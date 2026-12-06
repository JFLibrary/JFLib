// rendezvous -- NAT traversal (docs/TRANSPORT.md "NAT-Traversal"), without I/O: a netchan server as
// rendezvous, hole punching between two of its clients, and its relaying when that fails
//
//   Control::{WhoAmI, Seen, Register, Intro}, encode() / decode()   the control messages between a
//                                    client and its server, on the reliable channel (FLAG_CONTROL)
//   punch_mac(key, intro, flags), relay_addr(intro) / relay_intro(addr)
//   HostCore::new(HostConfig, secret, now)   one UDP socket's protocol: a ServerCore for the peers
//                                    (and clients) that come, ClientCores for links that go out (to
//                                    a rendezvous, to a peer)
//     .connect(addr, cfg, now) -> link   .register(via, locals, now)   .whoami(via, now)
//     .datagram(from, bytes, now)   .tick(now)   .take_out() -> (addr, bytes)   .poll_event()
//     .link(id) / .server()          the cores, to send and read; .pump(now) moves what they queued
//                                    to take_out
//
// The way (as ICE without its SDP, through netchan's own server):
// 1. Both peers have a connection to the same netchan server over UDP, from the socket they will
//    use for each other (HostCore).  WHOAMI asks the server for the address it sees (SEEN, like
//    STUN): the NAT's mapping towards the server, which a NAT with endpoint-independent mapping
//    also gives the peer; a symmetric one maps each destination apart, and the peer then sees
//    another address: the punches below find it when the other side's NAT lets the first punch in
//    (against a port-restricted or symmetric NAT it does not, and the guest goes through the
//    rendezvous).  REGISTER tells it the peer's addresses on its LAN and
//    the public key of the host's static key.
// 2. The server's app decides who meets whom (a lobby) and calls ServerCore::introduce(host,
//    guest): both get an INTRO with an id, a random punch key, the other's public and local
//    addresses and the payload a relayed connection has room for; the guest also the host's static
//    key, which it pins.
// 3. Both send PUNCH (26 bytes, its MAC under the punch key) every PUNCH_EVERY_US to every address
//    of the other; a punch that comes is answered once to where it came from (an address the
//    server could not see: a symmetric NAT's mapping for this peer).  Each side's NAT opens for the
//    other with its own punches.  The guest takes the first address a valid punch came from and
//    connects there with an ordinary netchan handshake; the host's ServerCore takes it as any
//    client, the keys pinned to the host's static key.
// 4. No punch within punch_ms, or the direct link ended before it connected (a replayed punch led
//    the guest elsewhere, the pinned key did not check, the NAT's mapping changed): the guest
//    connects through the server, once.  Its packets go in RELAYED
//    packets on its own connection to the server (sealed with those keys), the server checks that
//    the intro is the sender's and forwards them on the other's connection, under relay_bytes_per_s
//    per intro and the clients' rate limits.  A peer takes RELAYED packets of an intro only from the
//    rendezvous that made it, and the guest sends within the intro's room, whatever the host's
//    server takes.  Inside is the peers' own connection, sealed end to end under keys the server
//    does not have, as long as the guest pins the host's key: that key itself comes in the
//    rendezvous's INTRO, so against a rendezvous that lies the relay protects nothing, and a guest
//    without the key (no REGISTER) trusts the rendezvous outright.  The host's ServerCore sees the
//    guest at relay_addr(intro) (an address of 100::/64, the discard prefix: never a real one).
//    An intro too small for the relayed handshake (MIN_RELAY_PAYLOAD) is refused (Unsupported), so
//    is one whose INTRO no chunk could carry.
//
// What a NAT does to this (tested in apps/nettest --test nat): endpoint-independent mappings (full
// cone, restricted, port-restricted) always meet directly; a symmetric NAT meets a full cone or a
// restricted one through the answered punch; symmetric against port-restricted or symmetric is
// relayed.  Behind the same NAT the LAN addresses meet.  A punch proves that its sender has the
// intro's key; a replayed one can only lead the guest to the wrong address, where the pinned key
// fails (Reason::ServerKey).  A guest without the host's key (it did not REGISTER) therefore never
// connects directly, only through the rendezvous.  The host's socket sends punches to addresses
// that never wrote to it: with a PERMISSIONS file that needs net.connect for them (plat::policy;
// docs/TRANSPORT.md).
//
// One socket, many connections: a datagram goes to a link that has not ended, by its kind and token
// (CHALLENGE, ACCEPT and DENY to the link whose handshake nonce they answer, else the newest link of
// the address; a packet with a token to the link with that token); CONNECT, RESPONSE and tokens of no
// link go to the host's server.  So two links to one address may start at once, a link made again to
// the same address works, and a peer that connects from the address of a link out reaches the
// server.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec::Vec;

use plat::net::{IpAddr, SocketAddr};

use crate::endpoint::{ClientConfig, ClientCore, ClientEvent, Out, Route, ServerConfig, ServerCore, ServerEvent, State, RELAY_IDLE_US};
use crate::packet::{self, Packet, DATA_HEADER, PUNCH_ANSWER, PUNCH_HOST, TAG};
use crate::seal::Generator;

/// what a RELAYED packet adds to the packet it carries: the intro's id, and the header and tag of
/// the connection to the server
pub const RELAY_OVERHEAD: usize = 8 + DATA_HEADER + TAG;
/// the most LAN addresses a client registers
pub const MAX_LOCALS: usize = 4;
/// the smallest payload a rendezvous (and the links to it) may have for an intro: a RELAYED packet
/// must carry the peers' largest handshake packet and the intro's id
pub const MIN_RELAY_PAYLOAD: usize = 8 + packet::HANDSHAKE_SIZE;
/// how often a peer punches while it has not met the other (µs)
pub const PUNCH_EVERY_US: u64 = 50_000;
/// the intros a HostCore remembers (the oldest goes)
const MAX_INTROS: usize = 64;
/// the addresses a host reports punches from, per intro
const MAX_SEEN: usize = 8;

/// an introduction of two peers by their server (ClientEvent::Introduced)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intro {
    /// the intro's id: the PUNCH and RELAYED packets name it
    pub id: u64,
    /// whether this side hosts (accepts the other's connection) or is the guest (connects)
    pub host: bool,
    /// the key of the punches' MAC
    pub key: [u8; 32],
    /// the largest payload the peers' connection may have if it is relayed
    pub room: u16,
    /// (the guest) the host's static public key to pin, if it registered one
    pub peer_key: Option<[u8; 32]>,
    /// the other's address as the server sees it
    pub public: SocketAddr,
    /// the other's addresses on its LAN
    pub locals: Vec<SocketAddr>,
}

/// a control message between a client and its server (on the reliable channel, FLAG_CONTROL)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Control {
    /// the client asks which address the server sees
    WhoAmI,
    /// the server's answer
    Seen(SocketAddr),
    /// the client's LAN addresses and its static public key (for the guests it will host)
    Register { locals: Vec<SocketAddr>, key: Option<[u8; 32]> },
    /// the server introduces a peer
    Intro(Intro),
}

const C_WHOAMI: u8 = 1;
const C_SEEN: u8 = 2;
const C_REGISTER: u8 = 3;
const C_INTRO: u8 = 4;

fn put_addr(out: &mut Vec<u8>, a: &SocketAddr) {
    match a.ip {
        IpAddr::V4(b) => {
            out.push(4);
            out.extend_from_slice(&b);
        }
        IpAddr::V6(b) => {
            out.push(6);
            out.extend_from_slice(&b);
        }
    }
    out.extend_from_slice(&a.port.to_le_bytes());
}

fn put_key(out: &mut Vec<u8>, k: &Option<[u8; 32]>) {
    match k {
        Some(k) => {
            out.push(1);
            out.extend_from_slice(k);
        }
        None => out.push(0),
    }
}

/// a reader over untrusted bytes: None past their end
struct Rd<'a>(&'a [u8]);

impl Rd<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn arr<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut a = [0u8; N];
        a.copy_from_slice(self.take(N)?);
        Some(a)
    }

    fn addr(&mut self) -> Option<SocketAddr> {
        let ip = match self.u8()? {
            4 => IpAddr::V4(self.arr()?),
            6 => IpAddr::V6(self.arr()?),
            _ => return None,
        };
        Some(SocketAddr::new(ip, u16::from_le_bytes(self.arr()?)))
    }

    fn addrs(&mut self) -> Option<Vec<SocketAddr>> {
        let n = self.u8()? as usize;
        if n > MAX_LOCALS {
            return None;
        }
        (0..n).map(|_| self.addr()).collect()
    }

    fn key(&mut self) -> Option<Option<[u8; 32]>> {
        match self.u8()? {
            0 => Some(None),
            1 => Some(Some(self.arr()?)),
            _ => None,
        }
    }
}

impl Control {
    /// the message's bytes
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Control::WhoAmI => out.push(C_WHOAMI),
            Control::Seen(a) => {
                out.push(C_SEEN);
                put_addr(&mut out, a);
            }
            Control::Register { locals, key } => {
                out.push(C_REGISTER);
                let n = locals.len().min(MAX_LOCALS);
                out.push(n as u8);
                for a in &locals[..n] {
                    put_addr(&mut out, a);
                }
                put_key(&mut out, key);
            }
            Control::Intro(i) => {
                out.push(C_INTRO);
                out.extend_from_slice(&i.id.to_le_bytes());
                out.push(i.host as u8);
                out.extend_from_slice(&i.key);
                out.extend_from_slice(&i.room.to_le_bytes());
                put_key(&mut out, &i.peer_key);
                put_addr(&mut out, &i.public);
                let n = i.locals.len().min(MAX_LOCALS);
                out.push(n as u8);
                for a in &i.locals[..n] {
                    put_addr(&mut out, a);
                }
            }
        }
        out
    }

    /// read a message: None for anything that is not exactly one (an unknown kind too: a later
    /// version's message is ignored)
    pub fn decode(b: &[u8]) -> Option<Control> {
        let mut r = Rd(b);
        let c = match r.u8()? {
            C_WHOAMI => Control::WhoAmI,
            C_SEEN => Control::Seen(r.addr()?),
            C_REGISTER => Control::Register { locals: r.addrs()?, key: r.key()? },
            C_INTRO => {
                let id = u64::from_le_bytes(r.arr()?);
                let host = match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return None,
                };
                let key = r.arr()?;
                let room = u16::from_le_bytes(r.arr()?);
                let peer_key = r.key()?;
                let public = r.addr()?;
                let locals = r.addrs()?;
                Control::Intro(Intro { id, host, key, room, peer_key, public, locals })
            }
            _ => return None,
        };
        r.0.is_empty().then_some(c)
    }
}

/// the MAC of a PUNCH: the first 16 bytes of HMAC-SHA256 under the intro's key over the intro's id
/// and the flags
pub fn punch_mac(key: &[u8; 32], intro: u64, flags: u8) -> [u8; 16] {
    let mut d = [0u8; 22];
    d[..13].copy_from_slice(b"netchan punch");
    d[13..21].copy_from_slice(&intro.to_le_bytes());
    d[21] = flags;
    let h = crypto::hmac::hmac_sha256(key, &d);
    let mut m = [0u8; 16];
    m.copy_from_slice(&h[..16]);
    m
}

/// the address a host's ServerCore sees a relayed guest at: 100::/64 (RFC 6666, discard-only) with
/// the intro's id, port 0
pub fn relay_addr(intro: u64) -> SocketAddr {
    let mut a = [0u8; 16];
    a[0] = 1;
    a[8..].copy_from_slice(&intro.to_be_bytes());
    SocketAddr::new(IpAddr::V6(a), 0)
}

/// the intro of a relay_addr (None: a real address)
pub fn relay_intro(a: &SocketAddr) -> Option<u64> {
    match a.ip {
        IpAddr::V6(b) if b[0] == 1 && b[1..8].iter().all(|&x| x == 0) && a.port == 0 => Some(u64::from_be_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]])),
        _ => None,
    }
}

// ------------------------------------------------------------------ one socket: HostCore

/// a host's settings
#[derive(Clone, Copy, Debug)]
pub struct HostConfig {
    /// take connections on the socket (peers the rendezvous introduces, and any client): the
    /// server's settings; None: links that go out only
    pub server: Option<ServerConfig>,
    /// the links to peers (protocol, limits); its server_key is not used: a peer's pinned key is
    /// the one in the intro (the host's REGISTER), and a guest without one connects only through
    /// the rendezvous
    pub peer: ClientConfig,
    /// how long the guest punches before it connects through the rendezvous (ms); with the peer's
    /// connect_ms it should stay under the rendezvous's ServerConfig::intro_grace_ms, or the intro may
    /// be gone when the guest falls back
    pub punch_ms: u32,
    /// connect through the rendezvous when punching fails (its relay_bytes_per_s must allow it); such
    /// a link keeps to the payload the intro names, direct links and the server keep theirs
    pub relay: bool,
}

impl Default for HostConfig {
    fn default() -> Self {
        HostConfig { server: Some(ServerConfig::default()), peer: ClientConfig::default(), punch_ms: 3000, relay: true }
    }
}

/// what happened on a host
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HostEvent {
    /// an event of the server on the socket: peers (and clients) that connected here
    Server(ServerEvent),
    /// an event of a link that goes out (to a rendezvous, to a peer)
    Link { link: u32, event: ClientEvent },
    /// the rendezvous on link `via` introduced a peer: this side hosts it, or connects to it
    Introduced { via: u32, intro: u64, host: bool },
    /// a valid punch of the intro's peer came from `addr` (the host: its guest may connect from there)
    Punched { intro: u64, addr: SocketAddr },
    /// (the guest) the link to the introduced peer began: straight to `addr`, or relayed (None)
    Peer { intro: u64, link: u32, addr: Option<SocketAddr> },
}

/// what a host counted
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostStats {
    /// punches sent (answers included)
    pub punches: u64,
    /// punches that came for no intro, with a wrong MAC or from the wrong side
    pub bad_punches: u64,
    /// packets that went through the rendezvous, out and in
    pub relayed_out: u64,
    pub relayed_in: u64,
    /// relayed packets that did not fit or had nowhere to go
    pub relay_dropped: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Udp(SocketAddr),
    Relay { via: u32, intro: u64 },
}

struct Link {
    core: ClientCore,
    to: Target,
    connected: bool,
}

struct Punch {
    via: u32,
    host: bool,
    key: [u8; 32],
    room: usize,
    peer_key: Option<[u8; 32]>,
    cands: Vec<SocketAddr>,
    started: u64,
    // when it last punched (None: not yet; a first punch near the clock's zero waited 50 ms, past a
    // short punch_ms; CodeRabbit on #74)
    last: Option<u64>,
    // when it last answered a punch (None: not yet; at a clock near zero the first answer was held
    // back as if one had gone at zero; CodeRabbit on #74)
    last_answer: Option<u64>,
    seen: Vec<SocketAddr>,
    // (the guest) its link to the peer; done: punching is over; relayed: through the rendezvous
    // already (a direct link that fails falls back to it once)
    link: Option<u32>,
    done: bool,
    relayed: bool,
    // when a packet of the intro last went through the rendezvous (0: never)
    last_relay: u64,
}

/// one UDP socket's protocol (see the top of this file)
pub struct HostCore {
    cfg: HostConfig,
    server: Option<ServerCore>,
    links: BTreeMap<u32, Link>,
    next_link: u32,
    seeds: Generator,
    punches: BTreeMap<u64, Punch>,
    order: VecDeque<u64>,
    out: VecDeque<(SocketAddr, Vec<u8>)>,
    events: VecDeque<HostEvent>,
    stats: HostStats,
}

impl HostCore {
    /// a host; `secret`: 32 random bytes (the server's secret, its static key, the links' random
    /// bytes come from them; fixed in tests)
    pub fn new(cfg: HostConfig, secret: [u8; 32], now: u64) -> HostCore {
        // (the payloads stay as configured: a relayed link keeps to the intro's room by itself, its
        // own max_payload offered to the host's server and its sends capped (start_guest); cutting both
        // to what a rendezvous of 1200 relays held direct links under it too, CodeRabbit on #74)
        let derive = |label: &[u8]| crypto::hmac::hmac_sha256(&secret, label);
        let server = cfg.server.map(|s| {
            let mut sc = ServerCore::new(s, derive(b"netchan host server"), now);
            sc.set_static_key(derive(b"netchan host static"));
            sc
        });
        let seeds = Generator::new(&derive(b"netchan host links"));
        HostCore {
            cfg,
            server,
            links: BTreeMap::new(),
            next_link: 1,
            seeds,
            punches: BTreeMap::new(),
            order: VecDeque::new(),
            out: VecDeque::new(),
            events: VecDeque::new(),
            stats: HostStats::default(),
        }
    }

    /// the public half of the server's static key (the guests pin it; REGISTER tells the rendezvous)
    pub fn public_key(&self) -> Option<[u8; 32]> {
        // (the server's own: one set later with server().set_static_key counts; CodeRabbit on #74
        // found a copy taken at new() registered)
        self.server.as_ref().and_then(|s| s.public_key())
    }

    /// the server on the socket (None without HostConfig::server)
    pub fn server(&mut self) -> Option<&mut ServerCore> {
        self.server.as_mut()
    }

    /// a link that goes out (None once it ended and its Disconnected was passed on)
    pub fn link(&mut self, id: u32) -> Option<&mut ClientCore> {
        self.links.get_mut(&id).map(|l| &mut l.core)
    }

    /// the ids of the links
    pub fn links(&self) -> Vec<u32> {
        self.links.keys().copied().collect()
    }

    /// what the host counted
    pub fn stats(&self) -> HostStats {
        self.stats
    }

    /// a link to `addr` (a rendezvous, or any netchan server) -> its id; the handshake starts now
    pub fn connect(&mut self, addr: SocketAddr, cfg: ClientConfig, now: u64) -> u32 {
        self.add_link(Target::Udp(addr), cfg, None, now)
    }

    // `cap`: the largest payload the link sends
    fn add_link(&mut self, to: Target, cfg: ClientConfig, cap: Option<usize>, now: u64) -> u32 {
        let id = self.next_link;
        self.next_link = self.next_link.wrapping_add(1).max(1);
        let mut core = ClientCore::new(cfg, self.seeds.next_secret(), false);
        if let Some(c) = cap {
            core.cap_send(c);
        }
        core.start(now);
        self.links.insert(id, Link { core, to, connected: false });
        self.pump_link(id, now);
        id
    }

    /// ask the server of link `via` which address it sees (ClientEvent::Seen on that link)
    pub fn whoami(&mut self, via: u32, now: u64) -> Result<(), crate::Error> {
        let l = self.links.get_mut(&via).ok_or(crate::Error::NotConnected)?;
        l.core.whoami(now)?;
        self.pump_link(via, now);
        Ok(())
    }

    /// tell the rendezvous of link `via` this socket's LAN addresses and the server's public key
    pub fn register(&mut self, via: u32, locals: &[SocketAddr], now: u64) -> Result<(), crate::Error> {
        let key = self.public_key();
        let l = self.links.get_mut(&via).ok_or(crate::Error::NotConnected)?;
        l.core.register(locals, key, now)?;
        self.pump_link(via, now);
        Ok(())
    }

    /// a datagram that came to the socket
    pub fn datagram(&mut self, from: SocketAddr, data: &[u8], now: u64) {
        // (100::/64 is the relayed guests' inside the host: one from the network is forged)
        if relay_intro(&from).is_some() {
            self.stats.relay_dropped += 1;
            return;
        }
        let p = packet::parse(data);
        if let Some(Packet::Punch { intro, flags, mac }) = p {
            return self.on_punch(from, intro, flags, mac, now);
        }
        // a link of this address that has not ended (the newest first); what a server takes
        // (CONNECT, RESPONSE) goes to the host's server, a packet with a token to the link with that
        // token, else to the server (a review of #74: the first link of the address took all, also
        // an ended one, and a peer's CONNECT from the address of a link out)
        let live: Vec<u32> = self.links.iter().rev().filter(|(_, l)| l.to == Target::Udp(from) && !matches!(l.core.state(), State::Disconnected(_))).map(|(id, _)| *id).collect();
        let token = match p {
            Some(Packet::Data { token, .. } | Packet::Reliable { token, .. } | Packet::Fragment { token, .. } | Packet::Relayed { token, .. } | Packet::Disconnect { token, .. }) => Some(token),
            _ => None,
        };
        let link = match p {
            Some(Packet::Connect { .. } | Packet::Response { .. }) => None,
            // (by the nonce of the attempt they answer, CodeRabbit on #74; else the newest)
            Some(Packet::Challenge { nonce, .. } | Packet::Accept { nonce, .. } | Packet::Deny { nonce, .. }) => {
                live.iter().copied().find(|id| self.links.get(id).is_some_and(|l| l.core.handshake_nonce() == Some(nonce))).or(live.first().copied())
            }
            _ => match token {
                Some(t) => live.iter().copied().find(|id| self.links.get(id).is_some_and(|l| l.core.token() == Some(t))),
                None => live.first().copied(),
            }
            .or_else(|| if self.server.is_none() { live.first().copied() } else { None }),
        };
        if let Some(id) = link {
            if let Some(l) = self.links.get_mut(&id) {
                l.core.packet(data, now);
            }
            self.pump_link(id, now);
        } else if let Some(s) = self.server.as_mut() {
            s.datagram(from, data, now);
            self.pump_server(now);
        }
    }

    /// move what the links and the server queued (sends through link() and server()) to take_out,
    /// without ticking them
    pub fn pump(&mut self, now: u64) {
        let ids: Vec<u32> = self.links.keys().copied().collect();
        for id in ids {
            self.pump_link(id, now);
        }
        self.pump_server(now);
    }

    /// keep-alives, timeouts, resends, punches, the fall back to relaying
    pub fn tick(&mut self, now: u64) {
        let ids: Vec<u32> = self.links.keys().copied().collect();
        for id in ids {
            if let Some(l) = self.links.get_mut(&id) {
                l.core.tick(now);
            }
            self.pump_link(id, now);
        }
        if let Some(s) = self.server.as_mut() {
            s.tick(now);
        }
        self.pump_server(now);
        let intros: Vec<u64> = self.punches.keys().copied().collect();
        for intro in intros {
            self.punch_step(intro, now);
        }
    }

    /// the next datagram to send and where
    pub fn take_out(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        self.out.pop_front()
    }

    /// the next event
    pub fn poll_event(&mut self) -> Option<HostEvent> {
        self.events.pop_front()
    }

    fn send_punch(&mut self, to: SocketAddr, intro: u64, flags: u8) {
        let Some(p) = self.punches.get(&intro) else { return };
        let mac = punch_mac(&p.key, intro, flags);
        self.out.push_back((to, Packet::Punch { intro, flags, mac }.to_vec(false)));
        self.stats.punches += 1;
    }

    fn punch_step(&mut self, intro: u64, now: u64) {
        let Some(p) = self.punches.get(&intro) else { return };
        if p.done {
            return;
        }
        let limit = self.cfg.punch_ms as u64 * 1000;
        if !p.host && p.link.is_none() && now.saturating_sub(p.started) >= limit {
            // no punch came: through the rendezvous, or not at all
            let via = p.via;
            if self.cfg.relay && self.links.contains_key(&via) {
                self.start_guest(intro, None, now);
            } else if let Some(p) = self.punches.get_mut(&intro) {
                p.done = true;
            }
            return;
        }
        if p.host && now.saturating_sub(p.started) >= 2 * limit {
            if let Some(p) = self.punches.get_mut(&intro) {
                p.done = true;
            }
            return;
        }
        if p.last.is_some_and(|t| now.saturating_sub(t) < PUNCH_EVERY_US) {
            return;
        }
        let flags = if p.host { PUNCH_HOST } else { 0 };
        let cands = p.cands.clone();
        if let Some(p) = self.punches.get_mut(&intro) {
            p.last = Some(now);
        }
        for c in cands {
            self.send_punch(c, intro, flags);
        }
    }

    fn on_punch(&mut self, from: SocketAddr, intro: u64, flags: u8, mac: [u8; 16], now: u64) {
        let Some(p) = self.punches.get_mut(&intro) else {
            self.stats.bad_punches += 1;
            return;
        };
        // a punch of the other side, under the intro's key
        if (flags & PUNCH_HOST != 0) == p.host || flags & !(PUNCH_HOST | PUNCH_ANSWER) != 0 || !crypto::ct_eq(&mac, &punch_mac(&p.key, intro, flags)) {
            self.stats.bad_punches += 1;
            return;
        }
        let answer = flags & PUNCH_ANSWER == 0 && p.last_answer.is_none_or(|t| now.saturating_sub(t) >= 10_000);
        if answer {
            p.last_answer = Some(now);
        }
        let new = !p.seen.contains(&from) && p.seen.len() < MAX_SEEN;
        if new {
            p.seen.push(from);
        }
        let (host, start) = (p.host, !p.host && p.link.is_none() && !p.done);
        // (past punch_ms the guest goes through the rendezvous, also when the punch comes before the
        // tick that would decide it; CodeRabbit on #74)
        let late = now.saturating_sub(p.started) >= self.cfg.punch_ms as u64 * 1000;
        if answer {
            let f = PUNCH_ANSWER | if host { PUNCH_HOST } else { 0 };
            self.send_punch(from, intro, f);
        }
        if new {
            self.events.push_back(HostEvent::Punched { intro, addr: from });
        }
        if start && late {
            self.punch_step(intro, now);
        } else if start {
            self.start_guest(intro, Some(from), now);
        }
    }

    // (the guest) the link to the intro's peer: to `addr`, or relayed
    fn start_guest(&mut self, intro: u64, addr: Option<SocketAddr>, now: u64) {
        let Some(p) = self.punches.get_mut(&intro) else { return };
        p.done = true;
        let mut cfg = self.cfg.peer;
        // (only the intro's key: HostConfig::peer may be the rendezvous's config with its key)
        cfg.server_key = p.peer_key;
        // (the intro's room only through the rendezvous: a direct link keeps its payload;
        // CodeRabbit on #74)
        if addr.is_none() {
            cfg.max_payload = cfg.max_payload.min(p.room.max(1));
        }
        let (to, cap) = match addr {
            Some(a) => (Target::Udp(a), None),
            None => {
                p.relayed = true;
                // (what it sends, too: the host's server may take more than the rendezvous carries;
                // a review of #74 found the guest's larger packets dropped by send_relayed)
                (Target::Relay { via: p.via, intro }, Some(p.room.max(1)))
            }
        };
        let link = self.add_link(to, cfg, cap, now);
        if let Some(p) = self.punches.get_mut(&intro) {
            p.link = Some(link);
        }
        self.events.push_back(HostEvent::Peer { intro, link, addr });
    }

    fn on_intro(&mut self, via: u32, i: Intro, now: u64) {
        if self.punches.contains_key(&i.id) {
            return;
        }
        // room: the oldest intro that relays nothing goes; when all MAX_INTROS relay, the new one is
        // not taken (a review of #74: a relayed guest's entry went after 64 later intros).  One whose
        // rendezvous link has ended relays nothing any more, however lately it sent (a link to the
        // peer that is up already stays: it is not an entry here; CodeRabbit on #74)
        while self.order.len() >= MAX_INTROS {
            // (a guest's direct attempt still connecting keeps its entry: fall_back needs it when the
            // handshake fails, unless its rendezvous link has gone too; CodeRabbit on #74)
            let trying = |p: &Punch| !p.relayed && p.link.is_some_and(|l| self.links.get(&l).is_some_and(|k| !k.connected && matches!(k.to, Target::Udp(_))));
            let idle = self.order.iter().position(|o| {
                self.punches.get(o).is_none_or(|p| !self.links.contains_key(&p.via) || (!trying(p) && (p.last_relay == 0 || now.saturating_sub(p.last_relay) >= RELAY_IDLE_US)))
            });
            let Some(k) = idle else {
                self.stats.relay_dropped += 1;
                return;
            };
            if let Some(old) = self.order.remove(k) {
                self.punches.remove(&old);
            }
        }
        let mut cands: Vec<SocketAddr> = Vec::new();
        for a in i.locals.iter().chain(core::iter::once(&i.public)) {
            if !cands.contains(a) {
                cands.push(*a);
            }
        }
        // a guest without the host's key (it did not REGISTER) connects only through the rendezvous:
        // a direct link could not pin the host, and a replayed punch would lead it to anyone
        let (guest_unpinned, id, host) = (!i.host && i.peer_key.is_none(), i.id, i.host);
        self.punches.insert(
            i.id,
            Punch { via, host: i.host, key: i.key, room: i.room as usize, peer_key: i.peer_key, cands, started: now, last: None, last_answer: None, seen: Vec::new(), link: None, done: false, relayed: false, last_relay: 0 },
        );
        self.order.push_back(id);
        self.events.push_back(HostEvent::Introduced { via, intro: id, host });
        if guest_unpinned {
            if self.cfg.relay {
                self.start_guest(id, None, now);
            } else if let Some(p) = self.punches.get_mut(&id) {
                p.done = true;
            }
            return;
        }
        self.punch_step(id, now);
    }

    // a packet of the peer that came through the rendezvous on link `via`: only the intro's own
    // rendezvous may bring it (a review of #74: another server that knew the intro could put packets
    // into it)
    fn relayed_in(&mut self, via: u32, intro: u64, data: &[u8], now: u64) {
        let Some(p) = self.punches.get(&intro).filter(|p| p.via == via) else {
            self.stats.relay_dropped += 1;
            return;
        };
        // (where it goes: the host's server, or the guest's relayed link; only a packet handed on keeps
        // the entry busy and counts as relayed in: one dropped for a guest with a direct link held its
        // place for RELAY_IDLE_US, CodeRabbit on #74)
        let to_link = p.link.filter(|l| self.links.get(l).is_some_and(|l| matches!(l.to, Target::Relay { .. })));
        let to_server = p.host && self.server.is_some();
        if !to_server && to_link.is_none() {
            self.stats.relay_dropped += 1;
            return;
        }
        if let Some(p) = self.punches.get_mut(&intro) {
            p.last_relay = now;
        }
        self.stats.relayed_in += 1;
        if to_server {
            if let Some(s) = self.server.as_mut() {
                s.datagram(relay_addr(intro), data, now);
            }
            self.pump_server(now);
        } else if let Some(id) = to_link {
            if let Some(l) = self.links.get_mut(&id) {
                l.core.packet(data, now);
            }
            self.pump_link(id, now);
        }
    }

    // a packet for the intro's peer through the rendezvous on link `via`
    fn relay_out(&mut self, via: u32, intro: u64, data: &[u8], now: u64) {
        let Some(l) = self.links.get_mut(&via) else {
            self.stats.relay_dropped += 1;
            return;
        };
        if l.core.send_relayed(intro, data, now).is_err() {
            self.stats.relay_dropped += 1;
            return;
        }
        // (busy only once a packet went: one refused by send_relayed kept the entry for RELAY_IDLE_US;
        // CodeRabbit on #74)
        if let Some(p) = self.punches.get_mut(&intro) {
            p.last_relay = now;
        }
        let Some(l) = self.links.get_mut(&via) else { return };
        self.stats.relayed_out += 1;
        if let Target::Udp(a) = l.to {
            while let Some(b) = l.core.take_out() {
                self.out.push_back((a, b));
            }
        }
    }

    // (the guest) a direct link to a peer that ended before it connected: through the rendezvous
    fn fall_back(&mut self, link: u32, now: u64) {
        let never = self.links.get(&link).is_some_and(|l| !l.connected && matches!(l.to, Target::Udp(_)));
        let Some(intro) = self.punches.iter().find(|(_, p)| p.link == Some(link) && !p.host && !p.relayed).map(|(i, _)| *i) else { return };
        let via = self.punches.get(&intro).map_or(0, |p| p.via);
        if never && self.cfg.relay && self.links.contains_key(&via) {
            self.links.remove(&link);
            self.start_guest(intro, None, now);
        }
    }

    // a link's events and datagrams
    fn pump_link(&mut self, id: u32, now: u64) {
        let mut evs = Vec::new();
        if let Some(l) = self.links.get_mut(&id) {
            while let Some(e) = l.core.poll_event() {
                evs.push(e);
            }
        }
        for e in evs {
            match e {
                ClientEvent::Introduced(i) => self.on_intro(id, i, now),
                ClientEvent::Relayed { intro, data } => self.relayed_in(id, intro, &data, now),
                event => {
                    // (a link the app ended itself does not fall back; CodeRabbit on #74)
                    let ended = matches!(event, ClientEvent::Disconnected(ref r) if *r != crate::Reason::Local);
                    if matches!(event, ClientEvent::Connected) {
                        if let Some(l) = self.links.get_mut(&id) {
                            l.connected = true;
                        }
                    }
                    self.events.push_back(HostEvent::Link { link: id, event });
                    if ended {
                        self.fall_back(id, now);
                    }
                }
            }
        }
        let Some(l) = self.links.get_mut(&id) else { return };
        let mut outs = Vec::new();
        while let Some(b) = l.core.take_out() {
            outs.push(b);
        }
        let (to, ended) = (l.to, matches!(l.core.state(), State::Disconnected(_)));
        match to {
            Target::Udp(a) => self.out.extend(outs.into_iter().map(|b| (a, b))),
            Target::Relay { via, intro } => {
                for b in outs {
                    self.relay_out(via, intro, &b, now);
                }
            }
        }
        // (an ended link goes once its last events and datagrams are passed on; CodeRabbit on #74
        // found every link kept for good)
        if ended {
            self.links.remove(&id);
        }
    }

    // the server's events and datagrams (to a relayed guest through its intro's rendezvous)
    fn pump_server(&mut self, now: u64) {
        let Some(s) = self.server.as_mut() else { return };
        let mut outs = Vec::new();
        while let Some(o) = s.take_out() {
            if let Out::Send(Route::Udp(a), b) = o {
                outs.push((a, b));
            }
        }
        while let Some(e) = s.poll_event() {
            self.events.push_back(HostEvent::Server(e));
        }
        for (a, b) in outs {
            match relay_intro(&a) {
                Some(intro) => match self.punches.get(&intro).map(|p| p.via) {
                    Some(via) => self.relay_out(via, intro, &b, now),
                    None => self.stats.relay_dropped += 1,
                },
                None => self.out.push_back((a, b)),
            }
        }
    }
}

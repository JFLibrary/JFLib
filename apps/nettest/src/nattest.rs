// nattest -- lib/netchan's NAT traversal (rendezvous.rs) on a simulated internet with NATs: a
// rendezvous server (ServerCore) on a public address, two peers (HostCore) on private addresses
// behind NATs of every kind.  The NATs are the reference, modelled after RFC 4787: mapping
// endpoint-independent (full cone, restricted, port-restricted) or address-and-port-dependent
// (symmetric); filtering endpoint-independent (full cone), address-dependent (restricted) or
// address-and-port-dependent (port-restricted, symmetric); hairpinning on or off; a LAN behind one.
//
//   WHOAMI gives the NAT's mapping; for all 25 pairs of kinds (none, full, restricted, port-
//   restricted, symmetric) the peers meet: directly where a NAT lets them, through the rendezvous
//   where none can (symmetric against port-restricted or symmetric), and the expected one each
//   time; messages and reliable messages both ways, the host's server pinned by its static key;
//   behind one NAT through the LAN addresses, with and without hairpinning; hostile: punches with a
//   wrong MAC, a replayed punch from someone in the middle with a key of his own (the pinned key
//   refuses him, the guest falls back to the rendezvous), RELAYED of an intro that is not the
//   sender's, a flood of relayed packets against relay_bytes_per_s, intros of clients that are gone;
//   from the review of #74: RELAYED of an intro from another server (the same intro id), a link
//   made again to an address whose first one ended, a peer that connects from the address of a link
//   out, a rendezvous with a payload of 600 (the guest sends within the intro's room)

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use netchan::endpoint::{ClientConfig, ClientCore, ClientEvent, Out, Route, ServerConfig, ServerCore, ServerEvent, State};
use netchan::packet::{self, Packet};
use netchan::rendezvous::{relay_intro, HostConfig, HostCore, HostEvent};
use netchan::{Error, Reason};
use plat::net::{IpAddr, SocketAddr};

use crate::reltest::body;
use crate::{Ctx, Rng, PROTOCOL};

/// how a NAT maps and filters
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// no NAT: the peer has a public address
    None,
    /// endpoint-independent mapping and filtering
    Full,
    /// endpoint-independent mapping, address-dependent filtering
    Restricted,
    /// endpoint-independent mapping, address-and-port-dependent filtering
    PortRestricted,
    /// address-and-port-dependent mapping and filtering
    Symmetric,
}

const KINDS: [Kind; 5] = [Kind::None, Kind::Full, Kind::Restricted, Kind::PortRestricted, Kind::Symmetric];

/// one NAT: a public IPv4 address, the private network behind it (10.k.0.0/16)
struct Nat {
    kind: Kind,
    public: [u8; 4],
    net: u8,
    hairpin: bool,
    // mapping key (private, destination if symmetric) -> public port
    maps: BTreeMap<(SocketAddr, Option<SocketAddr>), u16>,
    // public port -> the private address and whom it sent to
    rev: BTreeMap<u16, (SocketAddr, BTreeSet<SocketAddr>)>,
    next_port: u16,
}

impl Nat {
    fn new(kind: Kind, k: u8, hairpin: bool) -> Nat {
        Nat { kind, public: [203, 0, 113, k], net: k, hairpin, maps: BTreeMap::new(), rev: BTreeMap::new(), next_port: 40_000 + k as u16 * 100 }
    }

    fn inside(&self, a: &SocketAddr) -> bool {
        matches!(a.ip, IpAddr::V4([10, n, _, _]) if n == self.net)
    }

    fn key(&self, from: SocketAddr, to: SocketAddr) -> (SocketAddr, Option<SocketAddr>) {
        (from, (self.kind == Kind::Symmetric).then_some(to))
    }

    /// a packet from `from` inside to `to` outside -> the source it leaves with
    fn out(&mut self, from: SocketAddr, to: SocketAddr) -> SocketAddr {
        let key = self.key(from, to);
        let port = match self.maps.get(&key) {
            Some(&p) => p,
            None => {
                let p = self.next_port;
                self.next_port += 1;
                self.maps.insert(key, p);
                self.rev.insert(p, (from, BTreeSet::new()));
                p
            }
        };
        if let Some(r) = self.rev.get_mut(&port) {
            r.1.insert(to);
        }
        SocketAddr::new(IpAddr::V4(self.public), port)
    }

    /// the source this NAT gives `from` towards `to` now, if it has one
    fn mapped(&self, from: SocketAddr, to: SocketAddr) -> Option<SocketAddr> {
        self.maps.get(&self.key(from, to)).map(|&p| SocketAddr::new(IpAddr::V4(self.public), p))
    }

    /// a packet from `from` to the public port `port` -> the private address it goes to (None:
    /// filtered, or no mapping)
    fn inbound(&self, port: u16, from: SocketAddr) -> Option<SocketAddr> {
        let (to, sent) = self.rev.get(&port)?;
        let ok = match self.kind {
            Kind::None | Kind::Full => true,
            Kind::Restricted => sent.iter().any(|s| s.ip == from.ip),
            Kind::PortRestricted | Kind::Symmetric => sent.contains(&from),
        };
        ok.then_some(*to)
    }
}

/// who is at an address
#[derive(Clone, Copy, PartialEq, Eq)]
enum Node {
    Rendezvous,
    Peer(usize),
    Mitm,
}

struct World {
    now: u64,
    rng: Rng,
    server: ServerCore,
    rv: SocketAddr,
    peers: Vec<(SocketAddr, Option<usize>, HostCore)>,
    nats: Vec<Nat>,
    /// someone in the middle: an address and a server of his own (a key of his own)
    mitm: Option<(SocketAddr, ServerCore)>,
    q: Vec<(u64, u64, SocketAddr, SocketAddr, Vec<u8>)>,
    order: u64,
    /// a datagram's way through the network (µs)
    delay: u64,
    /// every datagram a peer sent (to replay one)
    tap: Vec<(SocketAddr, SocketAddr, Vec<u8>)>,
    events: Vec<Vec<HostEvent>>,
    server_events: Vec<ServerEvent>,
}

fn host_cfg(punch_ms: u32) -> HostConfig {
    let scfg = ServerConfig { protocol: PROTOCOL, packets_per_s: 100_000, bytes_per_s: 1 << 28, timeout_ms: 10_000, ..ServerConfig::default() };
    let peer = ClientConfig { protocol: PROTOCOL, packets_per_s: 100_000, bytes_per_s: 1 << 28, timeout_ms: 10_000, connect_ms: 4000, ..ClientConfig::default() };
    HostConfig { server: Some(scfg), peer, punch_ms, relay: true }
}

fn rv_client() -> ClientConfig {
    ClientConfig { protocol: PROTOCOL, packets_per_s: 100_000, bytes_per_s: 1 << 28, timeout_ms: 10_000, ..ClientConfig::default() }
}

fn rv_server(relay: u32) -> ServerConfig {
    ServerConfig { protocol: PROTOCOL, packets_per_s: 100_000, bytes_per_s: 1 << 28, timeout_ms: 10_000, relay_bytes_per_s: relay, ..ServerConfig::default() }
}

impl World {
    fn new(seed: u64, relay: u32) -> World {
        World::with(seed, rv_server(relay))
    }

    /// a world whose rendezvous has this config
    fn with(seed: u64, scfg: ServerConfig) -> World {
        World::at(seed, scfg, 1_000_000_000)
    }

    /// a world whose clock starts at `now`
    fn at(seed: u64, scfg: ServerConfig, now: u64) -> World {
        World {
            now,
            rng: Rng::new(seed),
            server: ServerCore::new(scfg, [seed as u8; 32], now),
            rv: SocketAddr::new(IpAddr::V4([198, 51, 100, 1]), 7000),
            peers: Vec::new(),
            nats: Vec::new(),
            mitm: None,
            q: Vec::new(),
            order: 0,
            delay: 10_000,
            tap: Vec::new(),
            events: Vec::new(),
            server_events: Vec::new(),
        }
    }

    fn nat(&mut self, kind: Kind, hairpin: bool) -> Option<usize> {
        if kind == Kind::None {
            return None;
        }
        self.nats.push(Nat::new(kind, self.nats.len() as u8 + 1, hairpin));
        Some(self.nats.len() - 1)
    }

    /// a peer behind `nat` (None: on a public address) -> its index
    fn peer(&mut self, nat: Option<usize>, cfg: HostConfig) -> usize {
        let i = self.peers.len();
        let addr = match nat {
            Some(n) => SocketAddr::new(IpAddr::V4([10, self.nats[n].net, 0, 10 + i as u8]), 5000),
            None => SocketAddr::new(IpAddr::V4([192, 0, 2, 10 + i as u8]), 5000),
        };
        let mut secret = [0u8; 32];
        secret[..8].copy_from_slice(&self.rng.next_u64().to_le_bytes());
        self.peers.push((addr, nat, HostCore::new(cfg, secret, self.now)));
        self.events.push(Vec::new());
        i
    }

    fn node_at(&self, a: &SocketAddr) -> Option<Node> {
        if *a == self.rv {
            return Some(Node::Rendezvous);
        }
        if self.mitm.as_ref().is_some_and(|m| m.0 == *a) {
            return Some(Node::Mitm);
        }
        self.peers.iter().position(|p| p.0 == *a).map(Node::Peer)
    }

    /// a datagram from `from` (a node's own address) to `to`: through the NATs on its way
    fn send(&mut self, from: SocketAddr, to: SocketAddr, b: Vec<u8>) {
        let src_nat = self.nats.iter().position(|n| n.inside(&from));
        let mut src = from;
        if let Some(n) = src_nat {
            if self.nats[n].inside(&to) {
                // on the same LAN: straight there
                return self.queue(from, to, b);
            }
            if to.ip == IpAddr::V4(self.nats[n].public) && !self.nats[n].hairpin {
                return;
            }
            src = self.nats[n].out(from, to);
        }
        // (a private address of another LAN is not reachable from the internet)
        if matches!(to.ip, IpAddr::V4([10, ..])) {
            return;
        }
        // the destination's NAT
        let dst = match self.nats.iter().position(|n| to.ip == IpAddr::V4(n.public)) {
            Some(n) => match self.nats[n].inbound(to.port, src) {
                Some(p) => p,
                None => return,
            },
            None => to,
        };
        self.queue(src, dst, b);
    }

    fn queue(&mut self, src: SocketAddr, dst: SocketAddr, b: Vec<u8>) {
        self.order += 1;
        self.q.push((self.now + self.delay, self.order, src, dst, b));
    }

    fn flush(&mut self) {
        while let Some(o) = self.server.take_out() {
            if let Out::Send(Route::Udp(a), b) = o {
                let rv = self.rv;
                self.send(rv, a, b);
            }
        }
        for i in 0..self.peers.len() {
            while let Some((to, b)) = self.peers[i].2.take_out() {
                let from = self.peers[i].0;
                self.tap.push((from, to, b.clone()));
                self.send(from, to, b);
            }
        }
        if let Some((a, mut s)) = self.mitm.take() {
            while let Some(o) = s.take_out() {
                if let Out::Send(Route::Udp(to), b) = o {
                    self.send(a, to, b);
                }
            }
            self.mitm = Some((a, s));
        }
    }

    fn step(&mut self, dt: u64) {
        self.now += dt;
        let now = self.now;
        let mut due = Vec::new();
        let mut i = 0;
        while i < self.q.len() {
            if self.q[i].0 <= now {
                due.push(self.q.swap_remove(i));
            } else {
                i += 1;
            }
        }
        due.sort_by_key(|d| (d.0, d.1));
        for (_, _, src, dst, b) in due {
            match self.node_at(&dst) {
                Some(Node::Rendezvous) => self.server.datagram(src, &b, now),
                Some(Node::Peer(p)) => self.peers[p].2.datagram(src, &b, now),
                Some(Node::Mitm) => {
                    if let Some(m) = self.mitm.as_mut() {
                        m.1.datagram(src, &b, now);
                    }
                }
                None => {}
            }
        }
        self.server.tick(now);
        for p in self.peers.iter_mut() {
            p.2.tick(now);
        }
        if let Some(m) = self.mitm.as_mut() {
            m.1.tick(now);
            while m.1.poll_event().is_some() {}
        }
        while let Some(e) = self.server.poll_event() {
            self.server_events.push(e);
        }
        for (k, p) in self.peers.iter_mut().enumerate() {
            while let Some(e) = p.2.poll_event() {
                self.events[k].push(e);
            }
        }
        self.flush();
    }

    fn run_until(&mut self, ms: u64, mut done: impl FnMut(&World) -> bool) -> bool {
        for _ in 0..ms {
            self.step(1000);
            if done(self) {
                return true;
            }
        }
        false
    }

    /// the address the rendezvous sees peer `i` at (its NAT's mapping towards it)
    fn seen_at(&self, i: usize) -> SocketAddr {
        let (addr, nat, _) = &self.peers[i];
        match nat {
            Some(n) => self.nats[*n].mapped(*addr, self.rv).unwrap_or(*addr),
            None => *addr,
        }
    }

    /// the rendezvous's id of peer `i`
    fn id_of(&self, i: usize) -> Option<u32> {
        let at = self.seen_at(i);
        self.server.ids().into_iter().find(|&id| self.server.peer(id).is_some_and(|p| p.1 == Some(at)))
    }
}

/// what a meeting came to
struct Met {
    direct: bool,
    // both sides see the same way: the guest a direct address and the host a real one, or the guest
    // none and the host the intro's relay address (CodeRabbit on #74)
    consistent: bool,
    seen_ok: bool,
    messages: bool,
    reliable: bool,
    pinned: bool,
    // the guest went to the host's LAN address and the host's server saw the guest's
    lan: bool,
}

/// two peers behind `a` (the host) and `b` (the guest) meet through the rendezvous
fn meet(seed: u64, a: Kind, b: Kind, same_nat: Option<bool>, relay: u32) -> Option<Met> {
    let mut w = World::new(seed, relay);
    let (na, nb) = match same_nat {
        Some(hairpin) => {
            let n = w.nat(a, hairpin);
            (n, n)
        }
        None => (w.nat(a, false), w.nat(b, false)),
    };
    let h = w.peer(na, host_cfg(3000));
    let g = w.peer(nb, host_cfg(3000));
    let rv = w.rv;
    let now = w.now;
    let lh = w.peers[h].2.connect(rv, rv_client(), now);
    let lg = w.peers[g].2.connect(rv, rv_client(), now);
    w.flush();
    let up = |w: &World, i: usize, l: u32| w.events[i].iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Connected } if *link == l));
    if !w.run_until(3000, |w| up(w, h, lh) && up(w, g, lg)) {
        return None;
    }
    // the rendezvous: who we are, the LAN address and the host's key
    let now = w.now;
    for (i, l) in [(h, lh), (g, lg)] {
        let local = w.peers[i].0;
        let _ = w.peers[i].2.register(l, &[local], now);
        let _ = w.peers[i].2.whoami(l, now);
    }
    w.flush();
    let seen = |w: &World, i: usize| w.events[i].iter().find_map(|e| if let HostEvent::Link { event: ClientEvent::Seen(a), .. } = e { Some(*a) } else { None });
    w.run_until(1000, |w| seen(w, h).is_some() && seen(w, g).is_some());
    let seen_ok = seen(&w, h) == Some(w.seen_at(h)) && seen(&w, g) == Some(w.seen_at(g));
    let (ih, ig) = (w.id_of(h)?, w.id_of(g)?);
    let now = w.now;
    let intro = w.server.introduce(ih, ig, now).ok()?;
    w.flush();
    // the guest's link to the host, and the host's server takes it
    // (the newest: a direct link that failed is followed by a relayed one)
    let peer_link = |w: &World| w.events[g].iter().rev().find_map(|e| if let HostEvent::Peer { intro: i, link, addr } = e { (*i == intro).then_some((*link, *addr)) } else { None });
    let ok = w.run_until(10_000, |w| {
        let Some((pl, _)) = peer_link(w) else { return false };
        up(w, g, pl) && w.events[h].iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Connected { .. })))
    });
    if !ok {
        return None;
    }
    let (pl, addr) = peer_link(&w)?;
    let sid = w.events[h].iter().find_map(|e| if let HostEvent::Server(ServerEvent::Connected { id, .. }) = e { Some(*id) } else { None })?;
    // what the host's server sees: a real address, or the intro's relay address
    let host_saw = w.peers[h].2.server().and_then(|s| s.peer(sid)).and_then(|p| p.1);
    let direct = addr.is_some() && host_saw.is_some_and(|a| relay_intro(&a).is_none());
    let consistent = direct || (addr.is_none() && host_saw.is_some_and(|a| relay_intro(&a) == Some(intro)));
    // messages both ways, and reliable ones
    let now = w.now;
    let mut sent_up = 0;
    for k in 0..20u64 {
        if w.peers[g].2.link(pl).is_some_and(|c| c.send(&body(k, 50 + k as usize * 40), now).is_ok()) {
            sent_up += 1;
        }
        if let Some(s) = w.peers[h].2.server() {
            let _ = s.send(sid, &body(100 + k, 30 + k as usize * 50), now);
        }
    }
    if let Some(c) = w.peers[g].2.link(pl) {
        let _ = c.send_reliable(&body(500, 5000), now);
    }
    if let Some(s) = w.peers[h].2.server() {
        let _ = s.send_reliable(sid, &body(600, 7000), now);
    }
    w.flush();
    w.run_until(2000, |_| false);
    // (each message against what was sent, byte for byte: a valid body of another length or number
    // passed; one that comes twice fails it, the reliable ones too.  CodeRabbit on #74)
    let up_sent: BTreeSet<Vec<u8>> = (0..20u64).map(|k| body(k, 50 + k as usize * 40)).collect();
    let down_sent: BTreeSet<Vec<u8>> = (0..20u64).map(|k| body(100 + k, 30 + k as usize * 50)).collect();
    let (rel_up_sent, rel_down_sent) = (body(500, 5000), body(600, 7000));
    let (mut up_got, mut down_got, mut rel_up, mut rel_down) = (BTreeSet::new(), BTreeSet::new(), 0u32, 0u32);
    let (mut twice, mut foreign) = (0u32, 0u32);
    for e in &w.events[h] {
        match e {
            HostEvent::Server(ServerEvent::Message { data, .. }) => {
                foreign += !up_sent.contains(data) as u32;
                twice += !up_got.insert(data.clone()) as u32;
            }
            HostEvent::Server(ServerEvent::Reliable { data, .. }) => {
                if *data == rel_up_sent { rel_up += 1 } else { foreign += 1 }
            }
            _ => {}
        }
    }
    for e in &w.events[g] {
        match e {
            HostEvent::Link { link, event: ClientEvent::Message { data, .. } } if *link == pl => {
                foreign += !down_sent.contains(data) as u32;
                twice += !down_got.insert(data.clone()) as u32;
            }
            HostEvent::Link { link, event: ClientEvent::Reliable(data) } if *link == pl => {
                if *data == rel_down_sent { rel_down += 1 } else { foreign += 1 }
            }
            _ => {}
        }
    }
    let messages = sent_up == 20 && twice == 0 && foreign == 0 && up_got.len() == 20 && down_got.len() == 20;
    // the guest pinned the host's key: its link is sealed with it (a server without it is refused)
    let pinned = w.peers[g].2.link(pl).is_some_and(|c| c.state() == State::Connected) && w.peers[h].2.public_key().is_some();
    let lan = addr == Some(w.peers[h].0) && host_saw == Some(w.peers[g].0);
    Some(Met { direct, consistent, seen_ok, messages, reliable: rel_up == 1 && rel_down == 1, pinned, lan })
}

/// whether two NATs let their peers meet directly (RFC 4787's behaviours with answered punches)
fn direct_expected(a: Kind, b: Kind) -> bool {
    let hard = |k: Kind| matches!(k, Kind::PortRestricted | Kind::Symmetric);
    !((a == Kind::Symmetric && hard(b)) || (b == Kind::Symmetric && hard(a)))
}

fn matrix(c: &mut Ctx) {
    let mut table = String::new();
    for (i, &a) in KINDS.iter().enumerate() {
        for (j, &b) in KINDS.iter().enumerate() {
            let m = meet(100 + (i * 5 + j) as u64, a, b, None, 1 << 20);
            let want = direct_expected(a, b);
            let ok = m.as_ref().is_some_and(|m| m.direct == want && m.consistent && m.seen_ok && m.messages && m.reliable && m.pinned);
            c.check(ok, || match &m {
                None => format!("nat {:?} -> {:?}: they did not meet", a, b),
                Some(m) => format!("nat {:?} -> {:?}: direct {} (expected {}, both sides alike {}), seen {}, messages {}, reliable {}, pinned {}", a, b, m.direct, want, m.consistent, m.seen_ok, m.messages, m.reliable, m.pinned),
            });
            table.push(match &m {
                Some(m) if m.direct => 'D',
                Some(_) => 'R',
                None => '-',
            });
        }
        table.push(' ');
    }
    crate::out(&format!("  nat matrix (host rows none full restricted port-restricted symmetric, guest columns; D direct, R relayed): {}\n", table.trim_end()));
}

fn same_nat(c: &mut Ctx) {
    for (kind, hairpin) in [(Kind::PortRestricted, false), (Kind::Symmetric, false), (Kind::Full, true)] {
        let m = meet(300, kind, kind, Some(hairpin), 1 << 20);
        // (by their LAN addresses, both ways: with hairpinning they could also meet by the NAT's public
        // ones; CodeRabbit on #74)
        c.check(m.as_ref().is_some_and(|m| m.direct && m.lan && m.messages && m.reliable), || format!("nat: two peers behind one {:?} NAT (hairpin {}) did not meet directly over the LAN", kind, hairpin));
    }
}

/// a world with host and guest connected to the rendezvous and introduced -> (world, host, guest,
/// intro, the guest's link to the rendezvous)
fn introduced(seed: u64, a: Kind, b: Kind, relay: u32, punch_ms: u32) -> Option<(World, usize, usize, u64, u32)> {
    introduced_in(World::new(seed, relay), a, b, punch_ms)
}

/// a host behind `a` and a guest behind `b` registered with the rendezvous of `w` and introduced ->
/// the world, the host, the guest, the intro, the guest's link to the rendezvous
fn introduced_in(mut w: World, a: Kind, b: Kind, punch_ms: u32) -> Option<(World, usize, usize, u64, u32)> {
    let (na, nb) = (w.nat(a, false), w.nat(b, false));
    let h = w.peer(na, host_cfg(punch_ms));
    let g = w.peer(nb, host_cfg(punch_ms));
    let rv = w.rv;
    let now = w.now;
    let lh = w.peers[h].2.connect(rv, rv_client(), now);
    let lg = w.peers[g].2.connect(rv, rv_client(), now);
    w.flush();
    w.run_until(2000, |_| false);
    let now = w.now;
    let _ = w.peers[h].2.register(lh, &[], now);
    let _ = w.peers[g].2.register(lg, &[], now);
    w.flush();
    w.run_until(200, |_| false);
    let (ih, ig) = (w.id_of(h)?, w.id_of(g)?);
    let now = w.now;
    let intro = w.server.introduce(ih, ig, now).ok()?;
    w.flush();
    Some((w, h, g, intro, lg))
}

fn link_up(w: &World, i: usize, l: u32) -> bool {
    w.events[i].iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Connected } if *link == l))
}

fn hostile(c: &mut Ctx) {
    // punches with a wrong MAC, from someone else: counted, nothing follows (once the guest has the
    // intro, before a real punch came: a review of #74 found the punches reaching it before the
    // INTRO, where any punch of an unknown intro is dropped, MAC or not)
    if let Some((mut w, _h, g, intro, _)) = introduced(400, Kind::PortRestricted, Kind::Symmetric, 1 << 20, 3000) {
        let knows = w.run_until(500, |w| w.events[g].iter().any(|e| matches!(e, HostEvent::Introduced { intro: i, .. } if *i == intro)));
        let evil = SocketAddr::new(IpAddr::V4([192, 0, 2, 99]), 666);
        let before = w.peers[g].2.stats().bad_punches;
        let now = w.now;
        for f in [0u8, packet::PUNCH_HOST, packet::PUNCH_HOST | packet::PUNCH_ANSWER] {
            let b = Packet::Punch { intro, flags: f, mac: [7; 16] }.to_vec(false);
            w.peers[g].2.datagram(evil, &b, now);
        }
        let bad = w.peers[g].2.stats().bad_punches - before;
        w.step(1000);
        let led = w.events[g].iter().any(|e| matches!(e, HostEvent::Peer { addr: Some(a), .. } if *a == evil));
        c.check(knows && bad == 3 && !led, || format!("nat: 3 forged punches after the intro (it came: {}): {} counted, the guest went to the forger: {}", knows, bad, led));
    } else {
        c.check(false, || String::from("nat: forged punches: no intro"));
    }
    // someone in the middle replays the host's punch from his own address and answers the guest's
    // handshake with a server of his own: the pinned key refuses him, the guest falls back to the
    // rendezvous and meets the host there
    if let Some((mut w, h, g, intro, _)) = introduced(401, Kind::Full, Kind::Full, 1 << 20, 3000) {
        let evil = SocketAddr::new(IpAddr::V4([192, 0, 2, 66]), 4444);
        let mut ms = ServerCore::new(host_cfg(0).server.unwrap_or_default(), [66; 32], w.now);
        ms.set_static_key([67; 32]);
        w.mitm = Some((evil, ms));
        // the host's first punch, replayed to the guest before it arrives (10 ms later)
        let hp = |w: &World| w.tap.iter().find(|t| t.0 == w.peers[h].0 && matches!(packet::parse(&t.2), Some(Packet::Punch { .. }))).map(|t| t.2.clone());
        w.run_until(200, |w| hp(w).is_some());
        let real = hp(&w);
        let ok_replay = real.is_some();
        if let Some(b) = real {
            let now = w.now;
            w.peers[g].2.datagram(evil, &b, now);
            w.flush();
        }
        // (met: the host's server took the guest, and the guest's relayed link of this intro has its
        // ACCEPT; CodeRabbit on #74)
        let relayed_link = |w: &World| w.events[g].iter().find_map(|e| if let HostEvent::Peer { intro: i, addr: None, link } = e { (*i == intro).then_some(*link) } else { None });
        let up = w.run_until(15_000, |w| w.events[h].iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Connected { .. }))) && relayed_link(w).is_some_and(|l| link_up(w, g, l)));
        let refused = w.events[g].iter().any(|e| matches!(e, HostEvent::Link { event: ClientEvent::Disconnected(Reason::ServerKey), .. }));
        let relayed = relayed_link(&w).is_some();
        c.check(ok_replay && up && refused && relayed, || format!("nat: a replayed punch to someone in the middle: replayed {}, refused by the key {}, relayed after {}, met {}", ok_replay, refused, relayed, up));
    } else {
        c.check(false, || String::from("nat: middle: no intro"));
    }
    // RELAYED of an intro that is not the sender's: not forwarded
    if let Some((mut w, _h, _g, intro, _)) = introduced(402, Kind::Symmetric, Kind::Symmetric, 1 << 20, 3000) {
        let third = w.peer(None, host_cfg(3000));
        let rv = w.rv;
        let now = w.now;
        let l3 = w.peers[third].2.connect(rv, rv_client(), now);
        w.flush();
        w.run_until(1500, |_| false);
        let before = (w.server.server_stats().relayed, w.server.server_stats().relay_dropped);
        let now = w.now;
        let sent = w.peers[third].2.link(l3).map(|c| c.send_relayed(intro, &[9u8; 100], now));
        w.flush();
        w.run_until(200, |_| false);
        let st = w.server.server_stats();
        c.check(sent == Some(Ok(())) && st.relay_dropped == before.1 + 1 && st.relayed == before.0, || format!("nat: RELAYED of another's intro: sent {:?}, dropped {} -> {}, relayed {} -> {}", sent, before.1, st.relay_dropped, before.0, st.relayed));
        // intros of a client that is gone, of one with itself
        let id3 = w.server.ids().into_iter().max().unwrap_or(0);
        let now = w.now;
        c.check(w.server.introduce(id3, 9999, now) == Err(Error::NotConnected) && w.server.introduce(id3, id3, now) == Err(Error::Unsupported), || String::from("nat: introduce with a client that is gone, or with itself"));
    } else {
        c.check(false, || String::from("nat: foreign relay: no intro"));
    }
    // a flood through the rendezvous against relay_bytes_per_s 4000: the rest dropped
    if let Some((mut w, h, g, _intro, _)) = introduced(403, Kind::Symmetric, Kind::Symmetric, 4000, 3000) {
        let met = w.run_until(10_000, |w| w.events[h].iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Connected { .. }))));
        let pl = w.events[g].iter().rev().find_map(|e| if let HostEvent::Peer { link, .. } = e { Some(*link) } else { None });
        let before = w.server.server_stats();
        let got_before = w.events[h].iter().filter(|e| matches!(e, HostEvent::Server(ServerEvent::Message { data, .. }) if data.len() == 500)).count();
        let t0 = w.now;
        for _ in 0..3000 {
            let now = w.now;
            if let Some(c) = pl.and_then(|l| w.peers[g].2.link(l)) {
                let _ = c.send(&[5u8; 500], now);
            }
            w.flush();
            w.step(1000);
        }
        let st = w.server.server_stats();
        let secs = (w.now - t0) as f64 / 1e6;
        let got = w.events[h].iter().filter(|e| matches!(e, HostEvent::Server(ServerEvent::Message { data, .. }) if data.len() == 500)).count() - got_before;
        // (each forwarded message: the intro and a sealed packet, 537 bytes; the bucket holds 2 s)
        let most = ((secs + 2.0) * 4000.0 / 537.0) as usize + 1;
        c.check(met && st.relay_dropped > before.relay_dropped && got <= most && got > 0, || format!("nat: a relayed flood at 4000 B/s: {} messages came through in {:.1} s (at most {}), {} dropped", got, secs, most, st.relay_dropped - before.relay_dropped));
    } else {
        c.check(false, || String::from("nat: flood: no intro"));
    }
}

/// the review of #74: the rendezvous that made an intro is the only one to bring its RELAYED; links
/// to one address one after the other, and both ways between two hosts; the relayed guest's sends
/// within the intro's room
fn review74(c: &mut Ctx) {
    // a second server with the rendezvous's secret makes an intro of the same id between the host and
    // a third peer, and forwards that peer's RELAYED to the host: dropped there
    if let Some((mut w, h, _g, intro, _)) = introduced(404, Kind::Symmetric, Kind::Symmetric, 1 << 20, 3000) {
        let b_addr = SocketAddr::new(IpAddr::V4([192, 0, 2, 77]), 7000);
        w.mitm = Some((b_addr, ServerCore::new(rv_server(1 << 20), [404u64 as u8; 32], w.now)));
        let third = w.peer(None, host_cfg(3000));
        let now = w.now;
        let _ = w.peers[h].2.connect(b_addr, rv_client(), now);
        let l3 = w.peers[third].2.connect(b_addr, rv_client(), now);
        w.flush();
        w.run_until(1500, |w| w.mitm.as_ref().is_some_and(|m| m.1.ids().len() >= 2));
        let a3 = w.peers[third].0;
        let ids = w.mitm.as_ref().map(|m| m.1.ids()).unwrap_or_default();
        let id3 = ids.iter().copied().find(|&id| w.mitm.as_ref().is_some_and(|m| m.1.peer(id).is_some_and(|p| p.1 == Some(a3))));
        let idh = ids.iter().copied().find(|&id| Some(id) != id3);
        let now = w.now;
        let same = match (idh, id3, w.mitm.as_mut()) {
            (Some(x), Some(y), Some(m)) => m.1.introduce(x, y, now).ok() == Some(intro),
            _ => false,
        };
        w.flush();
        w.run_until(100, |_| false);
        let before = w.peers[h].2.stats();
        let now = w.now;
        let sent = w.peers[third].2.link(l3).map(|l| l.send_relayed(intro, &[9u8; 100], now));
        w.flush();
        w.run_until(200, |_| false);
        let st = w.peers[h].2.stats();
        // (more than one: the third peer, knowing no key of the host, also tries the relay through B)
        c.check(same && sent == Some(Ok(())) && st.relay_dropped > before.relay_dropped && st.relayed_in == before.relayed_in, || {
            format!("nat: RELAYED of the intro from another server: same id {}, sent {:?}, dropped {} -> {}, taken {} -> {}", same, sent, before.relay_dropped, st.relay_dropped, before.relayed_in, st.relayed_in)
        });
    } else {
        c.check(false, || String::from("nat: RELAYED from another server: no intro"));
    }
    // a link to the rendezvous ends; a new one to the same address connects (the replies went to the
    // first link of the address, the ended one)
    let mut w = World::new(405, 1 << 20);
    let p = w.peer(None, host_cfg(3000));
    let rv = w.rv;
    let now = w.now;
    let l1 = w.peers[p].2.connect(rv, rv_client(), now);
    w.flush();
    let first = w.run_until(1000, |w| link_up(w, p, l1));
    if let Some(id) = w.id_of(p) {
        w.server.disconnect(id, packet::BYE_NORMAL);
    }
    w.flush();
    let ended = w.run_until(500, |w| w.events[p].iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Disconnected(_) } if *link == l1)));
    // (and the ended link is gone, CodeRabbit on #74: every link stayed for good)
    let ended = ended && !w.peers[p].2.links().contains(&l1);
    let now = w.now;
    let l2 = w.peers[p].2.connect(rv, rv_client(), now);
    w.flush();
    let second = w.run_until(2000, |w| link_up(w, p, l2));
    c.check(first && ended && second, || format!("nat: a link again to the same address: first {}, ended {}, the second connected {}", first, ended, second));
    // two hosts, a link each way between the same two sockets: the second host's CONNECT reaches the
    // first one's server (not its link out), and messages go both ways on both
    let mut w = World::new(406, 1 << 20);
    let (p, q) = (w.peer(None, host_cfg(3000)), w.peer(None, host_cfg(3000)));
    let (ap, aq) = (w.peers[p].0, w.peers[q].0);
    let now = w.now;
    let lpq = w.peers[p].2.connect(aq, rv_client(), now);
    w.flush();
    let out_up = w.run_until(1000, |w| link_up(w, p, lpq));
    let now = w.now;
    let lqp = w.peers[q].2.connect(ap, rv_client(), now);
    w.flush();
    let in_up = w.run_until(2000, |w| link_up(w, q, lqp));
    let now = w.now;
    let s1 = w.peers[p].2.link(lpq).map(|l| l.send(b"p to q", now));
    let s2 = w.peers[q].2.link(lqp).map(|l| l.send(b"q to p", now));
    w.flush();
    let got = |w: &World, i: usize, m: &[u8]| w.events[i].iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Message { data, .. }) if data == m));
    let both = w.run_until(500, |w| got(w, q, b"p to q") && got(w, p, b"q to p"));
    c.check(out_up && in_up && s1.as_ref().is_some_and(|s| s.is_ok()) && s2.as_ref().is_some_and(|s| s.is_ok()) && both, || {
        format!("nat: links both ways between two hosts: out {}, in {}, messages both ways {}", out_up, in_up, both)
    });
    // a rendezvous with a payload of 600: the intro's room is 563, and the relayed guest sends 1000
    // bytes in pieces of it (it sent one packet of the host's 1163, which the rendezvous could not
    // carry)
    let w = World::with(407, ServerConfig { max_payload: 600, ..rv_server(1 << 20) });
    if let Some((mut w, h, g, _intro, _)) = introduced_in(w, Kind::Symmetric, Kind::Symmetric, 3000) {
        let peer = |w: &World| w.events[g].iter().rev().find_map(|e| if let HostEvent::Peer { link, addr: None, .. } = e { Some(*link) } else { None });
        let met = w.run_until(10_000, |w| w.events[h].iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Connected { .. }))) && peer(w).is_some_and(|l| link_up(w, g, l)));
        let pl = peer(&w);
        let now = w.now;
        let room = pl.and_then(|l| w.peers[g].2.link(l)).map(|c| c.max_payload());
        let sent = pl.and_then(|l| w.peers[g].2.link(l)).map(|c| c.send(&[6u8; 1000], now));
        w.flush();
        let got = w.run_until(1000, |w| w.events[h].iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Message { data, .. }) if data.len() == 1000)));
        c.check(met && room == Some(563) && sent.as_ref().is_some_and(|s| s.is_ok()) && got, || {
            format!("nat: relayed through a rendezvous of 600: met {}, the guest sends {:?} a packet, 1000 bytes sent {:?}, arrived {}", met, room, sent, got)
        });
    } else {
        c.check(false, || String::from("nat: rendezvous of 600: no intro"));
    }
}

/// peers connected to the rendezvous of `w` (behind NATs of `kinds`, each its own; `register`: they
/// REGISTER) -> their indexes and links to the rendezvous
fn crowd(w: &mut World, kinds: &[(Kind, HostConfig)], register: bool) -> Vec<(usize, u32)> {
    let mut out = Vec::new();
    for &(k, cfg) in kinds {
        let n = w.nat(k, false);
        let i = w.peer(n, cfg);
        let rv = w.rv;
        let now = w.now;
        let l = w.peers[i].2.connect(rv, rv_client(), now);
        out.push((i, l));
    }
    w.flush();
    w.run_until(2000, |_| false);
    if register {
        let now = w.now;
        for &(i, l) in &out {
            let _ = w.peers[i].2.register(l, &[], now);
        }
        w.flush();
        w.run_until(200, |_| false);
    }
    out
}

/// the second part of the review of #74 (github-actions): intros that relay are not pushed out, the
/// rendezvous forgets the intros of clients that left, both INTROs or none, a guest without the host's
/// key goes through the rendezvous, relayed guests are prefixes of their own, a relay address from
/// the network is forged
fn review74b(c: &mut Ctx) {
    let relayer = || HostConfig { punch_ms: 0, ..host_cfg(0) };
    let passive = || HostConfig { relay: false, ..host_cfg(3000) };
    let met = |w: &World, h: usize, n: usize| w.events[h].iter().filter(|e| matches!(e, HostEvent::Server(ServerEvent::Connected { .. }))).count() >= n;
    let peer_link = |w: &World, g: usize| w.events[g].iter().rev().find_map(|e| if let HostEvent::Peer { link, .. } = e { Some(*link) } else { None });
    let got = |w: &World, h: usize, m: &[u8]| w.events[h].iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Message { data, .. }) if data == m));
    // (the guest's side too: its ACCEPT comes after the host counted it)
    let guests_up = |w: &World, gs: &[usize]| gs.iter().all(|&g| peer_link(w, g).is_some_and(|l| link_up(w, g, l)));
    // a host relaying eight guests: a ninth intro is refused (Backlog), the eight go on
    let mut w = World::new(410, 1 << 20);
    let mut kinds = alloc::vec![(Kind::Symmetric, relayer())];
    kinds.extend((0..8).map(|_| (Kind::Symmetric, relayer())));
    kinds.push((Kind::Symmetric, passive()));
    let ps = crowd(&mut w, &kinds, true);
    let ids: Vec<Option<u32>> = ps.iter().map(|&(i, _)| w.id_of(i)).collect();
    let h = ps[0].0;
    let mut intros_ok = true;
    for k in 1..=8 {
        let now = w.now;
        intros_ok &= matches!((ids[0], ids[k]), (Some(a), Some(b)) if w.server.introduce(a, b, now).is_ok());
    }
    w.flush();
    let gs: Vec<usize> = ps[1..=8].iter().map(|p| p.0).collect();
    let all = w.run_until(15_000, |w| met(w, h, 8) && guests_up(w, &gs));
    let now = w.now;
    let ninth = match (ids[0], ids[9]) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now),
        _ => Err(Error::NotConnected),
    };
    w.flush();
    let g1 = ps[1].0;
    let now = w.now;
    let sent = peer_link(&w, g1).and_then(|l| w.peers[g1].2.link(l)).map(|c| c.send(b"guest 1 still", now).is_ok());
    w.flush();
    let still = w.run_until(1000, |w| got(w, h, b"guest 1 still"));
    c.check(intros_ok && all && ninth == Err(Error::Backlog) && sent == Some(true) && still, || {
        format!("nat: eight relayed guests: intros {}, met {}, a ninth intro {:?}, the first still relays {} ({:?})", intros_ok, all, ninth, still, sent)
    });
    // a host with one relayed guest and 64 later intros: its own entry for the relayed one stays
    // (no grace for intros at the rendezvous: the 64 later ones push out each other, CodeRabbit on #74)
    let mut w = World::with(411, ServerConfig { intro_grace_ms: 0, ..rv_server(1 << 20) });
    let ps = crowd(&mut w, &[(Kind::Symmetric, relayer()), (Kind::Symmetric, relayer()), (Kind::Symmetric, passive())], true);
    let (h, g1) = (ps[0].0, ps[1].0);
    let (ih, ig, ix) = (w.id_of(h), w.id_of(g1), w.id_of(ps[2].0));
    let now = w.now;
    let first = matches!((ih, ig), (Some(a), Some(b)) if w.server.introduce(a, b, now).is_ok());
    w.flush();
    let one = w.run_until(10_000, |w| met(w, h, 1) && guests_up(w, &[g1]));
    let mut later = 0;
    for _ in 0..64 {
        let now = w.now;
        later += matches!((ih, ix), (Some(a), Some(b)) if w.server.introduce(a, b, now).is_ok()) as u32;
    }
    w.flush();
    w.run_until(1500, |_| false);
    let now = w.now;
    let sent = peer_link(&w, g1).and_then(|l| w.peers[g1].2.link(l)).map(|c| c.send(b"after 64", now).is_ok());
    w.flush();
    let still = w.run_until(1000, |w| got(w, h, b"after 64"));
    c.check(first && one && later == 64 && sent == Some(true) && still, || format!("nat: a relayed guest and 64 later intros: met {}, later intros {} of 64, it still relays {}", one, later, still));
    // clients that leave take their intros with them, the host's leaving and the guest's alone each
    // (CodeRabbit on #74: both left before the count)
    for (k, host_leaves) in [(0u64, true), (1, false)] {
        let mut w = World::new(412 + 40 * k, 1 << 20);
        let ps = crowd(&mut w, &[(Kind::None, host_cfg(3000)), (Kind::None, host_cfg(3000))], true);
        let (ia, ib) = (w.id_of(ps[0].0), w.id_of(ps[1].0));
        let mut made = 0;
        for _ in 0..5 {
            let now = w.now;
            made += matches!((ia, ib), (Some(a), Some(b)) if w.server.introduce(a, b, now).is_ok()) as usize;
        }
        let kept = w.server.intros();
        if let Some(id) = if host_leaves { ia } else { ib } {
            w.server.disconnect(id, packet::BYE_NORMAL);
        }
        c.check(made == 5 && kept == 5 && w.server.intros() == 0, || format!("nat: intros of a {} that left: {} made, {} kept, {} after it left", if host_leaves { "host" } else { "guest" }, made, kept, w.server.intros()));
    }
    // a guest whose reliable queue is full: the intro is refused and the host gets no INTRO either
    let mut w = World::new(413, 1 << 20);
    let ps = crowd(&mut w, &[(Kind::None, host_cfg(3000)), (Kind::None, host_cfg(3000))], true);
    let (h, ia, ib) = (ps[0].0, w.id_of(ps[0].0), w.id_of(ps[1].0));
    let now = w.now;
    let mut full = false;
    if let Some(b) = ib {
        for _ in 0..8 {
            if w.server.send_reliable(b, &alloc::vec![0u8; 1 << 20], now) == Err(Error::Backlog) {
                full = true;
                break;
            }
        }
    }
    let r = match (ia, ib) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now),
        _ => Err(Error::NotConnected),
    };
    w.flush();
    w.run_until(500, |_| false);
    let told = w.events[h].iter().any(|e| matches!(e, HostEvent::Introduced { .. }));
    c.check(full && r == Err(Error::Backlog) && !told && w.server.intros() == 0, || format!("nat: an intro to a full queue: queue full {}, introduce {:?}, the host told anyway {}", full, r, told));
    // a host that did not REGISTER its key: the guest goes through the rendezvous, though the NATs
    // (full cone both) would let them meet directly
    let mut w = World::new(414, 1 << 20);
    let ps = crowd(&mut w, &[(Kind::Full, host_cfg(3000)), (Kind::Full, host_cfg(3000))], false);
    let (h, g) = (ps[0].0, ps[1].0);
    let (ia, ib) = (w.id_of(h), w.id_of(g));
    let now = w.now;
    let r = match (ia, ib) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now).is_ok(),
        _ => false,
    };
    w.flush();
    // (met: the host's server took the guest and the guest's relayed link has its ACCEPT; CodeRabbit on
    // #74: the host's side alone passed)
    let relayed_link = |w: &World| w.events[g].iter().find_map(|e| if let HostEvent::Peer { addr: None, link, .. } = e { Some(*link) } else { None });
    let up = w.run_until(10_000, |w| met(w, h, 1) && relayed_link(w).is_some_and(|l| link_up(w, g, l)));
    let direct = w.events[g].iter().any(|e| matches!(e, HostEvent::Peer { addr: Some(_), .. }));
    let relayed = relayed_link(&w).is_some();
    c.check(r && up && relayed && !direct, || format!("nat: no REGISTER of the host's key: met {}, relayed {}, direct {}", up, relayed, direct));
    // relayed guests at a host's server: each its own prefix of the handshake budget (32 a second,
    // a sixteenth for a prefix: twelve handshakes from 100::/64 at once went over it)
    let scfg = ServerConfig { challenges_per_s: 32, ..host_cfg(0).server.unwrap_or_default() };
    let mut s = ServerCore::new(scfg, [9; 32], 0);
    let mut ok = 0;
    for k in 0..12u64 {
        let from = netchan::rendezvous::relay_addr(1000 + k);
        let mut cl = ClientCore::new(rv_client(), [k as u8 + 1; 32], false);
        cl.start(0);
        for _ in 0..3 {
            while let Some(b) = cl.take_out() {
                s.datagram(from, &b, 0);
            }
            while let Some(o) = s.take_out() {
                if let Out::Send(_, b) = o {
                    cl.packet(&b, 0);
                }
            }
        }
        ok += (cl.state() == State::Connected) as u32;
    }
    c.check(ok == 12 && s.server_stats().throttled == 0, || format!("nat: twelve relayed guests at once: {} connected, {} throttled", ok, s.server_stats().throttled));
    // a datagram from the network with a relay address as its source: dropped, the server never sees it
    let mut hc = HostCore::new(host_cfg(3000), [8; 32], 0);
    let mut cl = ClientCore::new(rv_client(), [3; 32], false);
    cl.start(0);
    let before = hc.stats().relay_dropped;
    while let Some(b) = cl.take_out() {
        hc.datagram(netchan::rendezvous::relay_addr(77), &b, 0);
    }
    let challenged = hc.server().map_or(0, |s| s.server_stats().challenges);
    let answered = hc.take_out().is_some();
    c.check(hc.stats().relay_dropped == before + 1 && challenged == 0 && !answered, || {
        format!("nat: a relay address from the network: dropped {}, the server challenged it {} times, answered {}", hc.stats().relay_dropped - before, challenged, answered)
    });
}

/// CodeRabbit's review of #74: the host's current key, handshake answers by nonce, the intro's room
/// only when relayed, no fallback after the app's own disconnect, a WHOAMI on a full queue, a relay
/// that dropped a packet does not count as relaying, intros a relay could not carry, a wrong key
/// on the relayed link
fn review74c(c: &mut Ctx) {
    let passive = || HostConfig { relay: false, ..host_cfg(3000) };
    let host_up = |w: &World, h: usize| w.events[h].iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Connected { .. })));
    let peer_of = |w: &World, g: usize, direct: bool| w.events[g].iter().rev().find_map(|e| if let HostEvent::Peer { link, addr, .. } = e { (addr.is_some() == direct).then_some(*link) } else { None });
    // a key the app set on the host's server after new(): REGISTER sends it, the guest meets directly
    let mut w = World::new(420, 1 << 20);
    let ps = crowd(&mut w, &[(Kind::Full, host_cfg(3000)), (Kind::Full, host_cfg(3000))], false);
    let (h, g) = (ps[0].0, ps[1].0);
    if let Some(s) = w.peers[h].2.server() {
        s.set_static_key([77; 32]);
    }
    let same = w.peers[h].2.public_key() == w.peers[h].2.server().and_then(|s| s.public_key());
    let now = w.now;
    for &(i, l) in &ps {
        let _ = w.peers[i].2.register(l, &[], now);
    }
    w.flush();
    w.run_until(200, |_| false);
    let now = w.now;
    let ok = matches!((w.id_of(h), w.id_of(g)), (Some(a), Some(b)) if w.server.introduce(a, b, now).is_ok());
    w.flush();
    let met = w.run_until(5000, |w| host_up(w, h) && peer_of(w, g, true).is_some_and(|l| link_up(w, g, l)));
    let refused = w.events[g].iter().any(|e| matches!(e, HostEvent::Link { event: ClientEvent::Disconnected(Reason::ServerKey), .. }));
    c.check(same && ok && met && !refused, || format!("nat: a key set after new(): the same {}, met directly {}, refused by the key {}", same, met, refused));
    // two links to one address started together: each gets the answers of its own handshake
    let mut w = World::new(421, 1 << 20);
    let p = w.peer(None, host_cfg(3000));
    let (rv, now) = (w.rv, w.now);
    let la = w.peers[p].2.connect(rv, rv_client(), now);
    let lb = w.peers[p].2.connect(rv, rv_client(), now);
    w.flush();
    w.run_until(2000, |_| false);
    // (the rendezvous keeps one connection an address and lets the second handshake go unanswered;
    // the first link must get the answers to its own: they went to the newest link before)
    let (ua, ub) = (link_up(&w, p, la), link_up(&w, p, lb));
    c.check(ua && !ub, || format!("nat: two links to one address at once: the first connected {}, the second {}", ua, ub));
    // a rendezvous of 300 bytes: a direct link keeps its payload (the intro's 263 are the relay's)
    let w = World::with(422, ServerConfig { max_payload: 300, ..rv_server(1 << 20) });
    if let Some((mut w, h, g, _, _)) = introduced_in(w, Kind::Full, Kind::Full, 3000) {
        let met = w.run_until(5000, |w| host_up(w, h) && peer_of(w, g, true).is_some_and(|l| link_up(w, g, l)));
        let gid = w.events[h].iter().find_map(|e| if let HostEvent::Server(ServerEvent::Connected { id, .. }) = e { Some(*id) } else { None });
        let room = gid.and_then(|id| w.peers[h].2.server().and_then(|s| s.max_payload(id)));
        // (and a message of 1000 bytes goes as one packet, not in pieces; CodeRabbit on #74)
        let now = w.now;
        let sent = gid.and_then(|id| w.peers[h].2.server().map(|s| s.send(id, &[7u8; 1000], now)));
        w.flush();
        let pl = peer_of(&w, g, true);
        let got = w.run_until(1000, |w| w.events[g].iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Message { data, .. } } if Some(*link) == pl && data.len() == 1000 && data.iter().all(|&x| x == 7))));
        let pieces = gid.and_then(|id| w.peers[h].2.server().and_then(|s| s.stats(id))).map(|st| st.fragmented);
        c.check(met && room.is_some_and(|r| r > 1000) && sent.as_ref().is_some_and(|s| s.is_ok()) && got && pieces == Some(0), || {
            format!("nat: direct behind a rendezvous of 300: met {}, the host sends the guest {:?} a packet, 1000 bytes sent {:?}, arrived {}, in pieces {:?}", met, room, sent, got, pieces)
        });
    } else {
        c.check(false, || String::from("nat: rendezvous of 300: no intro"));
    }
    // the app ends the guest's direct link while it connects: no relayed one follows
    if let Some((mut w, _h, g, _, _)) = introduced(423, Kind::Full, Kind::Full, 1 << 20, 3000) {
        let started = w.run_until(3000, |w| peer_of(w, g, true).is_some());
        if let Some(l) = peer_of(&w, g, true) {
            if let Some(k) = w.peers[g].2.link(l) {
                k.disconnect();
            }
        }
        w.run_until(5000, |_| false);
        let relayed = peer_of(&w, g, false).is_some();
        c.check(started && !relayed, || format!("nat: the app's own disconnect of the direct link: started {}, relayed after it {}", started, relayed));
    } else {
        c.check(false, || String::from("nat: local disconnect: no intro"));
    }
    // WHOAMI while the client's reliable queue at the rendezvous is full: SEEN comes once it has room
    let mut w = World::with(424, ServerConfig { max_reliable_queued: 64 << 10, ..rv_server(1 << 20) });
    let ps = crowd(&mut w, &[(Kind::Full, host_cfg(3000))], false);
    let (p, l) = ps[0];
    let id = w.id_of(p);
    let now = w.now;
    let full = id.is_some_and(|id| w.server.send_reliable(id, &alloc::vec![1u8; 64 << 10], now).is_ok() && w.server.send_reliable(id, &[1u8; 10], now) == Err(Error::Backlog));
    let asked = w.peers[p].2.whoami(l, now).is_ok();
    w.flush();
    let seen = w.run_until(5000, |w| w.events[p].iter().any(|e| matches!(e, HostEvent::Link { event: ClientEvent::Seen(_), .. })));
    c.check(full && asked && seen, || format!("nat: WHOAMI on a full queue: full {}, asked {}, SEEN came {}", full, asked, seen));
    // eight intros whose RELAYED the rendezvous could not pass on (the host's link takes 600): they
    // relay nothing, so a ninth intro makes room
    let mut w = World::with(425, ServerConfig { intro_grace_ms: 0, ..rv_server(1 << 20) });
    let hn = w.nat(Kind::Symmetric, false);
    let h = w.peer(hn, host_cfg(3000));
    let (rv, now) = (w.rv, w.now);
    let lh = w.peers[h].2.connect(rv, ClientConfig { max_payload: 600, ..rv_client() }, now);
    let mut gs = Vec::new();
    for _ in 0..9 {
        let n = w.nat(Kind::Symmetric, false);
        let i = w.peer(n, passive());
        let l = w.peers[i].2.connect(rv, rv_client(), now);
        gs.push((i, l));
    }
    w.flush();
    w.run_until(2000, |_| false);
    let now = w.now;
    let _ = w.peers[h].2.register(lh, &[], now);
    w.flush();
    w.run_until(200, |_| false);
    let ih = w.id_of(h);
    let mut sent = 0;
    for &(i, l) in &gs[..8] {
        let now = w.now;
        if let (Some(a), Some(b)) = (ih, w.id_of(i)) {
            if let Ok(intro) = w.server.introduce(a, b, now) {
                sent += w.peers[i].2.link(l).is_some_and(|k| k.send_relayed(intro, &[0u8; 900], now).is_ok()) as u32;
            }
        }
    }
    let before = w.server.server_stats();
    w.flush();
    w.run_until(300, |_| false);
    let st = w.server.server_stats();
    let dropped = st.relay_dropped - before.relay_dropped == 8 && st.relayed == before.relayed;
    let now = w.now;
    let ninth = match (ih, w.id_of(gs[8].0)) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now),
        _ => Err(Error::NotConnected),
    };
    c.check(sent == 8 && dropped && ninth.is_ok(), || format!("nat: eight intros whose RELAYED was dropped: {} sent, dropped at the rendezvous {} (relayed {} -> {}), a ninth intro {:?}", sent, dropped, before.relayed, st.relayed, ninth));
    // a rendezvous whose payload cannot carry the peers' handshake relayed: no intro (103); at 104
    // the relayed handshake fits and they meet
    let mut w = World::with(426, ServerConfig { max_payload: 103, ..rv_server(1 << 20) });
    let ps = crowd(&mut w, &[(Kind::Symmetric, host_cfg(3000)), (Kind::Symmetric, host_cfg(3000))], true);
    let now = w.now;
    let small = match (w.id_of(ps[0].0), w.id_of(ps[1].0)) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now) == Err(Error::Unsupported),
        _ => false,
    };
    let w = World::with(427, ServerConfig { max_payload: 104, ..rv_server(1 << 20) });
    let fits = introduced_in(w, Kind::Symmetric, Kind::Symmetric, 3000).is_some_and(|(mut w, h, g, _, _)| w.run_until(10_000, |w| host_up(w, h) && peer_of(w, g, false).is_some_and(|l| link_up(w, g, l))));
    c.check(small && fits, || format!("nat: a rendezvous of 103 refuses the intro {}, one of 104 relays the handshake {}", small, fits));
    // a key registered for the host that is not its server's: the relayed link pins it and fails
    let mut w = World::new(428, 1 << 20);
    let ps = crowd(&mut w, &[(Kind::Symmetric, host_cfg(3000)), (Kind::Symmetric, host_cfg(3000))], false);
    let ((h, lh), (g, _)) = (ps[0], ps[1]);
    let now = w.now;
    let wrong = w.peers[h].2.link(lh).is_some_and(|k| k.register(&[], Some([9; 32]), now).is_ok());
    w.flush();
    w.run_until(200, |_| false);
    let now = w.now;
    let ok = matches!((w.id_of(h), w.id_of(g)), (Some(a), Some(b)) if w.server.introduce(a, b, now).is_ok());
    w.flush();
    w.run_until(10_000, |_| false);
    let relayed = peer_of(&w, g, false);
    let refused = relayed.is_some_and(|l| w.events[g].iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Disconnected(Reason::ServerKey) } if *link == l)));
    // (the host's server takes the handshake; the guest refuses its key)
    let up = relayed.is_some_and(|l| link_up(&w, g, l));
    c.check(wrong && ok && refused && !up, || format!("nat: a wrong key registered: relayed {:?}, refused by the key {}, connected {}", relayed, refused, up));
    // a rendezvous and a guest whose max_message is 32: the INTRO is a control message, within
    // reliable::CONTROL_MAX whatever the app's limit, and both get it; the guest's link stays
    // (CodeRabbit on #74: the guest ended it, Protocol)
    let mut w = World::with(431, ServerConfig { max_message: 32, ..rv_server(1 << 20) });
    let (h, g) = (w.peer(None, host_cfg(3000)), w.peer(None, host_cfg(3000)));
    let (rv, now) = (w.rv, w.now);
    let _lh = w.peers[h].2.connect(rv, rv_client(), now);
    let lg = w.peers[g].2.connect(rv, ClientConfig { max_message: 32, ..rv_client() }, now);
    w.flush();
    w.run_until(2000, |_| false);
    let now = w.now;
    let big = match (w.id_of(h), w.id_of(g)) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now),
        _ => Err(Error::NotConnected),
    };
    w.flush();
    let told = w.run_until(1000, |w| [h, g].iter().all(|&i| w.events[i].iter().any(|e| matches!(e, HostEvent::Introduced { .. }))));
    let ended = w.events[g].iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Disconnected(_) } if *link == lg));
    c.check(big.is_ok() && told && !ended, || format!("nat: an INTRO at max_message 32: {:?}, both told {}, the guest's link ended {}", big, told, ended));
    // control messages at payloads that carry no chunk: a client that takes 5 bytes gets Unsupported
    // for WHOAMI, and the rendezvous queues no SEEN it could never take; a rendezvous of 5 refuses
    // every control message at the client (CodeRabbit on #74)
    let mut w = World::new(429, 1 << 20);
    let p = w.peer(None, host_cfg(3000));
    let (rv, now) = (w.rv, w.now);
    let l = w.peers[p].2.connect(rv, ClientConfig { max_payload: 5, ..rv_client() }, now);
    w.flush();
    w.run_until(1000, |w| link_up(w, p, l));
    let now = w.now;
    let refused = w.peers[p].2.link(l).map(|k| k.whoami(now));
    let forced = w.peers[p].2.link(l).map(|k| k.send_control(&netchan::rendezvous::Control::WhoAmI, now));
    w.flush();
    w.run_until(1000, |_| false);
    let queued = w.id_of(p).and_then(|id| w.server.stats(id)).map(|s| s.reliable_queued);
    let mut w2 = World::with(430, ServerConfig { max_payload: 5, ..rv_server(1 << 20) });
    let p2 = w2.peer(None, host_cfg(3000));
    let (rv2, now2) = (w2.rv, w2.now);
    let l2 = w2.peers[p2].2.connect(rv2, rv_client(), now2);
    w2.flush();
    w2.run_until(1000, |w| link_up(w, p2, l2));
    let now2 = w2.now;
    let tiny = w2.peers[p2].2.link(l2).map(|k| k.whoami(now2));
    c.check(refused == Some(Err(Error::Unsupported)) && forced == Some(Ok(())) && queued == Some(0) && tiny == Some(Err(Error::Unsupported)), || {
        format!("nat: control at tiny payloads: WHOAMI at 5 {:?}, forced {:?}, queued at the rendezvous {:?}, at a rendezvous of 5 {:?}", refused, forced, queued, tiny)
    });
}

/// the fourth part of the review of #74 (CodeRabbit): intros whose rendezvous link ended make room
fn review74d(c: &mut Ctx) {
    let relayer = || HostConfig { punch_ms: 0, ..host_cfg(0) };
    // a guest with MAX_INTROS (64) intros that all sent through the rendezvous a moment ago (their
    // relayed handshakes; the host registered no key, so the guest goes through the rendezvous at
    // once); the app ends that link and connects again: a new intro over the new link is taken.  The
    // old entries have no way to the peer any more (they kept every place, and the intro was dropped).
    // (No grace at the rendezvous, so that it makes all 64)
    let mut w = World::with(429, ServerConfig { intro_grace_ms: 0, ..rv_server(1 << 20) });
    let ps = crowd(&mut w, &[(Kind::Symmetric, relayer()), (Kind::Symmetric, relayer())], false);
    let ((h, _), (g, la)) = (ps[0], ps[1]);
    let (ih, ig) = (w.id_of(h), w.id_of(g));
    let mut made = 0;
    for _ in 0..64 {
        let now = w.now;
        made += matches!((ih, ig), (Some(a), Some(b)) if w.server.introduce(a, b, now).is_ok()) as u32;
    }
    w.flush();
    w.run_until(300, |_| false);
    let relaying = w.events[g].iter().filter(|e| matches!(e, HostEvent::Peer { addr: None, .. })).count();
    if let Some(k) = w.peers[g].2.link(la) {
        k.disconnect();
    }
    w.flush();
    w.run_until(300, |_| false);
    let (rv, now) = (w.rv, w.now);
    let lb = w.peers[g].2.connect(rv, rv_client(), now);
    w.flush();
    let up = w.run_until(2000, |w| link_up(w, g, lb));
    let now = w.now;
    let id = match (ih, w.id_of(g)) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now).ok(),
        _ => None,
    };
    w.flush();
    let taken = w.run_until(1000, |w| w.events[g].iter().any(|e| matches!(e, HostEvent::Introduced { via, intro, .. } if *via == lb && Some(*intro) == id)));
    c.check(made == 64 && relaying == 64 && up && id.is_some() && taken, || {
        format!("nat: 64 relaying intros of an ended link: {} made, {} relayed, the new link up {}, a new intro {:?} taken {}", made, relaying, up, id, taken)
    });
    // a rendezvous whose reliable queue (max_reliable_queued 40: an INTRO has 8 bytes of id and 32 of
    // key alone) no INTRO fits: Unsupported, not
    // Backlog, with empty queues; and a WHOAMI whose SEEN (8 bytes and more) a queue of 4 never takes is
    // given up and counted, not tried on every tick
    let mut w = World::with(432, ServerConfig { max_reliable_queued: 40, ..rv_server(1 << 20) });
    let ps = crowd(&mut w, &[(Kind::None, host_cfg(3000)), (Kind::None, host_cfg(3000))], false);
    let now = w.now;
    let big = match (w.id_of(ps[0].0), w.id_of(ps[1].0)) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now),
        _ => Err(Error::NotConnected),
    };
    let mut w2 = World::with(433, ServerConfig { max_reliable_queued: 4, ..rv_server(1 << 20) });
    let ps2 = crowd(&mut w2, &[(Kind::None, host_cfg(3000))], false);
    let (p2, l2) = ps2[0];
    let now2 = w2.now;
    let asked = w2.peers[p2].2.whoami(l2, now2).is_ok();
    w2.flush();
    w2.run_until(500, |_| false);
    let seen = w2.events[p2].iter().any(|e| matches!(e, HostEvent::Link { event: ClientEvent::Seen(_), .. }));
    let unanswered = w2.server.server_stats().unanswered;
    c.check(big == Err(Error::Unsupported) && asked && !seen && unanswered == 1, || {
        format!("nat: a queue no INTRO fits: {:?}; a SEEN no queue takes: asked {}, answered {}, counted {}", big, asked, seen, unanswered)
    });
    // over a stream too, a client that takes 5 bytes gets Unsupported for WHOAMI
    let mut s = ServerCore::new(rv_server(1 << 20), [9; 32], 0);
    let mut cl = ClientCore::new(ClientConfig { max_payload: 5, ..rv_client() }, [8; 32], true);
    let mut now = 1_000_000u64;
    s.stream_open(3, Some(SocketAddr::new(IpAddr::V4([10, 1, 1, 1]), 5000)), now);
    cl.start(now);
    for _ in 0..400 {
        now += 1000;
        while let Some(b) = cl.take_out() {
            s.stream_message(3, &b, now);
        }
        while let Some(o) = s.take_out() {
            if let Out::Send(Route::Stream(3), b) = o {
                cl.packet(&b, now);
            }
        }
        s.tick(now);
        cl.tick(now);
        while s.poll_event().is_some() {}
        while cl.poll_event().is_some() {}
        if cl.state() == State::Connected {
            break;
        }
    }
    let (st, who) = (cl.state(), cl.whoami(now));
    c.check(st == State::Connected && who == Err(Error::Unsupported), || format!("nat: WHOAMI over a stream at 5 bytes: {:?}, {:?}", st, who));
    // RELAYED over a stream: Unsupported before anything is numbered (the server ends a stream that
    // carries one, Reason::Protocol; CodeRabbit on #74)
    let mut cl = ClientCore::new(rv_client(), [7; 32], true);
    let mut s = ServerCore::new(rv_server(1 << 20), [6; 32], 0);
    s.stream_open(4, Some(SocketAddr::new(IpAddr::V4([10, 1, 1, 2]), 5000)), now);
    cl.start(now);
    for _ in 0..400 {
        now += 1000;
        while let Some(b) = cl.take_out() {
            s.stream_message(4, &b, now);
        }
        while let Some(o) = s.take_out() {
            if let Out::Send(Route::Stream(4), b) = o {
                cl.packet(&b, now);
            }
        }
        s.tick(now);
        cl.tick(now);
        while s.poll_event().is_some() {}
        while cl.poll_event().is_some() {}
        if cl.state() == State::Connected {
            break;
        }
    }
    let sent_before = cl.stats().sent;
    let relayed = cl.send_relayed(1, &[1u8; 40], now);
    let numbered = cl.stats().sent - sent_before;
    c.check(cl.state() == State::Connected && relayed == Err(Error::Unsupported) && numbered == 0, || format!("nat: RELAYED over a stream: {:?}, {} packets numbered", relayed, numbered));
    // a valid PUNCH that comes after punch_ms, before the guest's next tick: the guest goes through the
    // rendezvous, not to a direct link (CodeRabbit on #74: on_punch skipped the deadline)
    if let Some((mut w, h, g, intro, _)) = introduced(435, Kind::Symmetric, Kind::Symmetric, 1 << 20, 300) {
        let hp = |w: &World| w.tap.iter().find(|t| t.0 == w.peers[h].0 && matches!(packet::parse(&t.2), Some(Packet::Punch { .. }))).map(|t| t.2.clone());
        w.run_until(200, |w| hp(w).is_some());
        let punch = hp(&w);
        let before = w.events[g].iter().any(|e| matches!(e, HostEvent::Peer { intro: i, .. } if *i == intro));
        let late = w.now + 1_000_000;
        if let Some(b) = punch.as_ref() {
            w.peers[g].2.datagram(SocketAddr::new(IpAddr::V4([192, 0, 2, 77]), 5555), b, late);
        }
        let mut evs = Vec::new();
        while let Some(e) = w.peers[g].2.poll_event() {
            evs.push(e);
        }
        let direct = evs.iter().any(|e| matches!(e, HostEvent::Peer { intro: i, addr: Some(_), .. } if *i == intro));
        let relayed = evs.iter().any(|e| matches!(e, HostEvent::Peer { intro: i, addr: None, .. } if *i == intro));
        c.check(punch.is_some() && !before && !direct && relayed, || format!("nat: a PUNCH after punch_ms: captured {}, a link before {}, direct {}, relayed {}", punch.is_some(), before, direct, relayed));
    } else {
        c.check(false, || String::from("nat: late punch: no intro"));
    }
    // a direct attempt still connecting keeps its intro when 64 new ones come: its handshake goes
    // unanswered (the host's punch replayed from an address where nobody listens), and after
    // connect_ms the guest falls back to the rendezvous (CodeRabbit on #74: the entry was pushed out,
    // and the fallback found nothing)
    // (no grace at the rendezvous: the host's own table is what this checks; with the grace, the
    // rendezvous holds the 64 back, see below)
    if let Some((mut w, h, g, intro, _)) = introduced_in(World::with(436, ServerConfig { intro_grace_ms: 0, ..rv_server(1 << 20) }), Kind::Symmetric, Kind::Symmetric, 3000) {
        let x = w.peer(None, HostConfig { relay: false, ..host_cfg(3000) });
        let (rv, now) = (w.rv, w.now);
        let lx = w.peers[x].2.connect(rv, rv_client(), now);
        w.flush();
        w.run_until(500, |w| link_up(w, x, lx));
        let hp = |w: &World| w.tap.iter().find(|t| t.0 == w.peers[h].0 && matches!(packet::parse(&t.2), Some(Packet::Punch { .. }))).map(|t| t.2.clone());
        w.run_until(200, |w| hp(w).is_some());
        if let Some(b) = hp(&w) {
            let now = w.now;
            w.peers[g].2.datagram(SocketAddr::new(IpAddr::V4([192, 0, 2, 88]), 4444), &b, now);
            w.flush();
        }
        let started = w.run_until(100, |w| w.events[g].iter().any(|e| matches!(e, HostEvent::Peer { intro: i, addr: Some(_), .. } if *i == intro)));
        let mut more = 0;
        for _ in 0..64 {
            let now = w.now;
            more += matches!((w.id_of(g), w.id_of(x)), (Some(a), Some(b)) if w.server.introduce(a, b, now).is_ok()) as u32;
        }
        w.flush();
        let fell = w.run_until(8000, |w| w.events[g].iter().any(|e| matches!(e, HostEvent::Peer { intro: i, addr: None, .. } if *i == intro)));
        c.check(started && more == 64 && fell, || format!("nat: a direct attempt under 64 new intros: started {}, {} intros, fell back to the rendezvous {}", started, more, fell));
    } else {
        c.check(false, || String::from("nat: protected attempt: no intro"));
    }
    // the rendezvous keeps an intro for intro_grace_ms: a guest's direct attempt that goes unanswered
    // falls back to it and connects, though eight new intros came for the guest meanwhile (the
    // rendezvous says Backlog to those past eight; CodeRabbit on #74: it pushed out the intro, and
    // the relayed link never connected)
    if let Some((mut w, h, g, intro, _)) = introduced(441, Kind::Symmetric, Kind::Symmetric, 1 << 20, 3000) {
        let x = w.peer(None, HostConfig { relay: false, ..host_cfg(3000) });
        let (rv, now) = (w.rv, w.now);
        let lx = w.peers[x].2.connect(rv, rv_client(), now);
        w.flush();
        w.run_until(500, |w| link_up(w, x, lx));
        let hp = |w: &World| w.tap.iter().find(|t| t.0 == w.peers[h].0 && matches!(packet::parse(&t.2), Some(Packet::Punch { .. }))).map(|t| t.2.clone());
        w.run_until(200, |w| hp(w).is_some());
        if let Some(b) = hp(&w) {
            let now = w.now;
            w.peers[g].2.datagram(SocketAddr::new(IpAddr::V4([192, 0, 2, 89]), 4444), &b, now);
            w.flush();
        }
        let (mut made, mut held) = (0, 0);
        for _ in 0..8 {
            let now = w.now;
            match (w.id_of(g), w.id_of(x)) {
                (Some(a), Some(b)) => match w.server.introduce(a, b, now) {
                    Ok(_) => made += 1,
                    Err(Error::Backlog) => held += 1,
                    Err(_) => {}
                },
                _ => {}
            }
        }
        w.flush();
        let relayed = |w: &World| w.events[g].iter().find_map(|e| if let HostEvent::Peer { intro: i, addr: None, link } = e { (*i == intro).then_some(*link) } else { None });
        let up = w.run_until(10_000, |w| relayed(w).is_some_and(|l| link_up(w, g, l)));
        c.check(made == 7 && held == 1 && up, || format!("nat: the rendezvous keeps an intro under eight new ones: {} made, {} held back, the fallback connected {}", made, held, up));
    } else {
        c.check(false, || String::from("nat: grace: no intro"));
    }
    // the first answer to a punch goes at once, also near the clock's zero: a host behind an
    // address-restricted NAT, a symmetric guest, punch_ms 8 and no relay; only the host's answer reaches
    // the guest (CodeRabbit on #74: it was held back as if one had gone at zero)
    let mut w = World::at(442, rv_server(1 << 20), 0);
    w.delay = 100;
    let quick = || HostConfig { relay: false, ..host_cfg(8) };
    let (hn, gn) = (w.nat(Kind::Restricted, false), w.nat(Kind::Symmetric, false));
    let (h, g) = (w.peer(hn, quick()), w.peer(gn, quick()));
    let (rv, now) = (w.rv, w.now);
    let (lh, lg) = (w.peers[h].2.connect(rv, rv_client(), now), w.peers[g].2.connect(rv, rv_client(), now));
    w.flush();
    let up = w.run_until(20, |w| link_up(w, h, lh) && link_up(w, g, lg));
    let now = w.now;
    let _ = w.peers[h].2.register(lh, &[], now);
    w.flush();
    w.run_until(1, |_| false);
    let now = w.now;
    let intro = match (w.id_of(h), w.id_of(g)) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now).ok(),
        _ => None,
    };
    w.flush();
    let at = w.now;
    let met = w.run_until(500, |w| w.events[g].iter().any(|e| matches!(e, HostEvent::Peer { addr: Some(_), link, .. } if link_up(w, g, *link))));
    c.check(up && intro.is_some() && at < 8_000 && met, || format!("nat: the first punch answer near the clock's zero: up {}, intro {:?} at {} µs, met directly {}", up, intro, at, met));
    // the pair's relay budget pays only for what goes on: 1000 bytes the host's link (600) cannot take
    // are dropped without it, and 500 bytes after them still go (budget 1200; CodeRabbit on #74: the
    // dropped ones took it first)
    let mut w = World::new(438, 600);
    let hn = w.nat(Kind::Symmetric, false);
    let h = w.peer(hn, host_cfg(3000));
    let gn = w.nat(Kind::Symmetric, false);
    let g = w.peer(gn, HostConfig { relay: false, ..host_cfg(3000) });
    let (rv, now) = (w.rv, w.now);
    let lh = w.peers[h].2.connect(rv, ClientConfig { max_payload: 600, ..rv_client() }, now);
    let lg = w.peers[g].2.connect(rv, rv_client(), now);
    w.flush();
    w.run_until(2000, |_| false);
    let now = w.now;
    let _ = w.peers[h].2.register(lh, &[], now);
    w.flush();
    w.run_until(200, |_| false);
    let now = w.now;
    let intro = match (w.id_of(h), w.id_of(g)) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now).ok(),
        _ => None,
    };
    w.flush();
    w.run_until(300, |_| false);
    let before = w.server.server_stats();
    let now = w.now;
    let big = intro.and_then(|i| w.peers[g].2.link(lg).map(|k| k.send_relayed(i, &[0u8; 992], now)));
    let small = intro.and_then(|i| w.peers[g].2.link(lg).map(|k| k.send_relayed(i, &[0u8; 492], now)));
    w.flush();
    w.run_until(300, |_| false);
    let st = w.server.server_stats();
    let (relayed, dropped) = (st.relayed - before.relayed, st.relay_dropped - before.relay_dropped);
    c.check(big == Some(Ok(())) && small == Some(Ok(())) && relayed == 1 && dropped == 1, || format!("nat: the relay budget after a packet too large: sent {:?} {:?}, relayed {}, dropped {}", big, small, relayed, dropped));
    // the first PUNCH goes at once, also near the clock's zero: an intro 10 ms after it with a
    // punch_ms of 20, no relay; the guest meets the host directly (CodeRabbit on #74: the first punch
    // waited 50 ms from zero, past both deadlines)
    let mut w = World::at(439, rv_server(1 << 20), 0);
    w.delay = 100;
    let quick = || HostConfig { relay: false, ..host_cfg(20) };
    let (h, g) = (w.peer(None, quick()), w.peer(None, quick()));
    let (rv, now) = (w.rv, w.now);
    let (lh, lg) = (w.peers[h].2.connect(rv, rv_client(), now), w.peers[g].2.connect(rv, rv_client(), now));
    w.flush();
    let up = w.run_until(20, |w| link_up(w, h, lh) && link_up(w, g, lg));
    let now = w.now;
    let _ = w.peers[h].2.register(lh, &[], now);
    w.flush();
    w.run_until(3, |_| false);
    let now = w.now;
    let intro = match (w.id_of(h), w.id_of(g)) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now).ok(),
        _ => None,
    };
    w.flush();
    let at = w.now;
    let met = w.run_until(500, |w| w.events[g].iter().any(|e| matches!(e, HostEvent::Peer { addr: Some(_), link, .. } if link_up(w, g, *link))));
    c.check(up && intro.is_some() && at < 50_000 && met, || format!("nat: a punch near the clock's zero: up {}, intro {:?} at {} µs, met directly {}", up, intro, at, met));
    // a wrong key registered and the host reachable directly, no relay: the direct link pins the
    // wrong key and fails, it never connects (CodeRabbit on #74: only the relayed path was checked)
    let mut w = World::new(440, 1 << 20);
    let ps = crowd(&mut w, &[(Kind::Full, host_cfg(3000)), (Kind::Full, HostConfig { relay: false, ..host_cfg(3000) })], false);
    let ((h, lh), (g, _)) = (ps[0], ps[1]);
    let now = w.now;
    let wrong = w.peers[h].2.link(lh).is_some_and(|k| k.register(&[], Some([9; 32]), now).is_ok());
    w.flush();
    w.run_until(200, |_| false);
    let now = w.now;
    let ok = matches!((w.id_of(h), w.id_of(g)), (Some(a), Some(b)) if w.server.introduce(a, b, now).is_ok());
    w.flush();
    w.run_until(6000, |_| false);
    let direct = w.events[g].iter().find_map(|e| if let HostEvent::Peer { addr: Some(_), link, .. } = e { Some(*link) } else { None });
    let refused = direct.is_some_and(|l| w.events[g].iter().any(|e| matches!(e, HostEvent::Link { link, event: ClientEvent::Disconnected(Reason::ServerKey) } if *link == l)));
    let up = direct.is_some_and(|l| link_up(&w, g, l));
    let relayed = w.events[g].iter().any(|e| matches!(e, HostEvent::Peer { addr: None, .. }));
    c.check(wrong && ok && refused && !up && !relayed, || format!("nat: a wrong key, directly: link {:?}, refused by the key {}, connected {}, relayed {}", direct, refused, up, relayed));
    // a host that may relay keeps its payload on a direct link: 1200 bytes go as one packet (the host
    // cut its server and links to 1163 when relay was on; CodeRabbit on #74)
    let whole = || {
        let mut h = host_cfg(3000);
        h.peer.max_unreliable = 0;
        if let Some(s) = h.server.as_mut() {
            s.max_unreliable = 0;
        }
        h
    };
    let mut w = World::new(434, 1 << 20);
    let ps = crowd(&mut w, &[(Kind::Full, whole()), (Kind::Full, whole())], true);
    let ((h, lh), (g, _)) = (ps[0], ps[1]);
    let now = w.now;
    let intro = match (w.id_of(h), w.id_of(g)) {
        (Some(a), Some(b)) => w.server.introduce(a, b, now).ok(),
        _ => None,
    };
    w.flush();
    let direct = |w: &World| w.events[g].iter().find_map(|e| if let HostEvent::Peer { intro: i, link, addr: Some(_) } = e { (Some(*i) == intro).then_some(*link) } else { None });
    let met = w.run_until(5000, |w| direct(w).is_some_and(|l| link_up(w, g, l)));
    let now = w.now;
    let sent = direct(&w).and_then(|l| w.peers[g].2.link(l)).map(|k| k.send(&[9u8; 1200], now));
    w.flush();
    let got = w.run_until(1000, |w| w.events[h].iter().any(|e| matches!(e, HostEvent::Server(ServerEvent::Message { data, .. }) if data.len() == 1200)));
    // then the host sends a RELAYED of that intro through the rendezvous: the guest has only its direct
    // link, drops it, and does not count it as relayed in (it kept the intro busy for RELAY_IDLE_US)
    let before = w.peers[g].2.stats();
    let now = w.now;
    let relayed = intro.and_then(|i| w.peers[h].2.link(lh).map(|k| k.send_relayed(i, &[1u8; 40], now).is_ok()));
    w.flush();
    w.run_until(300, |_| false);
    let after = w.peers[g].2.stats();
    c.check(met && sent.as_ref().is_some_and(|r| r.is_ok()) && got, || format!("nat: 1200 bytes on a direct link of a host that may relay: met {}, sent {:?}, arrived {}", met, sent, got));
    c.check(relayed == Some(true) && after.relayed_in == before.relayed_in && after.relay_dropped == before.relay_dropped + 1, || {
        format!("nat: a RELAYED for a guest with a direct link: sent {:?}, relayed in {} -> {}, dropped {} -> {}", relayed, before.relayed_in, after.relayed_in, before.relay_dropped, after.relay_dropped)
    });
}

pub fn run(quick: bool) -> Ctx {
    let mut c = Ctx::new("nat", quick);
    review74(&mut c);
    review74b(&mut c);
    review74c(&mut c);
    review74d(&mut c);
    matrix(&mut c);
    same_nat(&mut c);
    hostile(&mut c);
    c
}

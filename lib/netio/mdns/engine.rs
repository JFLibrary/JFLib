// engine -- mDNS (RFC 6762) and the records of DNS-SD (RFC 6763) without I/O: what a responder
// says and when, what a querier asks and what it heard.  The owner feeds it the datagrams it
// receives (with the interface they came in on) and the time, and sends what poll returns;
// mdns::run does that with plat's sockets, coretest drives two engines on one simulated link.
//
// Responder (section 8, 9, 10):
//   - a registration (Service) gives a PTR from the service type to the instance, one from
//     _services._dns-sd._udp.local to the type, one per subtype (shared records, 75 minutes),
//     SRV and TXT at the instance (unique, 2 minutes and 75 minutes); the host's A / AAAA records
//     come from the interface a question came in on (unique, 2 minutes)
//   - unique names are probed three times, 250 ms apart, after 0-250 ms (a QU question of type
//     ANY with the proposed records in the authority section); an answer for the name during
//     probing is a conflict: the instance becomes "NAME (2)", the host "NAME-2", and probing
//     starts again.  Simultaneous probes are settled by comparing the authority records (8.2):
//     the lexicographically later wins, the loser probes again after a second; identical
//     records are no conflict (the same host, another program of it, the looped-back probe)
//   - then announced twice, a second apart (cache-flush bit on the unique records); a link that
//     comes (or comes back a minute after its sends failed, send_failed; or an interface now on
//     another network: other IPv4 addresses or IPv6 prefixes): the names probed on it
//     before they are announced again everywhere (13), answered meanwhile on the links they
//     passed their probes on; a service's records are answered only where the host's name (its
//     SRV's target) is ours.  A change of network that keeps every IPv4 address and IPv6 prefix
//     of the interface is not seen (plat reads the interfaces, no link-change events)
//   - questions are answered with the records that match: a query from a port other than 5353
//     with a unicast reply that repeats the id and the question, TTLs at most 10 s, no
//     cache-flush bit (6.7); a QU question by unicast (the cache-flush bit set: to port 5353);
//     else by multicast, at once when every
//     answer is unique, after 20-120 ms otherwise (6); records the query lists as known answers
//     with at least half their TTL are left out (7.1); a record goes by multicast on an
//     interface at most once a second (a probe's defence: 250 ms); a question for a type a name of
//     ours lacks is answered with an NSEC of the types it has (6.1, cache-flush bit set)
//   - additional records: after a PTR the instance's SRV and TXT and the host's addresses, after
//     an SRV the target's addresses (RFC 6763 12)
//   - a unique record of ours heard with other data after probing is a conflict too (9): it is
//     probed again; an address of this host counts as ours (Avahi or mDNSResponder of the same
//     host announce its name with the same addresses)
//   - unregister: the records with TTL 0 (goodbye, 10.1) on each link it held, not one another
//     registration still answers with there (the type's PTR of the service enumeration)
// Querier (5.2, 7, 10):
//   - ask(name, type): queries after 20-120 ms, then 1 s, 2 s, ... up to an hour, with the
//     records of the cache that answer it and have more than half their TTL left (known
//     answers); asked again at 80, 85, 90 and 95 % of an answer's TTL while no new answer came
//   - an interface that goes (or is now on another network) takes what was heard on it
//     (Event::Removed)
//   - every record heard is cached per interface until its TTL runs out; TTL 0 or a newer record
//     of the same name and type with the cache-flush bit end it a second later (10.1, 10.2)
//   - events: a record an ask matches came or went
//
// Times are milliseconds of the owner's clock.  Datagrams from addresses not on the link of the
// interface they came in on are the owner's to drop (11); the engine takes what it is given.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use netpkt::dns::{self as wire, Header, Message, Question, RData, Rr, CLASS_IN, OPCODE_QUERY, TYPE_A, TYPE_AAAA, TYPE_ANY, TYPE_NSEC, TYPE_PTR, TYPE_SRV, TYPE_TXT};
use netpkt::Ipv4;
use netpkt::Ipv6;
use plat::net::{Interface, IpAddr, SocketAddr};

/// the mDNS port
pub const PORT: u16 = 5353;
/// the TTL of records that hold a host name (A, AAAA, SRV; RFC 6762 10)
pub const TTL_HOST: u32 = 120;
/// the TTL of the other records (PTR, TXT)
pub const TTL_OTHER: u32 = 4500;
/// the TTL of a unicast reply to a legacy query (6.7)
pub const TTL_LEGACY: u32 = 10;
/// the largest datagram the engine sends (an Ethernet MTU less the headers)
pub const MAX_PACKET: usize = 1440;
/// the services of the link (RFC 6763 9)
pub const SERVICES: &str = "_services._dns-sd._udp.local";
/// the cache-flush bit of a record's class, the unicast-response bit of a question's (18.12, 18.13)
const TOP: u16 = 0x8000;
/// at most this many records cached, asks, registrations
const MAX_CACHE: usize = 4096;
const MAX_PENDING: usize = 256;

/// a service to announce (DNS-SD): instance "My Printer", type "_ipp._tcp", port, TXT strings
/// ("key=value", "flag"; none: the one empty string RFC 6763 6.1 wants), subtypes ("_color")
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Service {
    pub instance: String,
    pub service: String,
    pub port: u16,
    pub txt: Vec<Vec<u8>>,
    pub subtypes: Vec<String>,
}

impl Service {
    pub fn new(instance: &str, service: &str, port: u16) -> Service {
        Service { instance: String::from(instance), service: String::from(service), port, txt: Vec::new(), subtypes: Vec::new() }
    }

    /// with a TXT entry key=value (value None: the key alone, a flag; RFC 6763 6.4)
    pub fn txt(mut self, key: &str, value: Option<&[u8]>) -> Service {
        let mut e = Vec::from(key.as_bytes());
        if let Some(v) = value {
            e.push(b'=');
            e.extend_from_slice(v);
        }
        self.txt.push(e);
        self
    }

    /// with a subtype ("_printer": found under _printer._sub.TYPE too)
    pub fn subtype(mut self, s: &str) -> Service {
        self.subtypes.push(String::from(s));
        self
    }
}

/// where a datagram goes
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum To {
    /// the mDNS group of the family (224.0.0.251, ff02::fb) on the interface of this index
    Group { iface: u32, v6: bool },
    /// one address (a unicast reply), sent from port 5353 by the interface's family
    Unicast(SocketAddr),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Out {
    pub to: To,
    pub data: Vec<u8>,
}

/// what the engine tells its owner
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// a registration's name (or the host's: id 0) was taken by another: it is now this one
    Renamed { id: u64, name: String },
    /// a registration (or the host) passed its probes and was announced
    Ready { id: u64, name: String },
    /// a record an ask matches was heard on an interface (new, or new data)
    Added { rr: Rr, iface: u32 },
    /// one went away (goodbye, flushed, its TTL ran out)
    Removed { rr: Rr, iface: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// probes sent so far, when the next goes
    Probing { sent: u8, next: u64 },
    /// announcements sent so far, when the next goes
    Announcing { sent: u8, next: u64 },
    Ready,
    /// no records (a host name the engine does not answer for)
    Off,
}

struct Reg {
    id: u64,
    label: String,
    /// "_ipp._tcp.local"
    service: String,
    subtypes: Vec<String>,
    port: u16,
    txt: Vec<Vec<u8>>,
    /// the instance's full name
    name: String,
    attempt: u32,
    state: State,
    /// the links its name passed its probes on (answered there while it probes on a new one)
    probed: Vec<(u32, bool)>,
    /// announced and not contested since (ready)
    announced: bool,
}

struct Ask {
    id: u64,
    name: String,
    qtype: u16,
    next: u64,
    interval: u64,
}

struct Heard {
    rr: Rr,
    key: Vec<u8>,
    iface: u32,
    got: u64,
    expires: u64,
    /// refresh queries sent since it was last heard (at 80, 85, 90, 95 % of its TTL, 5.2)
    refreshed: u8,
}

/// when a record of the cache is asked for again next (None: its four refreshes went out)
fn refresh_at(h: &Heard) -> Option<u64> {
    let life = h.rr.ttl as u64 * 1000;
    (h.refreshed < 4 && life > 0).then(|| h.got + life * (80 + 5 * h.refreshed as u64) / 100)
}

/// how long a link whose sends failed counts as gone (then it is tried again, probed anew)
const DOWN_MS: u64 = 60_000;

/// the network an interface is on, as far as its addresses tell: its IPv4 addresses and its
/// IPv6 prefixes (not link-local; a temporary address of the same prefix is the same network)
fn network(i: &Interface) -> (Vec<[u8; 4]>, Vec<([u8; 16], u8)>) {
    let mut v4: Vec<[u8; 4]> = Vec::new();
    let mut v6: Vec<([u8; 16], u8)> = Vec::new();
    for (a, len) in &i.addrs {
        match a {
            IpAddr::V4(b) => v4.push(*b),
            IpAddr::V6(b) if !(b[0] == 0xfe && b[1] & 0xc0 == 0x80) => {
                let mut p = *b;
                for (k, x) in p.iter_mut().enumerate() {
                    let keep = (*len as usize).saturating_sub(k * 8).min(8);
                    *x &= if keep == 0 { 0 } else { 0xffu8 << (8 - keep) };
                }
                v6.push((p, *len));
            }
            IpAddr::V6(_) => {}
        }
    }
    v4.sort_unstable();
    v4.dedup();
    v6.sort_unstable();
    v6.dedup();
    (v4, v6)
}

struct Pending {
    iface: u32,
    v6: bool,
    due: u64,
    answers: Vec<Rr>,
}

pub struct Engine {
    host: String,
    host_label: String,
    host_attempt: u32,
    host_state: State,
    /// the links the host's name passed its probes on
    host_probed: Vec<(u32, bool)>,
    host_announced: bool,
    ifaces: Vec<Interface>,
    /// the (interface, IPv6) the owner's sockets joined the group on (None: each family an
    /// interface has an address of)
    joined: Option<Vec<(u32, bool)>>,
    /// links whose sends failed, and until when they count as gone
    down: Vec<((u32, bool), u64)>,
    /// the time of the last call that gave one
    clock: u64,
    /// the names (0: the host) the latest poll counted announced: not so when its datagrams
    /// could go out on no link (send_failed)
    just_ready: Vec<u64>,
    /// the refreshes the latest poll counted: (record key, interface, the count before), taken
    /// back when no link of that interface could send
    just_refreshed: Vec<(Vec<u8>, u32, u8)>,
    regs: Vec<Reg>,
    asks: Vec<Ask>,
    cache: Vec<Heard>,
    pending: Vec<Pending>,
    /// (record key, interface) -> when it last went by multicast
    sent: Vec<(Vec<u8>, u32, u64)>,
    out: Vec<Out>,
    events: Vec<Event>,
    rng: u64,
    next_id: u64,
}

/// an instance's full name: its label (a dot or backslash in it escaped), the type, local
pub fn instance_name(instance: &str, service: &str) -> String {
    let mut l = String::new();
    for c in instance.chars() {
        if c == '.' || c == '\\' {
            l.push('\\');
        }
        l.push(c);
    }
    format!("{}.{}", l, local(service))
}

/// a label with a suffix, both in at most 63 bytes (a label's limit): the label cut at a
/// character boundary to make room ("Name" + " (2)"; RFC 6763 4.1.1)
pub fn numbered(label: &str, suffix: &str) -> String {
    let room = 63usize.saturating_sub(suffix.len());
    let mut cut = label.len().min(room);
    while !label.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}{}", &label[..cut], suffix)
}

/// a name under local ("_ipp._tcp" -> "_ipp._tcp.local"; one that ends in .local stays)
pub fn local(name: &str) -> String {
    let n = name.trim_end_matches('.');
    if n.eq_ignore_ascii_case("local") || n.to_ascii_lowercase().ends_with(".local") { String::from(n) } else { format!("{}.local", n) }
}

/// a name as its labels on the wire, ASCII in lower case (escapes undone: "JF\032Test" is
/// "JF Test"; the other bytes as they are, RFC 6762 16): how names compare
fn canon(n: &str) -> Vec<u8> {
    match wire::labels(n.trim_end_matches('.')) {
        Some(ls) => {
            let mut v = Vec::new();
            for l in ls {
                v.push(l.len() as u8);
                v.extend(l.iter().map(|c| c.to_ascii_lowercase()));
            }
            v
        }
        None => n.bytes().map(|c| c.to_ascii_lowercase()).collect(),
    }
}

/// whether two names are the same (by their labels, see canon)
pub fn same_name(a: &str, b: &str) -> bool {
    canon(a) == canon(b)
}

/// a record's identity: name, type, class without the cache-flush bit, data
fn key(r: &Rr) -> Vec<u8> {
    let mut k = canon(&r.name);
    k.push(0);
    k.extend_from_slice(&r.rtype.to_be_bytes());
    k.extend_from_slice(&(r.class & !TOP).to_be_bytes());
    k.extend(wire::rdata_wire(r).unwrap_or_default());
    k
}

fn answers(r: &Rr, name: &str, qtype: u16) -> bool {
    same_name(&r.name, name) && (qtype == TYPE_ANY || r.rtype == qtype)
}

/// the NSEC that says which types a name of ours has (RFC 6762 6.1: the answer to a question for
/// a type it lacks; the next name is the name itself) -- None when no unique record of `mine`
/// has the name (it is not ours, or has no record on this link)
fn nsec_of(mine: &[(Rr, bool)], name: &str) -> Option<Rr> {
    let own: Vec<&Rr> = mine.iter().filter(|(r, u)| *u && same_name(&r.name, name)).map(|(r, _)| r).collect();
    let first = own.first()?;
    let mut types: Vec<u16> = own.iter().map(|r| r.rtype).collect();
    types.sort_unstable();
    types.dedup();
    Some(Rr::new(&first.name, TTL_HOST, RData::Nsec { next: first.name.clone(), types }))
}

impl Engine {
    /// an engine for this host name ("thinkpad" or "thinkpad.local"; None: no host records, a
    /// querier only) on these interfaces; seed: its random numbers (delays, ids)
    pub fn new(host: Option<&str>, ifaces: Vec<Interface>, seed: u64) -> Engine {
        let label = host.map(|h| String::from(h.trim_end_matches('.').trim_end_matches(".local").split('.').next().unwrap_or(h))).unwrap_or_default();
        Engine {
            host: if label.is_empty() { String::new() } else { format!("{}.local", label) },
            host_label: label,
            host_attempt: 1,
            host_state: State::Off,
            host_probed: Vec::new(),
            host_announced: false,
            ifaces,
            joined: None,
            down: Vec::new(),
            clock: 0,
            just_ready: Vec::new(),
            just_refreshed: Vec::new(),
            regs: Vec::new(),
            asks: Vec::new(),
            cache: Vec::new(),
            pending: Vec::new(),
            sent: Vec::new(),
            out: Vec::new(),
            events: Vec::new(),
            rng: seed | 1,
            next_id: 1,
        }
    }

    /// the host name the engine answers for ("" none)
    pub fn host(&self) -> &str {
        &self.host
    }

    /// the interfaces it works on (from the owner: up, multicast, not the loopback)
    pub fn interfaces(&self) -> &[Interface] {
        &self.ifaces
    }

    /// new interfaces (addresses came or went), each family on each: what is announced is
    /// announced again; on a link that is new (or back) the names are probed first (13), what
    /// was heard on an interface that went is gone (Event::Removed)
    pub fn set_interfaces(&mut self, ifaces: Vec<Interface>, now: u64) {
        self.relink(ifaces, None, now);
    }

    /// new interfaces and the (interface, IPv6) the owner's sockets joined the group on: a
    /// family not joined is no link (its answers could not be heard)
    pub fn set_links(&mut self, ifaces: Vec<Interface>, joined: Vec<(u32, bool)>, now: u64) {
        self.relink(ifaces, Some(joined), now);
    }

    fn relink(&mut self, ifaces: Vec<Interface>, joined: Option<Vec<(u32, bool)>>, now: u64) {
        self.clock = now;
        if ifaces == self.ifaces && joined == self.joined {
            return;
        }
        let had = self.links();
        // an interface that went, or one now on another network (Wi-Fi that joined another one
        // keeps its index): what was heard there is gone, its links are new
        let renewed: Vec<u32> = ifaces.iter().filter(|n| self.ifaces.iter().any(|o| o.index == n.index && network(o) != network(n))).map(|n| n.index).collect();
        let mut gone: Vec<u32> = self.ifaces.iter().map(|i| i.index).filter(|x| !ifaces.iter().any(|i| i.index == *x)).collect();
        gone.extend(renewed.iter().copied());
        self.ifaces = ifaces;
        self.joined = joined;
        // a new reading of the interfaces: links whose sends failed are tried again
        self.down.clear();
        if !gone.is_empty() {
            let mut lost = Vec::new();
            self.cache.retain(|h| {
                let keep = !gone.contains(&h.iface);
                if !keep {
                    lost.push((h.rr.clone(), h.iface));
                }
                keep
            });
            for (rr, iface) in lost {
                if self.asked(&rr) {
                    self.events.push(Event::Removed { rr, iface });
                }
            }
            self.pending.retain(|p| !gone.contains(&p.iface));
            self.sent.retain(|(_, i, _)| !gone.contains(i));
        }
        let links = self.links();
        let held = |l: &(u32, bool)| links.contains(l) && !renewed.contains(&l.0);
        self.host_probed.retain(held);
        for r in self.regs.iter_mut() {
            r.probed.retain(held);
        }
        if links.iter().any(|l| !had.contains(l) || renewed.contains(&l.0)) {
            self.links_came(now);
        } else {
            if self.host_state == State::Ready {
                self.host_state = State::Announcing { sent: 0, next: now };
            }
            for r in self.regs.iter_mut().filter(|r| r.state == State::Ready) {
                r.state = State::Announcing { sent: 0, next: now };
            }
        }
    }

    /// a link came (or came back): every name is probed on the links it did not pass its probes
    /// on, from the first probe (one probing already starts its count again), then announced
    fn links_came(&mut self, now: u64) {
        let delay = self.random(0, 250);
        let again = |st: &mut State| match *st {
            State::Ready | State::Announcing { .. } => *st = State::Probing { sent: 0, next: now + delay },
            State::Probing { next, .. } => *st = State::Probing { sent: 0, next },
            State::Off => {}
        };
        again(&mut self.host_state);
        for r in self.regs.iter_mut() {
            again(&mut r.state);
        }
    }

    /// what the owner could not send on these links (the interface went, the socket refused),
    /// told before the next poll and before it takes the events: they count as gone for a
    /// minute (or until set_interfaces), probed anew when they come back; a refresh whose
    /// interface could send on none of its links is due again; with no link left no probe or
    /// announcement of that poll counted (probed again from the first; one it made ready is
    /// not, its Event::Ready taken back)
    pub fn send_failed(&mut self, failed: &[(u32, bool)], now: u64) {
        self.clock = now;
        let links = self.links();
        // a refresh whose interface could send on none of its links: due again
        for (k, iface, before) in core::mem::take(&mut self.just_refreshed) {
            if links.iter().filter(|l| l.0 == iface).all(|l| failed.contains(l)) {
                if let Some(h) = self.cache.iter_mut().find(|h| h.iface == iface && h.key == k) {
                    h.refreshed = before;
                }
            }
        }
        let mut any = false;
        for l in failed {
            if links.contains(l) && !self.down.iter().any(|(d, _)| d == l) {
                self.down.push((*l, now + DOWN_MS));
                any = true;
            }
        }
        let left = self.links();
        if any {
            self.host_probed.retain(|l| left.contains(l));
            for r in self.regs.iter_mut() {
                r.probed.retain(|l| left.contains(l));
            }
        }
        // nothing went out and no link is left (also when the interfaces were set anew meanwhile)
        if left.is_empty() && !failed.is_empty() {
            // a name the last poll counted announced is not: its last announcement went nowhere
            let ready = core::mem::take(&mut self.just_ready);
            // and its Event::Ready taken back (the owner takes the events after the sends)
            self.events.retain(|ev| !matches!(ev, Event::Ready { id, .. } if ready.contains(id)));
            if ready.contains(&0) {
                self.host_announced = false;
                self.host_state = State::Probing { sent: 0, next: now };
            }
            for r in self.regs.iter_mut().filter(|r| ready.contains(&r.id)) {
                r.announced = false;
                r.state = State::Probing { sent: 0, next: now };
            }
            let restart = |st: &mut State| {
                if matches!(st, State::Probing { .. } | State::Announcing { .. }) {
                    *st = State::Probing { sent: 0, next: now };
                }
            };
            restart(&mut self.host_state);
            for r in self.regs.iter_mut() {
                restart(&mut r.state);
            }
        }
    }

    /// whether a service's records fit what the engine sends: its probe (the question and the
    /// proposed SRV and TXT) and each of its answers in a datagram of MAX_PACKET
    pub fn fits(&self, s: &Service) -> bool {
        let service = local(&s.service);
        let r = Reg {
            id: 0,
            label: s.instance.clone(),
            name: instance_name(&s.instance, &service),
            service,
            subtypes: s.subtypes.clone(),
            port: s.port,
            txt: if s.txt.is_empty() { alloc::vec![Vec::new()] } else { s.txt.clone() },
            attempt: 1,
            state: State::Off,
            probed: Vec::new(),
            announced: false,
        };
        let recs = self.reg_records(&r);
        let probe = Message {
            header: Header { opcode: OPCODE_QUERY, ..Header::default() },
            questions: alloc::vec![Question { name: r.name.clone(), qtype: TYPE_ANY, qclass: CLASS_IN | TOP }],
            answers: Vec::new(),
            authority: recs.iter().filter(|(_, u)| *u).map(|(x, _)| x.clone()).collect(),
            additional: Vec::new(),
        };
        let one = |x: &Rr| Message { header: Header { qr: true, ..Header::default() }, questions: Vec::new(), answers: alloc::vec![x.clone()], authority: Vec::new(), additional: Vec::new() };
        // written whole (not cut) and read back with every question and record (the encoder leaves
        // out a name it cannot write, such as "_foo.._tcp", without saying so)
        let whole = |m: &Message| {
            let (b, cut) = m.to_bytes_max(MAX_PACKET);
            !cut && Message::parse(&b).is_ok_and(|p| p.questions.len() == m.questions.len() && p.answers.len() == m.answers.len() && p.authority.len() == m.authority.len())
        };
        whole(&probe) && recs.iter().all(|(x, _)| whole(&one(x)))
    }

    fn random(&mut self, lo: u64, hi: u64) -> u64 {
        // xorshift64
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        lo + self.rng % (hi - lo + 1)
    }

    // ------------------------------------------------------------ registrations

    /// announce a service (its host: this engine's) -> its id; Event::Ready when it is
    /// announced, Event::Renamed when its name was taken
    pub fn register(&mut self, s: &Service, now: u64) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let service = local(&s.service);
        let delay = self.random(0, 250);
        // a name another registration of this engine has (probing or announced): the next free
        // one at once, as a conflict would give it
        let mut attempt = 1;
        let mut name = instance_name(&s.instance, &service);
        while self.regs.iter().any(|r| same_name(&r.name, &name)) {
            attempt += 1;
            name = instance_name(&numbered(&s.instance, &format!(" ({})", attempt)), &service);
        }
        self.regs.push(Reg {
            id,
            label: s.instance.clone(),
            name,
            service,
            subtypes: s.subtypes.clone(),
            port: s.port,
            txt: if s.txt.is_empty() { alloc::vec![Vec::new()] } else { s.txt.clone() },
            attempt,
            state: State::Probing { sent: 0, next: now + delay },
            probed: Vec::new(),
            announced: false,
        });
        if self.host_state == State::Off && !self.host.is_empty() {
            let delay = self.random(0, 250);
            self.host_state = State::Probing { sent: 0, next: now + delay };
        }
        id
    }

    /// withdraw a service: its records go out with TTL 0 (goodbye) on each link it held, but not
    /// one another registration still answers with on that link (the type's PTR of the service
    /// enumeration)
    pub fn unregister(&mut self, id: u64, now: u64) {
        self.clock = now;
        let Some(i) = self.regs.iter().position(|r| r.id == id) else { return };
        let r = self.regs.remove(i);
        let mine: Vec<Rr> = self.reg_records(&r).into_iter().map(|(mut rr, _)| {
            rr.ttl = 0;
            rr
        }).collect();
        // per link: where it was ours, what no other registration still answers with there
        for (iface, v6) in self.links() {
            if !Engine::reg_on(&r, (iface, v6)) {
                continue;
            }
            let kept: Vec<Vec<u8>> = self.regs.iter().filter(|o| Engine::reg_on(o, (iface, v6))).flat_map(|o| self.reg_records(o)).map(|(x, _)| key(&x)).collect();
            let recs: Vec<Rr> = mine.iter().filter(|x| !kept.contains(&key(x))).cloned().collect();
            self.send_records(&recs, To::Group { iface, v6 }, now);
        }
    }

    /// what a registration is called now (it changes after a conflict); id 0: the host
    pub fn name(&self, id: u64) -> Option<String> {
        if id == 0 {
            return (!self.host.is_empty()).then(|| self.host.clone());
        }
        self.regs.iter().find(|r| r.id == id).map(|r| r.name.clone())
    }

    /// whether a registration (id 0: the host) passed its probes and was announced (and was not
    /// contested since; probing on a link that came keeps it ready)
    pub fn ready(&self, id: u64) -> bool {
        if id == 0 {
            return self.host_announced;
        }
        self.regs.iter().any(|r| r.id == id && r.announced)
    }

    /// the goodbyes of everything announced (before the owner stops)
    pub fn goodbye_all(&mut self, now: u64) -> Vec<Out> {
        let ids: Vec<u64> = self.regs.iter().map(|r| r.id).collect();
        for id in ids {
            self.unregister(id, now);
        }
        self.host_announced = false;
        if matches!(self.host_state, State::Ready | State::Announcing { .. }) || !self.host_probed.is_empty() {
            self.host_probed.clear();
            for (iface, v6) in self.links() {
                let mut recs = self.host_records(iface, v6);
                for x in recs.iter_mut() {
                    x.ttl = 0;
                }
                self.send_records(&recs, To::Group { iface, v6 }, now);
            }
            self.host_state = State::Off;
        }
        core::mem::take(&mut self.out)
    }

    fn reg_records(&self, r: &Reg) -> Vec<(Rr, bool)> {
        let mut v = alloc::vec![
            (Rr::new(&r.service, TTL_OTHER, RData::Ptr(r.name.clone())), false),
            (Rr::new(SERVICES, TTL_OTHER, RData::Ptr(r.service.clone())), false),
        ];
        for st in &r.subtypes {
            v.push((Rr::new(&format!("{}._sub.{}", st, r.service), TTL_OTHER, RData::Ptr(r.name.clone())), false));
        }
        v.push((Rr::new(&r.name, TTL_HOST, RData::Srv { priority: 0, weight: 0, port: r.port, target: self.host.clone() }), true));
        v.push((Rr::new(&r.name, TTL_OTHER, RData::Txt(r.txt.clone())), true));
        v
    }

    /// the host's addresses on an interface (of the family of the link the question came by,
    /// and of the other: an AAAA may answer over IPv4)
    fn host_records(&self, iface: u32, _v6: bool) -> Vec<Rr> {
        let Some(i) = self.ifaces.iter().find(|i| i.index == iface) else { return Vec::new() };
        i.addrs
            .iter()
            .map(|(a, _)| match a {
                IpAddr::V4(b) => Rr::new(&self.host, TTL_HOST, RData::A(Ipv4(*b))),
                IpAddr::V6(b) => Rr::new(&self.host, TTL_HOST, RData::Aaaa(Ipv6(*b))),
            })
            .collect()
    }

    /// every address of this host (a record of another responder with one of them is ours)
    fn own_address(&self, r: &Rr) -> bool {
        let ip = match &r.data {
            RData::A(a) => IpAddr::V4(a.0),
            RData::Aaaa(a) => IpAddr::V6(a.0),
            _ => return false,
        };
        self.ifaces.iter().any(|i| i.addrs.iter().any(|(a, _)| *a == ip))
    }

    /// whether the host's name is ours on a link: past its probes (or past them there while it
    /// probes on a link that came)
    fn host_on(&self, link: (u32, bool)) -> bool {
        !self.host.is_empty() && (matches!(self.host_state, State::Ready | State::Announcing { .. }) || self.host_probed.contains(&link))
    }

    /// whether a registration's name is ours on a link (as host_on)
    fn reg_on(r: &Reg, link: (u32, bool)) -> bool {
        matches!(r.state, State::Ready | State::Announcing { .. }) || r.probed.contains(&link)
    }

    /// the records the engine answers with on an interface: (record, unique), only names past
    /// their probes there, a service's only once the host its SRV names is (a host renamed after
    /// a conflict is probed before the SRV names it)
    fn answerable(&self, iface: u32, v6: bool) -> Vec<(Rr, bool)> {
        let mut v = Vec::new();
        let host_on = self.host_on((iface, v6));
        if host_on {
            v.extend(self.host_records(iface, v6).into_iter().map(|r| (r, true)));
        }
        if self.host.is_empty() || host_on {
            for r in self.regs.iter().filter(|r| Engine::reg_on(r, (iface, v6))) {
                v.extend(self.reg_records(r));
            }
        }
        v
    }

    /// the unique records of a name we probe or own on an interface, and whether it is probing
    /// there
    fn unique_of(&self, name: &str, iface: u32, v6: bool) -> Option<(Vec<Rr>, bool)> {
        let probing = |st: &State, probed: &[(u32, bool)]| matches!(st, State::Probing { .. }) && !probed.contains(&(iface, v6));
        if !self.host.is_empty() && self.host_state != State::Off && same_name(name, &self.host) {
            return Some((self.host_records(iface, v6), probing(&self.host_state, &self.host_probed)));
        }
        let r = self.regs.iter().find(|r| same_name(name, &r.name))?;
        Some((self.reg_records(r).into_iter().filter(|(_, u)| *u).map(|(r, _)| r).collect(), probing(&r.state, &r.probed)))
    }

    /// (interface, IPv6) of the links to send on: each interface for each family it has (and
    /// the owner joined), not one whose sends failed lately
    fn links(&self) -> Vec<(u32, bool)> {
        self.links_at(self.clock)
    }

    fn links_at(&self, now: u64) -> Vec<(u32, bool)> {
        let mut v = Vec::new();
        for i in &self.ifaces {
            let fams = [(i.ipv4().is_some(), false), (i.addrs.iter().any(|(a, _)| matches!(a, IpAddr::V6(_))), true)];
            for (has, v6) in fams {
                let l = (i.index, v6);
                if has && self.joined.as_ref().is_none_or(|j| j.contains(&l)) && !self.down.iter().any(|(d, until)| *d == l && *until > now) {
                    v.push(l);
                }
            }
        }
        v
    }

    // ------------------------------------------------------------ conflicts

    /// a name of ours is taken on a link: probing there, a new one (instances "NAME (2)", hosts
    /// "NAME-2"); after its probes there, the same one probed again (9).  Either way it is
    /// nowhere ours until it passed them
    fn conflict(&mut self, name: &str, link: (u32, bool), now: u64) {
        let delay = self.random(0, 250);
        if !self.host.is_empty() && same_name(name, &self.host) && self.host_state != State::Off {
            if matches!(self.host_state, State::Probing { .. }) && !self.host_probed.contains(&link) {
                self.host_attempt += 1;
                self.host = format!("{}.local", numbered(&self.host_label, &format!("-{}", self.host_attempt)));
                // the SRV records follow the host
                for r in self.regs.iter_mut().filter(|r| r.state == State::Ready) {
                    r.state = State::Announcing { sent: 0, next: now };
                }
                self.events.push(Event::Renamed { id: 0, name: self.host.clone() });
            }
            self.host_probed.clear();
            self.host_announced = false;
            self.host_state = State::Probing { sent: 0, next: now + delay };
            return;
        }
        let Some(i) = self.regs.iter().position(|r| same_name(name, &r.name)) else { return };
        let probing_here = matches!(self.regs[i].state, State::Probing { .. }) && !self.regs[i].probed.contains(&link);
        self.regs[i].probed.clear();
        self.regs[i].announced = false;
        if probing_here {
            // the next number whose name no other registration of this engine has
            let (label, service, id) = (self.regs[i].label.clone(), self.regs[i].service.clone(), self.regs[i].id);
            let mut attempt = self.regs[i].attempt;
            let fresh = loop {
                attempt += 1;
                let n = instance_name(&numbered(&label, &format!(" ({})", attempt)), &service);
                if !self.regs.iter().any(|r| r.id != id && same_name(&r.name, &n)) {
                    break n;
                }
            };
            self.regs[i].attempt = attempt;
            self.regs[i].name = fresh.clone();
            self.events.push(Event::Renamed { id, name: fresh });
        }
        self.regs[i].state = State::Probing { sent: 0, next: now + delay };
    }

    /// RFC 6762 8.2: who wins two probes for one name -> Less: theirs is later (we lose), Equal:
    /// the same records, Greater: ours wins
    fn tie_break(ours: &[Rr], theirs: &[&Rr]) -> core::cmp::Ordering {
        let sort = |v: &mut Vec<(u16, u16, Vec<u8>)>| v.sort();
        let mut a: Vec<(u16, u16, Vec<u8>)> = ours.iter().map(|r| (r.class & !TOP, r.rtype, wire::rdata_wire(r).unwrap_or_default())).collect();
        let mut b: Vec<(u16, u16, Vec<u8>)> = theirs.iter().map(|r| (r.class & !TOP, r.rtype, wire::rdata_wire(r).unwrap_or_default())).collect();
        sort(&mut a);
        sort(&mut b);
        a.dedup();
        b.dedup();
        a.cmp(&b)
    }

    // ------------------------------------------------------------ the querier

    /// ask for (name, type) until unask: queries as RFC 6762 5.2 times them; Event::Added and
    /// Removed for the records that answer it -> its id
    pub fn ask(&mut self, name: &str, qtype: u16, now: u64) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let first = self.random(20, 120);
        self.asks.push(Ask { id, name: String::from(name.trim_end_matches('.')), qtype, next: now + first, interval: 1000 });
        // what the cache knows already
        let known: Vec<(Rr, u32)> = self.cache.iter().filter(|h| h.expires > now && answers(&h.rr, name, qtype)).map(|h| (h.rr.clone(), h.iface)).collect();
        for (rr, iface) in known {
            self.events.push(Event::Added { rr, iface });
        }
        id
    }

    pub fn unask(&mut self, id: u64) {
        self.asks.retain(|a| a.id != id);
    }

    /// what the cache holds for (name, type): (record, interface)
    pub fn cached(&self, name: &str, qtype: u16, now: u64) -> Vec<(Rr, u32)> {
        self.cache.iter().filter(|h| h.expires > now && answers(&h.rr, name, qtype)).map(|h| (h.rr.clone(), h.iface)).collect()
    }

    fn asked(&self, r: &Rr) -> bool {
        self.asks.iter().any(|a| answers(r, &a.name, a.qtype))
    }

    fn cache_put(&mut self, mut rr: Rr, iface: u32, now: u64) {
        let flush = rr.class & TOP != 0;
        rr.class &= !TOP;
        let k = key(&rr);
        if flush {
            // older records of the name and type end in a second (RFC 6762 10.2)
            for h in self.cache.iter_mut() {
                if h.iface == iface && h.key != k && h.rr.rtype == rr.rtype && same_name(&h.rr.name, &rr.name) && now.saturating_sub(h.got) > 1000 {
                    h.expires = h.expires.min(now + 1000);
                }
            }
        }
        let expires = if rr.ttl == 0 { now + 1000 } else { now + rr.ttl as u64 * 1000 };
        if let Some(h) = self.cache.iter_mut().find(|h| h.iface == iface && h.key == k) {
            if rr.ttl == 0 {
                h.expires = h.expires.min(expires);
            } else {
                h.expires = expires;
                h.got = now;
                h.refreshed = 0;
                h.rr.ttl = rr.ttl;
            }
            return;
        }
        if rr.ttl == 0 {
            return;
        }
        if self.cache.len() >= MAX_CACHE {
            // the one that runs out first makes room
            if let Some(i) = self.cache.iter().enumerate().min_by_key(|(_, h)| h.expires).map(|(i, _)| i) {
                let h = self.cache.remove(i);
                if self.asked(&h.rr) {
                    self.events.push(Event::Removed { rr: h.rr, iface: h.iface });
                }
            }
        }
        if self.asked(&rr) {
            self.events.push(Event::Added { rr: rr.clone(), iface });
        }
        self.cache.push(Heard { rr, key: k, iface, got: now, expires, refreshed: 0 });
    }

    // ------------------------------------------------------------ incoming

    /// a datagram that came in on an interface (its index) from an address of its link
    pub fn handle(&mut self, data: &[u8], from: SocketAddr, iface: u32, now: u64) {
        let Ok(m) = Message::parse(data) else { return };
        if m.header.opcode != OPCODE_QUERY || m.rcode() != 0 {
            return;
        }
        if !self.ifaces.iter().any(|i| i.index == iface) {
            return;
        }
        let v6 = matches!(from.ip, IpAddr::V6(_)) && from.ip.mapped_v4().is_none();
        if m.header.qr {
            self.heard_response(&m, iface, v6, from, now);
        } else {
            self.heard_query(&m, iface, v6, from, now);
        }
    }

    fn heard_response(&mut self, m: &Message, iface: u32, v6: bool, from: SocketAddr, now: u64) {
        // only port 5353 speaks for the link (6): a legacy reply to someone else is no response
        if from.port != PORT {
            return;
        }
        let recs: Vec<&Rr> = m.answers.iter().chain(m.additional.iter()).filter(|r| r.rtype != wire::TYPE_OPT).collect();
        // conflicts with our unique names
        let mut taken: Vec<String> = Vec::new();
        for r in &recs {
            let Some((ours, probing)) = self.unique_of(&r.name, iface, v6) else { continue };
            // a goodbye and an address of this host are no conflict; an NSEC is one while probing
            // (8.1: any record of the name), unless this host's own responder sent it (Avahi,
            // mDNSResponder answering for the same host name), and never after announcing (it
            // claims no data of a type)
            let from_here = self.ifaces.iter().any(|i| i.addrs.iter().any(|(a, _)| *a == from.ip.mapped_v4().unwrap_or(from.ip)));
            if r.ttl == 0 || self.own_address(r) || (r.rtype == wire::TYPE_NSEC && (!probing || from_here)) {
                continue;
            }
            let k = key(r);
            let same = ours.iter().any(|o| key(o) == k) || self.answerable(iface, v6).iter().any(|(o, _)| key(o) == k);
            // probing (8.1): any record of the name that is not ours; announced (9): a record
            // of a type we have there, with other data
            let clash = !same && (probing || ours.iter().any(|o| o.rtype == r.rtype && (o.class & !TOP) == (r.class & !TOP)));
            if clash && !taken.iter().any(|t| same_name(t, &r.name)) {
                taken.push(r.name.clone());
            }
        }
        for t in taken {
            self.conflict(&t, (iface, v6), now);
        }
        for r in recs {
            self.cache_put(r.clone(), iface, now);
        }
    }

    fn heard_query(&mut self, m: &Message, iface: u32, v6: bool, from: SocketAddr, now: u64) {
        let legacy = from.port != PORT;
        // simultaneous probes (8.2): the authority section holds what the other proposes
        if !legacy && !m.authority.is_empty() {
            let names: Vec<String> = m.questions.iter().map(|q| q.name.clone()).collect();
            for n in names {
                let Some((ours, probing)) = self.unique_of(&n, iface, v6) else { continue };
                let theirs: Vec<&Rr> = m.authority.iter().filter(|r| same_name(&r.name, &n)).collect();
                if !probing || theirs.is_empty() {
                    continue;
                }
                if Engine::tie_break(&ours, &theirs) == core::cmp::Ordering::Less {
                    // the other wins: probe again in a second (8.2)
                    if !self.host.is_empty() && same_name(&n, &self.host) {
                        self.host_state = State::Probing { sent: 0, next: now + 1000 };
                    } else if let Some(r) = self.regs.iter_mut().find(|r| same_name(&n, &r.name)) {
                        r.state = State::Probing { sent: 0, next: now + 1000 };
                    }
                }
            }
        }
        let probe = !m.authority.is_empty();
        let mine = self.answerable(iface, v6);
        let mut unicast: Vec<Rr> = Vec::new();
        let mut multicast: Vec<(Rr, bool)> = Vec::new();
        for q in &m.questions {
            let qu = q.qclass & TOP != 0;
            if q.qclass & !TOP != CLASS_IN && q.qclass & !TOP != 255 {
                continue;
            }
            let mut hits: Vec<(Rr, bool)> = mine.iter().filter(|(r, _)| answers(r, &q.name, q.qtype)).cloned().collect();
            // a name of ours without the type: an NSEC says which types it has (6.1)
            if hits.is_empty() && q.qtype != TYPE_ANY {
                hits.extend(nsec_of(&mine, &q.name).map(|n| (n, true)));
            }
            for (r, unique) in &hits {
                let k = key(r);
                // known answers with at least half our TTL (7.1)
                if !legacy && m.answers.iter().any(|a| key(a) == k && a.ttl >= r.ttl / 2) {
                    continue;
                }
                // a QU question by unicast (5.4), a probe's too, whatever went by multicast
                // lately; a probe is defended by multicast as well
                if legacy || qu {
                    if !unicast.iter().any(|x| key(x) == k) {
                        unicast.push(r.clone());
                    }
                }
                if !legacy && (!qu || probe) && !multicast.iter().any(|(x, _)| key(x) == k) {
                    multicast.push((r.clone(), *unique));
                }
            }
        }
        if legacy && !unicast.is_empty() {
            self.legacy_reply(m, unicast, from, iface, v6);
            return;
        }
        if !unicast.is_empty() {
            let extra = self.additional(&unicast, iface, v6);
            self.send_response(&unicast, &extra, To::Unicast(from), now);
        }
        if multicast.is_empty() {
            return;
        }
        // a record goes by multicast on an interface at most once a second (a probe's defence:
        // 250 ms)
        let gap = if probe { 250 } else { 1000 };
        multicast.retain(|(r, _)| {
            let k = key(r);
            !self.sent.iter().any(|(sk, si, at)| *si == iface && *sk == k && now.saturating_sub(*at) < gap)
        });
        if multicast.is_empty() {
            return;
        }
        let all_unique = multicast.iter().all(|(_, u)| *u);
        let delay = if all_unique || probe { 0 } else { self.random(20, 120) };
        let rs: Vec<Rr> = multicast.into_iter().map(|(r, _)| r).collect();
        if let Some(p) = self.pending.iter_mut().find(|p| p.iface == iface && p.v6 == v6) {
            p.due = p.due.min(now + delay);
            for r in rs {
                if !p.answers.iter().any(|x| key(x) == key(&r)) {
                    p.answers.push(r);
                }
            }
        } else if self.pending.len() < MAX_PENDING {
            self.pending.push(Pending { iface, v6, due: now + delay, answers: rs });
        }
    }

    /// a reply to a legacy query (6.7): its id and question, TTLs at most 10 s, no cache-flush
    fn legacy_reply(&mut self, q: &Message, answers: Vec<Rr>, to: SocketAddr, iface: u32, v6: bool) {
        let extra = self.additional(&answers, iface, v6);
        let cap = |mut r: Rr| {
            r.ttl = r.ttl.min(TTL_LEGACY);
            r.class &= !TOP;
            r
        };
        let m = Message {
            header: Header { id: q.header.id, qr: true, opcode: OPCODE_QUERY, aa: true, ..Header::default() },
            questions: q.questions.iter().map(|x| Question { name: x.name.clone(), qtype: x.qtype, qclass: x.qclass & !TOP }).collect(),
            answers: answers.into_iter().map(cap).collect(),
            authority: Vec::new(),
            additional: extra.into_iter().map(cap).collect(),
        };
        let (data, _) = m.to_bytes_max(MAX_PACKET);
        self.out.push(Out { to: To::Unicast(to), data });
    }

    /// the additional records of answers (RFC 6763 12): after a PTR to an instance its SRV and
    /// TXT and the host's addresses, after an SRV the addresses of its target
    fn additional(&self, answers: &[Rr], iface: u32, v6: bool) -> Vec<Rr> {
        let mine = self.answerable(iface, v6);
        let mut out: Vec<Rr> = Vec::new();
        let add = |r: &Rr, out: &mut Vec<Rr>| {
            let k = key(r);
            if !answers.iter().any(|a| key(a) == k) && !out.iter().any(|a| key(a) == k) {
                out.push(r.clone());
            }
        };
        for a in answers {
            match &a.data {
                RData::Ptr(target) if a.rtype == TYPE_PTR => {
                    for (r, _) in mine.iter().filter(|(r, _)| same_name(&r.name, target) && matches!(r.rtype, TYPE_SRV | TYPE_TXT)) {
                        add(r, &mut out);
                    }
                    if mine.iter().any(|(r, _)| r.rtype == TYPE_SRV && same_name(&r.name, target)) {
                        for (r, _) in mine.iter().filter(|(r, _)| same_name(&r.name, &self.host) && matches!(r.rtype, TYPE_A | TYPE_AAAA)) {
                            add(r, &mut out);
                        }
                    }
                }
                RData::Srv { target, .. } => {
                    for (r, _) in mine.iter().filter(|(r, _)| same_name(&r.name, target) && matches!(r.rtype, TYPE_A | TYPE_AAAA)) {
                        add(r, &mut out);
                    }
                }
                _ => {}
            }
        }
        out
    }

    // ------------------------------------------------------------ outgoing

    /// records as a response (QR, AA; the cache-flush bit on the unique ones of ours, not in a
    /// goodbye's nor to a port other than 5353), split into datagrams of MAX_PACKET
    fn send_records(&mut self, recs: &[Rr], to: To, now: u64) {
        self.send_response(recs, &[], to, now);
    }

    /// a response with answers and additional records (the additional ones with the first
    /// datagram, as far as they fit)
    fn send_response(&mut self, recs: &[Rr], extra: &[Rr], to: To, now: u64) {
        if recs.is_empty() {
            return;
        }
        let unique = |r: &Rr| matches!(r.rtype, TYPE_SRV | TYPE_TXT | TYPE_A | TYPE_AAAA | TYPE_NSEC) && !r.name.to_ascii_lowercase().starts_with("_services.");
        // the cache-flush bit by multicast and by unicast to port 5353 (a QU answer), not to
        // another port (10.2; legacy replies are legacy_reply's)
        let flush_ok = match &to {
            To::Group { .. } => true,
            To::Unicast(a) => a.port == PORT,
        };
        let flagged: Vec<Rr> = recs
            .iter()
            .map(|r| {
                let mut x = r.clone();
                if unique(r) && r.ttl > 0 && flush_ok {
                    x.class |= TOP;
                }
                x
            })
            .collect();
        let iface = match &to {
            To::Group { iface, .. } => Some(*iface),
            To::Unicast(_) => None,
        };
        let extra: Vec<Rr> = extra
            .iter()
            .map(|r| {
                let mut x = r.clone();
                if unique(r) && r.ttl > 0 && flush_ok {
                    x.class |= TOP;
                }
                x
            })
            .collect();
        for (n, part) in pack(&flagged).into_iter().enumerate() {
            let m = Message { header: Header { qr: true, aa: true, opcode: OPCODE_QUERY, ..Header::default() }, questions: Vec::new(), answers: part, authority: Vec::new(), additional: if n == 0 { extra.clone() } else { Vec::new() } };
            // the additional records only as far as they fit (to_bytes_max drops whole records)
            let (data, _) = m.to_bytes_max(MAX_PACKET);
            self.out.push(Out { to: to.clone(), data });
        }
        if let Some(iface) = iface {
            for r in recs {
                let k = key(r);
                match self.sent.iter_mut().find(|(sk, si, _)| *si == iface && *sk == k) {
                    Some(e) => e.2 = now,
                    None => self.sent.push((k, iface, now)),
                }
            }
            if self.sent.len() > 1024 {
                self.sent.retain(|(_, _, at)| now.saturating_sub(*at) < 2000);
            }
        }
    }

    /// what is due: probes, announcements, delayed answers, queries, expired records -> the
    /// datagrams to send now
    pub fn poll(&mut self, now: u64) -> Vec<Out> {
        self.clock = now;
        self.just_ready.clear();
        self.just_refreshed.clear();
        // links whose sends failed a while ago: tried again, the names probed there first
        let before = self.down.len();
        self.down.retain(|(_, until)| *until > now);
        if self.down.len() < before {
            self.links_came(now);
        }
        self.poll_host(now);
        self.poll_regs(now);
        // delayed answers
        let due: Vec<Pending> = {
            let (d, keep): (Vec<Pending>, Vec<Pending>) = core::mem::take(&mut self.pending).into_iter().partition(|p| p.due <= now);
            self.pending = keep;
            d
        };
        for mut p in due {
            // only what is still ours: a registration withdrawn while its answer waited must not
            // come back after its goodbye
            let now_mine = self.answerable(p.iface, p.v6);
            let mine: Vec<Vec<u8>> = now_mine.iter().map(|(r, _)| key(r)).collect();
            // an NSEC as long as the name has the same types
            p.answers.retain(|r| mine.contains(&key(r)) || r.rtype == TYPE_NSEC && nsec_of(&now_mine, &r.name).is_some_and(|n| key(&n) == key(r)));
            if p.answers.is_empty() {
                continue;
            }
            let extra = self.additional(&p.answers, p.iface, p.v6);
            self.send_response(&p.answers, &extra, To::Group { iface: p.iface, v6: p.v6 }, now);
        }
        self.poll_asks(now);
        // expiry
        let mut gone = Vec::new();
        self.cache.retain(|h| {
            if h.expires <= now {
                gone.push((h.rr.clone(), h.iface));
                false
            } else {
                true
            }
        });
        for (rr, iface) in gone {
            if self.asked(&rr) {
                self.events.push(Event::Removed { rr, iface });
            }
        }
        core::mem::take(&mut self.out)
    }

    /// no link to send on: what is due waits a second, uncounted (nothing goes out, so nothing
    /// may count as probed or announced; set_interfaces brings links)
    fn wait_for_links(&mut self, now: u64) -> bool {
        if !self.links().is_empty() {
            return false;
        }
        let later = |st: &mut State| match st {
            State::Probing { next, .. } | State::Announcing { next, .. } if *next <= now => *next = now + 1000,
            _ => {}
        };
        later(&mut self.host_state);
        for r in self.regs.iter_mut() {
            later(&mut r.state);
        }
        true
    }

    fn poll_host(&mut self, now: u64) {
        if self.wait_for_links(now) {
            return;
        }
        match self.host_state {
            State::Probing { sent, next } if next <= now => {
                if sent < 3 {
                    // on the links it is not ours on yet
                    let targets: Vec<(u32, bool)> = self.links().into_iter().filter(|l| !self.host_probed.contains(l)).collect();
                    for (iface, v6) in targets {
                        let recs = self.host_records(iface, v6);
                        let host = self.host.clone();
                        self.probe(&[(host, recs)], iface, v6, sent == 0);
                    }
                    self.host_state = State::Probing { sent: sent + 1, next: now + 250 };
                } else {
                    self.host_probed = self.links();
                    self.host_state = State::Announcing { sent: 0, next: now };
                }
            }
            State::Announcing { sent, next } if next <= now => {
                for (iface, v6) in self.links() {
                    let recs = self.host_records(iface, v6);
                    self.send_records(&recs, To::Group { iface, v6 }, now);
                }
                if sent + 1 >= 2 {
                    self.host_state = State::Ready;
                    self.host_announced = true;
                    self.just_ready.push(0);
                    self.events.push(Event::Ready { id: 0, name: self.host.clone() });
                } else {
                    self.host_state = State::Announcing { sent: sent + 1, next: now + 1000 };
                }
            }
            _ => {}
        }
    }

    fn poll_regs(&mut self, now: u64) {
        if self.wait_for_links(now) {
            return;
        }
        // the host's name is settled once its probes passed (the SRV names it)
        let host_ready = self.host.is_empty() || matches!(self.host_state, State::Announcing { .. } | State::Ready);
        for i in 0..self.regs.len() {
            match self.regs[i].state {
                State::Probing { sent, next } if next <= now => {
                    if sent < 3 {
                        let name = self.regs[i].name.clone();
                        let recs: Vec<Rr> = self.reg_records(&self.regs[i]).into_iter().filter(|(_, u)| *u).map(|(r, _)| r).collect();
                        let targets: Vec<(u32, bool)> = self.links().into_iter().filter(|l| !self.regs[i].probed.contains(l)).collect();
                        for (iface, v6) in targets {
                            self.probe(&[(name.clone(), recs.clone())], iface, v6, sent == 0);
                        }
                        self.regs[i].state = State::Probing { sent: sent + 1, next: now + 250 };
                    } else {
                        self.regs[i].probed = self.links();
                        self.regs[i].state = State::Announcing { sent: 0, next: now };
                    }
                }
                // announced once the host's name is settled (the SRV names it)
                State::Announcing { sent, next } if next <= now && host_ready => {
                    let recs: Vec<Rr> = self.reg_records(&self.regs[i]).into_iter().map(|(r, _)| r).collect();
                    for (iface, v6) in self.links() {
                        let mut rs = recs.clone();
                        rs.extend(self.host_records(iface, v6));
                        self.send_records(&rs, To::Group { iface, v6 }, now);
                    }
                    if sent + 1 >= 2 {
                        self.regs[i].state = State::Ready;
                        self.regs[i].announced = true;
                        self.just_ready.push(self.regs[i].id);
                        self.events.push(Event::Ready { id: self.regs[i].id, name: self.regs[i].name.clone() });
                    } else {
                        self.regs[i].state = State::Announcing { sent: sent + 1, next: now + 1000 };
                    }
                }
                _ => {}
            }
        }
    }

    /// a probe: a question of type ANY per name (QU on the first), the proposed records in the
    /// authority section
    fn probe(&mut self, names: &[(String, Vec<Rr>)], iface: u32, v6: bool, first: bool) {
        let m = Message {
            header: Header { opcode: OPCODE_QUERY, ..Header::default() },
            questions: names.iter().map(|(n, _)| Question { name: n.clone(), qtype: TYPE_ANY, qclass: CLASS_IN | if first { TOP } else { 0 } }).collect(),
            answers: Vec::new(),
            authority: names.iter().flat_map(|(_, r)| r.iter().cloned()).collect(),
            additional: Vec::new(),
        };
        let (data, _) = m.to_bytes_max(MAX_PACKET);
        self.out.push(Out { to: To::Group { iface, v6 }, data });
    }

    fn poll_asks(&mut self, now: u64) {
        // answers an ask matches, past 80 % of their TTL: asked again, and again at 85, 90 and
        // 95 % while no new answer came (5.2); without a link nothing can go out, so they stay
        // due until one comes
        let mut again: Vec<(String, u16)> = Vec::new();
        // a refresh goes out on its record's interface: it waits for a link there
        let ifs: Vec<u32> = self.links().iter().map(|l| l.0).collect();
        for h in self.cache.iter_mut().filter(|h| ifs.contains(&h.iface)) {
            if !self.asks.iter().any(|a| answers(&h.rr, &a.name, a.qtype)) {
                continue;
            }
            // one query for the steps passed (a late poll does not send them one after another)
            let before = h.refreshed;
            while refresh_at(h).is_some_and(|at| now >= at) {
                h.refreshed += 1;
            }
            if h.refreshed != before {
                self.just_refreshed.push((h.key.clone(), h.iface, before));
                again.push((h.rr.name.clone(), h.rr.rtype));
            }
        }
        let mut due: Vec<(String, u16)> = Vec::new();
        let no_link = self.links().is_empty();
        for a in self.asks.iter_mut() {
            if a.next <= now {
                if no_link {
                    // nothing can go out: asked once a link comes, not an hour later
                    a.next = now + 1000;
                    continue;
                }
                due.push((a.name.clone(), a.qtype));
                a.next = now + a.interval;
                a.interval = (a.interval * 2).min(3_600_000);
            }
        }
        due.extend(again);
        due.dedup();
        if due.is_empty() {
            return;
        }
        for (iface, v6) in self.links() {
            // the questions in groups that fit a datagram, each group with the known answers
            // of its questions (what the cache has with more than half its TTL left); known
            // answers that do not fit are left out (7.2 would continue them in more datagrams
            // with TC; leaving them out only costs answers we already have)
            let mut groups: Vec<Vec<(String, u16)>> = Vec::new();
            for q in &due {
                let fits = |g: &Vec<(String, u16)>| {
                    let mut t = g.clone();
                    t.push(q.clone());
                    !Engine::query_of(&t, Vec::new()).to_bytes_max(MAX_PACKET).1
                };
                match groups.last_mut() {
                    Some(g) if fits(g) => g.push(q.clone()),
                    _ => groups.push(alloc::vec![q.clone()]),
                }
            }
            for g in groups {
                let known: Vec<Rr> = self
                    .cache
                    .iter()
                    .filter(|h| h.iface == iface && g.iter().any(|(n, t)| answers(&h.rr, n, *t)))
                    .filter(|h| h.expires.saturating_sub(now) > h.rr.ttl as u64 * 500)
                    .map(|h| {
                        let mut r = h.rr.clone();
                        r.ttl = (h.expires.saturating_sub(now) / 1000) as u32;
                        r
                    })
                    .collect();
                let (mut data, cut) = Engine::query_of(&g, known).to_bytes_max(MAX_PACKET);
                if cut {
                    data = Engine::query_of(&g, Vec::new()).to_bytes_max(MAX_PACKET).0;
                }
                self.out.push(Out { to: To::Group { iface, v6 }, data });
            }
        }
    }

    /// a query of these questions with these known answers
    fn query_of(qs: &[(String, u16)], known: Vec<Rr>) -> Message {
        Message {
            header: Header { opcode: OPCODE_QUERY, ..Header::default() },
            questions: qs.iter().map(|(n, t)| Question { name: n.clone(), qtype: *t, qclass: CLASS_IN }).collect(),
            answers: known,
            authority: Vec::new(),
            additional: Vec::new(),
        }
    }

    /// when poll has something to do next (ms of the owner's clock)
    pub fn next_wake(&self, now: u64) -> u64 {
        let mut t = now + 60_000;
        let mut at = |x: u64| t = t.min(x);
        match self.host_state {
            State::Probing { next, .. } | State::Announcing { next, .. } => at(next),
            _ => {}
        }
        // a service's announcement waits for the host's probes (whose own time wakes)
        let host_ready = self.host.is_empty() || matches!(self.host_state, State::Announcing { .. } | State::Ready);
        for r in &self.regs {
            match r.state {
                State::Probing { next, .. } => at(next),
                State::Announcing { next, .. } if host_ready => at(next),
                _ => {}
            }
        }
        for p in &self.pending {
            at(p.due);
        }
        for a in &self.asks {
            at(a.next);
        }
        // a refresh that is due waits for a link of its record's interface: no wake for it
        // without one, nor for a record no ask matches (it is not asked for again)
        let ifs: Vec<u32> = self.links_at(now).iter().map(|l| l.0).collect();
        for h in &self.cache {
            at(h.expires);
            if ifs.contains(&h.iface) && self.asked(&h.rr) {
                if let Some(x) = refresh_at(h) {
                    at(x);
                }
            }
        }
        // a link whose sends failed is tried again
        for (_, until) in &self.down {
            at(*until);
        }
        t.max(now)
    }

    /// what happened since the last call
    pub fn events(&mut self) -> Vec<Event> {
        core::mem::take(&mut self.events)
    }
}

/// records split into lists that fit a datagram each (halves until they fit)
fn pack(recs: &[Rr]) -> Vec<Vec<Rr>> {
    let m = Message { header: Header::default(), questions: Vec::new(), answers: recs.to_vec(), authority: Vec::new(), additional: Vec::new() };
    if recs.len() <= 1 || !m.to_bytes_max(MAX_PACKET).1 {
        return alloc::vec![recs.to_vec()];
    }
    let (a, b) = recs.split_at(recs.len() / 2);
    let mut v = pack(a);
    v.extend(pack(b));
    v
}

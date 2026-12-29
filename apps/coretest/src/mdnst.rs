// mdnst -- coretest group "mdns": netio::mdns (RFC 6762, 6763).  The engine on a simulated link
// (engines that hear each other's datagrams, a clock of 10 ms steps): probing and announcing,
// answers with additional records, conflicts (one name on two hosts, simultaneous probes, a late
// one), legacy and QU questions, known answers, the once-a-second rule, a probe's defence,
// goodbyes and the cache-flush bit, the system's responder of the same host, NSEC for a type a
// name lacks; links that come and go (probed on a new one, what an interface heard gone with
// it), sends that fail, a host renamed under its services, the type's PTR at a goodbye,
// refreshes at 80-95 %, wakes; the helpers (TXT, names), one-shot datagrams, plat's prefixes and
// interfaces, net.mdns in a manifest, the link a datagram came by (arrival_link).  Then on the
// real link when this computer has an interface that can multicast: a query to the group comes
// back with its interface's index, a Responder found by a one-shot browse, by resolve, by a
// Browser (its asks ending with the instance), its goodbye seen, NODATA, CNAME chains (one whose
// NSEC names the type asked for), and on Linux dns::Resolver answering .local by mDNS (a name a
// search domain puts there too).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use netio::mdns::engine::{instance_name, Engine, Event, Out, Service, To, PORT, TTL_LEGACY};
use netpkt::dns::{self as wire, Header, Message, Question, RData, Rr, CLASS_IN, OPCODE_QUERY, TYPE_A, TYPE_ANY, TYPE_PTR, TYPE_SRV, TYPE_TXT};
use plat::net::{Interface, IpAddr, SocketAddr};

use crate::T;

const IF: u32 = 2;

fn iface(a: [u8; 4]) -> Interface {
    let mut i = Interface::default();
    i.index = IF;
    i.name = String::from("eth0");
    i.up = true;
    i.multicast = true;
    i.addrs = vec![(IpAddr::V4(a), 24)];
    i
}

struct Node {
    e: Engine,
    addr: SocketAddr,
    events: Vec<Event>,
}

/// engines on one link: each one's multicast reaches all (itself too, as the loopback does),
/// a unicast datagram the engine with that address, or the tap
struct Link {
    nodes: Vec<Node>,
    now: u64,
    /// (sender, datagram, the time it went)
    log: Vec<(usize, Out, u64)>,
    tap: Vec<(SocketAddr, Vec<u8>)>,
}

impl Link {
    fn new() -> Link {
        Link { nodes: Vec::new(), now: 1_000_000, log: Vec::new(), tap: Vec::new() }
    }

    fn add(&mut self, host: Option<&str>, a: [u8; 4], seed: u64) -> usize {
        self.nodes.push(Node { e: Engine::new(host, vec![iface(a)], seed), addr: SocketAddr::new(IpAddr::V4(a), PORT), events: Vec::new() });
        self.nodes.len() - 1
    }

    fn deliver(&mut self, from: usize, o: Out) {
        let src = self.nodes[from].addr;
        match &o.to {
            To::Group { .. } => {
                for j in 0..self.nodes.len() {
                    self.nodes[j].e.handle(&o.data, src, IF, self.now);
                }
            }
            To::Unicast(a) => match self.nodes.iter().position(|n| n.addr.ip == a.ip) {
                Some(j) => self.nodes[j].e.handle(&o.data, src, IF, self.now),
                None => self.tap.push((*a, o.data.clone())),
            },
        }
        self.log.push((from, o, self.now));
    }

    fn step(&mut self) {
        for i in 0..self.nodes.len() {
            let outs = self.nodes[i].e.poll(self.now);
            for o in outs {
                self.deliver(i, o);
            }
            let ev = self.nodes[i].e.events();
            self.nodes[i].events.extend(ev);
        }
        self.now += 10;
    }

    fn run(&mut self, ms: u64) {
        let end = self.now + ms;
        while self.now < end {
            self.step();
        }
    }

    /// a datagram from outside the engines (a query of a test) to node j
    fn inject(&mut self, j: usize, m: &Message, from: SocketAddr) {
        let data = m.to_bytes();
        self.nodes[j].e.handle(&data, from, IF, self.now);
    }

    /// the messages node i sent since the log was cleared
    fn sent(&self, i: usize) -> Vec<(To, Message)> {
        self.sent_at(i).into_iter().map(|(_, to, m)| (to, m)).collect()
    }

    /// the same with the time each went
    fn sent_at(&self, i: usize) -> Vec<(u64, To, Message)> {
        self.log.iter().filter(|(f, _, _)| *f == i).filter_map(|(_, o, at)| Message::parse(&o.data).ok().map(|m| (*at, o.to.clone(), m))).collect()
    }
}

fn query(id: u16, qs: &[(&str, u16, u16)], known: Vec<Rr>, authority: Vec<Rr>) -> Message {
    Message {
        header: Header { id, opcode: OPCODE_QUERY, ..Header::default() },
        questions: qs.iter().map(|(n, t, c)| Question { name: String::from(*n), qtype: *t, qclass: *c }).collect(),
        answers: known,
        authority,
        additional: Vec::new(),
    }
}

fn ready(n: &Node, id: u64) -> bool {
    n.events.iter().any(|e| matches!(e, Event::Ready { id: x, .. } if *x == id))
}

pub fn run(t: &mut T) {
    helpers(t);
    arrival(t);
    register(t);
    conflicts(t);
    questions(t);
    goodbye(t);
    review(t);
    negative(t);
    relinks(t);
    live(t);
}

/// RFC 6762 6.1: a question for a type a name of ours lacks is answered with an NSEC of the types
/// it has (Copilot's review of #63: NODATA needs it)
fn resp_of(rs: Vec<Rr>) -> Message {
    Message { header: Header { qr: true, aa: true, ..Header::default() }, questions: Vec::new(), answers: rs, authority: Vec::new(), additional: Vec::new() }
}

/// what one engine sends polled every 10 ms for ms: (time, datagram)
fn drive(e: &mut Engine, now: &mut u64, ms: u64) -> Vec<(u64, Out)> {
    let mut v = Vec::new();
    let end = *now + ms;
    while *now < end {
        for o in e.poll(*now) {
            v.push((*now, o));
        }
        *now += 10;
    }
    v
}

fn parsed(v: &[(u64, Out)]) -> Vec<(u64, To, Message)> {
    v.iter().filter_map(|(at, o)| Message::parse(&o.data).ok().map(|m| (*at, o.to.clone(), m))).collect()
}

/// the multicast messages on one interface
fn on_link(out: &[(u64, To, Message)], i: u32) -> Vec<(u64, Message)> {
    out.iter().filter(|(_, to, _)| matches!(to, To::Group { iface, .. } if *iface == i)).map(|(at, _, m)| (*at, m.clone())).collect()
}

/// when the probes for a name went
fn probe_times(msgs: &[(u64, Message)], name: &str) -> Vec<u64> {
    msgs.iter().filter(|(_, m)| !m.header.qr && !m.authority.is_empty() && m.questions.iter().any(|q| q.name == name)).map(|(at, _)| *at).collect()
}

/// links that come and go, sends that fail, a host renamed under its services, shared records
/// at a goodbye, refreshes, wakes, one-shot datagrams
fn relinks(t: &mut T) {
    let from = |a: [u8; 4]| SocketAddr::new(IpAddr::V4(a), PORT);
    let wlan = |a: [u8; 4]| {
        let mut i = iface(a);
        i.index = 3;
        i.name = String::from("wlan0");
        i
    };
    // an interface that goes takes what was heard on it (Event::Removed)
    let mut e = Engine::new(None, vec![iface([10, 0, 0, 2])], 91);
    let mut now = 1_000_000u64;
    e.ask("p.local", TYPE_A, now);
    let mut a = Rr::new("p.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 3])));
    a.class |= 0x8000;
    e.handle(&resp_of(vec![a]).to_bytes(), from([10, 0, 0, 3]), IF, now + 10);
    let _ = e.events();
    e.set_interfaces(Vec::new(), now + 20);
    let ev = e.events();
    t.check("an interface gone: what was heard there too (Event::Removed)", e.cached("p.local", TYPE_A, now + 20).is_empty() && ev.iter().any(|x| matches!(x, Event::Removed { rr, .. } if rr.name == "p.local")));

    // a link that comes: the names probed there before they are announced again (13), still
    // answered on the link they hold, ready all along
    let mut e = Engine::new(Some("multi"), vec![iface([10, 0, 0, 1])], 92);
    now = 1_000_000;
    let id = e.register(&Service::new("Multi", "_x._tcp", 7), now);
    let _ = drive(&mut e, &mut now, 4000);
    let before = e.ready(id) && e.ready(0);
    e.set_interfaces(vec![iface([10, 0, 0, 1]), wlan([192, 168, 1, 5])], now);
    e.handle(&query(0, &[("multi.local", TYPE_A, CLASS_IN)], Vec::new(), Vec::new()).to_bytes(), from([10, 0, 0, 9]), IF, now);
    let t0 = now;
    let meanwhile = e.ready(id) && e.ready(0);
    let out = parsed(&drive(&mut e, &mut now, 4000));
    let (old, new) = (on_link(&out, IF), on_link(&out, 3));
    let (hp, sp) = (probe_times(&new, "multi.local"), probe_times(&new, "Multi._x._tcp.local"));
    let first_ann = new.iter().find(|(_, m)| m.header.qr).map(|(at, _)| *at);
    t.check(&format!("a link that comes: host and service probed three times there ({} / {})", hp.len(), sp.len()), hp.len() == 3 && sp.len() == 3);
    t.check("a link that comes: announced there only after its probes", first_ann.is_some_and(|x| hp.iter().chain(sp.iter()).all(|p| *p < x)));
    t.check("a link that comes: not probed again on the link it holds", probe_times(&old, "multi.local").is_empty() && probe_times(&old, "Multi._x._tcp.local").is_empty());
    t.check("a link that comes: answered on the old link meanwhile", old.iter().any(|(at, m)| *at == t0 && m.header.qr && m.answers.iter().any(|r| r.rtype == TYPE_A && r.name == "multi.local")));
    t.check("a link that comes: ready all along", before && meanwhile && e.ready(id) && e.ready(0));
    // one that comes while the name probes: three probes there all the same
    let mut e = Engine::new(Some("mid"), vec![iface([10, 0, 0, 1])], 93);
    now = 1_000_000;
    e.register(&Service::new("Mid", "_x._tcp", 8), now);
    let mut seen = 0;
    for _ in 0..200 {
        if seen >= 2 {
            break;
        }
        seen += parsed(&drive(&mut e, &mut now, 10)).iter().filter(|(_, _, m)| !m.header.qr && m.questions.iter().any(|q| q.name == "Mid._x._tcp.local")).count();
    }
    e.set_interfaces(vec![iface([10, 0, 0, 1]), wlan([192, 168, 1, 6])], now);
    let new = on_link(&parsed(&drive(&mut e, &mut now, 3000)), 3);
    let first_ann = new.iter().find(|(_, m)| m.header.qr && m.answers.iter().any(|r| r.rtype == TYPE_SRV)).map(|(at, _)| *at);
    let sp = probe_times(&new, "Mid._x._tcp.local").into_iter().filter(|p| first_ann.is_none_or(|x| *p < x)).count();
    t.check(&format!("a link that comes while the name probes: three probes there before it is announced ({})", sp), seen >= 2 && sp == 3 && first_ann.is_some());

    // a host renamed under its services (claimed after announcing: probed again; claimed while
    // probing: renamed): the SRV naming the new name only once that passed its probes, and no
    // busy wake while a service's announcement waits for them
    let mut e = Engine::new(Some("hx"), vec![iface([10, 0, 0, 1])], 94);
    now = 1_000_000;
    let id = e.register(&Service::new("Hx", "_x._tcp", 9), now);
    let _ = drive(&mut e, &mut now, 4000);
    let other = resp_of(vec![Rr::new("hx.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 77])))]).to_bytes();
    e.handle(&other, from([10, 0, 0, 77]), IF, now);
    let _ = drive(&mut e, &mut now, 10);
    e.handle(&other, from([10, 0, 0, 77]), IF, now);
    let renamed = e.host() == "hx-2.local";
    let asker = SocketAddr::new(IpAddr::V4([10, 0, 0, 9]), 40000);
    let (mut raw, mut busy) = (Vec::new(), 0);
    for k in 0..200u16 {
        e.handle(&query(k, &[("Hx._x._tcp.local", TYPE_SRV, CLASS_IN)], Vec::new(), Vec::new()).to_bytes(), asker, IF, now);
        if e.next_wake(now) <= now {
            busy += 1;
        }
        for o in e.poll(now) {
            raw.push((now, o));
        }
        now += 10;
    }
    let out = parsed(&raw);
    let srv_at: Vec<u64> = out.iter().filter(|(_, to, m)| *to == To::Unicast(asker) && m.answers.iter().any(|r| matches!(&r.data, RData::Srv { target, .. } if target == "hx-2.local"))).map(|(at, _, _)| *at).collect();
    let last_probe = probe_times(&on_link(&out, IF), "hx-2.local").last().copied();
    t.check("a host claimed twice: renamed hx-2", renamed);
    t.check(&format!("renamed host: the SRV naming it given out only after its probes ({} answers)", srv_at.len()), last_probe.is_some_and(|p| !srv_at.is_empty() && srv_at.iter().all(|x| *x >= p)));
    t.check(&format!("renamed host: no busy wake while the service waits for it ({} of 200 steps)", busy), busy < 20);
    t.check("renamed host: the service ready again", e.ready(id));

    // two instances of a type: the type's PTR (service enumeration) says goodbye with the last
    let mut e = Engine::new(Some("two"), vec![iface([10, 0, 0, 1])], 95);
    now = 1_000_000;
    let i1 = e.register(&Service::new("One", "_ipp._tcp", 1), now);
    let i2 = e.register(&Service::new("Two", "_ipp._tcp", 2), now);
    let _ = drive(&mut e, &mut now, 4000);
    let type_bye = |out: &[(u64, To, Message)]| out.iter().any(|(_, _, m)| m.answers.iter().any(|r| r.ttl == 0 && r.name == netio::mdns::engine::SERVICES));
    let inst_bye = |out: &[(u64, To, Message)], n: &str| out.iter().any(|(_, _, m)| m.answers.iter().any(|r| r.ttl == 0 && r.rtype == TYPE_PTR && r.data == RData::Ptr(String::from(n))));
    e.unregister(i1, now);
    let out = parsed(&drive(&mut e, &mut now, 10));
    t.check("one of two instances withdrawn: its PTR's goodbye, not the type's", inst_bye(&out, "One._ipp._tcp.local") && !type_bye(&out));
    e.unregister(i2, now);
    let out = parsed(&drive(&mut e, &mut now, 10));
    t.check("the last one withdrawn: the type's goodbye too", inst_bye(&out, "Two._ipp._tcp.local") && type_bye(&out));

    // the type's PTR per link: an instance withdrawn says goodbye for it on a link where the other
    // instance does not hold its name yet (it probes there again after losing a simultaneous
    // probe), not on the link both hold
    let mut e = Engine::new(Some("pl"), vec![iface([10, 0, 0, 1])], 102);
    now = 1_000_000;
    let p1 = e.register(&Service::new("One", "_ipp._tcp", 1), now);
    e.register(&Service::new("Two", "_ipp._tcp", 2), now);
    let _ = drive(&mut e, &mut now, 4000);
    e.set_interfaces(vec![iface([10, 0, 0, 1]), wlan([192, 168, 1, 7])], now);
    let txt = Rr::new("Two._ipp._tcp.local", 120, RData::Txt(vec![b"zz".to_vec()]));
    e.handle(&query(0, &[("Two._ipp._tcp.local", TYPE_ANY, CLASS_IN)], Vec::new(), vec![txt]).to_bytes(), from([192, 168, 1, 9]), 3, now);
    let _ = drive(&mut e, &mut now, 1100);
    e.unregister(p1, now);
    let out = parsed(&drive(&mut e, &mut now, 10));
    let type_bye = |i: u32| on_link(&out, i).iter().any(|(_, m)| m.answers.iter().any(|r| r.ttl == 0 && r.name == netio::mdns::engine::SERVICES));
    t.check("the type's PTR per link: goodbye where the other instance is not held, not where it is", type_bye(3) && !type_bye(IF));

    // a refresh nobody answers: again at 85, 90 and 95 % of the TTL (5.2)
    let mut e = Engine::new(None, vec![iface([10, 0, 0, 2])], 96);
    now = 1_000_000;
    e.ask("r.local", TYPE_A, now);
    let _ = drive(&mut e, &mut now, 300);
    let mut rr = Rr::new("r.local", 100, RData::A(netpkt::Ipv4([10, 0, 0, 4])));
    rr.class |= 0x8000;
    e.handle(&resp_of(vec![rr]).to_bytes(), from([10, 0, 0, 4]), IF, now);
    let got = now;
    let out = parsed(&drive(&mut e, &mut now, 99_000));
    let asked_in = |x: u64| out.iter().any(|(at, _, m)| *at >= got + x && *at < got + x + 200 && !m.header.qr && m.questions.iter().any(|q| q.name == "r.local"));
    t.check("a refresh unanswered: asked at 80, 85, 90 and 95 % of the TTL", [80_000u64, 85_000, 90_000, 95_000].iter().all(|&x| asked_in(x)));
    // a refresh whose sends failed is due again once its link is back (not counted as sent)
    let mut e = Engine::new(None, vec![iface([10, 0, 0, 2])], 103);
    now = 1_000_000;
    e.ask("rb.local", TYPE_A, now);
    let _ = drive(&mut e, &mut now, 300);
    let mut rr = Rr::new("rb.local", 100, RData::A(netpkt::Ipv4([10, 0, 0, 4])));
    rr.class |= 0x8000;
    e.handle(&resp_of(vec![rr]).to_bytes(), from([10, 0, 0, 4]), IF, now);
    let got = now;
    let _ = drive(&mut e, &mut now, 80_000);
    let asks_rb = |outs: &[Out]| outs.iter().any(|o| Message::parse(&o.data).is_ok_and(|m| !m.header.qr && m.questions.iter().any(|q| q.name == "rb.local")));
    let first = e.poll(got + 80_000);
    e.send_failed(&[(IF, false)], got + 80_000);
    let mut back = iface([10, 0, 0, 2]);
    back.addrs.push((IpAddr::V6([0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]), 64));
    e.set_interfaces(vec![back], got + 81_000);
    let again = e.poll(got + 81_000);
    t.check("a refresh whose send failed: asked again once the link is back", asks_rb(&first) && asks_rb(&again));

    // a Browser: an Added taken before an overflow, whose PTR is no longer in the cache (its
    // Removed dropped), gives no Found though the SRV, TXT and address are still there
    let b = netio::mdns::Browser::offline("_race._tcp", vec![iface([10, 0, 0, 2])]);
    let ptr = Rr::new("_race._tcp.local", 4500, RData::Ptr(String::from("Gone._race._tcp.local")));
    let srv = Rr::new("Gone._race._tcp.local", 120, RData::Srv { priority: 0, weight: 0, port: 9, target: String::from("gone.local") });
    let txtr = Rr::new("Gone._race._tcp.local", 4500, RData::Txt(vec![Vec::new()]));
    let addr = Rr::new("gone.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 3])));
    b.feed(&resp_of(vec![srv, txtr, addr]).to_bytes(), from([10, 0, 0, 3]), IF);
    b.push_event(Event::Added { rr: ptr.clone(), iface: IF });
    let stale = b.next(0);
    t.check(&format!("Browser: a stale Added (its PTR not cached) gives no Found ({:?})", stale), !matches!(stale, Some(netio::mdns::Browse::Found(_))));
    b.feed(&resp_of(vec![ptr]).to_bytes(), from([10, 0, 0, 3]), IF);
    let found = b.next(0);
    t.check("Browser: with its PTR it is found", matches!(&found, Some(netio::mdns::Browse::Found(f)) if f.name == "Gone._race._tcp.local" && f.port == 9));
    // a record no ask matches: not asked for again, so no wake for it
    let mut e = Engine::new(None, vec![iface([10, 0, 0, 2])], 97);
    now = 1_000_000;
    e.handle(&resp_of(vec![Rr::new("passive.local", 10, RData::A(netpkt::Ipv4([10, 0, 0, 5])))]).to_bytes(), from([10, 0, 0, 5]), IF, now);
    now += 9_000;
    let _ = e.poll(now);
    t.check("a record no ask matches: no wake for a refresh", e.next_wake(now) > now);

    // sends that fail on the only link: no probe or announcement counts, not ready; the link
    // tried again a minute later
    let mut e = Engine::new(Some("sf"), vec![iface([10, 0, 0, 1])], 98);
    now = 1_000_000;
    let id = e.register(&Service::new("Sf", "_x._tcp", 3), now);
    let _ = drive(&mut e, &mut now, 300);
    e.send_failed(&[(IF, false)], now);
    let quiet = drive(&mut e, &mut now, 5000);
    t.check("sends that fail: nothing more sent, not ready", quiet.is_empty() && !e.ready(id) && !e.ready(0));
    let _ = drive(&mut e, &mut now, 60_000);
    t.check("sends that fail: tried again a minute later, probed and announced", e.ready(id) && e.ready(0));
    // the last announcement goes out on no link: not ready (wait() reports no success)
    let mut e = Engine::new(Some("last"), vec![iface([10, 0, 0, 1])], 100);
    now = 1_000_000;
    let id = e.register(&Service::new("Last", "_x._tcp", 5), now);
    let mut caught = false;
    for _ in 0..400 {
        let _ = e.poll(now);
        if e.ready(id) {
            e.send_failed(&[(IF, false)], now);
            caught = true;
            break;
        }
        now += 10;
    }
    t.check("the announcement that made it ready went nowhere: not ready", caught && !e.ready(id));
    t.check("... and no Event::Ready for it", !e.events().iter().any(|x| matches!(x, Event::Ready { id: i, .. } if *i == id)));
    let _ = drive(&mut e, &mut now, 65_000);
    t.check("... ready once the link took its announcements", e.ready(id));
    // the same with the interfaces read anew between the poll and its failed sends (the link
    // gone by then): not ready either
    let mut e = Engine::new(Some("last2"), vec![iface([10, 0, 0, 1])], 104);
    now = 1_000_000;
    let id = e.register(&Service::new("Last2", "_x._tcp", 5), now);
    let mut caught = false;
    for _ in 0..400 {
        let _ = e.poll(now);
        if e.ready(id) {
            e.set_interfaces(Vec::new(), now);
            e.send_failed(&[(IF, false)], now);
            caught = true;
            break;
        }
        now += 10;
    }
    t.check("the interfaces gone between the poll and its failed sends: not ready", caught && !e.ready(id) && !e.events().iter().any(|x| matches!(x, Event::Ready { id: i, .. } if *i == id)));
    // the same interface on another network (Wi-Fi that joined another one keeps its index):
    // probed there anew, what it heard before gone; another address of the same IPv6 prefix is
    // the same network (announced again, not probed)
    let mut e = Engine::new(Some("roam"), vec![wlan([192, 168, 1, 5])], 101);
    now = 1_000_000;
    let id = e.register(&Service::new("Roam", "_x._tcp", 6), now);
    e.ask("old.local", TYPE_A, now);
    let _ = drive(&mut e, &mut now, 4000);
    e.handle(&resp_of(vec![Rr::new("old.local", 120, RData::A(netpkt::Ipv4([192, 168, 1, 9])))]).to_bytes(), from([192, 168, 1, 9]), 3, now);
    let _ = e.events();
    e.set_interfaces(vec![wlan([10, 0, 0, 5])], now);
    let gone = e.cached("old.local", TYPE_A, now).is_empty() && e.events().iter().any(|x| matches!(x, Event::Removed { rr, .. } if rr.name == "old.local"));
    let new = on_link(&parsed(&drive(&mut e, &mut now, 4000)), 3);
    let first_ann = new.iter().find(|(_, m)| m.header.qr && m.answers.iter().any(|r| r.rtype == TYPE_SRV)).map(|(at, _)| *at);
    let sp = probe_times(&new, "Roam._x._tcp.local");
    t.check(&format!("another network on the same interface: probed there before it is announced ({} probes)", sp.len()), sp.len() == 3 && first_ann.is_some_and(|x| sp.iter().all(|p| *p < x)) && e.ready(id));
    t.check("another network on the same interface: what was heard on the old one gone", gone);
    let mut v6 = wlan([10, 0, 0, 5]);
    v6.addrs.push((IpAddr::V6([0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]), 64));
    e.set_interfaces(vec![v6.clone()], now);
    let _ = drive(&mut e, &mut now, 4000);
    v6.addrs.push((IpAddr::V6([0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0x12, 0x34, 0, 0, 0, 0, 0xab, 0xcd]), 64));
    e.set_interfaces(vec![v6], now);
    let out = parsed(&drive(&mut e, &mut now, 4000));
    t.check("a temporary IPv6 address of the same prefix: announced again, not probed", probe_times(&on_link(&out, 3), "Roam._x._tcp.local").is_empty() && out.iter().any(|(_, _, m)| m.header.qr && m.answers.iter().any(|r| r.rtype == TYPE_SRV)));
    // a family the owner did not join: no link (its answers could not be heard)
    let mut both = iface([10, 0, 0, 1]);
    both.addrs.push((IpAddr::V6([0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]), 64));
    let mut e = Engine::new(Some("v4only"), Vec::new(), 99);
    now = 1_000_000;
    e.set_links(vec![both], vec![(IF, false)], now);
    e.register(&Service::new("V4", "_x._tcp", 4), now);
    let out = drive(&mut e, &mut now, 4000);
    t.check("IPv6 not joined: nothing sent over it", !out.is_empty() && out.iter().all(|(_, o)| matches!(o.to, To::Group { v6: false, .. })));

    // a CNAME chain on two links: an NSEC without the type on one, nothing yet on the other: not
    // answered there (asked for), answered once the other link has the record
    use netio::mdns::{absorb, answered, Heard};
    let mut h: Vec<Heard> = Vec::new();
    absorb(&mut h, Rr::new("t.local", 120, RData::Nsec { next: String::from("t.local"), types: vec![TYPE_TXT] }), 2);
    t.check("answered: per link on a chain's links (one link without word: no)", !answered(&h, "t.local", &[TYPE_A], Some(&[2, 3])));
    t.check("answered: any link outside a chain (the NSEC tells)", answered(&h, "t.local", &[TYPE_A], None));
    absorb(&mut h, Rr::new("t.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 8]))), 3);
    t.check("answered: per link once the other link has the record", answered(&h, "t.local", &[TYPE_A], Some(&[2, 3])));
    let mut h2: Vec<Heard> = Vec::new();
    absorb(&mut h2, Rr::new("t.local", 120, RData::Nsec { next: String::from("t.local"), types: vec![TYPE_TXT] }), 2);
    absorb(&mut h2, Rr::new("t.local", 120, RData::Nsec { next: String::from("t.local"), types: vec![TYPE_A] }), 3);
    t.check("answered: another link's NSEC names the type: not answered", !answered(&h2, "t.local", &[TYPE_A], None));

    // a one-shot query of many long questions: datagrams that fit, every question once
    let qs: Vec<(String, u16)> = (0..150).map(|i| (format!("{}{:03}._ipp._tcp.local", "i".repeat(60), i), TYPE_SRV)).collect();
    let ds = netio::mdns::query_datagrams(&qs, 7);
    let back: Vec<String> = ds.iter().filter_map(|d| Message::parse(d).ok()).flat_map(|m| m.questions.into_iter().map(|q| q.name)).collect();
    t.check(&format!("150 long questions: {} datagrams that fit, every question once", ds.len()), ds.len() > 1 && ds.iter().all(|d| d.len() <= netio::mdns::engine::MAX_PACKET) && back.len() == 150 && qs.iter().all(|(n, _)| back.contains(n)));
    t.check("browse shares: the largest budget without overflow", {
        let (p, d, a) = netio::mdns::browse_shares(u32::MAX);
        p as u64 + d as u64 + a as u64 == u32::MAX as u64 && p == (u32::MAX as u64 * 3 / 5) as u32
    });
}

fn negative(t: &mut T) {
    let mut l = Link::new();
    let a = l.add(Some("alpha"), [10, 0, 0, 1], 71);
    let now = l.now;
    let id = l.nodes[a].e.register(&Service::new("Lab", "_http._tcp", 8080), now);
    l.run(3000);
    t.check("NSEC: registered", l.nodes[a].e.ready(id));
    let peer = SocketAddr::new(IpAddr::V4([10, 0, 0, 7]), PORT);
    let nsec_in = |l: &Link, name: &str, group: bool| {
        l.sent(a).into_iter().filter(|(to, m)| m.header.qr && matches!(to, To::Group { .. }) == group).find_map(|(_, m)| {
            m.answers.into_iter().find(|x| x.rtype == wire::TYPE_NSEC && netio::mdns::engine::same_name(&x.name, name))
        })
    };
    let types_of = |r: &Option<Rr>| match r.as_ref().map(|r| &r.data) {
        Some(RData::Nsec { next, types }) if netio::mdns::engine::same_name(next, &r.as_ref().map(|r| r.name.clone()).unwrap_or_default()) => Some(types.clone()),
        _ => None,
    };
    // the host has IPv4 only: AAAA -> an NSEC of A, by multicast with the cache-flush bit
    l.log.clear();
    l.inject(a, &query(0, &[("alpha.local", wire::TYPE_AAAA, CLASS_IN)], Vec::new(), Vec::new()), peer);
    l.run(200);
    let n = nsec_in(&l, "alpha.local", true);
    t.check(&format!("NSEC: AAAA of a host with IPv4 only: an NSEC of A ({:?})", n), types_of(&n) == Some(vec![TYPE_A]) && n.as_ref().is_some_and(|r| r.class & 0x8000 != 0));
    // an instance: A -> an NSEC of TXT and SRV
    l.run(1100);
    l.log.clear();
    l.inject(a, &query(0, &[("Lab._http._tcp.local", TYPE_A, CLASS_IN)], Vec::new(), Vec::new()), peer);
    l.run(200);
    t.check("NSEC: A of an instance: an NSEC of TXT and SRV", types_of(&nsec_in(&l, "Lab._http._tcp.local", true)) == Some(vec![TYPE_TXT, TYPE_SRV]));
    // a legacy query gets it by unicast; a type the name has gets no NSEC; ANY none either
    l.run(1100);
    l.log.clear();
    let asker = SocketAddr::new(IpAddr::V4([10, 0, 0, 9]), 40000);
    l.inject(a, &query(0x4321, &[("alpha.local", wire::TYPE_AAAA, CLASS_IN)], Vec::new(), Vec::new()), asker);
    l.step();
    t.check("NSEC: by unicast to a legacy query", types_of(&nsec_in(&l, "alpha.local", false)) == Some(vec![TYPE_A]));
    l.run(1100);
    l.log.clear();
    l.inject(a, &query(0, &[("alpha.local", TYPE_A, CLASS_IN), ("alpha.local", TYPE_ANY, CLASS_IN)], Vec::new(), Vec::new()), peer);
    l.run(200);
    t.check("NSEC: none for a type the name has or for ANY", nsec_in(&l, "alpha.local", true).is_none() && l.sent(a).iter().any(|(_, m)| m.answers.iter().any(|x| x.rtype == TYPE_A)));
    // a querier engine on the link caches it like any record
    let b = l.add(None, [10, 0, 0, 2], 72);
    let now = l.now;
    l.nodes[b].e.ask("alpha.local", wire::TYPE_AAAA, now);
    l.run(1500);
    let now = l.now;
    t.check("NSEC: a querier hears it", !l.nodes[b].e.cached("alpha.local", wire::TYPE_NSEC, now).is_empty());
}

/// what the review of #63 found
fn review(t: &mut T) {
    // a name twice in one responder: the second takes the next free one before its probes
    let mut l = Link::new();
    let a = l.add(Some("alpha"), [10, 0, 0, 1], 81);
    let now = l.now;
    let x = l.nodes[a].e.register(&Service::new("Printer", "_ipp._tcp", 631), now);
    let y = l.nodes[a].e.register(&Service::new("Printer", "_ipp._tcp", 8631), now);
    t.eq("one responder, one name twice: the second is (2) at once", l.nodes[a].e.name(y), Some(String::from("Printer (2)._ipp._tcp.local")));
    l.run(3000);
    t.check("one responder, one name twice: both announced", l.nodes[a].e.ready(x) && l.nodes[a].e.ready(y));
    t.check("another name of the same type is no conflict", {
        let now = l.now;
        let z = l.nodes[a].e.register(&Service::new("Scanner", "_ipp._tcp", 632), now);
        l.nodes[a].e.name(z) == Some(String::from("Scanner._ipp._tcp.local"))
    });
    // after announcing: an NSEC of our name, a record of a type we do not have there: no conflict
    l.run(3000);
    let now = l.now;
    let resp = |rs: Vec<Rr>| Message { header: Header { qr: true, aa: true, ..Header::default() }, questions: Vec::new(), answers: rs, authority: Vec::new(), additional: Vec::new() };
    let nsec = Rr::new("alpha.local", 120, RData::Nsec { next: String::from("alpha.local"), types: vec![TYPE_A] });
    let other = Rr::new("Printer._ipp._tcp.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 50])));
    l.inject(a, &resp(vec![nsec, other]), SocketAddr::new(IpAddr::V4([10, 0, 0, 9]), PORT));
    t.check("announced: an NSEC of our name and a record of another type are no conflict", l.nodes[a].e.ready(0) && l.nodes[a].e.ready(x) && l.nodes[a].e.host() == "alpha.local");
    let _ = now;
    // a QU probe right after the record went by multicast: answered by unicast anyway
    l.run(1100);
    let q = query(0, &[("alpha.local", TYPE_A, CLASS_IN)], Vec::new(), Vec::new());
    let peer = SocketAddr::new(IpAddr::V4([10, 0, 0, 7]), PORT);
    l.inject(a, &q, peer);
    l.run(100);
    l.log.clear();
    let theirs = Rr::new("alpha.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 77])));
    l.inject(a, &query(0, &[("alpha.local", TYPE_ANY, CLASS_IN | 0x8000)], Vec::new(), vec![theirs]), peer);
    l.step();
    t.check("QU probe 100 ms after a multicast answer: defended by unicast", l.sent(a).iter().any(|(to, m)| *to == To::Unicast(peer) && m.answers.iter().any(|x| x.rtype == TYPE_A)));
    // a service whose TXT does not fit a datagram is refused; one that does is not
    let big = (0..6).fold(Service::new("Big", "_x._tcp", 1), |s, i| s.txt(&format!("k{}", i), Some(&[b'v'; 250])));
    t.check("fits: six TXT strings of 255 bytes do not", !l.nodes[a].e.fits(&big));
    t.check("fits: an ordinary service does", l.nodes[a].e.fits(&Service::new("Small", "_x._tcp", 1).txt("path", Some(b"/"))));
    t.check("fits: a type that is no name (\"_foo.._tcp\") does not", !l.nodes[a].e.fits(&Service::new("X", "_foo.._tcp", 1234)));
    // a conflict's new name is one no other registration of the responder has
    let mut l2 = Link::new();
    let p = l2.add(Some("pi"), [10, 0, 0, 1], 85);
    let now = l2.now;
    let p1 = l2.nodes[p].e.register(&Service::new("Printer", "_ipp._tcp", 631), now);
    let p2 = l2.nodes[p].e.register(&Service::new("Printer", "_ipp._tcp", 632), now);
    let clash = Rr::new("Printer._ipp._tcp.local", 120, RData::Srv { priority: 0, weight: 0, port: 9, target: String::from("other.local") });
    l2.inject(p, &resp(vec![clash]), SocketAddr::new(IpAddr::V4([10, 0, 0, 9]), PORT));
    t.check("a conflict's new name is free here: (3), not the (2) another registration has", l2.nodes[p].e.name(p1) == Some(String::from("Printer (3)._ipp._tcp.local")) && l2.nodes[p].e.name(p2) == Some(String::from("Printer (2)._ipp._tcp.local")));
    // an NSEC of a name being probed: a conflict from another host, none from this host's responder
    let mut l3 = Link::new();
    let h = l3.add(Some("probe"), [10, 0, 0, 1], 86);
    let now = l3.now;
    let hid = l3.nodes[h].e.register(&Service::new("Thing", "_x._tcp", 1), now);
    let nsec = Rr::new("Thing._x._tcp.local", 120, RData::Nsec { next: String::from("Thing._x._tcp.local"), types: vec![TYPE_TXT] });
    l3.inject(h, &resp(vec![nsec.clone()]), SocketAddr::new(IpAddr::V4([10, 0, 0, 1]), PORT));
    t.check("probing: an NSEC from this host's own responder is no conflict", l3.nodes[h].e.name(hid) == Some(String::from("Thing._x._tcp.local")));
    l3.inject(h, &resp(vec![nsec]), SocketAddr::new(IpAddr::V4([10, 0, 0, 9]), PORT));
    t.check("probing: an NSEC of the name from another host is a conflict (8.1)", l3.nodes[h].e.name(hid) == Some(String::from("Thing (2)._x._tcp.local")));
    // a 63-byte instance name renamed: the label cut to make room for " (2)", still a name
    use netio::mdns::engine::numbered;
    t.eq("numbered: cut to 63 bytes with the suffix", numbered(&"x".repeat(63), " (2)").len(), 63);
    t.eq("numbered: cut at a character boundary", numbered(&format!("{}ü", "y".repeat(61)), " (2)"), format!("{} (2)", "y".repeat(59)));
    t.eq("numbered: a short label as it is", numbered("Lab", " (2)"), String::from("Lab (2)"));
    let long = "L".repeat(63);
    let mut l4 = Link::new();
    let q = l4.add(Some("longhost"), [10, 0, 0, 1], 87);
    let now = l4.now;
    let q1 = l4.nodes[q].e.register(&Service::new(&long, "_x._tcp", 1), now);
    let q2 = l4.nodes[q].e.register(&Service::new(&long, "_x._tcp", 2), now);
    let label = |n: Option<String>| n.map(|n| netio::mdns::first_label(&n)).unwrap_or_default();
    t.check("63 bytes twice: the second label fits 63 bytes, ends in (2)", label(l4.nodes[q].e.name(q2)).len() <= 63 && label(l4.nodes[q].e.name(q2)).ends_with(" (2)"));
    l4.run(3000);
    t.check("63 bytes twice: both announced, the second with its SRV on the wire", l4.nodes[q].e.ready(q1) && l4.nodes[q].e.ready(q2) && l4.sent(q).iter().any(|(_, m)| m.answers.iter().any(|r| r.rtype == TYPE_SRV && r.data == RData::Srv { priority: 0, weight: 0, port: 2, target: String::from("longhost.local") })));
    let mut l5 = Link::new();
    let w = l5.add(Some("w"), [10, 0, 0, 1], 88);
    let now = l5.now;
    let w1 = l5.nodes[w].e.register(&Service::new(&long, "_y._tcp", 1), now);
    let clash = Rr::new(&netio::mdns::engine::instance_name(&long, "_y._tcp"), 120, RData::Srv { priority: 0, weight: 0, port: 9, target: String::from("o.local") });
    l5.inject(w, &resp(vec![clash]), SocketAddr::new(IpAddr::V4([10, 0, 0, 9]), PORT));
    t.check("63 bytes in a conflict: renamed within 63 bytes", label(l5.nodes[w].e.name(w1)).len() <= 63 && label(l5.nodes[w].e.name(w1)).ends_with(" (2)"));
    // a refresh due while no link can send (its sends failed): not lost, asked once the link is
    // back; no busy wake
    let mut e = Engine::new(None, vec![iface([10, 0, 0, 2])], 89);
    let mut now = 1_000_000u64;
    e.ask("x.local", TYPE_A, now);
    let _ = e.poll(now + 200);
    let mut a = Rr::new("x.local", 10, RData::A(netpkt::Ipv4([10, 0, 0, 3])));
    a.class |= 0x8000;
    let m = Message { header: Header { qr: true, aa: true, ..Header::default() }, questions: Vec::new(), answers: vec![a], authority: Vec::new(), additional: Vec::new() };
    e.handle(&m.to_bytes(), SocketAddr::new(IpAddr::V4([10, 0, 0, 3]), PORT), IF, now + 300);
    e.send_failed(&[(IF, false)], now + 400);
    now += 8_700;
    let quiet = e.poll(now).is_empty();
    t.check("refresh without a link: nothing sent, no wake right away", quiet && e.next_wake(now) > now);
    // the interfaces read again (a link-local address came; the same network): the link is
    // tried again
    let mut back = iface([10, 0, 0, 2]);
    back.addrs.push((IpAddr::V6([0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]), 64));
    e.set_interfaces(vec![back], now);
    let asked = e.poll(now).iter().any(|o| Message::parse(&o.data).is_ok_and(|m| !m.header.qr && m.questions.iter().any(|q| q.name == "x.local")));
    t.check("refresh without a link: asked once the link is back", asked);

    // browse's time: three fifths for the PTRs, a fifth each for the SRV/TXT round and the address
    // round, short budgets too (the address round is never squeezed out)
    use netio::mdns::browse_shares;
    t.check("browse shares 400 ms: 240, 80, 80", browse_shares(400) == (240, 80, 80));
    t.check("browse shares: always the whole time, the address round never empty", [3u32, 10, 50, 400, 1500, 4000].iter().all(|&ms| {
        let (p, d, a) = browse_shares(ms);
        p + d + a == ms && d > 0 && a > 0
    }));
    // one-shot answers: a goodbye removes what it names even when the collection is full
    use netio::mdns::{absorb, Heard, MAX_HEARD};
    let mut got: Vec<Heard> = Vec::new();
    for k in 0..MAX_HEARD {
        absorb(&mut got, Rr::new(&format!("h{}.local", k), 120, RData::A(netpkt::Ipv4([10, 0, 0, 1]))), 2);
    }
    absorb(&mut got, Rr::new("extra.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 2]))), 2);
    t.check("one-shot: nothing new past MAX_HEARD", got.len() == MAX_HEARD && !got.iter().any(|h| h.rr.name == "extra.local"));
    let mut bye = Rr::new("h7.local", 0, RData::A(netpkt::Ipv4([10, 0, 0, 1])));
    bye.class |= 0x8000;
    absorb(&mut got, bye, 2);
    t.check("one-shot: a goodbye at MAX_HEARD still removes its record", got.len() == MAX_HEARD - 1 && !got.iter().any(|h| h.rr.name == "h7.local"));
    absorb(&mut got, Rr::new("h8.local", 0, RData::A(netpkt::Ipv4([10, 0, 0, 1]))), 3);
    t.check("one-shot: a goodbye on another link leaves this link's record", got.iter().any(|h| h.rr.name == "h8.local"));
    // many long questions due at once: spread over datagrams that fit, none left out
    let mut e = Engine::new(None, vec![iface([10, 0, 0, 2])], 82);
    let now = 1_000_000u64;
    let names: Vec<String> = (0..40).map(|i| format!("{}{}.local", "q".repeat(60), i)).collect();
    for n in &names {
        e.ask(n, TYPE_A, now);
    }
    // every first query is due within 20-120 ms: all of them at +200
    let outs = e.poll(now + 200);
    let qs: Vec<Message> = outs.iter().filter_map(|o| Message::parse(&o.data).ok()).collect();
    t.check("many questions at once: every datagram fits", outs.iter().all(|o| o.data.len() <= netio::mdns::engine::MAX_PACKET));
    t.check(&format!("many questions at once: all asked ({} datagrams)", qs.len()), qs.len() > 1 && names.iter().all(|n| qs.iter().any(|m| m.questions.iter().any(|q| q.name == *n))));
    // asks without a link: not backed off, asked within a second of a link coming
    let mut e = Engine::new(None, Vec::new(), 84);
    let mut now = 1_000_000u64;
    e.ask("_lonely._tcp.local", TYPE_PTR, now);
    for _ in 0..1000 {
        let _ = e.poll(now);
        now += 10;
    }
    e.set_interfaces(vec![iface([10, 0, 0, 6])], now);
    let mut first = None;
    for k in 0..300u64 {
        if !e.poll(now + k * 10).is_empty() {
            first = Some(k * 10);
            break;
        }
    }
    t.check(&format!("an ask without a link: asked {:?} ms after a link came", first), first.is_some_and(|ms| ms <= 1100));
    // no link: not announced; a link that comes later: probed and announced there
    let mut e = Engine::new(Some("lonely"), Vec::new(), 83);
    let mut now = 1_000_000u64;
    let id = e.register(&Service::new("Alone", "_x._tcp", 1), now);
    let mut sent = 0;
    for _ in 0..400 {
        sent += e.poll(now).len();
        now += 10;
    }
    t.check("no link: nothing sent, not announced", sent == 0 && !e.ready(id) && !e.ready(0));
    e.set_interfaces(vec![iface([10, 0, 0, 5])], now);
    for _ in 0..400 {
        sent += e.poll(now).len();
        now += 10;
    }
    t.check("a link later: probed and announced there", sent > 0 && e.ready(id) && e.ready(0));
    // plat: 224.0.0.251 as an IPv4-mapped address is the mDNS group too
    let mapped = SocketAddr::new(IpAddr::V6([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 224, 0, 0, 251]), PORT);
    t.check("is_mdns_group: the IPv4-mapped group", plat::net::is_mdns_group(&mapped) && !plat::net::is_mdns_group(&SocketAddr::new(IpAddr::V4([224, 0, 0, 251]), 80)));
}

fn helpers(t: &mut T) {
    use netio::mdns::{first_label, txt_entries};
    let e = txt_entries(&[b"a=1".to_vec(), b"flag".to_vec(), b"A=2".to_vec(), b"=x".to_vec(), Vec::new(), b"b=".to_vec()]);
    t.check("txt: key=value, a key alone, the first of a key counts, no empty keys", e == vec![(String::from("a"), Some(b"1".to_vec())), (String::from("flag"), None), (String::from("b"), Some(Vec::new()))]);
    let n = instance_name("Lab 1.2\\x", "_http._tcp");
    t.eq("instance name: dots and backslashes escaped", n.clone(), String::from("Lab 1\\.2\\\\x._http._tcp.local"));
    t.eq("instance name: its first label back", first_label(&n), String::from("Lab 1.2\\x"));
    t.eq("instance name: UTF-8 kept", first_label(&instance_name("Drucker Büro", "_ipp._tcp")), String::from("Drucker Büro"));
    t.eq("local: a type under .local", netio::mdns::engine::local("_ipp._tcp."), String::from("_ipp._tcp.local"));
    let s = Service::new("x", "_a._tcp", 1).txt("path", Some(b"/")).txt("secure", None).subtype("_s");
    t.check("service: TXT and subtypes", s.txt == vec![b"path=/".to_vec(), b"secure".to_vec()] && s.subtypes == vec![String::from("_s")]);
    // plat's prefixes and links
    use plat::net::in_prefix;
    let ip = |a: [u8; 4]| IpAddr::V4(a);
    t.check("in_prefix: /24", in_prefix(&ip([192, 168, 1, 7]), &ip([192, 168, 1, 0]), 24));
    t.check("in_prefix: /25 leaves .200 out", !in_prefix(&ip([192, 168, 1, 200]), &ip([192, 168, 1, 0]), 25));
    t.check("in_prefix: /0 and /32", in_prefix(&ip([8, 8, 8, 8]), &ip([0, 0, 0, 0]), 0) && !in_prefix(&ip([10, 0, 0, 2]), &ip([10, 0, 0, 1]), 32));
    t.check("in_prefix: families apart", !in_prefix(&ip([10, 0, 0, 1]), &IpAddr::V6([0; 16]), 0));
    let mut i = iface([10, 1, 2, 3]);
    i.addrs.push((IpAddr::V6([0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1]), 64));
    let ll = IpAddr::V6([0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9]);
    t.check("on_link: its IPv4 subnet", i.on_link(&ip([10, 1, 2, 99]), 0) && !i.on_link(&ip([10, 1, 3, 1]), 0));
    t.check("on_link: its IPv6 prefix", i.on_link(&IpAddr::V6([0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 7]), 0));
    t.check("on_link: link-local by the scope", i.on_link(&ll, IF) && !i.on_link(&ll, IF + 1));
    t.check("on_link: an IPv4-mapped address as IPv4", i.on_link(&IpAddr::V6([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 10, 1, 2, 50]), 0));
    t.check("interfaces: every one has an index and a name", plat::net::interfaces().iter().all(|i| i.index != 0 && !i.name.is_empty()));
    t.check("interfaces: the loopback is there, up", plat::net::interfaces().iter().any(|i| i.loopback && i.up));
    // net.mdns in a manifest
    t.check("net.mdns: query and announce", plat::policy::check("net.mdns query\nnet.mdns announce\nask net.mdns announce \"Dienste anbieten\"\n").is_ok());
    t.check("net.mdns: needs an argument", plat::policy::check("net.mdns\n").is_err_and(|e| e.contains("query and/or announce")));
    t.check("net.mdns: only query and announce", plat::policy::check("net.mdns respond\n").is_err_and(|e| e.contains("query and/or announce")));
}

/// the link a datagram came by (arrival_link): the interface it came in by when its source is on
/// that link (overlapping IPv4 subnets told apart), this host's own address by the loopback (and
/// by no other interface outside the list), and without an index the subnet that holds the source
fn arrival(t: &mut T) {
    // the loopback is index 1 here
    let arrival_link = |ifs: &[Interface], from: &SocketAddr, index: Option<u32>| netio::mdns::arrival_link(ifs, from, index, &[1]);
    let mut a = iface([10, 0, 0, 5]);
    a.addrs.push((IpAddr::V6([0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5]), 64));
    let mut b = iface([10, 0, 0, 9]);
    b.index = IF + 1;
    b.name = String::from("eth1");
    b.addrs = vec![(IpAddr::V4([10, 0, 0, 9]), 16), (IpAddr::V4([172, 16, 0, 1]), 16)];
    let ifs = vec![a, b];
    let v4 = |x: [u8; 4]| SocketAddr::new(IpAddr::V4(x), PORT);
    let from = v4([10, 0, 0, 77]);
    t.eq("arrival: overlapping subnets, the interface it came in by", arrival_link(&ifs, &from, Some(IF + 1)), Some(IF + 1));
    t.eq("arrival: overlapping subnets, the other one", arrival_link(&ifs, &from, Some(IF)), Some(IF));
    t.eq("arrival: no index, the first subnet that holds it (link_of)", arrival_link(&ifs, &from, None), Some(IF));
    t.eq("arrival: no index, a source on no link", arrival_link(&ifs, &v4([192, 168, 7, 7]), None), None);
    t.eq("arrival: a source off the link it came in on is dropped", arrival_link(&ifs, &v4([172, 16, 3, 3]), Some(IF)), None);
    t.eq("arrival: the same source on its own link", arrival_link(&ifs, &v4([172, 16, 3, 3]), Some(IF + 1)), Some(IF + 1));
    let mapped = SocketAddr::new(IpAddr::V6([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 172, 16, 3, 3]), PORT);
    t.eq("arrival: an IPv4-mapped source as IPv4", arrival_link(&ifs, &mapped, Some(IF + 1)), Some(IF + 1));
    // by the loopback (an interface not in the list): only this host's own addresses, for the
    // interface that has the address
    t.eq("arrival: by the loopback from this host's own address", arrival_link(&ifs, &v4([10, 0, 0, 9]), Some(1)), Some(IF + 1));
    t.eq("arrival: by the loopback from an address not this host's", arrival_link(&ifs, &from, Some(1)), None);
    // by an interface outside the list that is not the loopback (one that cannot multicast, a
    // link not joined): dropped, even with this host's address as its source (forged)
    t.eq("arrival: by another interface, not the loopback, from this host's own address", arrival_link(&ifs, &v4([10, 0, 0, 9]), Some(IF + 7)), None);
    let ll = |scope: u32| SocketAddr::with_scope(IpAddr::V6([0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x33]), PORT, scope);
    t.eq("arrival: link-local by its scope on the interface it came in by", arrival_link(&ifs, &ll(IF), Some(IF)), Some(IF));
    t.eq("arrival: link-local of another scope is dropped", arrival_link(&ifs, &ll(IF + 1), Some(IF)), None);
    t.eq("arrival: link-local without an index, by its scope", arrival_link(&ifs, &ll(IF), None), Some(IF));
}

fn register(t: &mut T) {
    let mut l = Link::new();
    let a = l.add(Some("alpha"), [10, 0, 0, 1], 11);
    let b = l.add(None, [10, 0, 0, 2], 12);
    let s = Service::new("Lab", "_http._tcp", 8080).txt("path", Some(b"/x"));
    let now = l.now;
    let id = l.nodes[a].e.register(&s, now);
    l.run(600);
    let probes: Vec<Message> = l.sent(a).into_iter().filter(|(_, m)| !m.header.qr && m.questions.iter().any(|q| q.name == "Lab._http._tcp.local")).map(|(_, m)| m).collect();
    t.check("probe: a question of type ANY with the records in the authority section", probes.first().is_some_and(|m| m.questions[0].qtype == TYPE_ANY && m.authority.iter().any(|r| r.rtype == TYPE_SRV)));
    t.check("probe: the first asks for a unicast answer (QU)", probes.first().is_some_and(|m| m.questions[0].qclass & 0x8000 != 0) && probes.get(1).is_some_and(|m| m.questions[0].qclass & 0x8000 == 0));
    t.check("probe: not announced within 600 ms", !ready(&l.nodes[a], id));
    l.run(2400);
    let probes = l.sent(a).into_iter().filter(|(_, m)| !m.header.qr && m.questions.iter().any(|q| q.name == "Lab._http._tcp.local")).count();
    t.eq("probe: three of them", probes, 3);
    let ann: Vec<Message> = l.sent(a).into_iter().filter(|(_, m)| m.header.qr && m.answers.iter().any(|r| r.rtype == TYPE_SRV)).map(|(_, m)| m).collect();
    t.eq("announce: twice", ann.len(), 2);
    t.check("announce: the cache-flush bit on SRV and TXT, not on the PTR", ann.first().is_some_and(|m| m.answers.iter().all(|r| (r.rtype == TYPE_PTR) == (r.class & 0x8000 == 0))));
    t.check("announce: the host's address with it", ann.first().is_some_and(|m| m.answers.iter().any(|r| r.rtype == TYPE_A && r.name == "alpha.local" && r.data == RData::A(netpkt::Ipv4([10, 0, 0, 1])))));
    t.check("register: Ready", ready(&l.nodes[a], id) && l.nodes[a].e.ready(id) && l.nodes[a].e.ready(0));
    t.eq("register: its name", l.nodes[a].e.name(id), Some(String::from("Lab._http._tcp.local")));
    // a querier that heard nothing yet: the PTR, and SRV, TXT and A as additional records
    // (the one that heard the announcements lists them as known answers: no answer is due)
    let b = { let _ = b; l.add(None, [10, 0, 0, 4], 13) };
    l.log.clear();
    let now = l.now;
    l.nodes[b].e.ask("_http._tcp.local", TYPE_PTR, now);
    l.run(300);
    t.check("query: the PTR came (Event::Added)", l.nodes[b].events.iter().any(|e| matches!(e, Event::Added { rr, .. } if rr.rtype == TYPE_PTR && rr.data == RData::Ptr(String::from("Lab._http._tcp.local")))));
    let now = l.now;
    let srv = l.nodes[b].e.cached("Lab._http._tcp.local", TYPE_SRV, now);
    t.check("query: SRV in the additional records, target and port", srv.iter().any(|(r, _)| r.data == RData::Srv { priority: 0, weight: 0, port: 8080, target: String::from("alpha.local") }));
    t.check("query: TXT and the A record too", !l.nodes[b].e.cached("Lab._http._tcp.local", TYPE_TXT, now).is_empty() && !l.nodes[b].e.cached("alpha.local", TYPE_A, now).is_empty());
    let resp = l.sent(a).into_iter().find(|(_, m)| m.header.qr && m.answers.iter().any(|r| r.rtype == TYPE_PTR));
    t.check("answer: a PTR's additional records, not in the answers", resp.as_ref().is_some_and(|(_, m)| m.answers.iter().all(|r| r.rtype == TYPE_PTR) && m.additional.iter().any(|r| r.rtype == TYPE_SRV)));
    t.check("answer: a shared record after 20-120 ms, by multicast", resp.as_ref().is_some_and(|(to, _)| matches!(to, To::Group { .. })));
    let asked_at = l.sent_at(b).into_iter().find(|(_, _, m)| !m.header.qr && m.questions.iter().any(|q| q.name == "_http._tcp.local")).map(|(at, _, _)| at);
    let answered = asked_at.and_then(|q| l.sent_at(a).into_iter().find(|(at, _, m)| *at >= q && m.header.qr && m.answers.iter().any(|r| r.rtype == TYPE_PTR)).map(|(at, _, _)| at - q));
    t.check(&format!("answer: the shared record's delay ({:?} ms; 20-120, the clock in 10 ms steps)", answered), answered.is_some_and(|ms| (20..=130).contains(&ms)));
    t.check("subtype and service enumeration PTRs", {
        let mut l2 = Link::new();
        let x = l2.add(Some("beta"), [10, 0, 0, 5], 3);
        let y = l2.add(None, [10, 0, 0, 6], 4);
        let now = l2.now;
        l2.nodes[x].e.register(&Service::new("P", "_ipp._tcp", 631).subtype("_color"), now);
        l2.run(3000);
        let n = l2.now;
        l2.nodes[y].e.ask("_color._sub._ipp._tcp.local", TYPE_PTR, n);
        l2.nodes[y].e.ask("_services._dns-sd._udp.local", TYPE_PTR, n);
        l2.run(400);
        let n = l2.now;
        !l2.nodes[y].e.cached("_color._sub._ipp._tcp.local", TYPE_PTR, n).is_empty()
            && l2.nodes[y].e.cached("_services._dns-sd._udp.local", TYPE_PTR, n).iter().any(|(r, _)| r.data == RData::Ptr(String::from("_ipp._tcp.local")))
    });
}

fn conflicts(t: &mut T) {
    // the same instance name on two hosts at the same time: one of them renames
    let mut l = Link::new();
    let a = l.add(Some("alpha"), [10, 0, 0, 1], 21);
    let b = l.add(Some("beta"), [10, 0, 0, 2], 22);
    let now = l.now;
    let ia = l.nodes[a].e.register(&Service::new("Lab", "_http._tcp", 8080), now);
    let ib = l.nodes[b].e.register(&Service::new("Lab", "_http._tcp", 9090), now);
    l.run(6000);
    let (na, nb) = (l.nodes[a].e.name(ia).unwrap_or_default(), l.nodes[b].e.name(ib).unwrap_or_default());
    t.check(&format!("simultaneous probes: one keeps the name, the other is (2) ({} / {})", na, nb), (na == "Lab._http._tcp.local") != (nb == "Lab._http._tcp.local") && (na.starts_with("Lab \\(2\\)") || na.starts_with("Lab (2)") || nb.starts_with("Lab (2)")));
    t.check("simultaneous probes: both announced in the end", l.nodes[a].e.ready(ia) && l.nodes[b].e.ready(ib));
    t.check("simultaneous probes: Event::Renamed for the loser", l.nodes.iter().any(|n| n.events.iter().any(|e| matches!(e, Event::Renamed { name, .. } if name.starts_with("Lab (2)")))));
    // one host name, two hosts with other addresses
    let mut l = Link::new();
    let a = l.add(Some("same"), [10, 0, 0, 1], 31);
    let b = l.add(Some("same"), [10, 0, 0, 2], 32);
    let now = l.now;
    l.nodes[a].e.register(&Service::new("A", "_x._tcp", 1), now);
    l.nodes[b].e.register(&Service::new("B", "_x._tcp", 2), now);
    l.run(6000);
    let hosts = (String::from(l.nodes[a].e.host()), String::from(l.nodes[b].e.host()));
    t.check(&format!("host name on two hosts: one becomes NAME-2 ({:?})", hosts), (hosts.0 == "same.local") != (hosts.1 == "same.local") && (hosts.0 == "same-2.local" || hosts.1 == "same-2.local"));
    // a late one: the name is defended, the newcomer renames
    let mut l = Link::new();
    let a = l.add(Some("alpha"), [10, 0, 0, 1], 41);
    let now = l.now;
    let ia = l.nodes[a].e.register(&Service::new("Printer", "_ipp._tcp", 631), now);
    l.run(3000);
    let c = l.add(Some("gamma"), [10, 0, 0, 3], 43);
    l.log.clear();
    let now = l.now;
    let ic = l.nodes[c].e.register(&Service::new("Printer", "_ipp._tcp", 632), now);
    l.run(5000);
    t.eq("late probe: the holder keeps its name", l.nodes[a].e.name(ia), Some(String::from("Printer._ipp._tcp.local")));
    t.eq("late probe: the newcomer is renamed", l.nodes[c].e.name(ic), Some(String::from("Printer (2)._ipp._tcp.local")));
    let probe_at = l.sent_at(c).into_iter().find(|(_, _, m)| !m.header.qr && !m.authority.is_empty() && m.questions.iter().any(|q| q.name == "Printer._ipp._tcp.local")).map(|(at, _, _)| at);
    let defence_at = probe_at.and_then(|p| l.sent_at(a).into_iter().find(|(at, _, m)| *at >= p && m.header.qr && m.answers.iter().any(|r| r.rtype == TYPE_SRV)).map(|(at, _, _)| at - p));
    t.check(&format!("late probe: defended within 250 ms of its first probe ({:?} ms)", defence_at), defence_at.is_some_and(|ms| ms <= 250));
    // the system's responder of the same host announcing its name with our address: no conflict
    let mut l = Link::new();
    let a = l.add(Some("alpha"), [10, 0, 0, 1], 51);
    let now = l.now;
    l.nodes[a].e.register(&Service::new("S", "_x._tcp", 5), now);
    l.run(3000);
    let mut own = Rr::new("alpha.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 1])));
    own.class |= 0x8000;
    let avahi = Message { header: Header { qr: true, aa: true, ..Header::default() }, questions: Vec::new(), answers: vec![own], authority: Vec::new(), additional: Vec::new() };
    l.inject(a, &avahi, SocketAddr::new(IpAddr::V4([10, 0, 0, 1]), PORT));
    l.run(2000);
    t.check("own address from another responder of this host: no conflict", l.nodes[a].e.host() == "alpha.local" && !l.nodes[a].events.iter().any(|e| matches!(e, Event::Renamed { .. })));
    // a record of ours with other data after announcing: probed again, renamed when it stays
    let other = Rr::new("S._x._tcp.local", 120, RData::Srv { priority: 0, weight: 0, port: 99, target: String::from("elsewhere.local") });
    let clash = Message { header: Header { qr: true, aa: true, ..Header::default() }, questions: Vec::new(), answers: vec![other], authority: Vec::new(), additional: Vec::new() };
    l.inject(a, &clash, SocketAddr::new(IpAddr::V4([10, 0, 0, 9]), PORT));
    t.check("conflict after announcing: probing again", !l.nodes[a].e.ready(1));
    l.run(3000);
    t.check("conflict after announcing: announced again", l.nodes[a].e.ready(1));
}

fn questions(t: &mut T) {
    let mut l = Link::new();
    let a = l.add(Some("alpha"), [10, 0, 0, 1], 61);
    let now = l.now;
    let id = l.nodes[a].e.register(&Service::new("Lab", "_http._tcp", 8080), now);
    l.run(3000);
    t.check("questions: registered", l.nodes[a].e.ready(id));
    // a legacy query (another port): unicast, its id and question, TTL <= 10, no cache-flush
    l.log.clear();
    let asker = SocketAddr::new(IpAddr::V4([10, 0, 0, 9]), 40000);
    l.inject(a, &query(0x1234, &[("Lab._http._tcp.local", TYPE_SRV, CLASS_IN)], Vec::new(), Vec::new()), asker);
    l.step();
    let r = l.sent(a).into_iter().find(|(to, _)| *to == To::Unicast(asker)).map(|(_, m)| m);
    t.check("legacy: a unicast reply to its port", r.is_some());
    t.check("legacy: its id and question", r.as_ref().is_some_and(|m| m.header.id == 0x1234 && m.questions.len() == 1 && m.questions[0].name == "Lab._http._tcp.local"));
    t.check("legacy: TTLs at most 10 s, no cache-flush bit", r.as_ref().is_some_and(|m| !m.answers.is_empty() && m.answers.iter().chain(m.additional.iter()).all(|x| x.ttl <= TTL_LEGACY && x.class & 0x8000 == 0)));
    t.check("legacy: the SRV's address as additional record", r.as_ref().is_some_and(|m| m.additional.iter().any(|x| x.rtype == TYPE_A)));
    // QU: unicast to the asker's 5353
    l.log.clear();
    let peer = SocketAddr::new(IpAddr::V4([10, 0, 0, 7]), PORT);
    l.inject(a, &query(0, &[("alpha.local", TYPE_A, CLASS_IN | 0x8000)], Vec::new(), Vec::new()), peer);
    l.step();
    t.check("QU: a unicast answer to port 5353", l.sent(a).iter().any(|(to, m)| *to == To::Unicast(peer) && m.answers.iter().any(|x| x.rtype == TYPE_A)));
    t.check("QU: the cache-flush bit on its unique record (to port 5353, 10.2)", l.sent(a).iter().any(|(to, m)| *to == To::Unicast(peer) && m.answers.iter().any(|x| x.rtype == TYPE_A && x.class & 0x8000 != 0)));
    // known answers: left out with at least half the TTL, sent with less
    l.log.clear();
    let ptr = Rr::new("_http._tcp.local", 4500, RData::Ptr(String::from("Lab._http._tcp.local")));
    l.inject(a, &query(0, &[("_http._tcp.local", TYPE_PTR, CLASS_IN)], vec![ptr.clone()], Vec::new()), peer);
    l.run(300);
    t.check("known answer with its TTL: no answer", !l.sent(a).iter().any(|(_, m)| m.header.qr && m.answers.iter().any(|x| x.rtype == TYPE_PTR)));
    l.run(1100);
    l.log.clear();
    let stale = Rr { ttl: 1000, ..ptr };
    l.inject(a, &query(0, &[("_http._tcp.local", TYPE_PTR, CLASS_IN)], vec![stale], Vec::new()), peer);
    l.run(300);
    t.check("known answer under half its TTL: answered", l.sent(a).iter().any(|(_, m)| m.header.qr && m.answers.iter().any(|x| x.rtype == TYPE_PTR)));
    // once a second on an interface
    l.run(1100);
    l.log.clear();
    let q = query(0, &[("alpha.local", TYPE_A, CLASS_IN)], Vec::new(), Vec::new());
    l.inject(a, &q, peer);
    l.step();
    l.inject(a, &q, peer);
    l.run(200);
    let n = l.sent(a).iter().filter(|(_, m)| m.header.qr && m.answers.iter().any(|x| x.rtype == TYPE_A)).count();
    t.eq("the same question twice in 10 ms: one multicast answer", n, 1);
    // a probe for our name: defended at once (the 250 ms rule), even right after an answer
    l.log.clear();
    let theirs = Rr::new("alpha.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 77])));
    l.run(300);
    l.inject(a, &query(0, &[("alpha.local", TYPE_ANY, CLASS_IN)], Vec::new(), vec![theirs]), peer);
    l.step();
    t.check("probe for our name: answered at once", l.sent(a).iter().any(|(_, m)| m.header.qr && m.answers.iter().any(|x| x.rtype == TYPE_A)));
    // a response from another port is no response of the link
    let mut fake = Rr::new("ghost.local", 120, RData::A(netpkt::Ipv4([10, 0, 0, 66])));
    fake.class |= 0x8000;
    let m = Message { header: Header { qr: true, aa: true, ..Header::default() }, questions: Vec::new(), answers: vec![fake], authority: Vec::new(), additional: Vec::new() };
    l.inject(a, &m, SocketAddr::new(IpAddr::V4([10, 0, 0, 66]), 40001));
    let now = l.now;
    t.check("a response from a port other than 5353 is not cached", l.nodes[a].e.cached("ghost.local", TYPE_A, now).is_empty());
    // nothing to say: no answer
    l.log.clear();
    l.inject(a, &query(0, &[("nobody.local", TYPE_A, CLASS_IN)], Vec::new(), Vec::new()), peer);
    l.run(200);
    t.check("a question for a name we do not have: silence (nothing on the wire, parsable or not)", !l.log.iter().any(|(f, _, _)| *f == a));
}

fn goodbye(t: &mut T) {
    let mut l = Link::new();
    let a = l.add(Some("alpha"), [10, 0, 0, 1], 71);
    let b = l.add(None, [10, 0, 0, 2], 72);
    let now = l.now;
    let id = l.nodes[a].e.register(&Service::new("Lab", "_http._tcp", 8080), now);
    l.run(3000);
    let now = l.now;
    l.nodes[b].e.ask("_http._tcp.local", TYPE_PTR, now);
    l.run(300);
    t.check("goodbye: the querier has the PTR", l.nodes[b].events.iter().any(|e| matches!(e, Event::Added { rr, .. } if rr.rtype == TYPE_PTR)));
    l.log.clear();
    let now = l.now;
    l.nodes[a].e.unregister(id, now);
    l.step();
    t.check("goodbye: records with TTL 0", l.sent(a).iter().any(|(_, m)| m.header.qr && m.answers.iter().any(|x| x.rtype == TYPE_PTR && x.ttl == 0)));
    t.check("goodbye: not removed at once", !l.nodes[b].events.iter().any(|e| matches!(e, Event::Removed { .. })));
    l.run(1100);
    t.check("goodbye: removed a second later", l.nodes[b].events.iter().any(|e| matches!(e, Event::Removed { rr, .. } if rr.rtype == TYPE_PTR)));
    // an answer that waited (20-120 ms) when the registration was withdrawn: not sent, the
    // service does not come back after its goodbye
    let mut l2 = Link::new();
    let x = l2.add(Some("alpha"), [10, 0, 0, 1], 73);
    let now = l2.now;
    let id = l2.nodes[x].e.register(&Service::new("Gone", "_http._tcp", 80), now);
    l2.run(4500);
    let y = l2.add(None, [10, 0, 0, 3], 74);
    let now = l2.now;
    l2.nodes[y].e.ask("_http._tcp.local", TYPE_PTR, now);
    // until the question is out and the answer waits
    let mut waited = false;
    for _ in 0..30 {
        l2.step();
        if l2.log.iter().any(|(f, o, _)| *f == y && Message::parse(&o.data).is_ok_and(|m| !m.header.qr)) {
            waited = true;
            break;
        }
    }
    let now = l2.now;
    l2.nodes[x].e.unregister(id, now);
    l2.run(2500);
    let now = l2.now;
    t.check("goodbye: an answer that waited is not sent after it", waited && l2.nodes[y].e.cached("_http._tcp.local", TYPE_PTR, now).is_empty());

    // the cache-flush bit: a new SRV ends the old one a second later
    let now = l.now;
    l.nodes[b].e.ask("x._y._tcp.local", TYPE_SRV, now);
    let srv = |port: u16| {
        let mut r = Rr::new("x._y._tcp.local", 120, RData::Srv { priority: 0, weight: 0, port, target: String::from("h.local") });
        r.class |= 0x8000;
        Message { header: Header { qr: true, aa: true, ..Header::default() }, questions: Vec::new(), answers: vec![r], authority: Vec::new(), additional: Vec::new() }
    };
    let src = SocketAddr::new(IpAddr::V4([10, 0, 0, 8]), PORT);
    l.inject(b, &srv(1), src);
    l.run(1500);
    l.inject(b, &srv(2), src);
    let now = l.now;
    t.eq("cache-flush: both for a second", l.nodes[b].e.cached("x._y._tcp.local", TYPE_SRV, now).len(), 2);
    l.run(1100);
    let now = l.now;
    let left = l.nodes[b].e.cached("x._y._tcp.local", TYPE_SRV, now);
    t.check("cache-flush: then only the new one", left.len() == 1 && matches!(left[0].0.data, RData::Srv { port: 2, .. }));
    // an ask's queries: again after 1 s, 2 s (5.2), with the known answers
    l.log.clear();
    let now = l.now;
    l.nodes[b].e.ask("_z._tcp.local", TYPE_PTR, now);
    l.run(3500);
    let qs = l.sent(b).into_iter().filter(|(_, m)| !m.header.qr && m.questions.iter().any(|q| q.name == "_z._tcp.local")).count();
    t.eq("ask: queries at ~0, 1 s and 3 s", qs, 3);
}

/// macOS 15's Local Network privacy: a program that was not started from a terminal and that nobody allowed may
/// send nothing to the link ("no route to host"), and no program can ask whether it may (Apple's TN3179).  On
/// GitHub's Macs nobody can allow it; root may, so apple.yml runs this part as root
fn kept_out() -> Option<plat::net::NetError> {
    use plat::net::{NetErrorKind, UdpSocket, MDNS_PORT, MDNS_V4};
    if !cfg!(target_os = "macos") {
        return None;
    }
    let ifs = netio::mdns::link_interfaces();
    let i = ifs.iter().find(|i| i.ipv4().is_some())?;
    let s = UdpSocket::bind(&SocketAddr::new(IpAddr::UNSPECIFIED_V4, 0)).ok()?;
    s.set_multicast_interface(i).ok()?;
    let q = query(1, &[("jfarrival.local", TYPE_A, CLASS_IN)], Vec::new(), Vec::new()).to_bytes();
    s.send_to(&q, &SocketAddr::new(MDNS_V4, MDNS_PORT)).err().filter(|e| e.kind == NetErrorKind::Unreachable)
}

/// on the real link: a Responder of this process found by one-shot queries and by a Browser
fn live(t: &mut T) {
    if netio::mdns::link_interfaces().is_empty() {
        plat::write_stdout(b"SKIP mdns: live: no interface that is up and can multicast\n");
        return;
    }
    if let Some(e) = kept_out() {
        plat::write_stdout(format!("SKIP mdns: live: macOS keeps this program from the local network ({e}): allow it in the system settings, or run coretest --only mdns as root\n").as_bytes());
        return;
    }
    let tag = plat::random_u64() % 100_000;
    live_arrival(t, tag);
    let host = format!("jfmdns{}", tag);
    let r = match netio::mdns::Responder::with_host(&host) {
        Ok(r) => r,
        Err(e) => {
            plat::write_stdout(format!("SKIP mdns: live: port 5353 not shared here ({:?})\n", e.kind).as_bytes());
            return;
        }
    };
    let inst = format!("JF Test {}", tag);
    let svc = Service::new(&inst, "_jftest._tcp", 4242).txt("k", Some(b"v")).txt("flag", None);
    let reg = match r.register(&svc) {
        Ok(x) => x,
        Err(e) => {
            t.check(&format!("live: register ({:?})", e.kind), false);
            return;
        }
    };
    let name = reg.wait(6000);
    t.check(&format!("live: registered and announced ({:?})", name), name.as_ref().is_ok_and(|n| n.starts_with(&format!("JF Test {}", tag))));
    let found = netio::mdns::browse("_jftest._tcp", 1500).unwrap_or_default();
    let mine = found.iter().find(|f| f.instance == inst);
    t.check(&format!("live: browse finds it ({} found)", found.len()), mine.is_some());
    t.check("live: its port, TXT and an address", mine.is_some_and(|f| f.port == 4242 && f.txt.contains(&(String::from("k"), Some(b"v".to_vec()))) && f.txt.contains(&(String::from("flag"), None)) && !f.addrs.is_empty()));
    let addrs = netio::mdns::resolve(&format!("{}.local", host), 1500);
    let mine_ip = |a: &SocketAddr| plat::net::interfaces().iter().any(|i| i.addrs.iter().any(|(x, _)| *x == a.ip));
    t.check(&format!("live: resolve finds the host ({:?})", addrs.as_ref().map(|v| v.len())), addrs.as_ref().is_ok_and(|v| !v.is_empty() && v.iter().all(mine_ip)));
    t.check("live: query finds the SRV", netio::mdns::query(&reg.name(), TYPE_SRV, 1500).is_ok_and(|v| v.iter().any(|x| matches!(x.data, RData::Srv { port: 4242, .. }))));
    t.check("live: services lists the type", netio::mdns::services(1500).is_ok_and(|v| v.iter().any(|s| netio::mdns::engine::same_name(s, "_jftest._tcp.local"))));
    t.check("live: a name nobody has is NotFound", netio::mdns::resolve(&format!("nobody-{}.local", tag), 600).is_err_and(|e| e.kind == plat::net::NetErrorKind::NotFound));
    // a type the host lacks: its NSEC says so (6.1), an empty list (NODATA), not NotFound
    let nodata = netio::mdns::query(&format!("{}.local", host), TYPE_TXT, 1500);
    t.check(&format!("live: a type the host lacks is NODATA ({:?})", nodata.as_ref().map(|v| v.len())), nodata.is_ok_and(|v| v.is_empty()));
    // a responder that answers the PTR with the SRV alone (no TXT, no address): browse asks for
    // the address in its last round and finds the instance with it (TXT empty)
    match partial_responder(tag) {
        Some((stop, th, ip)) => {
            let found = netio::mdns::browse(&format!("_jfpart{}._tcp", tag), 1500).unwrap_or_default();
            let part = found.iter().find(|f| f.instance == format!("Part{}", tag));
            t.check(&format!("live: browse of an incomplete answer: the address asked for ({:?})", part.map(|f| &f.addrs)), part.is_some_and(|f| f.port == 4343 && f.txt.is_empty() && f.addrs.iter().any(|a| a.ip == IpAddr::V4(ip))));
            let via = netio::mdns::resolve(&format!("jfnsec-{}.local", tag), 1500);
            t.check(&format!("live: a CNAME with an NSEC that names A: the A record asked for ({:?})", via.as_ref().map(|v| v.len())), via.is_ok_and(|v| v.iter().any(|a| a.ip == IpAddr::V4(ip))));
            // CNAMEs (the same responder): two hops, each a query of its own; one out of .local
            let alias2 = format!("jfalias2-{}.local", tag);
            let q = netio::mdns::query(&alias2, TYPE_A, 1500);
            t.check(&format!("live: query follows two CNAMEs ({:?})", q.as_ref().map(|v| v.len())), q.is_ok_and(|v| v.len() == 1 && v[0].rtype == TYPE_A));
            t.check("live: resolve follows them too", netio::mdns::resolve(&alias2, 1500).is_ok_and(|v| !v.is_empty()));
            t.check("live: a CNAME out of .local is NotFound", netio::mdns::query(&format!("jfout-{}.local", tag), TYPE_A, 800).is_err_and(|e| e.kind == plat::net::NetErrorKind::NotFound));
            #[cfg(target_os = "linux")]
            {
                let res = netio::dns::Resolver::new(netio::dns::Config::default());
                let l = res.lookup(&alias2, TYPE_A);
                let want = [alias2.clone(), format!("jfalias1-{}.local", tag)];
                t.check(&format!("live: dns::Resolver::lookup: the chain in aliases ({:?})", l.as_ref().map(|l| (&l.name, &l.aliases))),
                    l.is_ok_and(|l| l.records.len() == 1 && netio::mdns::engine::same_name(&l.name, &format!("jfparthost{}.local", tag)) && l.aliases.len() == 2
                        && l.aliases.iter().zip(want.iter()).all(|(a, w)| netio::mdns::engine::same_name(a, w))));
            }
            stop.store(true, core::sync::atomic::Ordering::Release);
            th.join();
        }
        None => plat::write_stdout(b"SKIP mdns: live: the partial responder could not share 5353\n"),
    }
    let start = plat::time_us() / 1000;
    let none = netio::mdns::browse(&format!("_jfnone{}._tcp", tag), 800);
    let took = plat::time_us() / 1000 - start;
    t.check(&format!("live: browse keeps its time ({} ms of 800)", took), none.is_ok_and(|v| v.is_empty()) && took < 1300);
    #[cfg(target_os = "linux")]
    {
        let res = netio::dns::Resolver::new(netio::dns::Config::default());
        t.check("live: dns::Resolver answers .local by mDNS", res.resolve(&format!("{}.local", host), 80).is_ok_and(|v| v.iter().all(|a| a.port == 80) && !v.is_empty()));
        t.check("live: dns::Resolver::lookup of an SRV under .local", res.lookup(&reg.name(), wire::TYPE_SRV).is_ok_and(|l| l.records.len() == 1));
        t.check("live: dns::Resolver::lookup of a type the host lacks: NODATA", res.lookup(&format!("{}.local", host), TYPE_TXT).is_ok_and(|l| l.records.is_empty() && l.ttl > 0));
        // a search domain that makes the name one under .local: mDNS, not the name servers
        let mut cfg = netio::dns::Config::default();
        cfg.search = vec![String::from("local")];
        let res = netio::dns::Resolver::new(cfg);
        t.check("live: search local: resolve of the bare name by mDNS", res.resolve(&host, 80).is_ok_and(|v| !v.is_empty() && v.iter().all(|a| a.port == 80)));
        t.check("live: search local: lookup of the bare name by mDNS", res.lookup(&host, TYPE_A).is_ok_and(|l| !l.records.is_empty() && netio::mdns::engine::same_name(&l.name, &format!("{}.local", host))));
    }
    match netio::mdns::Browser::new("_jftest._tcp") {
        Ok(b) => {
            let mut seen = None;
            let end = plat::time_us() / 1000 + 6000;
            while plat::time_us() / 1000 < end {
                if let Some(netio::mdns::Browse::Found(f)) = b.next(500) {
                    if f.instance == inst {
                        seen = Some(f);
                        break;
                    }
                }
            }
            t.check("live: the Browser finds it", seen.as_ref().is_some_and(|f| f.port == 4242 && !f.addrs.is_empty()));
            // a second Browser that found it too: its events dropped after the goodbye (as an
            // overflow of its queue would), it compares with the cache and reports Lost all the same
            let b2 = netio::mdns::Browser::new("_jftest._tcp").ok();
            let mut seen2 = false;
            if let Some(b2) = &b2 {
                let end = plat::time_us() / 1000 + 6000;
                while plat::time_us() / 1000 < end && !seen2 {
                    if let Some(netio::mdns::Browse::Found(f)) = b2.next(500) {
                        seen2 = f.instance == inst;
                    }
                }
            }
            let ours = |b: &netio::mdns::Browser| b.asked().into_iter().filter(|n| n.contains(&format!("{}", tag))).count();
            t.check("live: the Browser asks for the instance and its host", ours(&b) == 2);
            let full = reg.name();
            drop(reg);
            let mut lost = false;
            let end = plat::time_us() / 1000 + 5000;
            while plat::time_us() / 1000 < end && !lost {
                if let Some(netio::mdns::Browse::Lost { name, .. }) = b.next(500) {
                    lost = netio::mdns::engine::same_name(&name, &full);
                }
            }
            t.check("live: the Browser sees the goodbye", lost);
            match (&b2, seen2) {
                (Some(b2), true) => {
                    // the PTR's goodbye ran out of its cache (a second), its Removed waits: dropped
                    plat::sleep_ms(1500);
                    b2.drop_events();
                    let mut lost2 = false;
                    let end = plat::time_us() / 1000 + 3000;
                    while plat::time_us() / 1000 < end && !lost2 {
                        if let Some(netio::mdns::Browse::Lost { name, .. }) = b2.next(300) {
                            lost2 = netio::mdns::engine::same_name(&name, &full);
                        }
                    }
                    t.check("live: a Browser whose events were dropped (overflow) reports Lost all the same", lost2);
                }
                _ => t.check("live: a second Browser finds it", false),
            }
            // its asks end with the instance (the PTR's goodbye comes a second later)
            let end = plat::time_us() / 1000 + 3000;
            while plat::time_us() / 1000 < end && ours(&b) > 0 {
                b.next(100);
            }
            t.check(&format!("live: the Browser's asks for it end ({} left)", ours(&b)), ours(&b) == 0);
        }
        Err(e) => t.check(&format!("live: Browser ({:?})", e.kind), false),
    }
    drop(r);
}

/// on the real link: a query sent to the group on an interface comes back (multicast loop) on a
/// socket of port 5353 with that interface's index (recv_from_on), and arrival_link takes it for
/// that link; IPv4 and IPv6 on the first interface of each
fn live_arrival(t: &mut T, tag: u64) {
    use plat::net::{UdpSocket, MDNS_PORT, MDNS_V4, MDNS_V6};
    let ifs = netio::mdns::link_interfaces();
    let loopback = netio::mdns::loopback_indices();
    for v6 in [false, true] {
        let fam = if v6 { "IPv6" } else { "IPv4" };
        let Some(i) = ifs.iter().find(|i| if v6 { i.addrs.iter().any(|(a, _)| matches!(a, IpAddr::V6(_))) } else { i.ipv4().is_some() }) else { continue };
        let any = if v6 { IpAddr::V6([0; 16]) } else { IpAddr::UNSPECIFIED_V4 };
        let group = if v6 { MDNS_V6 } else { MDNS_V4 };
        let Ok(rx) = UdpSocket::bind_shared(&SocketAddr::new(any, MDNS_PORT)) else {
            plat::write_stdout(format!("SKIP mdns: live arrival {fam}: port 5353 not shared here\n").as_bytes());
            continue;
        };
        let Ok(tx) = UdpSocket::bind(&SocketAddr::new(any, 0)) else {
            t.check(&format!("live arrival {fam}: a socket to send from"), false);
            continue;
        };
        // (Windows applies the loop to the receiving socket, the others to the sending one)
        let set = rx.join_multicast(&group, i).is_ok() && rx.set_recv_interface(true).is_ok() && rx.set_multicast_loop(true).is_ok();
        let set = set && tx.set_multicast_interface(i).is_ok() && tx.set_multicast_loop(true).is_ok() && tx.set_multicast_hops(255).is_ok();
        t.check(&format!("live arrival {fam}: joined, interface read, loop on"), set);
        let name = format!("jfarrival{}-{}.local", tag, fam);
        let q = query((plat::random_u64() as u16).max(1), &[(&name, TYPE_A, CLASS_IN)], Vec::new(), Vec::new()).to_bytes();
        let sent = tx.send_to(&q, &SocketAddr::new(group, MDNS_PORT)).is_ok();
        let mut buf = vec![0u8; 9000];
        let mut got = None;
        let end = plat::time_us() / 1000 + 2000;
        while sent && got.is_none() && plat::time_us() / 1000 < end {
            if let Ok((n, from, index)) = rx.recv_from_on(&mut buf, 200) {
                if buf[..n] == q[..] {
                    got = Some((from, index));
                }
            }
        }
        t.check(&format!("live arrival {fam}: the query comes with its interface's index ({:?}, sent on {})", got.map(|g| g.1), i.index), got.is_some_and(|(_, x)| x == Some(i.index)));
        t.check(&format!("live arrival {fam}: arrival_link takes it for that link"), got.is_some_and(|(from, x)| netio::mdns::arrival_link(&ifs, &from, x, &loopback) == Some(i.index)));
    }
}

/// coretest --mdns-tool OP ARGS [--ms N] (tools/mdns_check.py):
///   resolve NAME           the addresses, one per line ("NOTFOUND")
///   browse TYPE            per instance: "INSTANCE\tPORT\tHOST\tKEY=VALUE,...\tADDRESS,..."
///   services               the service types, one per line
///   query NAME TYPE        the records: "NAME\tTYPE\tDATA"
///   publish HOST INSTANCE TYPE PORT [KEY=VALUE..]   register, print "READY NAME", stay N ms
///                          (default 10000), print "BYE"
pub fn tool(args: &[String]) -> i32 {
    let rest: Vec<&str> = args.iter().skip_while(|a| a.as_str() != "--mdns-tool").skip(1).map(|s| s.as_str()).take_while(|a| *a != "--ms").collect();
    let ms: u32 = plat::arg_value("--ms").and_then(|v| v.parse().ok()).unwrap_or(0);
    let out = |s: String| plat::write_stdout(s.as_bytes());
    let fail = |e: plat::net::NetError| {
        plat::write_stdout(if e.kind == plat::net::NetErrorKind::NotFound { b"NOTFOUND\n" as &[u8] } else { b"ERROR\n" });
        if e.kind == plat::net::NetErrorKind::NotFound { 0 } else { 1 }
    };
    match rest.as_slice() {
        ["resolve", name] => match netio::mdns::resolve(name, if ms == 0 { 1500 } else { ms }) {
            Ok(v) => {
                for a in v {
                    out(format!("{}\n", a.ip));
                }
                0
            }
            Err(e) => fail(e),
        },
        ["browse", ty] => match netio::mdns::browse(ty, if ms == 0 { 2000 } else { ms }) {
            Ok(v) => {
                for f in v {
                    let txt: Vec<String> = f.txt.iter().map(|(k, v)| match v {
                        Some(v) => format!("{}={}", k, String::from_utf8_lossy(v)),
                        None => k.clone(),
                    }).collect();
                    let addrs: Vec<String> = f.addrs.iter().map(|a| format!("{}", a.ip)).collect();
                    out(format!("{}\t{}\t{}\t{}\t{}\n", f.instance, f.port, f.host, txt.join(","), addrs.join(",")));
                }
                0
            }
            Err(e) => fail(e),
        },
        ["query", name, ty] => {
            let Some(t) = wire::type_by_name(ty) else { return 2 };
            match netio::mdns::query(name, t, if ms == 0 { 1500 } else { ms }) {
                Ok(v) => {
                    for r in v {
                        out(format!("{}\t{}\t{}\n", r.name, wire::type_name(r.rtype), r.data.text()));
                    }
                    0
                }
                Err(e) => fail(e),
            }
        }
        ["services"] => match netio::mdns::services(if ms == 0 { 2000 } else { ms }) {
            Ok(v) => {
                for s in v {
                    out(format!("{}\n", s));
                }
                0
            }
            Err(e) => fail(e),
        },
        ["publish", host, inst, ty, port, kv @ ..] => {
            let Ok(port) = port.parse::<u16>() else { return 2 };
            let r = match netio::mdns::Responder::with_host(host) {
                Ok(r) => r,
                Err(e) => return fail(e),
            };
            let mut svc = Service::new(inst, ty, port);
            for x in kv {
                svc = match x.split_once('=') {
                    Some((k, v)) => svc.txt(k, Some(v.as_bytes())),
                    None => svc.txt(x, None),
                };
            }
            let reg = match r.register(&svc) {
                Ok(g) => g,
                Err(e) => return fail(e),
            };
            match reg.wait(8000) {
                Ok(n) => out(format!("READY {}\t{}\n", n, r.host())),
                Err(e) => return fail(e),
            }
            plat::sleep_ms(if ms == 0 { 10_000 } else { ms });
            drop(reg);
            drop(r);
            out(String::from("BYE\n"));
            0
        }
        _ => 2,
    }
}

/// a responder of the test's own on port 5353: a PTR of _jfpartTAG._tcp is answered with the SRV
/// alone (no TXT, no address), the target's A only when asked for it; jfalias2-TAG.local is a
/// CNAME of jfalias1-TAG.local, that one of the target, jfout-TAG.local one of a name outside
/// .local (each alone); legacy queries by unicast, the others by multicast -> (stop flag, thread)
fn partial_responder(tag: u64) -> Option<(alloc::sync::Arc<core::sync::atomic::AtomicBool>, plat::Thread, [u8; 4])> {
    use plat::net::{UdpSocket, MDNS_PORT, MDNS_V4};
    let ifaces: Vec<Interface> = netio::mdns::link_interfaces().into_iter().filter(|i| i.ipv4().is_some()).collect();
    let sock = UdpSocket::bind_shared(&SocketAddr::new(IpAddr::UNSPECIFIED_V4, MDNS_PORT)).ok()?;
    // sent from (and its A record of) an interface whose join succeeded
    let joined: Vec<Interface> = ifaces.into_iter().filter(|i| sock.join_multicast(&MDNS_V4, i).is_ok()).collect();
    let first = joined.first()?.clone();
    let ip = first.ipv4()?;
    let _ = sock.set_multicast_hops(255);
    let _ = sock.set_multicast_interface(&first);
    let ty = format!("_jfpart{}._tcp.local", tag);
    let inst = format!("Part{}.{}", tag, ty);
    let host = format!("jfparthost{}.local", tag);
    // CNAMEs: alias2 -> alias1 -> host, out -> a name outside .local
    let alias1 = format!("jfalias1-{}.local", tag);
    let alias2 = format!("jfalias2-{}.local", tag);
    let out = format!("jfout-{}.local", tag);
    // a CNAME to the host with an NSEC of the host that names A: the A record is asked for
    let nsec_alias = format!("jfnsec-{}.local", tag);
    let stop = alloc::sync::Arc::new(core::sync::atomic::AtomicBool::new(false));
    let st = stop.clone();
    let th = plat::thread_spawn(64 * 1024, alloc::boxed::Box::new(move || {
        let mut buf = vec![0u8; 9000];
        while !st.load(core::sync::atomic::Ordering::Acquire) {
            let Ok((n, from)) = sock.recv_from(&mut buf, 100) else { continue };
            let Ok(q) = Message::parse(&buf[..n]) else { continue };
            if q.header.qr {
                continue;
            }
            let mut answers = Vec::new();
            let mut additional = Vec::new();
            for x in &q.questions {
                if netio::mdns::engine::same_name(&x.name, &ty) && x.qtype == TYPE_PTR {
                    answers.push(Rr::new(&ty, 120, RData::Ptr(inst.clone())));
                    additional.push(Rr::new(&inst, 120, RData::Srv { priority: 0, weight: 0, port: 4343, target: host.clone() }));
                } else if netio::mdns::engine::same_name(&x.name, &host) && x.qtype == TYPE_A {
                    answers.push(Rr::new(&host, 120, RData::A(netpkt::Ipv4(ip))));
                } else if x.qtype != wire::TYPE_CNAME {
                    let target = [(&alias2, &alias1), (&alias1, &host), (&nsec_alias, &host)].into_iter().find(|(n, _)| netio::mdns::engine::same_name(&x.name, n)).map(|(_, t)| t.clone())
                        .or_else(|| netio::mdns::engine::same_name(&x.name, &out).then(|| String::from("jfout.example.org")));
                    if let Some(target) = target {
                        answers.push(Rr::new(&x.name, 120, RData::Cname(target)));
                        if netio::mdns::engine::same_name(&x.name, &nsec_alias) {
                            additional.push(Rr::new(&host, 120, RData::Nsec { next: host.clone(), types: vec![TYPE_A] }));
                        }
                    }
                }
            }
            if answers.is_empty() {
                continue;
            }
            let legacy = from.port != MDNS_PORT;
            let m = Message {
                header: Header { id: if legacy { q.header.id } else { 0 }, qr: true, aa: true, opcode: OPCODE_QUERY, ..Header::default() },
                questions: if legacy { q.questions.clone() } else { Vec::new() },
                answers,
                authority: Vec::new(),
                additional,
            };
            let to = if legacy { from } else { SocketAddr::new(MDNS_V4, MDNS_PORT) };
            let _ = sock.send_to(&m.to_bytes(), &to);
        }
    }))?;
    Some((stop, th, ip))
}

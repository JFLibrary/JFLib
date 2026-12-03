// mdns -- Multicast DNS (RFC 6762) and DNS-Based Service Discovery (RFC 6763) on the local link
//
//   resolve(host, timeout_ms) -> NetResult<Vec<SocketAddr>>   the addresses of a name under
//                     .local (port 0; a link-local IPv6 address with the scope of the
//                     interface it came by)
//   query(name, rtype, timeout_ms) -> NetResult<Vec<Rr>>   the records of a type at a name; an
//                     empty list when the name answered without the type (an NSEC that says
//                     so, RFC 6762 6.1: NODATA)
//                     Both follow CNAMEs within .local (at most 8; one that leads out of .local
//                     or in a circle is NotFound), not when CNAME or ANY is asked for; the next
//                     name counts on the links the CNAME came by.  Nobody answered: NotFound.
//   browse(service, timeout_ms) -> NetResult<Vec<Found>>   the instances of a service type
//                     ("_http._tcp", "_ipp._tcp.local") with their host, port, TXT and
//                     addresses
//   services(timeout_ms) -> NetResult<Vec<String>>   the service types of the link
//                     (_services._dns-sd._udp.local, RFC 6763 9)
//                     These four are one-shot queries (RFC 6762 5.1), sent twice: from a port of
//                     their own, which responders answer by unicast (6.7) whenever they last
//                     multicast the record, and from port 5353 shared with the system's
//                     responder (Avahi, mDNSResponder), where the answers come by multicast as to
//                     every querier (iOS leaves the first kind unanswered).
//                     Sent on every interface that is up and can multicast (not the loopback),
//                     IPv4 and IPv6, again after a third of the time, the questions spread over
//                     datagrams of engine::MAX_PACKET; answers count only from an address on
//                     the link they came by (11, arrival_link), a goodbye removes what an
//                     earlier round heard.  browse and services find nothing: an empty list;
//                     NotFound only when there is no interface to send on.
//   Responder::new() / with_host(name) -> NetResult<Responder>   answers for this host
//                     (plat::net::hostname under .local, or name) and the services it registers
//     .register(&Service) -> NetResult<Registration>   probed, announced, defended (engine.rs)
//     Registration::name() (it changes when the name was taken: "Printer (2)") /
//                     wait(ms) -> NetResult<String> its name once announced / dropping it sends
//                     the goodbye
//   Browser::new(service) -> NetResult<Browser>   watches a service type on port 5353
//     .next(ms) -> Option<Browse>   Browse::Found(Found) when an instance on a link is resolved
//                     (again when it changes), Browse::Lost { name, iface } when it says goodbye,
//                     runs out or its host has no address left there; per link: an instance on
//                     two links is two, each with that link's SRV, TXT and addresses
//   Service::new(instance, type, port).txt(key, Some(value)).subtype("_color")
//   Found { name, instance, service, host, port, txt: [(key, value)], addrs, iface }
//   link_interfaces() -> Vec<Interface>   the interfaces it works on: up, able to multicast,
//                     not the loopback, with an address
//   loopback_indices() -> Vec<u32>   the loopback interfaces (this host's own datagrams)
//   arrival_link(ifaces, from, index, loopback) -> Option<u32>   the link a datagram came by
//                     (below)
//   engine: the protocol without I/O (Engine, Out, Event, Service)
//
// The Responder and the Browser share port 5353 with the system's responder and other
// programs (plat::net::UdpSocket::bind_shared), join 224.0.0.251 and ff02::fb on each interface
// and send with TTL / hop limit 255.  One thread per family receives and runs the engine's
// timers; the interfaces are read again every 10 s.  A host whose name another host holds is
// renamed ("NAME-2.local"); the system's own responder answering for the same name with the same
// addresses is no conflict.  The link a datagram came by is the interface it came in by
// (plat::net::UdpSocket::recv_from_on: IP_PKTINFO and IPV6_PKTINFO through recvmsg, WSARecvMsg on
// Windows), and only when its source is on that interface's link (RFC 6762 11): two interfaces
// with overlapping IPv4 subnets are told apart.  This host's own datagrams to its own address come
// by the loopback; they count for the interface that has the source address.  A datagram that came
// in by any other interface (one that cannot multicast, a link the sockets did not join) is
// dropped, even with this host's address as its source.  Where the system
// does not say, the link is the interface whose subnet holds the source (an IPv6 link-local
// source: its scope), and overlapping subnets cannot be told apart.
//
// Permissions (docs/PERMISSIONS.md): net.mdns query for the queries and the Browser, net.mdns
// announce for the Responder (plat checks each datagram: QR clear needs query, QR set announce;
// Browser::new and Responder::register check on the calling thread too, since their threads send
// outside a plugin's scope).  Without net.mdns query names under .local go to the DNS servers as
// they did before (dns::Config::local_unicast's way), no multicast is sent.
// On Linux, where JFLib resolves names itself, dns::resolve, dns::lookup and dns::Resolver
// answer names under .local with resolve / query, as nss-mdns does (mdns4_minimal): such a name
// does not go to the DNS servers.  Windows, macOS, iOS and Android resolve .local through their
// own resolver (dns::resolve).  iOS gives raw multicast only with Apple's multicast entitlement
// and Android only with a MulticastLock: there the system's services (dns_sd, NsdManager) are the
// way, not yet here.

pub mod engine;
mod run;

use alloc::string::String;
use alloc::vec::Vec;

use netpkt::dns::{self as wire, Header, Message, Question, RData, Rr, CLASS_IN, OPCODE_QUERY, TYPE_A, TYPE_AAAA, TYPE_PTR, TYPE_SRV, TYPE_TXT};
use plat::net::{Interface, IpAddr, NetError, NetErrorKind, NetResult, SocketAddr, UdpSocket, MDNS_PORT, MDNS_V4, MDNS_V6};

pub use engine::Service;
pub use run::{Browse, Browser, Registration, Responder};

/// an instance of a service, resolved
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Found {
    /// the full name ("My Printer._ipp._tcp.local", zone-file escapes)
    pub name: String,
    /// its first label as text ("My Printer")
    pub instance: String,
    /// "_ipp._tcp.local"
    pub service: String,
    /// the SRV target ("printer.local")
    pub host: String,
    pub port: u16,
    /// the TXT entries in order: key, value (None: a key alone; RFC 6763 6.4: the first of a
    /// key counts)
    pub txt: Vec<(String, Option<Vec<u8>>)>,
    /// the host's addresses with the port
    pub addrs: Vec<SocketAddr>,
    /// the index of the interface (the link) it was found on: an instance on two links is
    /// found twice, each with that link's port, TXT and addresses
    pub iface: u32,
}

/// the interfaces mDNS works on: up, multicast, not the loopback, with an address
pub fn link_interfaces() -> Vec<Interface> {
    split_interfaces(plat::net::interfaces()).0
}

/// the indices of this computer's loopback interfaces: the only interfaces besides the link
/// interfaces that arrival_link takes a datagram by (this host's own)
pub fn loopback_indices() -> Vec<u32> {
    split_interfaces(plat::net::interfaces()).1
}

// the system's interfaces as link_interfaces and loopback_indices, from one reading
pub(crate) fn split_interfaces(all: Vec<Interface>) -> (Vec<Interface>, Vec<u32>) {
    let lo = all.iter().filter(|i| i.loopback && i.index != 0).map(|i| i.index).collect();
    (all.into_iter().filter(|i| i.up && i.multicast && !i.loopback && i.index != 0 && !i.addrs.is_empty()).collect(), lo)
}

/// the interface whose link an address is on (an IPv6 link-local one by its scope)
pub(crate) fn link_of(ifaces: &[Interface], from: &SocketAddr) -> Option<u32> {
    let ip = from.ip.mapped_v4().unwrap_or(from.ip);
    ifaces.iter().find(|i| i.on_link(&ip, from.scope)).map(|i| i.index)
}

/// the link a datagram from `from` came by, given the interface it came in by (`index`, from
/// plat::net::UdpSocket::recv_from_on; None where the system did not say): that interface when it
/// is one of `ifaces` and `from` is on its link; when it is one of the loopbacks (`loopback`,
/// loopback_indices: this host's own datagrams to its own address come by it) the interface that
/// has `from` as an address; any other interface (one that cannot multicast, a link not joined)
/// none, whatever the source says; without an index the interface whose link holds `from`
/// (link_of).  None: from no link, dropped (RFC 6762 11)
pub fn arrival_link(ifaces: &[Interface], from: &SocketAddr, index: Option<u32>, loopback: &[u32]) -> Option<u32> {
    let Some(k) = index else { return link_of(ifaces, from) };
    let ip = from.ip.mapped_v4().unwrap_or(from.ip);
    if let Some(i) = ifaces.iter().find(|i| i.index == k) {
        return i.on_link(&ip, from.scope).then_some(k);
    }
    if !loopback.contains(&k) {
        return None;
    }
    ifaces.iter().find(|i| i.addrs.iter().any(|(a, _)| *a == ip)).map(|i| i.index)
}

/// the TXT strings as (key, value): "key=value", "key" alone; empty strings and empty keys
/// left out, a key a second time ignored (RFC 6763 6.4)
pub fn txt_entries(strings: &[Vec<u8>]) -> Vec<(String, Option<Vec<u8>>)> {
    let mut out: Vec<(String, Option<Vec<u8>>)> = Vec::new();
    for s in strings {
        let (k, v) = match s.iter().position(|&c| c == b'=') {
            Some(i) => (&s[..i], Some(s[i + 1..].to_vec())),
            None => (&s[..], None),
        };
        if k.is_empty() {
            continue;
        }
        let key = String::from_utf8_lossy(k).into_owned();
        if !out.iter().any(|(x, _)| x.eq_ignore_ascii_case(&key)) {
            out.push((key, v));
        }
    }
    out
}

/// the first label of a name as text (escapes undone, UTF-8)
pub fn first_label(name: &str) -> String {
    wire::labels(name).and_then(|l| l.into_iter().next()).map(|l| String::from_utf8_lossy(&l).into_owned()).unwrap_or_default()
}

/// a record heard by a one-shot query, with the interface it came by
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Heard {
    pub rr: Rr,
    pub iface: u32,
}

/// at most this many records a one-shot query collects
pub const MAX_HEARD: usize = 4096;

/// a record of an answer into what a one-shot query collected: a goodbye (TTL 0) removes what it
/// names on that link and is no answer (RFC 6762 10.1), a record already there is not added
/// again, nothing new past MAX_HEARD
pub fn absorb(out: &mut Vec<Heard>, mut rr: Rr, iface: u32) {
    rr.class &= 0x7fff;
    let same = |h: &Heard| h.iface == iface && h.rr.rtype == rr.rtype && engine::same_name(&h.rr.name, &rr.name) && h.rr.data == rr.data;
    if rr.ttl == 0 {
        out.retain(|h| !same(h));
        return;
    }
    if !out.iter().any(same) && out.len() < MAX_HEARD {
        out.push(Heard { rr, iface });
    }
}

/// a one-shot query of these questions with this id, spread over datagrams of
/// engine::MAX_PACKET (many long names do not fit one)
#[doc(hidden)]
pub fn query_datagrams(questions: &[(String, u16)], id: u16) -> Vec<Vec<u8>> {
    let query = |qs: &[(String, u16)]| {
        Message {
            header: Header { id, opcode: OPCODE_QUERY, ..Header::default() },
            questions: qs.iter().map(|(n, t)| Question { name: String::from(n.trim_end_matches('.')), qtype: *t, qclass: CLASS_IN }).collect(),
            answers: Vec::new(),
            authority: Vec::new(),
            additional: Vec::new(),
        }
        .to_bytes()
    };
    let mut groups: Vec<Vec<(String, u16)>> = Vec::new();
    for q in questions {
        let fits = |g: &Vec<(String, u16)>| {
            let mut t = g.clone();
            t.push(q.clone());
            query(&t).len() <= engine::MAX_PACKET
        };
        match groups.last_mut() {
            Some(g) if fits(g) => g.push(q.clone()),
            _ => groups.push(alloc::vec![q.clone()]),
        }
    }
    groups.iter().map(|g| query(g)).collect()
}

/// one-shot queries (RFC 6762 5.1) for these questions from ports of their own on every
/// interface, the answers absorbed into out (a goodbye removes what an earlier round put there);
/// waits up to timeout_ms, at most settle_ms after done() said yes (and still says it)
fn oneshot(questions: &[(String, u16)], timeout_ms: u32, settle_ms: u32, done: &dyn Fn(&[Heard]) -> bool, out: &mut Vec<Heard>) -> NetResult<()> {
    // the time counts from here: reading the interfaces, opening the sockets and sending are part
    // of it (a caller that shares a budget, browse, keeps its next round)
    let start = plat::time_us() / 1000;
    let deadline = start + timeout_ms.max(1) as u64;
    let (ifaces, loopback) = split_interfaces(plat::net::interfaces());
    if ifaces.is_empty() {
        return Err(NetError::new(NetErrorKind::NotFound, 0));
    }
    let id = (plat::random_u64() as u16).max(1);
    // a query from port 5353 carries id 0 (18.1)
    let own = query_datagrams(questions, id);
    let from_5353 = query_datagrams(questions, 0);
    // asked twice per family: from a port of its own, which responders answer by unicast (6.7),
    // with no regard to when they last multicast the record; and from port 5353 shared, the
    // group joined, where the answers come by multicast as to every querier (iOS leaves the
    // first kind unanswered).  The second only where 5353 can be shared
    let has = |i: &Interface, v6: bool| if v6 { i.addrs.iter().any(|(a, _)| matches!(a, IpAddr::V6(_))) } else { i.ipv4().is_some() };
    // each datagram with the interface it came in by, where the system says (arrival_link)
    let mut socks: Vec<(UdpSocket, bool, bool)> = Vec::new();
    for v6 in [false, true] {
        let any = if v6 { IpAddr::V6([0; 16]) } else { IpAddr::UNSPECIFIED_V4 };
        if let Ok(s) = UdpSocket::bind(&SocketAddr::new(any, 0)) {
            let _ = s.set_recv_interface(true);
            socks.push((s, false, v6));
        }
        if let Ok(s) = UdpSocket::bind_shared(&SocketAddr::new(any, MDNS_PORT)) {
            let group = if v6 { MDNS_V6 } else { MDNS_V4 };
            if ifaces.iter().filter(|i| has(i, v6)).filter(|i| s.join_multicast(&group, i).is_ok()).count() > 0 {
                let _ = s.set_multicast_loop(true);
                let _ = s.set_recv_interface(true);
                socks.push((s, true, v6));
            }
        }
    }
    let send = || -> NetResult<bool> {
        let mut any = false;
        for i in &ifaces {
            for (s, shared, v6) in socks.iter() {
                if !has(i, *v6) {
                    continue;
                }
                let group = if *v6 { MDNS_V6 } else { MDNS_V4 };
                if s.set_multicast_interface(i).is_err() {
                    continue;
                }
                let _ = s.set_multicast_hops(255);
                for d in if *shared { &from_5353 } else { &own } {
                    // the time is up: nothing more goes out (what came stays)
                    if plat::time_us() / 1000 >= deadline {
                        return Ok(any);
                    }
                    match s.send_to(d, &SocketAddr::new(group, MDNS_PORT)) {
                        Ok(_) => any = true,
                        Err(e) if e.kind == NetErrorKind::Denied => return Err(e),
                        Err(_) => {}
                    }
                }
            }
        }
        Ok(any)
    };
    if !send()? {
        // setting up took the time: nothing asked, nothing found
        if plat::time_us() / 1000 >= deadline {
            return Ok(());
        }
        return Err(NetError::new(NetErrorKind::NotFound, 0));
    }
    let mut again = start + (timeout_ms as u64 / 3).max(100);
    let mut settle: Option<u64> = None;
    let mut buf = alloc::vec![0u8; 9000];
    loop {
        let now = plat::time_us() / 1000;
        let end = settle.map_or(deadline, |s| s.min(deadline));
        if now >= end {
            break;
        }
        if now >= again && !done(out) {
            again = u64::MAX;
            let _ = send();
        }
        let wait = ((end - now) as u32).clamp(1, 20);
        let wait = (wait / socks.len().max(1) as u32).max(1);
        for (s, shared, _) in socks.iter() {
            let Ok((n, from, index)) = s.recv_from_on(&mut buf, wait) else { continue };
            let Ok(r) = Message::parse(&buf[..n]) else { continue };
            if !r.header.qr || r.rcode() != 0 {
                continue;
            }
            // on 5353 the link's responses (from 5353, any id); on a port of its own the
            // replies to this query (its id)
            if if *shared { from.port != MDNS_PORT } else { r.header.id != id } {
                continue;
            }
            let Some(iface) = arrival_link(&ifaces, &from, index, &loopback) else { continue };
            for rr in r.answers.into_iter().chain(r.additional) {
                if rr.rtype != wire::TYPE_OPT {
                    absorb(out, rr, iface);
                }
            }
            // the time after done counts from when it said yes; a goodbye that took the answer
            // away gives the rest of the time back
            if !done(out) {
                settle = None;
            } else if settle.is_none() {
                settle = Some(plat::time_us() / 1000 + settle_ms as u64);
            }
        }
    }
    Ok(())
}

/// the addresses of A / AAAA records for a name (on one link: Some(its interface)), with the
/// port (link-local IPv6 with the scope of the interface the answer came by)
fn addresses(heard: &[Heard], name: &str, port: u16, iface: Option<u32>) -> Vec<SocketAddr> {
    let mut out: Vec<SocketAddr> = Vec::new();
    for h in heard.iter().filter(|h| engine::same_name(&h.rr.name, name) && iface.is_none_or(|i| h.iface == i)) {
        let a = match &h.rr.data {
            RData::A(a) => SocketAddr::new(IpAddr::V4(a.0), port),
            RData::Aaaa(a) => {
                let link = a.0[0] == 0xfe && a.0[1] & 0xc0 == 0x80;
                SocketAddr::with_scope(IpAddr::V6(a.0), port, if link { h.iface } else { 0 })
            }
            _ => continue,
        };
        if !out.contains(&a) {
            out.push(a);
        }
    }
    // IPv4 first: a link-local IPv6 address needs its scope, which some programs drop
    out.sort_by_key(|a| matches!(a.ip, IpAddr::V6(_)));
    out
}

/// how many CNAMEs a query follows at most
const MAX_CHAIN: usize = 8;

/// what one-shot queries found for a name: where its CNAME chain led (within .local), the names
/// before it (the asked one first), the records of the types there with the interface each came
/// by (none: NODATA, the name answered without them), the lowest TTL of the chain and of the
/// records (of the NSEC or other records that told of the name for NODATA)
#[derive(Clone, Debug)]
pub(crate) struct Chain {
    pub name: String,
    pub aliases: Vec<String>,
    pub records: Vec<Heard>,
    pub ttl: u32,
}

/// the records of these types at a name, its CNAMEs followed (not when CNAME or ANY is asked
/// for; a chain that leaves .local, loops or is longer than MAX_CHAIN is NotFound; the next name
/// counts on the links the CNAME came by), within timeout_ms in all.  A name that answers
/// without the types (an NSEC of it that lacks them, RFC 6762 6.1, or records of other types) is
/// NODATA: no records; a name nobody answers for is NotFound
pub(crate) fn chain(name: &str, types: &[u16], timeout_ms: u32) -> NetResult<Chain> {
    let deadline = plat::time_us() / 1000 + timeout_ms.max(1) as u64;
    let any = types.contains(&wire::TYPE_ANY);
    let follow = !any && !types.contains(&wire::TYPE_CNAME);
    let wanted = |r: &Rr, at: &str| engine::same_name(&r.name, at) && (any && r.rtype != wire::TYPE_OPT || types.contains(&r.rtype));
    // an NSEC that names a type asked for (or a CNAME to follow) says the record is there: no
    // negative answer
    let claims = |r: &Rr| matches!(&r.data, RData::Nsec { types: ts, .. } if r.rtype == wire::TYPE_NSEC && (types.iter().any(|t| ts.contains(t)) || follow && ts.contains(&wire::TYPE_CNAME)));
    let not_found = || NetError::new(NetErrorKind::NotFound, 0);
    let mut name = String::from(name.trim_end_matches('.'));
    let mut aliases: Vec<String> = Vec::new();
    let mut ttl = u32::MAX;
    let mut heard: Vec<Heard> = Vec::new();
    // the links the chain holds on (None: any): an alias on one link leads to its target there
    let mut links: Option<Vec<u32>> = None;
    // the CNAMEs followed (alias, target)
    let mut edges: Vec<(String, String)> = Vec::new();
    loop {
        let at = name.clone();
        let on = |h: &Heard| links.as_ref().is_none_or(|l| l.contains(&h.iface));
        let told = |h: &[Heard]| answered(h, &at, types, links.as_deref());
        // asked unless an earlier answer held it already (a CNAME's target with its records)
        if !told(&heard) {
            let left = deadline.saturating_sub(plat::time_us() / 1000);
            if left == 0 {
                return Err(not_found());
            }
            let qs: Vec<(String, u16)> = types.iter().map(|t| (at.clone(), *t)).collect();
            oneshot(&qs, left as u32, 150, &told, &mut heard)?;
        }
        if follow {
            let cname = heard.iter().filter(|h| on(h)).find_map(|h| match &h.rr.data {
                RData::Cname(target) if h.rr.rtype == wire::TYPE_CNAME && engine::same_name(&h.rr.name, &at) => Some((String::from(target.trim_end_matches('.')), h.rr.ttl)),
                _ => None,
            });
            if let Some((target, t)) = cname {
                let seen = engine::same_name(&target, &at) || aliases.iter().any(|a| engine::same_name(a, &target));
                if aliases.len() >= MAX_CHAIN || seen || !crate::dns::is_local(&target) {
                    return Err(not_found());
                }
                let here: Vec<u32> = heard
                    .iter()
                    .filter(|h| on(h) && h.rr.rtype == wire::TYPE_CNAME && engine::same_name(&h.rr.name, &at) && matches!(&h.rr.data, RData::Cname(x) if engine::same_name(x, &target)))
                    .map(|h| h.iface)
                    .collect();
                links = Some(here);
                ttl = ttl.min(t);
                edges.push((at.clone(), target.clone()));
                aliases.push(core::mem::replace(&mut name, target));
                continue;
            }
        }
        // the links that still hold every CNAME of the chain (a goodbye in a later round took one
        // away): only their records count; none left is NotFound
        let mut live: Option<Vec<u32>> = None;
        for (a, tg) in &edges {
            let here: Vec<u32> = heard
                .iter()
                .filter(|h| h.rr.rtype == wire::TYPE_CNAME && engine::same_name(&h.rr.name, a) && matches!(&h.rr.data, RData::Cname(x) if engine::same_name(x, tg)))
                .map(|h| h.iface)
                .collect();
            live = Some(match live {
                None => here,
                Some(prev) => prev.into_iter().filter(|i| here.contains(i)).collect(),
            });
        }
        if live.as_ref().is_some_and(|l| l.is_empty()) {
            return Err(not_found());
        }
        let held = |h: &Heard| on(h) && live.as_ref().is_none_or(|l| l.contains(&h.iface));
        let records: Vec<Heard> = heard.iter().filter(|h| held(h) && wanted(&h.rr, &at)).cloned().collect();
        let low = if records.is_empty() {
            // NODATA: the name told of itself without the types; else nobody has it
            heard.iter().filter(|h| held(h) && engine::same_name(&h.rr.name, &at) && !claims(&h.rr)).map(|h| h.rr.ttl).min().ok_or_else(not_found)?
        } else {
            records.iter().map(|h| h.rr.ttl).min().unwrap_or(0)
        };
        return Ok(Chain { name, aliases, records, ttl: ttl.min(low) });
    }
}

/// whether one-shot answers tell of a name for these types: a record of them, a CNAME to follow
/// (not when CNAME or ANY is asked for), an NSEC that lacks them -- unless another link's NSEC
/// names them (they are asked for there).  On these links (a CNAME chain's) each must have told;
/// None: any link
#[doc(hidden)]
pub fn answered(heard: &[Heard], name: &str, types: &[u16], links: Option<&[u32]>) -> bool {
    let any = types.contains(&wire::TYPE_ANY);
    let follow = !any && !types.contains(&wire::TYPE_CNAME);
    let claims = |r: &Rr| matches!(&r.data, RData::Nsec { types: ts, .. } if r.rtype == wire::TYPE_NSEC && (types.iter().any(|t| ts.contains(t)) || follow && ts.contains(&wire::TYPE_CNAME)));
    let told_on = |on: &dyn Fn(u32) -> bool| {
        let here: Vec<&Heard> = heard.iter().filter(|x| on(x.iface) && engine::same_name(&x.rr.name, name)).collect();
        here.iter().any(|x| any && x.rr.rtype != wire::TYPE_OPT || types.contains(&x.rr.rtype))
            || follow && here.iter().any(|x| x.rr.rtype == wire::TYPE_CNAME)
            || here.iter().any(|x| x.rr.rtype == wire::TYPE_NSEC && !claims(&x.rr)) && !here.iter().any(|x| claims(&x.rr))
    };
    match links {
        Some(ls) => !ls.is_empty() && ls.iter().all(|&i| told_on(&|x| x == i)),
        None => told_on(&|_| true),
    }
}

/// the addresses of a name under .local (see the top of this file)
pub fn resolve(host: &str, timeout_ms: u32) -> NetResult<Vec<SocketAddr>> {
    let c = chain(host, &[TYPE_A, TYPE_AAAA], timeout_ms)?;
    let v = addresses(&c.records, &c.name, 0, None);
    if v.is_empty() {
        return Err(NetError::new(NetErrorKind::NotFound, 0));
    }
    Ok(v)
}

/// the records of a type at a name or where its CNAMEs led (see the top of this file)
pub fn query(name: &str, rtype: u16, timeout_ms: u32) -> NetResult<Vec<Rr>> {
    let mut out: Vec<Rr> = Vec::new();
    for h in chain(name, &[rtype], timeout_ms)?.records {
        if !out.contains(&h.rr) {
            out.push(h.rr);
        }
    }
    Ok(out)
}

/// the service types of the link (RFC 6763 9)
pub fn services(timeout_ms: u32) -> NetResult<Vec<String>> {
    let mut heard: Vec<Heard> = Vec::new();
    oneshot(&[(String::from(engine::SERVICES), TYPE_PTR)], timeout_ms, timeout_ms, &|_| false, &mut heard)?;
    let mut out: Vec<String> = Vec::new();
    for h in heard {
        if let RData::Ptr(t) = h.rr.data {
            if engine::same_name(&h.rr.name, engine::SERVICES) && !out.iter().any(|x| engine::same_name(x, &t)) {
                out.push(t);
            }
        }
    }
    Ok(out)
}

/// how browse shares timeout_ms: (the PTR round, the round for SRV and TXT records the answers
/// left out, the round for addresses) -- three fifths, one, one; a round that ends early leaves
/// its time to the next
pub fn browse_shares(timeout_ms: u32) -> (u32, u32, u32) {
    let t = timeout_ms.max(3);
    let ptr = (t as u64 * 3 / 5) as u32;
    let detail = (t - ptr) / 2;
    (ptr, detail, t - ptr - detail)
}

/// the instances of a service type, resolved (one-shot; SRV, TXT and addresses from the
/// answers' additional records, else asked for in one round each): per link, all within
/// timeout_ms (browse_shares); an instance whose addresses did not come in time has none, one
/// whose PTR said goodbye meanwhile is left out
pub fn browse(service: &str, timeout_ms: u32) -> NetResult<Vec<Found>> {
    let service = engine::local(service);
    let now = || plat::time_us() / 1000;
    // the rounds end at fixed times from the start: what one takes over its share (setting up,
    // sending) does not move the others
    let (ptr_ms, detail_ms, _) = browse_shares(timeout_ms);
    let t0 = now();
    let detail_end = t0 + ptr_ms as u64 + detail_ms as u64;
    let end = t0 + timeout_ms.max(3) as u64;
    let until = |t: u64| t.saturating_sub(now()) as u32;
    // one collection for all rounds: a goodbye in a later one removes what an earlier one heard
    let mut heard: Vec<Heard> = Vec::new();
    oneshot(&[(service.clone(), TYPE_PTR)], ptr_ms, ptr_ms, &|_| false, &mut heard)?;
    // the instances, per link
    let mut insts: Vec<(String, u32)> = Vec::new();
    for h in heard.iter().filter(|h| h.rr.rtype == TYPE_PTR && engine::same_name(&h.rr.name, &service)) {
        if let RData::Ptr(t) = &h.rr.data {
            if !insts.iter().any(|(n, i)| *i == h.iface && engine::same_name(n, t)) {
                insts.push((t.clone(), h.iface));
            }
        }
    }
    let has = |heard: &[Heard], name: &str, t: u16, iface: u32| heard.iter().any(|h| h.iface == iface && h.rr.rtype == t && engine::same_name(&h.rr.name, name));
    // one round for the SRV and TXT records the answers left out
    let mut ask: Vec<(String, u16)> = Vec::new();
    for (n, i) in &insts {
        for t in [TYPE_SRV, TYPE_TXT] {
            if !has(&heard, n, t, *i) && !ask.iter().any(|(x, y)| *y == t && engine::same_name(x, n)) {
                ask.push((n.clone(), t));
            }
        }
    }
    if !ask.is_empty() && until(detail_end) > 0 {
        // done when what was missing came (what the PTRs' answers held counts already); until the
        // end of its share, so the round for the addresses keeps its own
        let missing: Vec<(String, u16, u32)> = insts
            .iter()
            .flat_map(|(n, i)| [TYPE_SRV, TYPE_TXT].into_iter().filter(|t| !has(&heard, n, *t, *i)).map(|t| (n.clone(), t, *i)).collect::<Vec<_>>())
            .collect();
        let _ = oneshot(&ask, until(detail_end), 100, &|h| missing.iter().all(|(n, t, i)| has(h, n, *t, *i)), &mut heard);
    }
    let srv_of = |heard: &[Heard], n: &str, i: u32| {
        heard.iter().find_map(|h| match &h.rr.data {
            RData::Srv { port, target, .. } if h.iface == i && engine::same_name(&h.rr.name, n) => Some((target.clone(), *port)),
            _ => None,
        })
    };
    // one round for the addresses of the targets
    let mut ask: Vec<(String, u16)> = Vec::new();
    for (n, i) in &insts {
        let Some((host, _)) = srv_of(&heard, n, *i) else { continue };
        if addresses(&heard, &host, 0, Some(*i)).is_empty() && !ask.iter().any(|(x, _)| engine::same_name(x, &host)) {
            ask.push((host.clone(), TYPE_A));
            ask.push((host, TYPE_AAAA));
        }
    }
    // the address round always runs when addresses are missing (its share, at least its queries)
    if !ask.is_empty() {
        let _ = oneshot(&ask, until(end).max(1), 150, &|_| false, &mut heard);
    }
    let mut out = Vec::new();
    for (inst, iface) in insts {
        // still listed (its PTR did not say goodbye in a later round)
        let listed = heard.iter().any(|h| h.iface == iface && h.rr.rtype == TYPE_PTR && engine::same_name(&h.rr.name, &service) && matches!(&h.rr.data, RData::Ptr(t) if engine::same_name(t, &inst)));
        if !listed {
            continue;
        }
        let Some((host, port)) = srv_of(&heard, &inst, iface) else { continue };
        let txt = heard
            .iter()
            .find_map(|h| match &h.rr.data {
                RData::Txt(s) if h.iface == iface && engine::same_name(&h.rr.name, &inst) => Some(txt_entries(s)),
                _ => None,
            })
            .unwrap_or_default();
        let addrs = addresses(&heard, &host, port, Some(iface));
        out.push(Found { instance: first_label(&inst), name: inst, service: service.clone(), host, port, txt, addrs, iface });
    }
    Ok(out)
}

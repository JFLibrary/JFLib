// mdns -- Multicast DNS (RFC 6762) and DNS-Based Service Discovery (RFC 6763) on the local link
//
//   resolve(host, timeout_ms) -> NetResult<Vec<SocketAddr>>   the addresses of a name under
//                     .local (port 0; a link-local IPv6 address with the scope of the
//                     interface it came by)
//   query(name, rtype, timeout_ms) -> NetResult<Vec<Rr>>   the records of a type at a name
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
//                     IPv4 and IPv6, again after a third of the time; answers count only from
//                     an address on the link of an interface (11).  Nothing found: NotFound.
//   Responder::new() / with_host(name) -> NetResult<Responder>   answers for this host
//                     (plat::net::hostname under .local, or name) and the services it registers
//     .register(&Service) -> NetResult<Registration>   probed, announced, defended (engine.rs)
//     Registration::name() (it changes when the name was taken: "Printer (2)") /
//                     wait(ms) -> NetResult<String> its name once announced / dropping it sends
//                     the goodbye
//   Browser::new(service) -> NetResult<Browser>   watches a service type on port 5353
//     .next(ms) -> Option<Browse>   Browse::Found(Found) when an instance is resolved (again
//                     when it changes), Browse::Lost(name) when it says goodbye or runs out
//   Service::new(instance, type, port).txt(key, Some(value)).subtype("_color")
//   Found { name, instance, service, host, port, txt: [(key, value)], addrs }
//   link_interfaces() -> Vec<Interface>   the interfaces it works on: up, able to multicast,
//                     not the loopback, with an address
//   engine: the protocol without I/O (Engine, Out, Event, Service)
//
// The Responder and the Browser share port 5353 with the system's responder and other
// programs (plat::net::UdpSocket::bind_shared), join 224.0.0.251 and ff02::fb on each interface
// and send with TTL / hop limit 255.  One thread per family receives and runs the engine's
// timers; the interfaces are read again every 10 s.  A host whose name another host holds is
// renamed ("NAME-2.local"); the system's own responder answering for the same name with the same
// addresses is no conflict.
//
// Permissions (docs/PERMISSIONS.md): net.mdns query for the queries and the Browser, net.mdns
// announce for the Responder (plat checks each datagram: QR clear needs query, QR set announce).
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
}

/// the interfaces mDNS works on: up, multicast, not the loopback, with an address
pub fn link_interfaces() -> Vec<Interface> {
    plat::net::interfaces().into_iter().filter(|i| i.up && i.multicast && !i.loopback && i.index != 0 && !i.addrs.is_empty()).collect()
}

/// the interface whose link an address is on (an IPv6 link-local one by its scope)
pub(crate) fn link_of(ifaces: &[Interface], from: &SocketAddr) -> Option<u32> {
    let ip = from.ip.mapped_v4().unwrap_or(from.ip);
    ifaces.iter().find(|i| i.on_link(&ip, from.scope)).map(|i| i.index)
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
struct Heard {
    rr: Rr,
    iface: u32,
}

/// one-shot queries (RFC 6762 5.1) for these questions from ports of their own on every
/// interface; waits up to timeout_ms, at most settle_ms after done() first said yes
fn oneshot(questions: &[(String, u16)], timeout_ms: u32, settle_ms: u32, done: &dyn Fn(&[Heard]) -> bool) -> NetResult<Vec<Heard>> {
    let ifaces = link_interfaces();
    if ifaces.is_empty() {
        return Err(NetError::new(NetErrorKind::NotFound, 0));
    }
    let id = (plat::random_u64() as u16).max(1);
    let query = |id: u16| {
        Message {
            header: Header { id, opcode: OPCODE_QUERY, ..Header::default() },
            questions: questions.iter().map(|(n, t)| Question { name: String::from(n.trim_end_matches('.')), qtype: *t, qclass: CLASS_IN }).collect(),
            answers: Vec::new(),
            authority: Vec::new(),
            additional: Vec::new(),
        }
        .to_bytes()
    };
    // asked twice per family: from a port of its own, which responders answer by unicast (6.7),
    // with no regard to when they last multicast the record; and from port 5353 shared, the
    // group joined, where the answers come by multicast as to every querier (iOS leaves the
    // first kind unanswered).  The second only where 5353 can be shared
    let has = |i: &Interface, v6: bool| if v6 { i.addrs.iter().any(|(a, _)| matches!(a, IpAddr::V6(_))) } else { i.ipv4().is_some() };
    let mut socks: Vec<(UdpSocket, bool, bool)> = Vec::new();
    for v6 in [false, true] {
        let any = if v6 { IpAddr::V6([0; 16]) } else { IpAddr::UNSPECIFIED_V4 };
        if let Ok(s) = UdpSocket::bind(&SocketAddr::new(any, 0)) {
            socks.push((s, false, v6));
        }
        if let Ok(s) = UdpSocket::bind_shared(&SocketAddr::new(any, MDNS_PORT)) {
            let group = if v6 { MDNS_V6 } else { MDNS_V4 };
            if ifaces.iter().filter(|i| has(i, v6)).filter(|i| s.join_multicast(&group, i).is_ok()).count() > 0 {
                let _ = s.set_multicast_loop(true);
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
                // a query from port 5353 carries id 0 (18.1)
                match s.send_to(&query(if *shared { 0 } else { id }), &SocketAddr::new(group, MDNS_PORT)) {
                    Ok(_) => any = true,
                    Err(e) if e.kind == NetErrorKind::Denied => return Err(e),
                    Err(_) => {}
                }
            }
        }
        Ok(any)
    };
    if !send()? {
        return Err(NetError::new(NetErrorKind::NotFound, 0));
    }
    let start = plat::time_us() / 1000;
    let deadline = start + timeout_ms.max(1) as u64;
    let mut again = start + (timeout_ms as u64 / 3).max(100);
    let mut settle: Option<u64> = None;
    let mut out: Vec<Heard> = Vec::new();
    let mut buf = alloc::vec![0u8; 9000];
    loop {
        let now = plat::time_us() / 1000;
        let end = settle.map_or(deadline, |s| s.min(deadline));
        if now >= end {
            break;
        }
        if now >= again && !done(&out) {
            again = u64::MAX;
            let _ = send();
        }
        let wait = ((end - now) as u32).clamp(1, 20);
        let wait = (wait / socks.len().max(1) as u32).max(1);
        for (s, shared, _) in socks.iter() {
            let Ok((n, from)) = s.recv_from(&mut buf, wait) else { continue };
            let Ok(r) = Message::parse(&buf[..n]) else { continue };
            if !r.header.qr || r.rcode() != 0 {
                continue;
            }
            // on 5353 the link's responses (from 5353, any id); on a port of its own the
            // replies to this query (its id)
            if if *shared { from.port != MDNS_PORT } else { r.header.id != id } {
                continue;
            }
            if out.len() >= 4096 {
                continue;
            }
            let Some(iface) = link_of(&ifaces, &from) else { continue };
            for rr in r.answers.into_iter().chain(r.additional) {
                if rr.rtype == wire::TYPE_OPT {
                    continue;
                }
                let mut rr = rr;
                rr.class &= 0x7fff;
                let dup = out.iter().any(|h| h.iface == iface && h.rr.rtype == rr.rtype && engine::same_name(&h.rr.name, &rr.name) && h.rr.data == rr.data);
                if !dup {
                    out.push(Heard { rr, iface });
                }
            }
            if settle.is_none() && done(&out) {
                settle = Some(plat::time_us() / 1000 + settle_ms as u64);
            }
        }
    }
    Ok(out)
}

/// the addresses of A / AAAA records for a name, with the port (link-local IPv6 with the scope
/// of the interface the answer came by)
fn addresses(heard: &[Heard], name: &str, port: u16) -> Vec<SocketAddr> {
    let mut out: Vec<SocketAddr> = Vec::new();
    for h in heard.iter().filter(|h| engine::same_name(&h.rr.name, name)) {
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

/// the addresses of a name under .local (see the top of this file)
pub fn resolve(host: &str, timeout_ms: u32) -> NetResult<Vec<SocketAddr>> {
    let name = host.trim_end_matches('.');
    let heard = oneshot(&[(String::from(name), TYPE_A), (String::from(name), TYPE_AAAA)], timeout_ms, 150, &|h| !addresses(h, name, 0).is_empty())?;
    let v = addresses(&heard, name, 0);
    if v.is_empty() {
        return Err(NetError::new(NetErrorKind::NotFound, 0));
    }
    Ok(v)
}

/// the records of a type at a name (one-shot)
pub fn query(name: &str, rtype: u16, timeout_ms: u32) -> NetResult<Vec<Rr>> {
    let n = name.trim_end_matches('.');
    let matches = |r: &Rr| engine::same_name(&r.name, n) && (r.rtype == rtype || rtype == wire::TYPE_ANY);
    let heard = oneshot(&[(String::from(n), rtype)], timeout_ms, 150, &|h| h.iter().any(|x| matches(&x.rr)))?;
    let mut out: Vec<Rr> = Vec::new();
    for h in heard.into_iter().filter(|h| matches(&h.rr)) {
        if !out.contains(&h.rr) {
            out.push(h.rr);
        }
    }
    if out.is_empty() {
        return Err(NetError::new(NetErrorKind::NotFound, 0));
    }
    Ok(out)
}

/// the service types of the link (RFC 6763 9)
pub fn services(timeout_ms: u32) -> NetResult<Vec<String>> {
    let heard = oneshot(&[(String::from(engine::SERVICES), TYPE_PTR)], timeout_ms, timeout_ms, &|_| false)?;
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

/// the instances of a service type, resolved (one-shot; SRV, TXT and addresses from the
/// answers' additional records, else asked for)
pub fn browse(service: &str, timeout_ms: u32) -> NetResult<Vec<Found>> {
    let service = engine::local(service);
    let mut heard = oneshot(&[(service.clone(), TYPE_PTR)], timeout_ms, timeout_ms, &|_| false)?;
    let instances: Vec<String> = heard
        .iter()
        .filter(|h| h.rr.rtype == TYPE_PTR && engine::same_name(&h.rr.name, &service))
        .filter_map(|h| match &h.rr.data {
            RData::Ptr(t) => Some(t.clone()),
            _ => None,
        })
        .fold(Vec::new(), |mut v: Vec<String>, t| {
            if !v.iter().any(|x| engine::same_name(x, &t)) {
                v.push(t);
            }
            v
        });
    let mut out = Vec::new();
    for inst in instances {
        let has = |heard: &[Heard], t: u16| heard.iter().any(|h| h.rr.rtype == t && engine::same_name(&h.rr.name, &inst));
        if !has(&heard, TYPE_SRV) || !has(&heard, TYPE_TXT) {
            if let Ok(more) = oneshot(&[(inst.clone(), TYPE_SRV), (inst.clone(), TYPE_TXT)], (timeout_ms / 2).max(300), 100, &|h| has(h, TYPE_SRV) && has(h, TYPE_TXT)) {
                heard.extend(more);
            }
        }
        let Some((host, port)) = heard.iter().find_map(|h| match &h.rr.data {
            RData::Srv { port, target, .. } if engine::same_name(&h.rr.name, &inst) => Some((target.clone(), *port)),
            _ => None,
        }) else {
            continue;
        };
        let txt = heard
            .iter()
            .find_map(|h| match &h.rr.data {
                RData::Txt(s) if engine::same_name(&h.rr.name, &inst) => Some(txt_entries(s)),
                _ => None,
            })
            .unwrap_or_default();
        let mut addrs = addresses(&heard, &host, port);
        if addrs.is_empty() {
            addrs = resolve(&host, (timeout_ms / 2).max(300)).map(|v| v.into_iter().map(|a| SocketAddr::with_scope(a.ip, port, a.scope)).collect()).unwrap_or_default();
        }
        out.push(Found { instance: first_label(&inst), name: inst, service: service.clone(), host, port, txt, addrs });
    }
    Ok(out)
}

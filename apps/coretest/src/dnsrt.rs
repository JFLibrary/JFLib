// dnsrt -- checks of netio::dns's resolver: lookups of any type (MX, TXT, SRV, CAA, TLSA, HTTPS)
// from a test zone on loopback over UDP, TCP, DNS over TLS and DNS over HTTPS; the answer bound
// to its question (CNAME chains, records of other names, spoofed datagrams), the RCODEs and the
// search list; EDNS(0) and the fallback without it; the cache (TTLs, negative answers by their
// SOA, entries that run out); encrypted servers without a plain fallback, padded queries, kept
// connections.  `coretest --dns-tool NAME TYPE [...]` prints a lookup for tools/dns_check.py

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use netio::dns::{self, read_reply, Config, Dnssec, Lookup, Reply, Resolver, Security, Server};
use netio::http::{Request, Response};
use netio::server::{Server as HttpServer, ServerConfig};
use netio::tls::{ClientConfig, Trust};
use netio::Url;
use netpkt::dns::{self as wire, Edns, Header, Message, RData, Rr, Soa, Svcb};
use plat::net::{IpAddr, NetErrorKind, SocketAddr, TcpListener};
use plat::sync::Mutex;

use crate::T;

/// queries the test zone got, by name
static SEEN: Mutex<Vec<(String, u32)>> = Mutex::new(Vec::new());

fn seen(name: &str) -> u32 {
    SEEN.lock().iter().find(|x| x.0 == name).map_or(0, |x| x.1)
}

fn count(name: &str) {
    let mut g = SEEN.lock();
    match g.iter_mut().find(|x| x.0 == name) {
        Some(x) => x.1 += 1,
        None => g.push((String::from(name), 1)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Via {
    Udp,
    Tcp,
    Tls,
    Https,
}

fn txt(name: &str, ttl: u32, s: &str) -> Rr {
    Rr::new(name, ttl, RData::Txt(vec![s.as_bytes().to_vec()]))
}

fn soa() -> Rr {
    let s = Soa { mname: String::from("ns.test"), rname: String::from("admin.test"), serial: 1, refresh: 3600, retry: 600, expire: 86_400, minimum: 60 };
    Rr::new("test", 120, RData::Soa(s))
}

/// the test zone's answer to a query (None: none at all); `refuse`: REFUSED to everything
fn reply(q: &[u8], via: Via, refuse: bool) -> Option<Vec<u8>> {
    let qm = Message::parse(q).ok()?;
    let question = qm.questions.first()?.clone();
    let name = question.name.to_ascii_lowercase();
    count(&name);
    let edns = qm.edns().ok().flatten();
    let mut r = Message::reply_to(&qm);
    r.header.ra = true;
    if refuse {
        r.header.rcode = wire::RCODE_REFUSED;
        return Some(r.to_bytes());
    }
    let n = name.as_str();
    match n {
        "mx.test" => r.answers.push(Rr::new(n, 300, RData::Mx { pref: 10, host: String::from("mail.test") })),
        "txt.test" => r.answers.push(Rr::new(n, 300, RData::Txt(vec![b"hello".to_vec(), b"world".to_vec()]))),
        "_sip._tcp.test" => r.answers.push(Rr::new(n, 300, RData::Srv { priority: 10, weight: 60, port: 5060, target: String::from("sip.test") })),
        "caa.test" => r.answers.push(Rr::new(n, 300, RData::Caa { flags: 0, tag: String::from("issue"), value: b"letsencrypt.org".to_vec() })),
        "_443._tcp.tls.test" => r.answers.push(Rr::new(n, 300, RData::Tlsa { usage: 3, selector: 1, matching: 1, data: vec![0x5a; 32] })),
        "svc.test" => {
            let params = vec![(wire::SVC_ALPN, b"\x02h2\x02h3".to_vec()), (wire::SVC_PORT, vec![0x20, 0xfb]), (wire::SVC_IPV4HINT, vec![10, 0, 0, 1])];
            r.answers.push(Rr::new(n, 300, RData::Https(Svcb { priority: 1, target: String::new(), params })));
        }
        "alias.test" => {
            r.answers.push(Rr::new(n, 30, RData::Cname(String::from("Target.test"))));
            r.answers.push(txt("target.test", 300, "end"));
        }
        "foreign.test" => {
            r.answers.push(txt("evil.test", 300, "bad"));
            r.answers.push(txt(n, 300, "ok"));
            r.additional.push(txt("evil.test", 300, "worse"));
        }
        "nx.test" => {
            r.header.rcode = wire::RCODE_NXDOMAIN;
            r.authority.push(soa());
        }
        "nxbare.test" => r.header.rcode = wire::RCODE_NXDOMAIN,
        "nodata.test" => r.authority.push(soa()),
        // NODATA whose SOA would keep it two hours
        "nodatalong.test" => {
            let s = Soa { mname: String::from("ns.test"), rname: String::from("admin.test"), serial: 1, refresh: 3600, retry: 600, expire: 86_400, minimum: 7200 };
            r.authority.push(Rr::new("test", 7200, RData::Soa(s)));
        }
        "fail.test" => r.header.rcode = wire::RCODE_SERVFAIL,
        "noanswer.test" => return None,
        // a server of before EDNS: FORMERR without OPT (and without the question)
        "old.test" if edns.is_some() => {
            let h = Header { id: qm.header.id, qr: true, rcode: wire::RCODE_FORMERR, ..Header::default() };
            return Some(Message { header: h, ..Message::default() }.to_bytes());
        }
        "old.test" => r.answers.push(txt(n, 300, "old")),
        "edns.test" => {
            let size = edns.as_ref().map_or(0, |e| e.udp_size);
            let padded = edns.as_ref().is_some_and(|e| e.option(wire::OPT_PADDING).is_some());
            r.answers.push(txt(n, 0, &format!("udp={} padded={} len%128={}", size, padded, q.len() % 128)));
        }
        "big.test" if via == Via::Udp => r.header.tc = true,
        // over UDP cut in the middle of a record, TC set (as systemd-resolved does)
        "cut.test" => {
            for i in 0..60 {
                r.answers.push(txt(n, 300, &format!("record {} of a large answer", i)));
            }
            if via == Via::Udp {
                let mut b = r.to_bytes();
                b.truncate(600);
                b[2] |= 0x02;
                return Some(b);
            }
        }
        "big.test" => {
            for i in 0..60 {
                r.answers.push(txt(n, 300, &format!("record {} of a large answer", i)));
            }
        }
        "id.test" => r.answers.push(txt(n, 0, &format!("id={}", qm.header.id))),
        "zero.test" => r.answers.push(txt(n, 0, "now")),
        "short.test" => r.answers.push(txt(n, 1, "brief")),
        "spoof.test" => r.answers.push(txt(n, 0, "real")),
        "a.test" => match question.qtype {
            wire::TYPE_A => r.answers.push(Rr::new(n, 300, RData::A(netpkt::Ipv4([10, 0, 0, 1])))),
            wire::TYPE_AAAA => r.answers.push(Rr::new(n, 300, RData::Aaaa(netpkt::Ipv6::parse("fd00::1").unwrap_or(netpkt::Ipv6::UNSPECIFIED)))),
            _ => r.authority.push(soa()),
        },
        _ if n.starts_with("count") => r.answers.push(txt(n, 300, "counted")),
        _ => {
            r.header.rcode = wire::RCODE_NXDOMAIN;
            r.authority.push(soa());
        }
    }
    if edns.is_some() {
        r.set_edns(Some(&Edns::new(1232)));
    }
    Some(r.to_bytes())
}

/// the test zone over UDP and TCP on one loopback port
fn plain_server(refuse: bool) -> Option<SocketAddr> {
    let (tcp, udp) = crate::dnst::bind_same_port(SocketAddr::new(IpAddr::LOCALHOST_V4, 0))?;
    let addr = tcp.local_addr().ok()?;
    plat::thread_spawn(64 * 1024, Box::new(move || {
        let mut buf = [0u8; 2048];
        while let Ok((n, from)) = udp.recv_from(&mut buf, 60_000) {
            let q = &buf[..n];
            // spoofed answers first: another question with the right id, the right question with
            // another id
            if Message::parse(q).ok().and_then(|m| m.questions.first().map(|x| x.name.clone())).as_deref() == Some("spoof.test") {
                if let (Ok(mut m), Some(evil)) = (Message::parse(q), dns::query(0, "evil.test", 16)) {
                    if let Some(mut wrong) = reply(&evil, Via::Udp, false) {
                        wrong[..2].copy_from_slice(&q[..2]);
                        let _ = udp.send_to(&wrong, &from);
                    }
                    m.header.id ^= 0x5555;
                    if let Some(other) = reply(&m.to_bytes(), Via::Udp, false) {
                        let _ = udp.send_to(&other, &from);
                    }
                }
            }
            if let Some(a) = reply(q, Via::Udp, refuse) {
                let _ = udp.send_to(&a, &from);
            }
        }
    }))?;
    plat::thread_spawn(64 * 1024, Box::new(move || {
        while let Ok(Some((s, _))) = tcp.accept_timeout(60_000) {
            s.set_read_timeout(Some(2000));
            while let Some(q) = framed(&s) {
                match reply(&q, Via::Tcp, refuse) {
                    Some(a) => {
                        let mut out = (a.len() as u16).to_be_bytes().to_vec();
                        out.extend_from_slice(&a);
                        if s.write_all(&out).is_err() {
                            break;
                        }
                    }
                    None => break,
                }
            }
        }
    }))?;
    Some(addr)
}

fn framed(s: &dyn netio::Stream) -> Option<Vec<u8>> {
    let mut len = [0u8; 2];
    read_all(s, &mut len)?;
    let mut q = vec![0u8; u16::from_be_bytes(len) as usize];
    read_all(s, &mut q)?;
    Some(q)
}

fn read_all(s: &dyn netio::Stream, buf: &mut [u8]) -> Option<()> {
    let mut got = 0;
    while got < buf.len() {
        match s.read(&mut buf[got..]) {
            Ok(0) | Err(_) => return None,
            Ok(n) => got += n,
        }
    }
    Some(())
}

/// the test zone over TLS (port of its own); `oneshot`: the connection closes after one answer
fn tls_server(p: &crate::tlst::Pki, conns: Arc<AtomicU32>, oneshot: bool) -> Option<SocketAddr> {
    let l = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok()?;
    let addr = l.local_addr().ok()?;
    let scfg = netio::tls::ServerConfig::new(p.server.clone());
    plat::thread_spawn(64 * 1024, Box::new(move || {
        while let Ok(Some((tcp, _))) = l.accept_timeout(60_000) {
            let (scfg, conns) = (scfg.clone(), conns.clone());
            plat::thread_spawn(256 * 1024, Box::new(move || {
                let Ok(s) = netio::tls::accept(Box::new(tcp), scfg) else { return };
                conns.fetch_add(1, Ordering::SeqCst);
                netio::Stream::set_timeouts(&s, Some(5000), Some(5000));
                while let Some(q) = framed(&s) {
                    let Some(a) = reply(&q, Via::Tls, false) else { break };
                    let mut out = (a.len() as u16).to_be_bytes().to_vec();
                    out.extend_from_slice(&a);
                    if netio::Stream::write_all(&s, &out).is_err() || oneshot {
                        break;
                    }
                }
            }));
        }
    }))?;
    Some(addr)
}

/// the test zone over HTTPS: POST /dns-query with application/dns-message
fn https_server(p: &crate::tlst::Pki, conns: Arc<AtomicU32>) -> Option<HttpServer> {
    let scfg = netio::tls::ServerConfig::new(p.server.clone());
    let wrap: netio::server::Wrap = Arc::new(move |tcp: plat::net::TcpStream| {
        let s = netio::tls::accept(Box::new(tcp), scfg.clone()).ok()?;
        conns.fetch_add(1, Ordering::SeqCst);
        Some((Box::new(s) as Box<dyn netio::Stream>, None))
    });
    let handler = |r: &Request| {
        if r.method != "POST" || r.path() != "/dns-query" {
            return Response::new(404);
        }
        if r.header("content-type") != Some("application/dns-message") {
            return Response::new(415);
        }
        match reply(&r.body, Via::Https, false) {
            Some(a) => Response::bytes(200, "application/dns-message", a),
            None => Response::new(500),
        }
    };
    HttpServer::start_with(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0), ServerConfig { threads: 2, ..ServerConfig::default() }, Arc::new(handler), Some(wrap)).ok()
}

fn texts(r: &plat::net::NetResult<Lookup>) -> Result<Vec<String>, NetErrorKind> {
    match r {
        Ok(l) => Ok(l.records.iter().map(|x| x.data.text()).collect()),
        Err(e) => Err(e.kind),
    }
}

/// a Resolver is shared between threads
const fn shared<X: Send + Sync>() {}
const _: () = shared::<Resolver>();

pub fn run(t: &mut T) {
    replies(t);
    let Some(ns) = plain_server(false) else { return t.check("test name server", false) };
    let cfg = Config { nameservers: vec![ns], timeout_ms: 1000, attempts: 1, ..Config::default() };
    types(t, &cfg);
    binding(t, &cfg);
    rcodes(t, &cfg);
    cache(t, &cfg);
    let p = crate::tlst::pki(55);
    encrypted(t, &p, ns);
}

/// read_reply on its own: the checks before any record counts
fn replies(t: &mut T) {
    let Some(q) = netio::dns::query(0x4242, "a.test", wire::TYPE_A) else { return t.check("a query", false) };
    let Some(good) = reply(&q, Via::Udp, false) else { return t.check("an answer", false) };
    t.check("an answer of the zone", matches!(read_reply(&good, &q), Reply::Found(ref l) if l.records.len() == 1 && l.ttl == 300));
    let edit = |f: &dyn Fn(&mut Message)| {
        let mut m = Message::parse(&good).unwrap_or_default();
        f(&mut m);
        m.to_bytes()
    };
    t.eq("another id", read_reply(&edit(&|m| m.header.id ^= 1), &q), Reply::Bad);
    t.eq("not a response", read_reply(&edit(&|m| m.header.qr = false), &q), Reply::Bad);
    t.eq("another opcode", read_reply(&edit(&|m| m.header.opcode = 2), &q), Reply::Bad);
    t.eq("another type asked", read_reply(&edit(&|m| m.questions[0].qtype = wire::TYPE_AAAA), &q), Reply::Bad);
    t.eq("another class asked", read_reply(&edit(&|m| m.questions[0].qclass = 3), &q), Reply::Bad);
    t.eq("two questions", read_reply(&edit(&|m| m.questions.push(m.questions[0].clone())), &q), Reply::Bad);
    t.eq("no question (not FORMERR)", read_reply(&edit(&|m| m.questions.clear()), &q), Reply::Bad);
    t.check("the asked name in another case", matches!(read_reply(&edit(&|m| m.questions[0].name = String::from("A.TeSt")), &q), Reply::Found(_)));
    t.eq("two OPT records", read_reply(&edit(&|m| m.additional = vec![Edns::new(512).to_rr(), Edns::new(512).to_rr()]), &q), Reply::Bad);
    let mut bad = Edns::new(512);
    bad.ext_rcode = 1;
    t.eq("BADVERS", read_reply(&edit(&|m| m.set_edns(Some(&bad))), &q), Reply::Failed(wire::RCODE_BADVERS));
    t.eq("SERVFAIL", read_reply(&edit(&|m| m.header.rcode = wire::RCODE_SERVFAIL), &q), Reply::Failed(2));
    t.eq("truncated", read_reply(&edit(&|m| m.header.tc = true), &q), Reply::Truncated);
    t.eq("a malformed message", read_reply(&good[..good.len() - 1], &q), Reply::Bad);
    // cut in a record: truncated when TC is set and the header and question fit the query
    let cut = |f: &dyn Fn(&mut Message)| {
        let mut b = edit(f);
        b.truncate(b.len() - 3);
        b
    };
    t.eq("cut in a record, TC set: truncated", read_reply(&cut(&|m| m.header.tc = true), &q), Reply::Truncated);
    t.eq("cut in a record without TC", read_reply(&cut(&|_| {}), &q), Reply::Bad);
    t.eq("cut, TC set, another id", read_reply(&cut(&|m| {
        m.header.tc = true;
        m.header.id ^= 1;
    }), &q), Reply::Bad);
    t.eq("cut, TC set, another question", read_reply(&cut(&|m| {
        m.header.tc = true;
        m.questions[0].name = String::from("b.test");
    }), &q), Reply::Bad);
    // NXDOMAIN at the end of a CNAME chain: kept no longer than the CNAME
    if let Some(cq) = netio::dns::query(0x4343, "alias.test", wire::TYPE_TXT) {
        let mut m = Message::reply_to(&Message::parse(&cq).unwrap_or_default());
        m.header.rcode = wire::RCODE_NXDOMAIN;
        m.answers.push(Rr::new("alias.test", 30, RData::Cname(String::from("gone.test"))));
        m.authority.push(soa());
        t.eq("NXDOMAIN after a CNAME: the chain's TTL", read_reply(&m.to_bytes(), &cq), Reply::NoName(Some(30)));
    }
    t.check("a TTL over 2^31 - 1 counts as 0", matches!(read_reply(&edit(&|m| m.answers[0].ttl = 0x8000_0000), &q), Reply::Found(ref l) if l.ttl == 0));
    t.check("records of class CH do not count", matches!(read_reply(&edit(&|m| m.answers[0].class = 3), &q), Reply::Found(ref l) if l.records.is_empty()));
    // FORMERR to a query with EDNS, without OPT: ask again without EDNS
    let mut eq = Message::parse(&q).unwrap_or_default();
    eq.set_edns(Some(&Edns::new(1232)));
    let eqb = eq.to_bytes();
    let formerr = Message { header: Header { id: 0x4242, qr: true, rcode: wire::RCODE_FORMERR, ..Header::default() }, ..Message::default() }.to_bytes();
    t.eq("FORMERR without OPT: no EDNS", read_reply(&formerr, &eqb), Reply::NoEdns);
    t.eq("FORMERR to a query without EDNS", read_reply(&formerr, &q), Reply::Bad);
}

fn types(t: &mut T, cfg: &Config) {
    let r = Resolver::new(cfg.clone());
    t.eq("MX", texts(&r.lookup("mx.test", wire::TYPE_MX)), Ok(vec![String::from("10 mail.test")]));
    t.eq("TXT", texts(&r.lookup("txt.test", wire::TYPE_TXT)), Ok(vec![String::from("\"hello\" \"world\"")]));
    t.eq("SRV", texts(&r.lookup("_sip._tcp.test", wire::TYPE_SRV)), Ok(vec![String::from("10 60 5060 sip.test")]));
    t.eq("CAA", texts(&r.lookup("caa.test", wire::TYPE_CAA)), Ok(vec![String::from("0 issue \"letsencrypt.org\"")]));
    t.eq("TLSA", texts(&r.lookup("_443._tcp.tls.test", wire::TYPE_TLSA)), Ok(vec![format!("3 1 1 {}", "5A".repeat(32))]));
    let https = r.lookup("svc.test", wire::TYPE_HTTPS);
    t.eq("HTTPS", texts(&https), Ok(vec![String::from("1 . alpn=\"h2,h3\" port=8443 ipv4hint=10.0.0.1")]));
    let port = https.ok().and_then(|l| match &l.records.first()?.data {
        RData::Https(s) => s.port(),
        _ => None,
    });
    t.eq("HTTPS: the port", port, Some(8443));
    t.eq("A and AAAA through the resolver, IPv4 first", r.resolve("a.test", 443).map(|v| v.iter().map(|a| format!("{}", a)).collect::<Vec<_>>()),
        Ok(vec![String::from("10.0.0.1:443"), String::from("[fd00::1]:443")]));
    t.eq("a type the name lacks: NODATA, no records", texts(&r.lookup("mx.test", wire::TYPE_TXT)).map(|v| v.len()), Ok(0));
    // EDNS(0) with 1232 bytes, no padding in the clear
    t.check("EDNS(0) offers 1232 bytes", texts(&r.lookup("edns.test", wire::TYPE_TXT)).is_ok_and(|v| v.first().is_some_and(|s| s.starts_with("\"udp=1232 padded=false"))));
    t.eq("a server without EDNS: asked again without it", texts(&r.lookup("old.test", wire::TYPE_TXT)), Ok(vec![String::from("\"old\"")]));
    t.eq("truncated: over TCP", texts(&r.lookup("big.test", wire::TYPE_TXT)).map(|v| v.len()), Ok(60));
    // the search list, ndots
    let searching = Resolver::new(Config { search: vec![String::from("test")], ndots: 1, ..cfg.clone() });
    t.check("search domain", searching.lookup("mx", wire::TYPE_MX).is_ok_and(|l| l.name == "mx.test" && l.records.len() == 1));
    t.check("an absolute name is not searched", searching.lookup("mx.", wire::TYPE_MX).is_err());
    t.check("localhost: no query", r.lookup("localhost", wire::TYPE_A).is_ok_and(|l| l.records.first().is_some_and(|x| x.data.text() == "127.0.0.1")));
    t.eq("an empty label", r.lookup("a..test", wire::TYPE_A).map_err(|e| e.kind).map(|_| ()), Err(NetErrorKind::NotFound));
}

fn binding(t: &mut T, cfg: &Config) {
    let r = Resolver::new(cfg.clone());
    let a = r.lookup("alias.test", wire::TYPE_TXT);
    t.eq("a CNAME chain: the records of its end", texts(&a), Ok(vec![String::from("\"end\"")]));
    t.check("a CNAME chain: names and the lowest TTL", a.is_ok_and(|l| wire::name_eq(&l.name, "target.test") && l.aliases == ["alias.test"] && l.ttl == 30));
    t.check("the chain itself when CNAME is asked", r.lookup("alias.test", wire::TYPE_CNAME).is_ok_and(|l| l.aliases.is_empty() && l.records.len() == 1));
    t.eq("records of other names are not taken", texts(&r.lookup("foreign.test", wire::TYPE_TXT)), Ok(vec![String::from("\"ok\"")]));
    let before = seen("spoof.test");
    t.eq("spoofed datagrams before the answer are ignored", texts(&r.lookup("spoof.test", wire::TYPE_TXT)), Ok(vec![String::from("\"real\"")]));
    t.eq("the spoofed ones did not end the wait (one query)", seen("spoof.test") - before, 2);
}

fn rcodes(t: &mut T, cfg: &Config) {
    let r = Resolver::new(cfg.clone()).with_cache(0);
    t.eq("NXDOMAIN", r.lookup("nx.test", wire::TYPE_A).map(|_| ()).map_err(|e| e.kind), Err(NetErrorKind::NotFound));
    t.eq("SERVFAIL", r.lookup("fail.test", wire::TYPE_A).map(|_| ()).map_err(|e| e.kind), Err(NetErrorKind::Other));
    let t0 = plat::time_us();
    t.eq("no answer: TimedOut", r.lookup("noanswer.test", wire::TYPE_A).map(|_| ()).map_err(|e| e.kind), Err(NetErrorKind::TimedOut));
    t.check("no answer: timeout_ms and attempts kept (1 s)", plat::time_us() - t0 < 1_800_000);
    // a server that refuses, then one that answers
    if let Some(refusing) = plain_server(true) {
        let two = Resolver::new(Config { nameservers: vec![refusing, cfg.nameservers[0]], ..cfg.clone() });
        t.eq("REFUSED: the next server", texts(&two.lookup("mx.test", wire::TYPE_MX)), Ok(vec![String::from("10 mail.test")]));
        let only = Resolver::new(Config { nameservers: vec![refusing], ..cfg.clone() });
        t.eq("REFUSED by every server", only.lookup("mx.test", wire::TYPE_MX).map(|_| ()).map_err(|e| e.kind), Err(NetErrorKind::Other));
    }
    t.eq("no name server", Resolver::new(Config::default()).lookup("mx.test", wire::TYPE_MX).map(|_| ()).map_err(|e| e.kind), Err(NetErrorKind::Other));
    let c = Config::from_resolv_conf("nameserver 10.0.0.1\noptions timeout:3 attempts:4\n");
    t.eq("resolv.conf: timeout and attempts", (c.timeout_ms, c.attempts), (3000, 4));
    let c = Config::from_resolv_conf("nameserver 10.0.0.1\noptions timeout:99 attempts:0\n");
    t.eq("resolv.conf: timeout and attempts within glibc's limits", (c.timeout_ms, c.attempts), (30_000, 1));
}

fn cache(t: &mut T, cfg: &Config) {
    let r = Resolver::new(cfg.clone());
    let n0 = seen("count1.test");
    let first = r.lookup("count1.test", wire::TYPE_TXT);
    let second = r.lookup("count1.test", wire::TYPE_TXT);
    t.eq("cached: one query for two lookups", seen("count1.test") - n0, 1);
    t.check("cached: the same records, the TTL not above the first", matches!((&first, &second), (Ok(a), Ok(b)) if a.records.len() == b.records.len() && b.ttl <= a.ttl && b.records[0].ttl <= 300));
    t.check("the name's case does not matter", r.lookup("COUNT1.test", wire::TYPE_TXT).is_ok() && seen("count1.test") - n0 == 1);
    t.check("another type is another entry", r.lookup("count1.test", wire::TYPE_MX).is_ok() && seen("count1.test") - n0 == 2);
    r.clear_cache();
    let _ = r.lookup("count1.test", wire::TYPE_TXT);
    t.eq("clear_cache: asked again", seen("count1.test") - n0, 3);
    let z0 = seen("zero.test");
    let _ = (r.lookup("zero.test", wire::TYPE_TXT), r.lookup("zero.test", wire::TYPE_TXT));
    t.eq("TTL 0: not kept", seen("zero.test") - z0, 2);
    let x0 = seen("nx.test");
    let _ = (r.lookup("nx.test", wire::TYPE_A), r.lookup("nx.test", wire::TYPE_A));
    t.eq("NXDOMAIN with an SOA: kept", seen("nx.test") - x0, 1);
    let b0 = seen("nxbare.test");
    let _ = (r.lookup("nxbare.test", wire::TYPE_A), r.lookup("nxbare.test", wire::TYPE_A));
    t.eq("NXDOMAIN without an SOA: not kept", seen("nxbare.test") - b0, 2);
    let d0 = seen("nodata.test");
    let nd = (r.lookup("nodata.test", wire::TYPE_A), r.lookup("nodata.test", wire::TYPE_A));
    t.check("NODATA with an SOA: kept, its TTL the SOA's MINIMUM", seen("nodata.test") - d0 == 1 && matches!(nd.0, Ok(ref l) if l.records.is_empty() && l.ttl == 60));
    let s0 = seen("short.test");
    let _ = r.lookup("short.test", wire::TYPE_TXT);
    let _ = r.lookup("short.test", wire::TYPE_TXT);
    plat::sleep_ms(1100);
    let _ = r.lookup("short.test", wire::TYPE_TXT);
    t.eq("a TTL that ran out: asked again", seen("short.test") - s0, 2);
    let l0 = seen("nodatalong.test");
    let long = (r.lookup("nodatalong.test", wire::TYPE_A), r.lookup("nodatalong.test", wire::TYPE_A));
    t.check("NODATA kept an hour at most (its SOA says two)", seen("nodatalong.test") - l0 == 1 && matches!(long.1, Ok(ref l) if l.records.is_empty() && l.ttl <= 3600));
    t.eq("an answer cut in a record over UDP: again over TCP", texts(&r.lookup("cut.test", wire::TYPE_TXT)).map(|v| v.len()), Ok(60));
    // localhost by its labels; a final escaped dot is part of the name
    t.eq("x\\.localhost is no name under localhost", r.lookup("x\\.localhost", wire::TYPE_A).map(|_| ()).map_err(|e| e.kind), Err(NetErrorKind::NotFound));
    t.check("app.localhost. still loopback", r.lookup("app.localhost.", wire::TYPE_A).is_ok_and(|l| l.records.len() == 1));
    let e0 = seen("dot\\.");
    let _ = r.lookup("dot\\..", wire::TYPE_TXT);
    t.eq("a\\.. is asked for (its last dot the root's)", seen("dot\\.") - e0, 1);
    let small = Resolver::new(cfg.clone()).with_cache(2);
    let c0 = (seen("count2.test"), seen("count3.test"), seen("count4.test"));
    for n in ["count2.test", "count3.test", "count4.test", "count3.test", "count4.test"] {
        let _ = small.lookup(n, wire::TYPE_TXT);
    }
    t.eq("a full cache: the one that expires first goes", (seen("count2.test") - c0.0, seen("count3.test") - c0.1, seen("count4.test") - c0.2), (1, 1, 1));
    let off = Resolver::new(cfg.clone()).with_cache(0);
    let o0 = seen("count5.test");
    let _ = (off.lookup("count5.test", wire::TYPE_TXT), off.lookup("count5.test", wire::TYPE_TXT));
    t.eq("with_cache(0): no cache", seen("count5.test") - o0, 2);
}

fn encrypted(t: &mut T, p: &crate::tlst::Pki, plain: SocketAddr) {
    let anchors = || Trust::Anchors(vec![p.ca.clone()]);
    let conns = Arc::new(AtomicU32::new(0));
    let Some(dot) = tls_server(p, conns.clone(), false) else { return t.check("DoT server", false) };
    let tls = |name: &str| Server::Tls { addr: dot, tls: ClientConfig::new(anchors(), name) };
    // the plain server is there too: it must not be asked
    let r = Resolver::new(Config { nameservers: vec![plain], secure: vec![tls("localhost")], timeout_ms: 2000, attempts: 1, ..Config::default() }).with_cache(0);
    let p0 = seen("mx.test");
    t.eq("DoT: MX", texts(&r.lookup("mx.test", wire::TYPE_MX)), Ok(vec![String::from("10 mail.test")]));
    t.eq("DoT: SRV", texts(&r.lookup("_sip._tcp.test", wire::TYPE_SRV)), Ok(vec![String::from("10 60 5060 sip.test")]));
    t.eq("DoT: a large answer over the stream", texts(&r.lookup("big.test", wire::TYPE_TXT)).map(|v| v.len()), Ok(60));
    t.check("DoT: queries padded to 128 bytes", texts(&r.lookup("edns.test", wire::TYPE_TXT)).is_ok_and(|v| v.first().is_some_and(|s| s.contains("padded=true len%128=0"))));
    t.eq("DoT: one connection for every query", conns.load(Ordering::SeqCst), 1);
    t.eq("DoT: the plain server not asked", seen("mx.test") - p0, 1);
    t.eq("DoT: NXDOMAIN", r.lookup("nx.test", wire::TYPE_A).map(|_| ()).map_err(|e| e.kind), Err(NetErrorKind::NotFound));
    let wrong = Resolver::new(Config { nameservers: vec![plain], secure: vec![tls("other.test")], timeout_ms: 2000, attempts: 1, ..Config::default() }).with_cache(0);
    let w0 = seen("count6.test");
    t.check("DoT: a certificate for another name refused", wrong.lookup("count6.test", wire::TYPE_TXT).is_err());
    t.eq("DoT: no fallback to the plain server", seen("count6.test") - w0, 0);
    let oneshot_conns = Arc::new(AtomicU32::new(0));
    if let Some(once) = tls_server(p, oneshot_conns.clone(), true) {
        let r1 = Resolver::new(Config { secure: vec![Server::Tls { addr: once, tls: ClientConfig::new(anchors(), "localhost") }], timeout_ms: 2000, attempts: 1, ..Config::default() }).with_cache(0);
        let ok = (0..3).all(|_| r1.lookup("mx.test", wire::TYPE_MX).is_ok());
        t.check("DoT: a connection the server closed is opened again", ok && oneshot_conns.load(Ordering::SeqCst) == 3);
    }
    // DNS over HTTPS
    let hconns = Arc::new(AtomicU32::new(0));
    let Some(doh) = https_server(p, hconns.clone()) else { return t.check("DoH server", false) };
    let port = doh.local_addr().port;
    let https = |port: u16, target: &str, addrs: Vec<SocketAddr>| -> Server {
        let tls = ClientConfig { alpn: vec![String::from("http/1.1")], ..ClientConfig::new(anchors(), "localhost") };
        let url = Url { scheme: String::from("https"), host: String::from("localhost"), port, target: String::from(target) };
        Server::Https { url, addrs, tls }
    };
    let h = Resolver::new(Config { nameservers: vec![plain], secure: vec![https(port, "/dns-query", Vec::new())], timeout_ms: 2000, attempts: 1, ..Config::default() }).with_cache(0);
    t.eq("DoH: CAA", texts(&h.lookup("caa.test", wire::TYPE_CAA)), Ok(vec![String::from("0 issue \"letsencrypt.org\"")]));
    t.eq("DoH: id 0 (RFC 8484 4.1)", texts(&h.lookup("id.test", wire::TYPE_TXT)), Ok(vec![String::from("\"id=0\"")]));
    t.check("DoH: queries padded", texts(&h.lookup("edns.test", wire::TYPE_TXT)).is_ok_and(|v| v.first().is_some_and(|s| s.contains("padded=true len%128=0"))));
    t.eq("DoH: NXDOMAIN", h.lookup("nx.test", wire::TYPE_A).map(|_| ()).map_err(|e| e.kind), Err(NetErrorKind::NotFound));
    t.eq("DoH: connections kept", hconns.load(Ordering::SeqCst), 1);
    // the URL's port is wrong, the address given is right: no lookup of the host, the
    // certificate still checked for it
    let at = Resolver::new(Config { secure: vec![https(1, "/dns-query", vec![SocketAddr::new(IpAddr::LOCALHOST_V4, port)])], timeout_ms: 2000, attempts: 1, ..Config::default() });
    t.eq("DoH: the server's addresses", texts(&at.lookup("mx.test", wire::TYPE_MX)), Ok(vec![String::from("10 mail.test")]));
    let lost = Resolver::new(Config { nameservers: vec![plain], secure: vec![https(port, "/elsewhere", Vec::new())], timeout_ms: 2000, attempts: 1, ..Config::default() });
    let l0 = seen("count7.test");
    t.check("DoH: an answer other than 200 does not count", lost.lookup("count7.test", wire::TYPE_TXT).is_err());
    t.eq("DoH: no fallback to the plain server", seen("count7.test") - l0, 0);
    t.check("Server::https: only https URLs", Server::https("http://dns.example/dns-query").is_none() && Server::https("https://dns.example/dns-query").is_some());
    // an HTTP/2 server that refuses every stream of the first connection (REFUSED_STREAM, the
    // connection left usable) and answers on another: the query asked again goes on a new
    // connection, not the refusing one the pool would give
    let refuser = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0));
    if refuser.is_err() {
        t.check("DoH: the refusing server's listener", false);
    }
    if let Ok(l) = refuser {
        let h2_port = l.local_addr().map(|a| a.port).unwrap_or(0);
        let conns = Arc::new(AtomicU32::new(0));
        let c2 = conns.clone();
        // the first connection's worker wrote its REFUSED_STREAM out
        let refused = Arc::new(core::sync::atomic::AtomicBool::new(false));
        let r2 = refused.clone();
        let mut scfg = netio::tls::ServerConfig::new(p.server.clone());
        scfg.alpn = vec![String::from("h2")];
        let acceptor = plat::thread_spawn(64 * 1024, Box::new(move || {
            let mut workers = Vec::new();
            while let Ok(Some((tcp, _))) = l.accept_timeout(3000) {
                let k = c2.fetch_add(1, Ordering::SeqCst);
                let scfg = scfg.clone();
                let r3 = r2.clone();
                workers.push(plat::thread_spawn(256 * 1024, Box::new(move || {
                    let Ok(s) = netio::tls::accept(Box::new(tcp), scfg) else { return };
                    let mut core = netpkt::h2::Conn::server(netpkt::h2::Config::default());
                    let mut bodies: alloc::collections::BTreeMap<u32, Vec<u8>> = alloc::collections::BTreeMap::new();
                    let mut buf = vec![0u8; 16 * 1024];
                    let t0 = plat::time_us();
                    let mut owed = false;
                    while plat::time_us() - t0 < 3_000_000 {
                        if netio::Stream::write_all(&s, &core.take_out()).is_err() {
                            break;
                        }
                        if owed {
                            r3.store(true, Ordering::SeqCst);
                        }
                        netio::Stream::set_timeouts(&s, Some(50), None);
                        match netio::Stream::read(&s, &mut buf) {
                            Ok(0) => break,
                            Ok(n) => core.push(&buf[..n]),
                            Err(e) if e.kind == NetErrorKind::TimedOut => continue,
                            Err(_) => break,
                        }
                        for e in core.take_events() {
                            match e {
                                netpkt::h2::Event::Headers { stream, .. } if k == 0 => {
                                    core.reset(stream, netpkt::h2::REFUSED_STREAM);
                                    owed = true;
                                }
                                netpkt::h2::Event::Data { stream, data, end } => {
                                    bodies.entry(stream).or_default().extend_from_slice(&data);
                                    if end {
                                        let a = reply(&bodies.remove(&stream).unwrap_or_default(), Via::Https, false).unwrap_or_default();
                                        let len = format!("{}", a.len());
                                        core.respond(stream, &[netpkt::hpack::Field::new(b":status", b"200"), netpkt::hpack::Field::new(b"content-type", b"application/dns-message"), netpkt::hpack::Field::new(b"content-length", len.as_bytes())], false);
                                        core.send(stream, &a);
                                        core.end(stream);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                })));
                // the second connection is the last this test makes
                if k >= 1 {
                    break;
                }
            }
            for w in workers.into_iter().flatten() {
                w.join();
            }
        }));
        let tls = ClientConfig { alpn: vec![String::from("h2")], ..ClientConfig::new(anchors(), "localhost") };
        let url = Url { scheme: String::from("https"), host: String::from("localhost"), port: h2_port, target: String::from("/dns-query") };
        let r = Resolver::new(Config { secure: vec![Server::Https { url, addrs: Vec::new(), tls }], timeout_ms: 2000, attempts: 1, ..Config::default() }).with_cache(0);
        let got = texts(&r.lookup("mx.test", wire::TYPE_MX));
        drop(r);
        if let Some(a) = acceptor {
            a.join();
        }
        t.check(&format!("DoH: a stream refused on a pooled HTTP/2 connection: asked again on a new one ({got:?}, {} connections, refused {})", conns.load(Ordering::SeqCst), refused.load(Ordering::SeqCst)), got == Ok(vec![String::from("10 mail.test")]) && conns.load(Ordering::SeqCst) == 2 && refused.load(Ordering::SeqCst));
    }
    // Server::Https built by hand with an http URL: refused before anything is sent
    if let Ok(l) = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)) {
        let plain_port = l.local_addr().map(|a| a.port).unwrap_or(0);
        let got = Arc::new(AtomicU32::new(0));
        let g = got.clone();
        let _ = plat::thread_spawn(64 * 1024, Box::new(move || {
            while let Ok(Some(_)) = l.accept_timeout(3000) {
                g.fetch_add(1, Ordering::SeqCst);
            }
        }));
        let mut s = https(plain_port, "/dns-query", Vec::new());
        if let Server::Https { url, .. } = &mut s {
            url.scheme = String::from("http");
        }
        let r = Resolver::new(Config { secure: vec![s], timeout_ms: 1000, attempts: 1, ..Config::default() }).with_cache(0);
        let res = r.lookup("mx.test", wire::TYPE_MX);
        plat::sleep_ms(200);
        t.check("DoH: an http URL is refused, nothing sent", res.is_err() && got.load(Ordering::SeqCst) == 0);
    }
    doh.stop();
}

/// `coretest --dns-tool NAME TYPE [--server ADDR]... [--tls ADDR NAME] [--https URL] [--ca PEM]`:
/// one lookup, printed as "NAME TTL IN TYPE DATA" lines, NODATA, NXDOMAIN or "ERROR kind"
pub fn tool(args: &[String]) -> i32 {
    let rest: Vec<&String> = args.iter().skip_while(|a| a.as_str() != "--dns-tool").skip(1).collect();
    let (Some(name), Some(ty)) = (rest.first(), rest.get(1).and_then(|s| wire::type_by_name(s))) else {
        plat::write_stdout(b"usage: coretest --dns-tool NAME TYPE [--server ADDR]... [--tls ADDR NAME] [--https URL] [--ca PEM] [--dnssec] [--anchor ZONE TAG ALG DIGEST-TYPE HEX]... [--sha1]\n");
        return 2;
    };
    let addr = |s: &str, port: u16| SocketAddr::parse(s).or_else(|| IpAddr::parse(s).map(|ip| SocketAddr::new(ip, port)));
    let trust = || match plat::arg_value("--ca").and_then(|f| plat::read_file(&f)) {
        Some(pem) => Trust::Anchors(netio::pem::decode_all(&String::from_utf8_lossy(&pem), "CERTIFICATE").iter().filter_map(|d| netio::x509::Cert::parse(d)).collect()),
        None => Trust::System(Vec::new()),
    };
    let mut cfg = Config { timeout_ms: 3000, ..Config::default() };
    let mut i = 2;
    while i < rest.len() {
        match rest[i].as_str() {
            "--server" => {
                if let Some(a) = rest.get(i + 1).and_then(|s| addr(s, 53)) {
                    cfg.nameservers.push(a);
                }
                i += 1;
            }
            "--tls" => {
                if let (Some(a), Some(n)) = (rest.get(i + 1).and_then(|s| addr(s, 853)), rest.get(i + 2)) {
                    cfg.secure.push(Server::Tls { addr: a, tls: ClientConfig::new(trust(), n) });
                }
                i += 2;
            }
            "--https" => {
                if let Some(u) = rest.get(i + 1).and_then(|s| Url::parse(s)) {
                    let tls = ClientConfig { alpn: vec![String::from("http/1.1")], ..ClientConfig::new(trust(), &u.host) };
                    cfg.secure.push(Server::Https { url: u, addrs: Vec::new(), tls });
                }
                i += 1;
            }
            // DNSSEC: the root's anchors, or anchors of one's own (a test zone)
            "--dnssec" => {
                cfg.dnssec.get_or_insert_with(Dnssec::root);
            }
            "--anchor" => {
                let f: Vec<&str> = rest.iter().skip(i + 1).take(5).map(|s| s.as_str()).collect();
                if let [zone, tag, alg, dt, hex] = f[..] {
                    let ds = wire::Ds { key_tag: tag.parse().unwrap_or(0), algorithm: alg.parse().unwrap_or(0), digest_type: dt.parse().unwrap_or(0), digest: crypto::unhex(hex).unwrap_or_default() };
                    cfg.dnssec = Some(cfg.dnssec.take().unwrap_or_else(Dnssec::none).anchor(zone, ds));
                }
                i += 5;
            }
            "--sha1" => {
                cfg.dnssec = cfg.dnssec.take().map(|d| d.sha1(true));
            }
            _ => {}
        }
        i += 1;
    }
    if cfg.nameservers.is_empty() && cfg.secure.is_empty() {
        cfg = Config { dnssec: cfg.dnssec.take(), ..Config::system() };
    }
    let security = |l: &netio::dns::Lookup| match l.security {
        Security::Secure => "; secure\n",
        Security::Insecure => "; insecure\n",
        _ => "",
    };
    let out = match Resolver::new(cfg).lookup(name, ty) {
        Ok(l) if l.records.is_empty() => format!("NODATA\n{}", security(&l)),
        Ok(l) => {
            let mut s: String = l.records.iter().map(|r| format!("{} {} IN {} {}\n", if r.name.is_empty() { "." } else { &r.name }, r.ttl, wire::type_name(r.rtype), r.data.text())).collect();
            s.push_str(security(&l));
            s
        }
        Err(e) if e.kind == NetErrorKind::NotFound => String::from("NXDOMAIN\n"),
        Err(e) if e.code == netio::dns::BOGUS => String::from("ERROR bogus\n"),
        Err(e) => format!("ERROR {:?}\n", e.kind),
    };
    plat::write_stdout(out.as_bytes());
    0
}

/// `coretest --dane-tool HOST [PORT] [--server ADDR]`: the TLSA records of _PORT._tcp.HOST with
/// DNSSEC (the root's anchors), then a TLS handshake with dane::trust -> "OK dane" (usable
/// records decided), "OK pkix" (none usable or none secure: the system's CAs), "NOTLS" (no
/// connection), "REFUSED reason" or "ERROR bogus" (the TLSA lookup was bogus)
pub fn dane_tool(args: &[String]) -> i32 {
    let rest: Vec<&String> = args.iter().skip_while(|a| a.as_str() != "--dane-tool").skip(1).collect();
    let Some(host) = rest.first() else {
        plat::write_stdout(b"usage: coretest --dane-tool HOST [PORT] [--server ADDR]\n");
        return 2;
    };
    let port: u16 = rest.get(1).and_then(|p| p.parse().ok()).unwrap_or(443);
    let mut cfg = Config::system();
    if let Some(a) = plat::arg_value("--server").and_then(|s| SocketAddr::parse(&s).or_else(|| IpAddr::parse(&s).map(|ip| SocketAddr::new(ip, 53)))) {
        cfg.nameservers = vec![a];
    }
    cfg.dnssec = Some(Dnssec::root());
    cfg.timeout_ms = 3000;
    let r = Resolver::new(cfg);
    let out = match netio::dane::trust(&r, host, port) {
        Err(e) if e.code == dns::BOGUS => String::from("ERROR bogus\n"),
        Err(e) => format!("ERROR {:?}\n", e.kind),
        Ok(trust) => {
            let kind = if matches!(trust, Trust::Dane(_)) { "dane" } else { "pkix" };
            match r.resolve(host, port).ok().and_then(|a| a.into_iter().find_map(|a| plat::net::TcpStream::connect(&a, 5000).ok())) {
                None => String::from("NOTLS\n"),
                Some(tcp) => {
                    netio::Stream::set_timeouts(&tcp, Some(5000), Some(5000));
                    match netio::tls::connect(Box::new(tcp), ClientConfig::new(trust, host)) {
                        Ok(_) => format!("OK {}\n", kind),
                        Err(e) => format!("REFUSED {} {:?}\n", kind, e),
                    }
                }
            }
        }
    };
    plat::write_stdout(out.as_bytes());
    0
}

// the resolver: queries over UDP and TCP and the encrypted transports, answers bound to their
// question (read_reply), the search list, the cache

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use netpkt::dns::{self as wire, Edns, Message, RData, Rr};
use plat::net::{IpAddr, NetError, NetErrorKind, NetResult, SocketAddr, TcpStream, UdpSocket};
use plat::sync::Mutex;

use super::cache::{Cache, Cached};
use super::secure::Up;
use super::validate::{bogus, Work, Zones, BOGUS_TTL, ZONE_ENTRIES};
use super::{by_mdns, candidates, hosts_lookup, loopback_name, not_found, Config, Lookup, Security, TYPE_A, TYPE_AAAA};

/// the UDP size offered with EDNS(0) (the DNS flag day 2020: no fragments on common paths)
pub(super) const EDNS_UDP: u16 = 1232;
const TIMEOUT_MS: u32 = 2000;
const ATTEMPTS: u32 = 2;
/// CNAME steps followed in an answer
const MAX_CHAIN: usize = 8;
/// the cache's size by default
const CACHE_ENTRIES: usize = 1000;

/// what an answer says about its question
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reply {
    /// the name exists: its records of the type (none: NODATA) and how long they may be kept
    Found(Lookup),
    /// no such name (NXDOMAIN); how many seconds that may be kept (None: not at all, no SOA)
    NoName(Option<u32>),
    /// too large for UDP: ask over TCP
    Truncated,
    /// FORMERR without EDNS in the answer to a query with it: ask again without (RFC 6891 7)
    NoEdns,
    /// the server failed or refused (its whole RCODE: SERVFAIL 2, NOTIMP 4, REFUSED 5, ...)
    Failed(u16),
    /// malformed, or not an answer to the query
    Bad,
}

/// an answer and the message it came in (the validator reads the message's records)
#[derive(Clone, Debug)]
pub(super) struct Answer {
    pub(super) reply: Reply,
    pub(super) raw: Vec<u8>,
}

impl Answer {
    fn of(raw: &[u8], q: &[u8]) -> Answer {
        Answer { reply: read_reply(raw, q), raw: raw.to_vec() }
    }
}

/// a TTL as it may be used: one over 2^31 - 1 is 0 (RFC 2181 8)
fn ttl_of(t: u32) -> u32 {
    if t > i32::MAX as u32 { 0 } else { t }
}

/// how long a negative answer for `name` may be kept: the SOA of its zone in the authority
/// section, the lower of the record's TTL and its MINIMUM (RFC 2308 5)
fn negative_ttl(a: &Message, name: &str) -> Option<u32> {
    a.authority.iter().find_map(|r| match &r.data {
        RData::Soa(s) if r.class == wire::CLASS_IN && wire::is_subdomain(name, &r.name) => Some(ttl_of(r.ttl).min(s.minimum)),
        _ => None,
    })
}

/// what the answer `m` says to the query `q` (both whole messages): the id, the response bit, a
/// standard query, the question, the RCODE; the records of the asked name or of the end of its
/// CNAME chain in the answer section, of the asked type and class IN
pub fn read_reply(m: &[u8], q: &[u8]) -> Reply {
    let Ok(qm) = Message::parse(q) else { return Reply::Bad };
    let Some(question) = qm.questions.first() else { return Reply::Bad };
    let Ok(a) = Message::parse(m) else { return truncated(m, &qm, question) };
    let h = a.header;
    if h.id != qm.header.id || !h.qr || h.opcode != wire::OPCODE_QUERY {
        return Reply::Bad;
    }
    let Ok(edns) = a.edns() else { return Reply::Bad };
    let rcode = a.rcode();
    let ours = |x: &wire::Question| wire::name_eq(&x.name, &question.name) && x.qtype == question.qtype && x.qclass == question.qclass;
    // a server without EDNS may leave the question out of its FORMERR
    if rcode == wire::RCODE_FORMERR as u16 && edns.is_none() && matches!(qm.edns(), Ok(Some(_))) && a.questions.iter().all(ours) && a.questions.len() <= 1 {
        return Reply::NoEdns;
    }
    if a.questions.len() != 1 || !ours(&a.questions[0]) {
        return Reply::Bad;
    }
    if h.tc {
        return Reply::Truncated;
    }
    // the CNAME chain from the asked name (not when CNAME itself was asked for)
    let mut name = question.name.clone();
    let mut aliases = Vec::new();
    let mut ttl = u32::MAX;
    if question.qtype != wire::TYPE_CNAME {
        for _ in 0..MAX_CHAIN {
            let next = a.answers.iter().find_map(|r| match &r.data {
                RData::Cname(target) if r.class == wire::CLASS_IN && wire::name_eq(&r.name, &name) => Some((target.clone(), r.ttl)),
                _ => None,
            });
            let Some((target, t)) = next else { break };
            ttl = ttl.min(ttl_of(t));
            aliases.push(core::mem::replace(&mut name, target));
        }
    }
    match rcode {
        0 => {}
        // at the end of a CNAME chain: no longer than the chain holds
        3 => return Reply::NoName(negative_ttl(&a, &name).map(|t| t.min(ttl))),
        r => return Reply::Failed(r),
    }
    let any = question.qtype == wire::TYPE_ANY;
    let records: Vec<Rr> = a
        .answers
        .iter()
        .filter(|r| r.class == wire::CLASS_IN && wire::name_eq(&r.name, &name) && (r.rtype == question.qtype || any && r.rtype != wire::TYPE_OPT))
        .cloned()
        .collect();
    if records.is_empty() {
        // NODATA: kept as long as the SOA says, not at all without one
        ttl = ttl.min(negative_ttl(&a, &name).unwrap_or(0));
    }
    for r in &records {
        ttl = ttl.min(ttl_of(r.ttl));
    }
    if ttl == u32::MAX {
        ttl = 0;
    }
    Reply::Found(Lookup { name, aliases, records, ttl, security: Security::Unchecked })
}

/// a message that does not parse: Truncated when it is a truncated answer to q (TC set, the
/// query's id, a response to a standard query, its one question), else Bad.  A server may cut
/// the message in the middle of a record (systemd-resolved cuts at the size the query offered),
/// so only the header and the question are read
fn truncated(m: &[u8], qm: &Message, question: &wire::Question) -> Reply {
    let Some(h) = m.get(..12) else { return Reply::Bad };
    let (id, flags, qd) = (u16::from_be_bytes([h[0], h[1]]), u16::from_be_bytes([h[2], h[3]]), u16::from_be_bytes([h[4], h[5]]));
    let (qr, opcode, tc) = (flags & 0x8000 != 0, ((flags >> 11) & 0xF) as u8, flags & 0x0200 != 0);
    if !tc || !qr || id != qm.header.id || opcode != wire::OPCODE_QUERY || qd != 1 {
        return Reply::Bad;
    }
    let Some((name, at)) = wire::read_name(m, 12) else { return Reply::Bad };
    let Some(tail) = m.get(at..at + 4) else { return Reply::Bad };
    let (qtype, qclass) = (u16::from_be_bytes([tail[0], tail[1]]), u16::from_be_bytes([tail[2], tail[3]]));
    if wire::name_eq(&name, &question.name) && qtype == question.qtype && qclass == question.qclass { Reply::Truncated } else { Reply::Bad }
}

/// a query: recursion desired, EDNS(0) with 1232 bytes unless `edns` is false, padded to a
/// multiple of 128 bytes when `pad` (RFC 8467 4.1); with `dnssec` DO (the signatures and
/// proofs wanted, RFC 3225) and CD (the server's own validation off: this side checks, RFC
/// 4035 4.9.2) -> None when the name is not one
pub(super) fn make_query(id: u16, name: &str, rtype: u16, edns: bool, pad: bool, dnssec: bool) -> Option<Vec<u8>> {
    wire::labels(name)?;
    let mut m = Message::query(id, name, rtype, true);
    m.header.cd = dnssec;
    if edns {
        let mut e = Edns::new(EDNS_UDP);
        e.dnssec_ok = dnssec;
        if pad {
            m.set_edns(Some(&e));
            let len = m.to_bytes().len();
            e.options.push((wire::OPT_PADDING, vec![0; (128 - (len + 4) % 128) % 128]));
        }
        m.set_edns(Some(&e));
    }
    let b = m.to_bytes();
    // the question written (a name that does not fit is left out)
    (b.len() > 12 && b[4..6] == [0, 1]).then_some(b)
}

fn random_id() -> u16 {
    u16::from_le_bytes(plat::random_bytes())
}

/// one query over UDP to `server`, waiting `ms` for an answer that fits (others are ignored)
fn udp_exchange(server: &SocketAddr, q: &[u8], ms: u32) -> Option<Answer> {
    let local = if matches!(server.ip, IpAddr::V6(_)) { SocketAddr::new(IpAddr::V6([0; 16]), 0) } else { SocketAddr::new(IpAddr::UNSPECIFIED_V4, 0) };
    let s = UdpSocket::bind(&local).ok()?;
    s.send_to(q, server).ok()?;
    // a whole datagram, also from a server that sends more than EDNS offered
    let mut buf = vec![0u8; 65_535];
    let deadline = plat::time_us() + ms as u64 * 1000;
    loop {
        let left = deadline.saturating_sub(plat::time_us()) / 1000;
        if left == 0 {
            return None;
        }
        let (n, from) = s.recv_from(&mut buf, left as u32).ok()?;
        // an answer from somewhere else, or one that does not fit the query, is ignored
        if from != *server {
            continue;
        }
        match Answer::of(&buf[..n], q) {
            Answer { reply: Reply::Bad, .. } => continue,
            a => return Some(a),
        }
    }
}

/// a message with its two-byte length (RFC 1035 4.2.2) over a stream
pub(super) fn framed_write(s: &dyn crate::Stream, q: &[u8]) -> bool {
    let mut framed = (q.len() as u16).to_be_bytes().to_vec();
    framed.extend_from_slice(q);
    s.write_all(&framed).is_ok()
}

fn read_exact(s: &dyn crate::Stream, buf: &mut [u8]) -> bool {
    let mut got = 0;
    while got < buf.len() {
        match s.read(&mut buf[got..]) {
            Ok(0) | Err(_) => return false,
            Ok(n) => got += n,
        }
    }
    true
}

/// the next message on a stream with its two-byte length
pub(super) fn framed_read(s: &dyn crate::Stream) -> Option<Vec<u8>> {
    let mut len = [0u8; 2];
    if !read_exact(s, &mut len) {
        return None;
    }
    let mut m = vec![0u8; u16::from_be_bytes(len) as usize];
    read_exact(s, &mut m).then_some(m)
}

/// one query over TCP (answers to other ids on the connection are skipped)
fn tcp_exchange(server: &SocketAddr, q: &[u8], ms: u32) -> Option<Answer> {
    let s = TcpStream::connect(server, ms).ok()?;
    crate::Stream::set_timeouts(&s, Some(ms), Some(ms));
    if !framed_write(&s, q) {
        return None;
    }
    stream_reply(&s, q)
}

/// the answer to `q` on a stream: messages with another id are skipped (at most 8); a
/// truncated one does not count
pub(super) fn stream_reply(s: &dyn crate::Stream, q: &[u8]) -> Option<Answer> {
    for _ in 0..8 {
        let m = framed_read(s)?;
        if m.get(..2) != q.get(..2) {
            continue;
        }
        let mut a = Answer::of(&m, q);
        if a.reply == Reply::Truncated {
            a.reply = Reply::Bad;
        }
        return Some(a);
    }
    None
}

/// what one name and type came to
enum Got {
    Found(Lookup),
    NoName,
}

/// a resolver with its configuration, its encrypted servers' connections and a cache
pub struct Resolver {
    pub(super) cfg: Config,
    cache: Mutex<Cache>,
    secure: Vec<Up>,
    /// DNSSEC: what is known of zones (their keys, insecure, bogus) and of names (zone cuts)
    pub(super) zones: Mutex<Zones>,
}

impl Resolver {
    /// a resolver of this configuration with a cache of 1000 entries
    pub fn new(cfg: Config) -> Resolver {
        let secure = cfg.secure.iter().map(|s| Up::new(s.clone(), timeout(&cfg))).collect();
        Resolver { cfg, cache: Mutex::new(Cache::new(CACHE_ENTRIES)), secure, zones: Mutex::new(Zones::new(ZONE_ENTRIES)) }
    }
    /// this computer's configuration (Config::system)
    pub fn system() -> Resolver {
        Resolver::new(Config::system())
    }
    /// a cache of at most this many answers (0: none)
    pub fn with_cache(self, entries: usize) -> Resolver {
        *self.cache.lock() = Cache::new(entries);
        self
    }
    /// the configuration it was made with
    pub fn config(&self) -> &Config {
        &self.cfg
    }
    /// forgets the cached answers (and what DNSSEC knows of zones)
    pub fn clear_cache(&self) {
        self.cache.lock().clear();
        self.zones.lock().clear();
    }

    /// the records of `name` of type `rtype` (see the top of dns.rs)
    pub fn lookup(&self, name: &str, rtype: u16) -> NetResult<Lookup> {
        if loopback_name(name) {
            return Ok(loopback(name, rtype));
        }
        // a name, or the root as "." (the root's NS and DNSKEY records)
        if wire::labels(name).is_none_or(|l| l.is_empty() && name != ".") {
            return Err(not_found());
        }
        if !plat::policy::net_name_allowed(name) {
            return Err(NetError::new(NetErrorKind::Denied, 0));
        }
        if by_mdns(&self.cfg, name) {
            return self.lookup_mdns(name, rtype);
        }
        let mut nodata = None;
        let mut failed = None;
        for n in candidates(name, &self.cfg) {
            // a search domain may make it a name under .local: that one by mDNS too
            let got = if by_mdns(&self.cfg, &n) {
                match self.lookup_mdns(&n, rtype) {
                    Ok(l) => Ok(Got::Found(l)),
                    Err(e) if e.kind == NetErrorKind::NotFound => Ok(Got::NoName),
                    Err(e) => Err(e),
                }
            } else {
                self.ask(&n, rtype)
            };
            match got {
                Ok(Got::Found(l)) if !l.records.is_empty() => return Ok(l),
                Ok(Got::Found(l)) => {
                    nodata.get_or_insert(l);
                }
                Ok(Got::NoName) => {}
                Err(e) if e.kind == NetErrorKind::TimedOut => return nodata.ok_or(e),
                Err(e) => failed = Some(e),
            }
        }
        nodata.ok_or_else(|| failed.unwrap_or_else(not_found))
    }

    /// the addresses of a host (as dns::resolve_with: numbers, localhost, the hosts file, the
    /// app's permissions), A and AAAA through this resolver and its cache
    pub fn resolve(&self, host: &str, port: u16) -> NetResult<Vec<SocketAddr>> {
        let h = host.trim_start_matches('[').trim_end_matches(']');
        if let Some((ip, scope)) = plat::net::ip_scope_parse(h) {
            return Ok(vec![SocketAddr::with_scope(ip, port, scope)]);
        }
        if loopback_name(h) {
            let addrs = vec![SocketAddr::new(IpAddr::LOCALHOST_V4, port), SocketAddr::new(IpAddr::LOCALHOST_V6, port)];
            plat::policy::net_resolved(h, &addrs); // a rule for the name covers them
            return Ok(addrs);
        }
        if h.is_empty() || h.len() > 253 || !h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_') {
            return Err(not_found());
        }
        // the app's permissions: only names of its net.connect rules are looked up
        if !plat::policy::net_name_allowed(h) {
            return Err(NetError::new(NetErrorKind::Denied, 0));
        }
        let mut ips = hosts_lookup(&self.cfg.hosts, h);
        if ips.is_empty() && by_mdns(&self.cfg, h) {
            // .local: mDNS alone (as nss-mdns's mdns4_minimal [NOTFOUND=return]), link-local
            // addresses with the scope of the interface they came by
            let addrs: Vec<SocketAddr> = crate::mdns::resolve(h, self.mdns_ms())?.into_iter().map(|a| SocketAddr::with_scope(a.ip, port, a.scope)).collect();
            plat::policy::net_resolved(h, &addrs);
            return Ok(addrs);
        }
        if ips.is_empty() {
            let mut failed = None;
            'names: for n in candidates(h, &self.cfg) {
                // a search domain may make it a name under .local: that one by mDNS, its
                // link-local addresses with their scope, connections by the asked name's rules
                if by_mdns(&self.cfg, &n) {
                    match crate::mdns::resolve(&n, self.mdns_ms()) {
                        Ok(v) => {
                            let addrs: Vec<SocketAddr> = v.into_iter().map(|a| SocketAddr::with_scope(a.ip, port, a.scope)).collect();
                            plat::policy::net_resolved(h, &addrs);
                            return Ok(addrs);
                        }
                        Err(e) if e.kind == NetErrorKind::NotFound => {}
                        Err(e) => failed = Some(e),
                    }
                    continue;
                }
                for t in [TYPE_A, TYPE_AAAA] {
                    match self.ask(&n, t) {
                        Ok(Got::Found(l)) => ips.extend(l.records.iter().filter_map(|r| match &r.data {
                            RData::A(a) => Some(IpAddr::V4(a.0)),
                            RData::Aaaa(a) => Some(IpAddr::V6(a.0)),
                            _ => None,
                        })),
                        Ok(Got::NoName) => {}
                        Err(e) if e.kind == NetErrorKind::TimedOut && ips.is_empty() => return Err(e),
                        Err(e) => failed = Some(e),
                    }
                }
                if !ips.is_empty() {
                    break 'names;
                }
            }
            if ips.is_empty() {
                return Err(failed.unwrap_or_else(not_found));
            }
        }
        ips.sort_by_key(|ip| matches!(ip, IpAddr::V6(_)));
        let addrs: Vec<SocketAddr> = ips.into_iter().map(|ip| SocketAddr::new(ip, port)).collect();
        plat::policy::net_resolved(h, &addrs); // connections to them follow the name's rules
        Ok(addrs)
    }

    /// how long mDNS is waited for: the configuration's timeout, else 1.5 s
    fn mdns_ms(&self) -> u32 {
        if self.cfg.timeout_ms == 0 { 1500 } else { self.cfg.timeout_ms }
    }

    /// a name under .local by mDNS: its records of the type, its CNAMEs followed within .local
    /// (Lookup::aliases); none (NODATA) when the name answered without the type (an NSEC);
    /// NotFound when nothing answered.  Not DNSSEC's (Insecure when validation is on: .local is
    /// not signed)
    fn lookup_mdns(&self, name: &str, rtype: u16) -> NetResult<Lookup> {
        let c = crate::mdns::chain(name, &[rtype], self.mdns_ms())?;
        let mut records: Vec<Rr> = Vec::new();
        for h in c.records {
            if !records.contains(&h.rr) {
                records.push(h.rr);
            }
        }
        let security = if self.cfg.dnssec.is_some() { Security::Insecure } else { Security::Unchecked };
        Ok(Lookup { name: c.name, aliases: c.aliases, records, ttl: c.ttl, security })
    }

    /// one name and type: from the cache, or from the servers (and then into the cache)
    fn ask(&self, name: &str, rtype: u16) -> NetResult<Got> {
        let now = plat::time_us();
        if let Some(c) = self.cache.lock().get(name, rtype, now) {
            return Ok(match c {
                Cached::Found(l) => Got::Found(l),
                Cached::NoName => Got::NoName,
                Cached::Bogus => return Err(bogus()),
            });
        }
        let answer = self.ask_raw(name, rtype)?;
        let reply = match &self.cfg.dnssec {
            Some(d) => {
                let mut work = Work::new(d);
                match self.validate(name, rtype, answer, &mut work) {
                    Ok(r) => r,
                    Err(e) => {
                        self.cache.lock().put(name, rtype, Cached::Bogus, BOGUS_TTL, plat::time_us());
                        return Err(e);
                    }
                }
            }
            None => answer.reply,
        };
        let now = plat::time_us();
        Ok(match reply {
            Reply::Found(l) => {
                self.cache.lock().put(name, rtype, Cached::Found(l.clone()), l.ttl, now);
                Got::Found(l)
            }
            Reply::NoName(ttl) => {
                self.cache.lock().put(name, rtype, Cached::NoName, ttl.unwrap_or(0), now);
                Got::NoName
            }
            _ => return Err(NetError::new(NetErrorKind::Other, 0)),
        })
    }

    /// one name and type from the servers, with DO and CD when DNSSEC is on: the answer and its
    /// message, NOERROR or NXDOMAIN (anything else is an error)
    pub(super) fn ask_raw(&self, name: &str, rtype: u16) -> NetResult<Answer> {
        if self.secure.is_empty() { self.ask_plain(name, rtype) } else { self.ask_secure(name, rtype) }
    }

    /// over the plain name servers: UDP, TCP when truncated, without EDNS after a FORMERR
    fn ask_plain(&self, name: &str, rtype: u16) -> NetResult<Answer> {
        if self.cfg.nameservers.is_empty() {
            return Err(NetError::new(NetErrorKind::Other, 0));
        }
        let ms = timeout(&self.cfg);
        let mut edns = true;
        let dnssec = self.cfg.dnssec.is_some();
        let mut q = make_query(random_id(), name, rtype, true, false, dnssec).ok_or_else(not_found)?;
        let mut failed = false;
        for _round in 0..attempts(&self.cfg) {
            for server in &self.cfg.nameservers {
                let mut r = udp_exchange(server, &q, ms);
                if r.as_ref().is_some_and(|a| a.reply == Reply::NoEdns) && edns {
                    edns = false;
                    q = make_query(random_id(), name, rtype, false, false, dnssec).ok_or_else(not_found)?;
                    r = udp_exchange(server, &q, ms);
                }
                if r.as_ref().is_some_and(|a| a.reply == Reply::Truncated) {
                    r = tcp_exchange(server, &q, ms);
                }
                match r {
                    Some(a) if matches!(a.reply, Reply::Found(_) | Reply::NoName(_)) => return Ok(a),
                    Some(Answer { reply: Reply::Failed(_), .. }) => failed = true,
                    _ => {}
                }
            }
        }
        Err(NetError::new(if failed { NetErrorKind::Other } else { NetErrorKind::TimedOut }, 0))
    }

    /// over the encrypted servers only
    fn ask_secure(&self, name: &str, rtype: u16) -> NetResult<Answer> {
        let mut failed = false;
        let mut last = NetErrorKind::TimedOut;
        for _round in 0..attempts(&self.cfg) {
            for up in &self.secure {
                match up.ask(name, rtype, self.cfg.dnssec.is_some()) {
                    Ok(a) if matches!(a.reply, Reply::Found(_) | Reply::NoName(_)) => return Ok(a),
                    // an authenticated server's answer that does not count (an HTTP status other
                    // than 200, a malformed message): it failed, it did not stay silent
                    Ok(_) => failed = true,
                    Err(e) => last = e.kind,
                }
            }
        }
        Err(NetError::new(if failed { NetErrorKind::Other } else { last }, 0))
    }
}

pub(super) fn timeout(cfg: &Config) -> u32 {
    if cfg.timeout_ms == 0 { TIMEOUT_MS } else { cfg.timeout_ms }
}

fn attempts(cfg: &Config) -> u32 {
    if cfg.attempts == 0 { ATTEMPTS } else { cfg.attempts }
}

/// localhost and the names below it: loopback addresses, no other records (RFC 6761 6.3)
fn loopback(name: &str, rtype: u16) -> Lookup {
    let n = String::from(name.trim_end_matches('.'));
    let records = match rtype {
        TYPE_A => vec![Rr::new(&n, 0, RData::A(netpkt::Ipv4([127, 0, 0, 1])))],
        TYPE_AAAA => {
            let mut one = [0u8; 16];
            one[15] = 1;
            vec![Rr::new(&n, 0, RData::Aaaa(netpkt::Ipv6(one)))]
        }
        _ => Vec::new(),
    };
    Lookup { name: n, aliases: Vec::new(), records, ttl: 0, security: Security::Unchecked }
}

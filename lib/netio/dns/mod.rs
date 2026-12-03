// dns -- host names to addresses, and the records of any type
//
//   resolve(host, port) -> NetResult<Vec<SocketAddr>>   numeric addresses, "localhost" and
//                     names under .localhost, with a final dot as well (the loopback addresses,
//                     RFC 6761) directly, on every system; Windows, macOS, iOS and Android: the
//                     system resolver (plat::net::resolve, getaddrinfo on Apple: VPNs with name
//                     servers of their own, .local over mDNS, iOS's profiles and the app
//                     sandbox, none of which /etc/resolv.conf shows; on Android Bionic's, which
//                     asks netd: private DNS, VPNs, the app's network); Linux: /etc/hosts, then
//                     names under .local by mDNS (crate::mdns, as nss-mdns's mdns4_minimal:
//                     not found there is not found), the others by the name servers of
//                     /etc/resolv.conf (search domains, ndots)
//   resolve_with(host, port, &Config)   the same with a given configuration (tests, a server
//                                       of one's own, encrypted servers)
//   lookup(name, rtype) -> NetResult<Lookup>   the records of one type (netpkt::dns::TYPE_MX,
//                     TXT, SRV, CAA, TLSA, HTTPS, ...) from this computer's name servers
//                     (Config::system; search domains as for resolve)
//   Resolver::new(Config) / Resolver::system()   lookups with a cache: lookup(name, rtype),
//                     resolve(host, port), with_cache(entries), clear_cache()
//   Lookup { name, aliases, records, ttl, security }   the records (netpkt::dns::Rr) of the
//                     asked type, of the name the CNAME chain led to (aliases: the names before
//                     it); security: what DNSSEC says (Secure, Insecure; Unchecked when it is off)
//   Config::system()                    /etc/hosts + /etc/resolv.conf; Windows: the hosts file
//                                       of %SystemRoot% and the DNS servers of the adapters
//                                       (plat::net::dns_servers); Android: no name servers
//                                       (there is no /etc/resolv.conf, netd keeps them) and no
//                                       hosts: resolve_with answers numbers and localhost only
//   Config { secure: [Server::tls(addr, "dns.example"), Server::https(url)?], .. }   DNS over
//                     TLS (RFC 7858) and over HTTPS (RFC 8484); Server::Tls / Server::Https
//                     with a tls::ClientConfig of one's own (a private CA, a pinned key)
//   read_reply(answer, query) -> Reply   what an answer to one of these queries says (the
//                     checks below), for a transport of the caller's
//   Config { dnssec: Some(Dnssec::root()), .. }   DNSSEC validation (off by default): the root's
//                     keys as anchors, or others (Dnssec::none().anchor(zone, ds)); RSA/SHA-1
//                     with .sha1(true); a bogus answer is NetErrorKind::Other with code BOGUS
//
// Name servers on IPv6 link-local addresses carry their zone into the socket address
// (sin6_scope_id): "nameserver fe80::1%eth0" (the interface by name or by number, "%2";
// plat::net::ip_scope_parse), the adapter's index on Windows.  A server whose zone names no
// interface of this computer is left out.
//
// Queries of this resolver (resolve on Linux, resolve_with, lookup and Resolver everywhere; the
// system resolver of Windows, macOS, iOS and Android checks its answers in its own way): one
// question with recursion desired and EDNS(0) offering 1232 bytes over UDP (the DNS flag day
// 2020); a server that answers FORMERR without EDNS is asked again without it (RFC 6891 7);
// timeout_ms per server and attempt (2 s; resolv.conf "options timeout:" in seconds), attempts
// rounds over the servers (2; "attempts:"); over TCP when the answer is truncated.  Over UDP an
// answer counts only from the server asked, with the query's id, as a response (QR) to a
// standard query; any answer must carry the query's question (an NXDOMAIN too; only a FORMERR
// without EDNS to a query with EDNS may leave it out, and the query goes again without EDNS),
// and only records
// of the asked name count, or of the name its CNAME chain in the answer leads to (at most 8
// steps): records for other names, of other classes and the authority and additional sections
// are not taken (but an SOA there for the TTL of a negative answer), names compared label by
// label, ASCII case ignored.  Over UDP an answer that does not fit is ignored and the wait goes
// on.  A malformed message (netpkt::dns::Message::parse) does not count.
//
// Results: records of the type (Ok), none because the name has none of the type (NODATA: Ok,
// records empty), no such name (NXDOMAIN: NetErrorKind::NotFound), the servers failed or refused
// (SERVFAIL, REFUSED, ...: Other), none answered (TimedOut; the names of the search list are not
// asked then), no server configured (Other).  The search list: a name with fewer than ndots dots
// and no final dot is tried with each search domain first; the next name is asked after NXDOMAIN
// and NODATA, the first NODATA comes back when no name has records.  IPv4 addresses come first
// in resolve (the system resolver keeps its own order, RFC 6724's, and a link-local address's
// zone).
//
// The cache (Resolver; not resolve, resolve_with and lookup, which leave caching to the system's
// resolver): per name and type, the answers this resolver took (never another record of a
// message), as long as their lowest TTL says (at most a day; a TTL over 2^31 - 1 counts as 0,
// RFC 2181 8), negative answers by their SOA (the lower of its TTL and MINIMUM, RFC 2308 5; at
// most an hour; without an SOA none); at most `entries` (1000), the one that expires first
// goes when it is full.  A cached answer comes back with the TTLs counted down.
//
// Encrypted servers (Config::secure): when there are any, only they are asked -- no fallback to
// the plain name servers; queries are padded to a multiple of 128 bytes (RFC 8467 4.1).  TLS:
// port 853 by the caller's address, the certificate checked for the server's name (the strict
// profile of RFC 8310: the system's CAs unless the ClientConfig says else), the connection kept
// for the next query (a new one when the server closed it).  HTTPS: POST of the query with id 0
// (RFC 8484 4.1) as application/dns-message, an answer counts with status 200 and that type;
// the URL's host by dns::resolve, or the server's addrs (the certificate still checked for the
// URL's host); connections kept (Client's Pool).
//
// Names under .local (by their labels) are Multicast DNS's (RFC 6762 3): lookup, a Resolver and,
// on Linux, resolve (JFLib's own resolver; elsewhere resolve is the system's, which treats .local
// by its own rules) ask them by mDNS (crate::mdns: one-shot queries, the configuration's timeout
// or 1.5 s) and never send them to the name servers, unless Config::local_unicast says the
// network uses .local in its unicast DNS, or the app has no net.mdns query (then they go to the
// name servers as before, and no multicast is sent); so is a name a search domain puts under
// .local ("printer" with search local).  A CNAME is followed within .local (Lookup::aliases), a name that answers without
// the type (an NSEC, RFC 6762 6.1) is NODATA.  Not on iOS and Android, where raw multicast is not
// the app's (crate::mdns).  Lookup::security is Insecure for them with DNSSEC on (.local is not
// signed).
//
// DNSSEC (Config::dnssec; validate.rs, netpkt::dnssec): queries carry DO and CD (RFC 4035
// 4.9.2: the server's validation off, this side checks), so the server must pass signatures
// through (systemd-resolved, Unbound, the public resolvers do).  Every RRset an answer is made
// of is checked against the keys of the zone that signed it, and those keys up to an anchor:
// each zone's DNSKEY RRset must be signed by a key a DS of its parent names (or an anchor), each
// DS RRset by the parent's keys.  The DNSKEY and DS records are asked for as needed and what they
// showed is kept per zone (500 zones, their TTL, at most a day).  NXDOMAIN and NODATA need their
// NSEC or NSEC3 proof (RFC 4035 5.4, RFC 5155 8; empty non-terminals, wildcards, RFC 9824's
// compact answers, which come back as NXDOMAIN), a wildcard's answer the proof that the name
// itself is not there, a DNAME's CNAME may be unsigned.  Unsigned data is checked from the
// anchor down, one DS query per label, until a delegation turns out unsigned.  A secure answer is
// kept no longer than its signatures hold (RFC 4035 5.3.3).  Secure: all of
// it verified.  Insecure: part of it lies below a delegation without DS (by NSEC, NSEC3 or
// opt-out), below DS records of no supported algorithm or digest, or is denied by NSEC3 with more
// than 50 iterations (RFC 9276), or no anchor is above it.  Anything else is bogus: refused, and
// kept 30 s so it is not checked again at once.  Algorithms: RSA/SHA-256, RSA/SHA-512, ECDSA
// P-256 and P-384, Ed25519, Ed448; RSA/SHA-1 (5, 7) counts as unsupported (RFC 9905) unless
// Dnssec::sha1 says else; DS digests SHA-1, SHA-256, SHA-384 (a SHA-1 one is ignored beside
// the others, RFC 4509 3).  Signatures hold from their inception to their expiration with a
// tenth of that span as skew (one hour to a day).  One lookup may cost 48 queries and 64
// signatures at most (KeyTrap, CVE-2023-50387); beyond that it is bogus.  The anchors of
// Dnssec::root are the root zone's KSK-2017 and KSK-2024 (no RFC 5011 tracking: a later
// rollover needs new ones).
//
// The app's permissions: a name its net.connect rules do not cover fails with
// NetErrorKind::Denied before any query; the addresses of a covered name are registered
// (plat::policy::net_resolved), so connections to them follow that name's ports.  Names under
// .localhost need no rule, since nothing is asked for them, but their loopback addresses are
// registered too: a rule for app.localhost:8080 covers them.  An encrypted server is a
// connection like any other: its address and port (853), or the DoH URL's host, need a rule.

mod cache;
mod resolver;
mod secure;
mod validate;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use plat::net::{IpAddr, NetError, NetErrorKind, NetResult, SocketAddr};

pub use resolver::{read_reply, Reply, Resolver};
pub use netpkt::dnssec::Policy;
pub use secure::Server;

const TYPE_A: u16 = 1;
const TYPE_AAAA: u16 = 28;

#[derive(Clone, Debug, Default)]
pub struct Config {
    /// the text of a hosts file
    pub hosts: String,
    pub nameservers: Vec<SocketAddr>,
    pub search: Vec<String>,
    /// names with at least this many dots are tried as they are first
    pub ndots: usize,
    /// encrypted name servers: when there are any, `nameservers` is not asked
    pub secure: Vec<Server>,
    /// how long one server is waited for in each attempt (0: 2000)
    pub timeout_ms: u32,
    /// rounds over the servers (0: 2)
    pub attempts: u32,
    /// DNSSEC validation (None: off): answers checked against these trust anchors, the bogus
    /// ones refused (NetErrorKind::Other, code BOGUS), Lookup::security for the rest
    pub dnssec: Option<Dnssec>,
    /// names under .local go to the name servers like any other (a network that uses .local
    /// in its unicast DNS); false (the default): they are asked by mDNS (crate::mdns, RFC 6762
    /// 3) and never sent to the name servers (not on iOS and Android, see mdns; nor for an app
    /// without net.mdns query, whose .local names go to the name servers)
    pub local_unicast: bool,
}

/// whether a name is under .local (by its labels: "x\.local" is one label)
pub(crate) fn is_local(name: &str) -> bool {
    netpkt::dns::labels(name.trim_end_matches('.')).is_some_and(|l| l.len() >= 2 && l.last().is_some_and(|x| x.eq_ignore_ascii_case(b"local")))
}

/// whether a resolver with this configuration asks mDNS for a name: a name under .local, unless
/// the configuration sends those to the name servers or the app (where it is called: a plugin's
/// scope too) has no net.mdns query -- then it goes to the name servers as it did before mDNS
pub(crate) fn by_mdns(cfg: &Config, name: &str) -> bool {
    !cfg.local_unicast && !cfg!(any(target_os = "ios", target_os = "android")) && is_local(name) && plat::policy::net_mdns_allowed(plat::policy::MDNS_QUERY)
}

/// NetError::code of an answer DNSSEC refuses (bogus): Extended DNS Error 6, "DNSSEC Bogus"
/// (RFC 8914), negated so that it is no operating system's error code
pub const BOGUS: i32 = -6;

/// what DNSSEC says of a Lookup
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Security {
    /// not checked: DNSSEC validation is off (Config::dnssec), or the name is localhost
    Unchecked,
    /// every record of the answer (the CNAME chain too, or the proof that there is none)
    /// verified up to a trust anchor
    Secure,
    /// part of the answer is provably unsigned: below a delegation without DS, DS records of
    /// unsupported algorithms or digests only, NSEC3 opt-out or too many iterations
    Insecure,
}

/// DNSSEC validation's settings (Config::dnssec)
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Dnssec {
    /// where the chain of trust starts: DS records of these zones' keys ("." the root)
    pub anchors: Vec<(String, netpkt::dns::Ds)>,
    /// the algorithms that count (RSA/SHA-1 not, RFC 9905; Policy::sha1 turns it on)
    pub policy: netpkt::dnssec::Policy,
}

impl Dnssec {
    /// the root zone's key signing keys as anchors: KSK-2017 (20326) and KSK-2024 (38696), as
    /// IANA publishes them (root-anchors.xml); RFC 9905's policy
    pub fn root() -> Dnssec {
        let ds = |key_tag: u16, digest: &str| netpkt::dns::Ds { key_tag, algorithm: 8, digest_type: 2, digest: crypto::unhex(digest).unwrap_or_default() };
        Dnssec {
            anchors: alloc::vec![
                (String::from("."), ds(20326, "e06d44b80b8f1d39a95c0b0d7c65d08458e880409bbc683457104237c7f8ec8d")),
                (String::from("."), ds(38696, "683d2d0acb8c9b712a1948b27f741219298d0a450d612c483af444a4c0fb2b16")),
            ],
            policy: netpkt::dnssec::Policy::new(),
        }
    }

    /// no anchors: only those added with `anchor` (a zone of one's own, a test)
    pub fn none() -> Dnssec {
        Dnssec { anchors: Vec::new(), policy: netpkt::dnssec::Policy::new() }
    }

    /// one more trust anchor: a DS record of the zone's key
    pub fn anchor(mut self, zone: &str, ds: netpkt::dns::Ds) -> Dnssec {
        self.anchors.push((String::from(zone), ds));
        self
    }

    /// RSA/SHA-1 (algorithms 5 and 7) counts as supported (RFC 9905: operators treat it as not)
    pub fn sha1(mut self, on: bool) -> Dnssec {
        self.policy.sha1 = on;
        self
    }
}

impl Config {
    /// /etc/hosts and /etc/resolv.conf of this machine
    pub fn system() -> Config {
        let read = |p: &str| plat::read_file(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        if cfg!(windows) {
            let mut c = Config { ndots: 1, ..Config::default() };
            c.nameservers = plat::net::dns_servers().into_iter().take(3).collect();
            if c.nameservers.is_empty() {
                c.nameservers.push(SocketAddr::new(IpAddr::LOCALHOST_V4, 53));
            }
            let root = plat::env("SystemRoot").unwrap_or_else(|| String::from("C:\\Windows"));
            c.hosts = read(&format!("{}\\System32\\drivers\\etc\\hosts", root));
            return c;
        }
        if cfg!(target_os = "android") {
            return Config { ndots: 1, ..Config::default() };
        }
        let mut c = Config::from_resolv_conf(&read("/etc/resolv.conf"));
        c.hosts = read("/etc/hosts");
        c
    }

    pub fn from_resolv_conf(text: &str) -> Config {
        let mut c = Config { ndots: 1, ..Config::default() };
        for line in text.lines() {
            let line = line.split(['#', ';']).next().unwrap_or("");
            let mut w = line.split_whitespace();
            match w.next() {
                Some("nameserver") => {
                    // a link-local server with its zone (fe80::1%eth0, fe80::1%2)
                    if let Some((ip, scope)) = w.next().and_then(plat::net::ip_scope_parse) {
                        if c.nameservers.len() < 3 {
                            c.nameservers.push(SocketAddr::with_scope(ip, 53, scope));
                        }
                    }
                }
                Some("search") | Some("domain") => c.search = w.map(|d| String::from(d.trim_end_matches('.'))).filter(|d| !d.is_empty()).collect(),
                Some("options") => {
                    for o in w {
                        if let Some(n) = o.strip_prefix("ndots:").and_then(|n| n.parse().ok()) {
                            c.ndots = n;
                        }
                        // glibc's limits: timeout up to 30 s, attempts up to 5
                        if let Some(n) = o.strip_prefix("timeout:").and_then(|n| n.parse::<u32>().ok()) {
                            c.timeout_ms = n.clamp(1, 30) * 1000;
                        }
                        if let Some(n) = o.strip_prefix("attempts:").and_then(|n| n.parse::<u32>().ok()) {
                            c.attempts = n.clamp(1, 5);
                        }
                    }
                }
                _ => {}
            }
        }
        if c.nameservers.is_empty() {
            c.nameservers.push(SocketAddr::new(IpAddr::LOCALHOST_V4, 53));
        }
        c
    }
}

/// the records a lookup found
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lookup {
    /// the name the records belong to: the asked one, or where its CNAME chain led
    pub name: String,
    /// the names of the CNAME chain before `name`, the asked one first (empty without a chain)
    pub aliases: Vec<String>,
    /// the records of the asked type (none: the name has none of it)
    pub records: Vec<netpkt::dns::Rr>,
    /// how many seconds the answer may be kept (the lowest TTL, of the chain too)
    pub ttl: u32,
    /// what DNSSEC says of the answer (Unchecked when validation is off)
    pub security: Security,
}

/// the addresses of a hosts file's lines for `name` (names compare case-insensitively)
pub fn hosts_lookup(hosts: &str, name: &str) -> Vec<IpAddr> {
    let name = name.trim_end_matches('.');
    let mut out = Vec::new();
    for line in hosts.lines() {
        let line = line.split('#').next().unwrap_or("");
        let mut w = line.split_whitespace();
        let Some(ip) = w.next().and_then(|a| IpAddr::parse(a.split('%').next().unwrap_or(a))) else { continue };
        if w.any(|n| n.trim_end_matches('.').eq_ignore_ascii_case(name)) && !out.contains(&ip) {
            out.push(ip);
        }
    }
    out
}

/// a query for one name and type (no EDNS: the plain form of RFC 1035)
pub fn query(id: u16, name: &str, qtype: u16) -> Option<Vec<u8>> {
    let mut q = Vec::with_capacity(32 + name.len());
    q.extend_from_slice(&id.to_be_bytes());
    q.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]); // recursion desired, one question
    for label in name.trim_end_matches('.').split('.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    if q.len() > 12 + 255 {
        return None;
    }
    q.extend_from_slice(&qtype.to_be_bytes());
    q.extend_from_slice(&[0, 1]);
    Some(q)
}

/// what an answer says (parse_answer: addresses only)
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Answer {
    /// the addresses of the asked type (maybe none: the name exists without them)
    Found(Vec<IpAddr>),
    /// the name does not exist
    NoName,
    /// too large for UDP: ask over TCP
    Truncated,
    /// a server failure or an answer that does not fit the question
    Bad,
}

/// the A or AAAA records of an answer to `q` (a query of `query`), with the checks of
/// read_reply
pub fn parse_answer(m: &[u8], q: &[u8], qtype: u16) -> Answer {
    match read_reply(m, q) {
        Reply::Found(l) => Answer::Found(
            l.records
                .iter()
                .filter(|r| r.rtype == qtype)
                .filter_map(|r| match &r.data {
                    netpkt::dns::RData::A(a) => Some(IpAddr::V4(a.0)),
                    netpkt::dns::RData::Aaaa(a) => Some(IpAddr::V6(a.0)),
                    _ => None,
                })
                .collect(),
        ),
        Reply::NoName(_) => Answer::NoName,
        Reply::Truncated => Answer::Truncated,
        _ => Answer::Bad,
    }
}

fn not_found() -> NetError {
    NetError::new(NetErrorKind::NotFound, 0)
}

/// "localhost" and the names under .localhost (RFC 6761 6.3), the absolute form (app.localhost.)
/// too, as the rules compare names
fn loopback_name(h: &str) -> bool {
    // by its labels: "x\.localhost" is one label, no name under localhost
    netpkt::dns::labels(h).is_some_and(|l| l.last().is_some_and(|x| x.eq_ignore_ascii_case(b"localhost")))
}

/// a name without its final dot when that dot is the root's, and whether there was one ("a\."
/// ends in an escaped dot, part of its label)
pub(crate) fn strip_root(h: &str) -> (&str, bool) {
    let b = h.as_bytes();
    if b.last() != Some(&b'.') {
        return (h, false);
    }
    let escapes = b[..b.len() - 1].iter().rev().take_while(|&&c| c == b'\\').count();
    if escapes % 2 == 1 { (h, false) } else { (&h[..h.len() - 1], true) }
}

/// the names to try for `h`: as given first when it has enough dots (or ends with a dot), then
/// with the search domains
fn candidates(h: &str, cfg: &Config) -> Vec<String> {
    let (bare, absolute) = strip_root(h);
    let mut names: Vec<String> = Vec::new();
    let dots = h.matches('.').count();
    if absolute || dots >= cfg.ndots {
        names.push(String::from(bare));
    }
    if !absolute {
        names.extend(cfg.search.iter().map(|d| format!("{}.{}", h, d)));
        if dots < cfg.ndots {
            names.push(String::from(h));
        }
    }
    names
}

pub fn resolve_with(host: &str, port: u16, cfg: &Config) -> NetResult<Vec<SocketAddr>> {
    Resolver::new(cfg.clone()).with_cache(0).resolve(host, port)
}

/// the records of `name` of one type (see the top of this file)
pub fn lookup(name: &str, rtype: u16) -> NetResult<Lookup> {
    Resolver::system().with_cache(0).lookup(name, rtype)
}

/// the addresses of a host (see the top of this file)
pub fn resolve(host: &str, port: u16) -> NetResult<Vec<SocketAddr>> {
    if cfg!(any(windows, target_vendor = "apple", target_os = "android")) {
        return plat::net::resolve(host, port);
    }
    // numbers and localhost need no system files (an app's rules may not grant them)
    let h = host.trim_start_matches('[').trim_end_matches(']');
    if plat::net::ip_scope_parse(h).is_some() || loopback_name(h) {
        return resolve_with(host, port, &Config::default());
    }
    resolve_with(host, port, &Config::system())
}

// dns -- the Domain Name System message format (RFC 1035; AAAA RFC 3596; negative answers
// RFC 2308; EDNS(0) RFC 6891; SRV RFC 2782; DNAME RFC 6672; the DNSSEC records RFC 4034 and
// 5155; SSHFP RFC 4255; TLSA RFC 6698; CDS/CDNSKEY RFC 7344; SVCB/HTTPS RFC 9460; CAA RFC 8659)
//
//   Header { id, qr, opcode, aa, tc, rd, ra, ad, cd, rcode }   flags() / from_flags(id, f)
//   Question { name, qtype, qclass }
//   Rr { name, rtype, class, ttl, data: RData }      Rr::new(name, ttl, data)
//   RData            A, Aaaa, Ns, Cname, Ptr, Mx { pref, host }, Soa(Soa), Txt(strings),
//                    Srv { priority, weight, port, target }, Dname, Caa { flags, tag, value },
//                    Tlsa { usage, selector, matching, data }, Sshfp, Ds / Cds (Ds),
//                    Dnskey / Cdnskey (Dnskey: key_tag()), Rrsig, Nsec { next, types },
//                    Nsec3, Nsec3Param, Svcb / Https (Svcb: param, alpn, port, hints, ech),
//                    Other(bytes); rtype() / text() (zone-file form, as dig prints it)
//   Edns { udp_size, ext_rcode, version, dnssec_ok, options }   the OPT record: Message::edns()
//                    (several or a malformed one: an error) / set_edns / rcode() (all 12 bits);
//                    ede() an Extended DNS Error (RFC 8914)
//
// Names inside the data of the newer types are written without compression (RFC 3597 4) and
// read only without it, but for SRV, whose target may come compressed (RFC 3597 4), and NSEC,
// whose next name Multicast DNS may compress (RFC 6762 18.14).  A record
// whose data does not fit its type is refused (DnsErr::BadRecord): an SVCB/HTTPS record in
// service mode with keys out of order, a mandatory key it lacks, or a known key's value of the
// wrong form (RFC 9460 2.2, 8); a CAA tag that is empty or not letters and digits; a type bitmap
// whose windows are out of order or of length 0 or over 32 (RFC 4034 4.1.2).
//   Message { header, questions, answers, authority, additional }
//                    parse(b) (names with compression pointers; loops, forward pointers, more
//                    than 126 pointers and names over 255 bytes are refused) / to_bytes() (names compressed against
//                    earlier ones, RFC 1035 4.1.4) / to_bytes_max(limit) -> (bytes, truncated):
//                    whole records only, TC set when something was left out /
//                    query(id, name, qtype, rd) / reply_to(&query)
//   read_name(msg, off) -> Option<(String, usize)> / write_name(out, name, &mut Compressor)
//   rdata_wire(&Rr): a record's data with its names in full (mDNS compares it, RFC 6762 8.2)
//   name_eq / is_subdomain(name, zone) / parent(name) / reverse_v4(ip) / parse_reverse_v4
//   TYPE_* / CLASS_IN / RCODE_* / OPCODE_QUERY; type_name / type_by_name / rcode_name
//
// Names are text without the final dot ("www.example.com"; the root is ""); a dot or a
// backslash inside a label and bytes outside printable ASCII are written \. \\ \DDD as in
// zone files.  Comparisons ignore ASCII case (RFC 4343).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::addr::{Ipv4, Ipv6};
use crate::{be16, be32, put16};

pub const DNS_HDR: usize = 12;
/// the largest answer over UDP without EDNS (RFC 1035 4.2.1)
pub const UDP_MAX: usize = 512;

pub const TYPE_A: u16 = 1;
pub const TYPE_NS: u16 = 2;
pub const TYPE_CNAME: u16 = 5;
pub const TYPE_SOA: u16 = 6;
pub const TYPE_PTR: u16 = 12;
pub const TYPE_MX: u16 = 15;
pub const TYPE_TXT: u16 = 16;
pub const TYPE_AAAA: u16 = 28;
pub const TYPE_SRV: u16 = 33;
pub const TYPE_NAPTR: u16 = 35;
pub const TYPE_DNAME: u16 = 39;
pub const TYPE_OPT: u16 = 41;
pub const TYPE_DS: u16 = 43;
pub const TYPE_SSHFP: u16 = 44;
pub const TYPE_RRSIG: u16 = 46;
pub const TYPE_NSEC: u16 = 47;
pub const TYPE_DNSKEY: u16 = 48;
pub const TYPE_NSEC3: u16 = 50;
pub const TYPE_NSEC3PARAM: u16 = 51;
pub const TYPE_TLSA: u16 = 52;
pub const TYPE_CDS: u16 = 59;
pub const TYPE_CDNSKEY: u16 = 60;
pub const TYPE_SVCB: u16 = 64;
pub const TYPE_HTTPS: u16 = 65;
pub const TYPE_ANY: u16 = 255;
pub const TYPE_CAA: u16 = 257;
pub const CLASS_IN: u16 = 1;

/// the keys of SVCB / HTTPS parameters (RFC 9460 14.3.2; dohpath RFC 9461, ohttp RFC 9540)
pub const SVC_MANDATORY: u16 = 0;
pub const SVC_ALPN: u16 = 1;
pub const SVC_NO_DEFAULT_ALPN: u16 = 2;
pub const SVC_PORT: u16 = 3;
pub const SVC_IPV4HINT: u16 = 4;
pub const SVC_ECH: u16 = 5;
pub const SVC_IPV6HINT: u16 = 6;
pub const SVC_DOHPATH: u16 = 7;
pub const SVC_OHTTP: u16 = 8;

/// EDNS(0) options (RFC 6891 and the IANA registry)
pub const OPT_NSID: u16 = 3;
pub const OPT_CLIENT_SUBNET: u16 = 8;
pub const OPT_COOKIE: u16 = 10;
pub const OPT_TCP_KEEPALIVE: u16 = 11;
pub const OPT_PADDING: u16 = 12;
pub const OPT_EDE: u16 = 15;

pub const OPCODE_QUERY: u8 = 0;
pub const RCODE_NOERROR: u8 = 0;
pub const RCODE_FORMERR: u8 = 1;
pub const RCODE_SERVFAIL: u8 = 2;
pub const RCODE_NXDOMAIN: u8 = 3;
pub const RCODE_NOTIMP: u8 = 4;
pub const RCODE_REFUSED: u8 = 5;
/// the extended RCODE of an EDNS version the server does not know (Message::rcode, RFC 6891)
pub const RCODE_BADVERS: u16 = 16;

const TYPE_NAMES: &[(u16, &str)] = &[
    (TYPE_A, "A"),
    (TYPE_NS, "NS"),
    (TYPE_CNAME, "CNAME"),
    (TYPE_SOA, "SOA"),
    (TYPE_PTR, "PTR"),
    (TYPE_MX, "MX"),
    (TYPE_TXT, "TXT"),
    (TYPE_AAAA, "AAAA"),
    (TYPE_SRV, "SRV"),
    (TYPE_NAPTR, "NAPTR"),
    (TYPE_DNAME, "DNAME"),
    (TYPE_OPT, "OPT"),
    (TYPE_DS, "DS"),
    (TYPE_SSHFP, "SSHFP"),
    (TYPE_RRSIG, "RRSIG"),
    (TYPE_NSEC, "NSEC"),
    (TYPE_DNSKEY, "DNSKEY"),
    (TYPE_NSEC3, "NSEC3"),
    (TYPE_NSEC3PARAM, "NSEC3PARAM"),
    (TYPE_TLSA, "TLSA"),
    (TYPE_CDS, "CDS"),
    (TYPE_CDNSKEY, "CDNSKEY"),
    (TYPE_SVCB, "SVCB"),
    (TYPE_HTTPS, "HTTPS"),
    (TYPE_ANY, "ANY"),
    (TYPE_CAA, "CAA"),
];

/// "A", "MX", ... ("TYPE99" for others, RFC 3597)
pub fn type_name(t: u16) -> String {
    match TYPE_NAMES.iter().find(|x| x.0 == t) {
        Some(x) => String::from(x.1),
        None => format!("TYPE{}", t),
    }
}

/// the type of a mnemonic ("a", "MX", "TYPE99")
pub fn type_by_name(s: &str) -> Option<u16> {
    let u = s.to_ascii_uppercase();
    if let Some(x) = TYPE_NAMES.iter().find(|x| x.1 == u) {
        return Some(x.0);
    }
    u.strip_prefix("TYPE").filter(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())).and_then(|n| n.parse().ok())
}

/// "NOERROR", "NXDOMAIN", ...
pub fn rcode_name(r: u8) -> &'static str {
    match r {
        RCODE_NOERROR => "NOERROR",
        RCODE_FORMERR => "FORMERR",
        RCODE_SERVFAIL => "SERVFAIL",
        RCODE_NXDOMAIN => "NXDOMAIN",
        RCODE_NOTIMP => "NOTIMP",
        RCODE_REFUSED => "REFUSED",
        _ => "RCODE?",
    }
}

/// why a message could not be read
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DnsErr {
    /// it ends inside a header, a name or a record
    Short,
    /// a label, a pointer or the length of a name is wrong
    BadName,
    /// the data of a record does not fit its type or length
    BadRecord,
}

/// the fixed header
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Header {
    pub id: u16,
    /// a response
    pub qr: bool,
    pub opcode: u8,
    /// authoritative answer
    pub aa: bool,
    /// truncated
    pub tc: bool,
    /// recursion desired
    pub rd: bool,
    /// recursion available
    pub ra: bool,
    /// authentic data (DNSSEC)
    pub ad: bool,
    /// checking disabled (DNSSEC)
    pub cd: bool,
    pub rcode: u8,
}

impl Header {
    /// the 16 flag bits
    pub fn flags(&self) -> u16 {
        (self.qr as u16) << 15
            | ((self.opcode & 15) as u16) << 11
            | (self.aa as u16) << 10
            | (self.tc as u16) << 9
            | (self.rd as u16) << 8
            | (self.ra as u16) << 7
            | (self.ad as u16) << 5
            | (self.cd as u16) << 4
            | (self.rcode & 15) as u16
    }
    pub fn from_flags(id: u16, f: u16) -> Header {
        Header {
            id,
            qr: f & 0x8000 != 0,
            opcode: ((f >> 11) & 15) as u8,
            aa: f & 0x0400 != 0,
            tc: f & 0x0200 != 0,
            rd: f & 0x0100 != 0,
            ra: f & 0x0080 != 0,
            ad: f & 0x0020 != 0,
            cd: f & 0x0010 != 0,
            rcode: (f & 15) as u8,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub name: String,
    pub qtype: u16,
    pub qclass: u16,
}

/// the data of a start of authority record
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Soa {
    /// the primary name server
    pub mname: String,
    /// the mailbox of the responsible person (the first dot is the @)
    pub rname: String,
    pub serial: u32,
    pub refresh: u32,
    pub retry: u32,
    pub expire: u32,
    /// the TTL of negative answers (RFC 2308)
    pub minimum: u32,
}

/// the data of a resource record
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RData {
    A(Ipv4),
    Aaaa(Ipv6),
    Ns(String),
    Cname(String),
    Ptr(String),
    Mx { pref: u16, host: String },
    Soa(Soa),
    /// character strings of up to 255 bytes each
    Txt(Vec<Vec<u8>>),
    /// a service's host and port (RFC 2782)
    Srv { priority: u16, weight: u16, port: u16, target: String },
    /// the names below this one are those below the target (RFC 6672)
    Dname(String),
    /// which CAs may issue certificates for the name (RFC 8659): tag "issue", "issuewild",
    /// "iodef", ...; flag 128 is critical
    Caa { flags: u8, tag: String, value: Vec<u8> },
    /// a certificate or key of a TLS service (DANE, RFC 6698): usage 0-3, selector 0 (the whole
    /// certificate) or 1 (its public key), matching 0 (the data itself), 1 (SHA-256), 2 (SHA-512)
    Tlsa { usage: u8, selector: u8, matching: u8, data: Vec<u8> },
    /// an SSH host key's fingerprint (RFC 4255, 6594, 7479)
    Sshfp { algorithm: u8, fp_type: u8, fingerprint: Vec<u8> },
    Ds(Ds),
    /// a DS the child zone publishes for its parent (RFC 7344)
    Cds(Ds),
    Dnskey(Dnskey),
    /// a DNSKEY the child zone publishes for its parent (RFC 7344)
    Cdnskey(Dnskey),
    Rrsig(Rrsig),
    /// the next name of the zone and the types this one has (RFC 4034 4)
    Nsec { next: String, types: Vec<u16> },
    Nsec3(Nsec3),
    Nsec3Param(Nsec3Param),
    Svcb(Svcb),
    /// SVCB for https (RFC 9460 9)
    Https(Svcb),
    /// any other type, as it was on the wire
    Other(Vec<u8>),
}

/// a delegation signer: the digest of a child zone's key (RFC 4034 5)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ds {
    pub key_tag: u16,
    pub algorithm: u8,
    /// 1 SHA-1, 2 SHA-256, 4 SHA-384
    pub digest_type: u8,
    pub digest: Vec<u8>,
}

/// a zone's public key (RFC 4034 2)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dnskey {
    /// 256: a zone key; 257: a zone key and a secure entry point (a KSK); 128 revoked (RFC 5011)
    pub flags: u16,
    /// always 3; a key with another value does not verify anything (RFC 4034 2.1.2)
    pub protocol: u8,
    pub algorithm: u8,
    pub key: Vec<u8>,
}

impl Dnskey {
    /// the record's data on the wire
    pub fn rdata(&self) -> Vec<u8> {
        let mut d = Vec::with_capacity(4 + self.key.len());
        d.extend_from_slice(&self.flags.to_be_bytes());
        d.push(self.protocol);
        d.push(self.algorithm);
        d.extend_from_slice(&self.key);
        d
    }
    /// the key tag that DS and RRSIG records name (RFC 4034 appendix B; not for algorithm 1)
    pub fn key_tag(&self) -> u16 {
        let mut ac: u32 = 0;
        for (i, &b) in self.rdata().iter().enumerate() {
            ac += if i & 1 == 1 { b as u32 } else { (b as u32) << 8 };
        }
        ac += (ac >> 16) & 0xFFFF;
        (ac & 0xFFFF) as u16
    }
}

/// a signature over the records of one name and type (RFC 4034 3)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rrsig {
    pub type_covered: u16,
    pub algorithm: u8,
    /// the labels of the signed name, a leading "*" not counted
    pub labels: u8,
    pub original_ttl: u32,
    /// seconds since 1970 (serial number arithmetic, RFC 1982)
    pub expiration: u32,
    pub inception: u32,
    pub key_tag: u16,
    /// the zone that signed
    pub signer: String,
    pub signature: Vec<u8>,
}

/// hashed denial of existence (RFC 5155 3)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nsec3 {
    /// 1: SHA-1
    pub hash: u8,
    /// 1: opt-out
    pub flags: u8,
    pub iterations: u16,
    pub salt: Vec<u8>,
    /// the next hashed owner name (raw, not in base32)
    pub next: Vec<u8>,
    pub types: Vec<u16>,
}

/// the NSEC3 parameters of a zone (RFC 5155 4)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nsec3Param {
    pub hash: u8,
    pub flags: u8,
    pub iterations: u16,
    pub salt: Vec<u8>,
}

/// a service binding (RFC 9460): priority 0 is alias mode (another name for the service, its
/// parameters ignored), above that service mode with the parameters (key, value) in the order
/// of their keys
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Svcb {
    pub priority: u16,
    /// "" (the root, "."): the owner name itself in service mode
    pub target: String,
    pub params: Vec<(u16, Vec<u8>)>,
}

impl Svcb {
    /// the value of a parameter
    pub fn param(&self, key: u16) -> Option<&[u8]> {
        self.params.iter().find(|p| p.0 == key).map(|p| p.1.as_slice())
    }
    /// alias mode: the target names the service
    pub fn is_alias(&self) -> bool {
        self.priority == 0
    }
    /// the protocols of "alpn" (empty without)
    pub fn alpn(&self) -> Vec<Vec<u8>> {
        self.param(SVC_ALPN).and_then(alpn_ids).map(|v| v.into_iter().map(|s| s.to_vec()).collect()).unwrap_or_default()
    }
    /// the port of "port" (None: the scheme's own)
    pub fn port(&self) -> Option<u16> {
        self.param(SVC_PORT).filter(|v| v.len() == 2).map(|v| u16::from_be_bytes([v[0], v[1]]))
    }
    /// the addresses of "ipv4hint" (empty without)
    pub fn ipv4_hints(&self) -> Vec<Ipv4> {
        self.param(SVC_IPV4HINT).map(|v| v.chunks_exact(4).map(|c| Ipv4([c[0], c[1], c[2], c[3]])).collect()).unwrap_or_default()
    }
    /// the addresses of "ipv6hint" (empty without)
    pub fn ipv6_hints(&self) -> Vec<Ipv6> {
        self.param(SVC_IPV6HINT).map(|v| v.chunks_exact(16).map(|c| Ipv6(c.try_into().unwrap_or([0; 16]))).collect()).unwrap_or_default()
    }
    /// the ECHConfigList of "ech" (RFC 9849)
    pub fn ech(&self) -> Option<&[u8]> {
        self.param(SVC_ECH)
    }
    /// service mode's rules (RFC 9460 2.2, 8): keys in rising order, each once; the keys
    /// "mandatory" names, in rising order, present and not "mandatory" itself; the known keys'
    /// values of their form
    fn well_formed(&self) -> bool {
        if self.params.windows(2).any(|w| w[0].0 >= w[1].0) {
            return false;
        }
        self.params.iter().all(|(k, v)| match *k {
            SVC_MANDATORY => {
                let keys: Vec<u16> = v.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
                !v.is_empty()
                    && v.len() % 2 == 0
                    && keys.windows(2).all(|w| w[0] < w[1])
                    // the parameters are in rising order (checked above): a search per key, so
                    // a long list in one record costs no more than its length times a logarithm
                    && keys.iter().all(|&m| m != SVC_MANDATORY && self.params.binary_search_by_key(&m, |p| p.0).is_ok())
            }
            SVC_ALPN => !v.is_empty() && alpn_ids(v).is_some(),
            SVC_NO_DEFAULT_ALPN => v.is_empty(),
            SVC_PORT => v.len() == 2,
            SVC_IPV4HINT => !v.is_empty() && v.len() % 4 == 0,
            SVC_IPV6HINT => !v.is_empty() && v.len() % 16 == 0,
            _ => true,
        })
    }
    /// "1 . alpn=\"h3,h2\" ipv4hint=192.0.2.1" (RFC 9460 appendix A)
    pub fn text(&self) -> String {
        let mut t = format!("{} {}", self.priority, name_text(&self.target));
        for (k, v) in &self.params {
            t.push(' ');
            t.push_str(&svc_param_text(*k, v));
        }
        t
    }
}

/// the protocol ids of an "alpn" value: each with its length, none empty
fn alpn_ids(v: &[u8]) -> Option<Vec<&[u8]>> {
    let mut out = Vec::new();
    let mut q = 0;
    while q < v.len() {
        let l = v[q] as usize;
        let id = v.get(q + 1..q + 1 + l)?;
        if l == 0 {
            return None;
        }
        out.push(id);
        q += 1 + l;
    }
    Some(out)
}

fn svc_key_name(k: u16) -> String {
    let s = match k {
        SVC_MANDATORY => "mandatory",
        SVC_ALPN => "alpn",
        SVC_NO_DEFAULT_ALPN => "no-default-alpn",
        SVC_PORT => "port",
        SVC_IPV4HINT => "ipv4hint",
        SVC_ECH => "ech",
        SVC_IPV6HINT => "ipv6hint",
        SVC_DOHPATH => "dohpath",
        SVC_OHTTP => "ohttp",
        _ => return format!("key{}", k),
    };
    String::from(s)
}

/// a character string's inside in zone-file form ("\"" and "\\" escaped, \DDD outside
/// printable ASCII); `comma`: a comma escaped too, as a value list's items need (RFC 9460 A.1)
fn escaped(s: &[u8], comma: bool, t: &mut String) {
    for &c in s {
        match c {
            b',' if comma => t.push_str("\\\\,"),
            b'\\' if comma => t.push_str("\\\\\\\\"),
            b'"' | b'\\' => {
                t.push('\\');
                t.push(c as char);
            }
            0x20..=0x7E => t.push(c as char),
            _ => t.push_str(&format!("\\{:03}", c)),
        }
    }
}

fn svc_param_text(k: u16, v: &[u8]) -> String {
    let name = svc_key_name(k);
    let list = |parts: Vec<String>| parts.join(",");
    match k {
        SVC_MANDATORY if !v.is_empty() && v.len() % 2 == 0 => {
            format!("{}={}", name, list(v.chunks(2).map(|c| svc_key_name(u16::from_be_bytes([c[0], c[1]]))).collect()))
        }
        SVC_ALPN if alpn_ids(v).is_some_and(|ids| !ids.is_empty()) => {
            let mut t = String::from("alpn=\"");
            for (i, id) in alpn_ids(v).unwrap_or_default().iter().enumerate() {
                if i > 0 {
                    t.push(',');
                }
                escaped(id, true, &mut t);
            }
            t.push('"');
            t
        }
        SVC_NO_DEFAULT_ALPN if v.is_empty() => name,
        SVC_PORT if v.len() == 2 => format!("port={}", u16::from_be_bytes([v[0], v[1]])),
        SVC_IPV4HINT if !v.is_empty() && v.len() % 4 == 0 => {
            format!("{}={}", name, list(v.chunks(4).map(|c| format!("{}", Ipv4([c[0], c[1], c[2], c[3]]))).collect()))
        }
        SVC_IPV6HINT if !v.is_empty() && v.len() % 16 == 0 => {
            format!("{}={}", name, list(v.chunks(16).map(|c| format!("{}", Ipv6(c.try_into().unwrap_or([0; 16])))).collect()))
        }
        SVC_ECH => format!("ech={}", crypto::b64::encode(v)),
        _ if v.is_empty() => name,
        _ => {
            let mut t = format!("{}=\"", name);
            escaped(v, false, &mut t);
            t.push('"');
            t
        }
    }
}

/// a name in record data as zone files write it: the root is "."
fn name_text(n: &str) -> &str {
    if n.is_empty() { "." } else { n }
}

/// upper-case hex, "-" for none (as dig writes a salt)
fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return String::from("-");
    }
    let mut t = String::with_capacity(b.len() * 2);
    for c in b {
        t.push_str(&format!("{:02X}", c));
    }
    t
}

/// base32 with the extended hex alphabet, no padding (RFC 4648 7; NSEC3's hashed names)
pub fn base32hex(b: &[u8]) -> String {
    const A: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";
    let mut out = String::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for &x in b {
        acc = (acc << 8) | x as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(A[((acc >> bits) & 31) as usize] as char);
        }
        acc &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(A[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// " A NS SOA" for a type bitmap
fn types_text(types: &[u16]) -> String {
    let mut t = String::new();
    for &ty in types {
        t.push(' ');
        t.push_str(&type_name(ty));
    }
    t
}

/// YYYYMMDDHHmmSS of seconds since 1970 (RRSIG, RFC 4034 3.2)
fn time_text(secs: u32) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    // days to a civil date (H. Hinnant's algorithm)
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{:04}{:02}{:02}{:02}{:02}{:02}", y, m, d, rem / 3600, rem / 60 % 60, rem % 60)
}

impl RData {
    /// the record type of the data (None for Other)
    pub fn rtype(&self) -> Option<u16> {
        Some(match self {
            RData::A(_) => TYPE_A,
            RData::Aaaa(_) => TYPE_AAAA,
            RData::Ns(_) => TYPE_NS,
            RData::Cname(_) => TYPE_CNAME,
            RData::Ptr(_) => TYPE_PTR,
            RData::Mx { .. } => TYPE_MX,
            RData::Soa(_) => TYPE_SOA,
            RData::Txt(_) => TYPE_TXT,
            RData::Srv { .. } => TYPE_SRV,
            RData::Dname(_) => TYPE_DNAME,
            RData::Caa { .. } => TYPE_CAA,
            RData::Tlsa { .. } => TYPE_TLSA,
            RData::Sshfp { .. } => TYPE_SSHFP,
            RData::Ds(_) => TYPE_DS,
            RData::Cds(_) => TYPE_CDS,
            RData::Dnskey(_) => TYPE_DNSKEY,
            RData::Cdnskey(_) => TYPE_CDNSKEY,
            RData::Rrsig(_) => TYPE_RRSIG,
            RData::Nsec { .. } => TYPE_NSEC,
            RData::Nsec3(_) => TYPE_NSEC3,
            RData::Nsec3Param(_) => TYPE_NSEC3PARAM,
            RData::Svcb(_) => TYPE_SVCB,
            RData::Https(_) => TYPE_HTTPS,
            RData::Other(_) => return None,
        })
    }
    /// the data in zone-file form ("10.0.0.1", "10 mail.example.com", "\"text\""; names in the
    /// data without the final dot, the root as "."; keys and signatures in base64, digests in
    /// hex, as dig +nosplit prints them)
    pub fn text(&self) -> String {
        match self {
            RData::A(a) => format!("{}", a),
            RData::Aaaa(a) => format!("{}", a),
            RData::Ns(n) | RData::Cname(n) | RData::Ptr(n) | RData::Dname(n) => String::from(name_text(n)),
            RData::Mx { pref, host } => format!("{} {}", pref, name_text(host)),
            RData::Soa(s) => format!("{} {} {} {} {} {} {}", name_text(&s.mname), name_text(&s.rname), s.serial, s.refresh, s.retry, s.expire, s.minimum),
            RData::Txt(v) => {
                let parts: Vec<String> = v
                    .iter()
                    .map(|s| {
                        let mut t = String::from("\"");
                        escaped(s, false, &mut t);
                        t.push('"');
                        t
                    })
                    .collect();
                parts.join(" ")
            }
            RData::Srv { priority, weight, port, target } => format!("{} {} {} {}", priority, weight, port, name_text(target)),
            RData::Caa { flags, tag, value } => {
                let mut t = format!("{} {} \"", flags, tag);
                escaped(value, false, &mut t);
                t.push('"');
                t
            }
            RData::Tlsa { usage, selector, matching, data } => format!("{} {} {} {}", usage, selector, matching, hex(data)),
            RData::Sshfp { algorithm, fp_type, fingerprint } => format!("{} {} {}", algorithm, fp_type, hex(fingerprint)),
            RData::Ds(d) | RData::Cds(d) => format!("{} {} {} {}", d.key_tag, d.algorithm, d.digest_type, hex(&d.digest)),
            RData::Dnskey(k) | RData::Cdnskey(k) => format!("{} {} {} {}", k.flags, k.protocol, k.algorithm, crypto::b64::encode(&k.key)),
            RData::Rrsig(r) => format!(
                "{} {} {} {} {} {} {} {} {}",
                type_name(r.type_covered),
                r.algorithm,
                r.labels,
                r.original_ttl,
                time_text(r.expiration),
                time_text(r.inception),
                r.key_tag,
                name_text(&r.signer),
                crypto::b64::encode(&r.signature)
            ),
            RData::Nsec { next, types } => format!("{}{}", name_text(next), types_text(types)),
            RData::Nsec3(n) => format!("{} {} {} {} {}{}", n.hash, n.flags, n.iterations, hex(&n.salt), base32hex(&n.next), types_text(&n.types)),
            RData::Nsec3Param(n) => format!("{} {} {} {}", n.hash, n.flags, n.iterations, hex(&n.salt)),
            RData::Svcb(s) | RData::Https(s) => s.text(),
            RData::Other(b) => {
                let mut t = format!("\\# {}", b.len());
                if !b.is_empty() {
                    t.push(' ');
                    for c in b {
                        t.push_str(&format!("{:02x}", c));
                    }
                }
                t
            }
        }
    }
}

/// a resource record
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rr {
    pub name: String,
    pub rtype: u16,
    pub class: u16,
    pub ttl: u32,
    pub data: RData,
}

impl Rr {
    /// a record of class IN; the type follows the data
    pub fn new(name: &str, ttl: u32, data: RData) -> Rr {
        Rr { name: String::from(name), rtype: data.rtype().unwrap_or(0), class: CLASS_IN, ttl, data }
    }
}

/// a whole message
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub header: Header,
    pub questions: Vec<Question>,
    pub answers: Vec<Rr>,
    pub authority: Vec<Rr>,
    pub additional: Vec<Rr>,
}

/// the OPT pseudo-record of EDNS(0) (RFC 6891 6)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edns {
    /// the largest UDP message the sender takes (the record's class; below 512 counts as 512)
    pub udp_size: u16,
    /// the upper eight bits of the RCODE
    pub ext_rcode: u8,
    pub version: u8,
    /// DNSSEC OK: the sender wants DNSSEC records (RFC 3225)
    pub dnssec_ok: bool,
    /// (code, data) of each option, in order
    pub options: Vec<(u16, Vec<u8>)>,
}

impl Edns {
    /// version 0, this UDP size, DO clear, no options
    pub fn new(udp_size: u16) -> Edns {
        Edns { udp_size, ext_rcode: 0, version: 0, dnssec_ok: false, options: Vec::new() }
    }
    /// the data of the first option with this code
    pub fn option(&self, code: u16) -> Option<&[u8]> {
        self.options.iter().find(|o| o.0 == code).map(|o| o.1.as_slice())
    }
    /// an Extended DNS Error (RFC 8914): its INFO-CODE and EXTRA-TEXT
    pub fn ede(&self) -> Option<(u16, String)> {
        let v = self.option(OPT_EDE).filter(|v| v.len() >= 2)?;
        Some((u16::from_be_bytes([v[0], v[1]]), String::from_utf8_lossy(&v[2..]).into_owned()))
    }
    /// the OPT record read (None: not OPT, not at the root, or options that do not fit)
    pub fn from_rr(r: &Rr) -> Option<Edns> {
        if r.rtype != TYPE_OPT || !r.name.is_empty() {
            return None;
        }
        let RData::Other(d) = &r.data else { return None };
        let mut options = Vec::new();
        let mut q = 0;
        while q < d.len() {
            let h = d.get(q..q + 4)?;
            let (code, len) = (u16::from_be_bytes([h[0], h[1]]), u16::from_be_bytes([h[2], h[3]]) as usize);
            options.push((code, d.get(q + 4..q + 4 + len)?.to_vec()));
            q += 4 + len;
        }
        Some(Edns { udp_size: r.class, ext_rcode: (r.ttl >> 24) as u8, version: (r.ttl >> 16) as u8, dnssec_ok: r.ttl & 0x8000 != 0, options })
    }
    /// the OPT record of this (at the root; its class is the UDP size, its TTL the flags)
    pub fn to_rr(&self) -> Rr {
        let mut d = Vec::new();
        for (code, v) in &self.options {
            d.extend_from_slice(&code.to_be_bytes());
            d.extend_from_slice(&(v.len().min(0xFFFF) as u16).to_be_bytes());
            d.extend_from_slice(&v[..v.len().min(0xFFFF)]);
        }
        let ttl = (self.ext_rcode as u32) << 24 | (self.version as u32) << 16 | (self.dnssec_ok as u32) << 15;
        Rr { name: String::new(), rtype: TYPE_OPT, class: self.udp_size, ttl, data: RData::Other(d) }
    }
}

// ---------------------------------------------------------------- names

/// the labels of a name in text form (None: empty label, label over 63 bytes, name over 255
/// bytes on the wire, bad escape)
pub fn labels(name: &str) -> Option<Vec<Vec<u8>>> {
    let b = name.as_bytes();
    let mut out: Vec<Vec<u8>> = Vec::new();
    if b.is_empty() || b == b"." {
        return Some(out);
    }
    let mut cur: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'\\' {
            let d = b.get(i + 1..i + 4);
            match d {
                Some(d) if d.iter().all(|x| x.is_ascii_digit()) => {
                    let v = (d[0] - b'0') as u32 * 100 + (d[1] - b'0') as u32 * 10 + (d[2] - b'0') as u32;
                    if v > 255 {
                        return None;
                    }
                    cur.push(v as u8);
                    i += 4;
                }
                _ => {
                    cur.push(*b.get(i + 1)?);
                    i += 2;
                }
            }
            continue;
        }
        if c == b'.' {
            if cur.is_empty() {
                return None;
            }
            out.push(core::mem::take(&mut cur));
            i += 1;
            // one final dot is the root
            if i == b.len() {
                break;
            }
            continue;
        }
        cur.push(c);
        i += 1;
    }
    if !cur.is_empty() {
        out.push(cur);
    } else if !b.ends_with(b".") {
        return None;
    }
    if out.iter().any(|l| l.len() > 63) || out.iter().map(|l| l.len() + 1).sum::<usize>() + 1 > 255 {
        return None;
    }
    Some(out)
}

fn push_label_text(s: &mut String, l: &[u8]) {
    for &c in l {
        match c {
            b'.' | b'\\' => {
                s.push('\\');
                s.push(c as char);
            }
            0x21..=0x7E => s.push(c as char),
            _ => s.push_str(&format!("\\{:03}", c)),
        }
    }
}

/// the name at `off` of a message and the offset after it (where the name ends in place, not
/// where a pointer led)
pub fn read_name(msg: &[u8], off: usize) -> Option<(String, usize)> {
    let mut s = String::new();
    let mut p = off;
    let mut end = None;
    let mut wire = 1usize;
    // pointers followed: a name of at most 255 bytes needs at most 126 (as Go's resolver);
    // a chain of pointers, each one step back, otherwise made every name of a message walk
    // the whole message (quadratic)
    let mut jumps = 0u32;
    loop {
        let l = *msg.get(p)? as usize;
        match l & 0xC0 {
            0x00 => {
                if l == 0 {
                    return Some((s, end.unwrap_or(p + 1)));
                }
                let lab = msg.get(p + 1..p + 1 + l)?;
                wire += l + 1;
                if wire > 255 {
                    return None;
                }
                if !s.is_empty() {
                    s.push('.');
                }
                push_label_text(&mut s, lab);
                p += 1 + l;
            }
            0xC0 => {
                let q = ((l & 0x3F) << 8) | *msg.get(p + 1)? as usize;
                // only backwards: no loops
                jumps += 1;
                if q >= p || jumps > 126 {
                    return None;
                }
                if end.is_none() {
                    end = Some(p + 2);
                }
                p = q;
            }
            _ => return None,
        }
    }
}

/// remembers where names were written so later names can point there (RFC 1035 4.1.4)
#[derive(Clone, Debug, Default)]
pub struct Compressor {
    at: BTreeMap<Vec<u8>, u16>,
    /// off: every name is written in full
    pub off: bool,
}

impl Compressor {
    pub fn new() -> Compressor {
        Compressor::default()
    }
    /// forgets the names written at `off` or later (the output was cut back there)
    pub fn forget_from(&mut self, off: usize) {
        self.at.retain(|_, a| (*a as usize) < off);
    }
}

/// the wire form of labels[i..], lowercased: the key of a suffix
fn suffix_key(ls: &[Vec<u8>]) -> Vec<u8> {
    let mut k = Vec::new();
    for l in ls {
        k.push(l.len() as u8);
        k.extend(l.iter().map(|c| c.to_ascii_lowercase()));
    }
    k
}

/// appends a name in wire form (with pointers to earlier names when the compressor allows);
/// false when the name is not valid
pub fn write_name(out: &mut Vec<u8>, name: &str, c: &mut Compressor) -> bool {
    let Some(ls) = labels(name) else {
        return false;
    };
    for i in 0..ls.len() {
        if !c.off {
            let key = suffix_key(&ls[i..]);
            if let Some(&at) = c.at.get(&key) {
                let p = 0xC000 | at;
                out.extend_from_slice(&p.to_be_bytes());
                return true;
            }
            if out.len() < 0x4000 {
                c.at.insert(key, out.len() as u16);
            }
        }
        out.push(ls[i].len() as u8);
        out.extend_from_slice(&ls[i]);
    }
    out.push(0);
    true
}

/// two names are the same (ASCII case ignored)
pub fn name_eq(a: &str, b: &str) -> bool {
    a.trim_end_matches('.').eq_ignore_ascii_case(b.trim_end_matches('.'))
}

/// `name` is `zone` or lies below it ("www.lab" in "lab"; every name lies in the root "")
pub fn is_subdomain(name: &str, zone: &str) -> bool {
    let (n, z) = (name.trim_end_matches('.'), zone.trim_end_matches('.'));
    if z.is_empty() || n.eq_ignore_ascii_case(z) {
        return true;
    }
    let (nb, zb) = (n.as_bytes(), z.as_bytes());
    nb.len() > zb.len() + 1 && nb[nb.len() - zb.len() - 1] == b'.' && nb[nb.len() - zb.len()..].eq_ignore_ascii_case(zb)
}

/// the name without its first label ("lab" for "www.lab", "" for "lab")
pub fn parent(name: &str) -> &str {
    let b = name.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'.' => return &name[i + 1..],
            _ => i += 1,
        }
    }
    ""
}

/// the PTR name of an address ("4.3.2.1.in-addr.arpa")
pub fn reverse_v4(ip: Ipv4) -> String {
    format!("{}.{}.{}.{}.in-addr.arpa", ip.0[3], ip.0[2], ip.0[1], ip.0[0])
}

/// the address of a PTR name ("4.3.2.1.in-addr.arpa" -> 1.2.3.4)
pub fn parse_reverse_v4(name: &str) -> Option<Ipv4> {
    let n = name.trim_end_matches('.');
    let lower = n.to_ascii_lowercase();
    let head = lower.strip_suffix(".in-addr.arpa")?;
    let parts: Vec<&str> = head.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut a = [0u8; 4];
    for (i, p) in parts.iter().enumerate() {
        a[3 - i] = p.parse().ok()?;
    }
    Some(Ipv4(a))
}

// ---------------------------------------------------------------- reading

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}

impl Rd<'_> {
    fn u16(&mut self) -> Result<u16, DnsErr> {
        if self.p + 2 > self.b.len() {
            return Err(DnsErr::Short);
        }
        let v = be16(self.b, self.p);
        self.p += 2;
        Ok(v)
    }
    fn u32(&mut self) -> Result<u32, DnsErr> {
        if self.p + 4 > self.b.len() {
            return Err(DnsErr::Short);
        }
        let v = be32(self.b, self.p);
        self.p += 4;
        Ok(v)
    }
    fn name(&mut self) -> Result<String, DnsErr> {
        if self.p >= self.b.len() {
            return Err(DnsErr::Short);
        }
        let (n, e) = read_name(self.b, self.p).ok_or(DnsErr::BadName)?;
        self.p = e;
        Ok(n)
    }
    fn rr(&mut self) -> Result<Rr, DnsErr> {
        let name = self.name()?;
        let rtype = self.u16()?;
        let class = self.u16()?;
        let ttl = self.u32()?;
        let len = self.u16()? as usize;
        let start = self.p;
        let end = start + len;
        if end > self.b.len() {
            return Err(DnsErr::Short);
        }
        let d = &self.b[start..end];
        let data = match rtype {
            TYPE_A if len == 4 => RData::A(Ipv4([d[0], d[1], d[2], d[3]])),
            TYPE_AAAA if len == 16 => RData::Aaaa(Ipv6(d.try_into().unwrap_or([0; 16]))),
            TYPE_A | TYPE_AAAA => return Err(DnsErr::BadRecord),
            TYPE_NS | TYPE_CNAME | TYPE_PTR => {
                let n = self.name()?;
                match rtype {
                    TYPE_NS => RData::Ns(n),
                    TYPE_CNAME => RData::Cname(n),
                    _ => RData::Ptr(n),
                }
            }
            TYPE_MX => {
                let pref = self.u16()?;
                RData::Mx { pref, host: self.name()? }
            }
            TYPE_SOA => {
                let mname = self.name()?;
                let rname = self.name()?;
                let (serial, refresh, retry, expire, minimum) = (self.u32()?, self.u32()?, self.u32()?, self.u32()?, self.u32()?);
                RData::Soa(Soa { mname, rname, serial, refresh, retry, expire, minimum })
            }
            TYPE_TXT => {
                let mut v = Vec::new();
                let mut q = 0;
                while q < d.len() {
                    let l = d[q] as usize;
                    if q + 1 + l > d.len() {
                        return Err(DnsErr::BadRecord);
                    }
                    v.push(d[q + 1..q + 1 + l].to_vec());
                    q += 1 + l;
                }
                RData::Txt(v)
            }
            // the one newer type whose target may come compressed (RFC 3597 4)
            TYPE_SRV => {
                let (priority, weight, port) = (self.u16()?, self.u16()?, self.u16()?);
                RData::Srv { priority, weight, port, target: self.name()? }
            }
            // NSEC's next name may come compressed in Multicast DNS (RFC 6762 18.14: Apple's
            // mDNSResponder does); unicast DNS sends it in full (RFC 4034 4.1.1)
            TYPE_NSEC => {
                let next = self.name()?;
                if self.p > end {
                    return Err(DnsErr::BadRecord);
                }
                let types = read_types(&self.b[self.p..end])?;
                RData::Nsec { next, types }
            }
            TYPE_DNAME | TYPE_CAA | TYPE_TLSA | TYPE_SSHFP | TYPE_DS | TYPE_CDS | TYPE_DNSKEY | TYPE_CDNSKEY | TYPE_RRSIG
            | TYPE_NSEC3 | TYPE_NSEC3PARAM | TYPE_SVCB | TYPE_HTTPS => typed(rtype, d)?,
            _ => RData::Other(d.to_vec()),
        };
        // names inside the data must end exactly at its length
        if matches!(rtype, TYPE_NS | TYPE_CNAME | TYPE_PTR | TYPE_MX | TYPE_SOA | TYPE_SRV) && self.p != end {
            return Err(DnsErr::BadRecord);
        }
        self.p = end;
        Ok(Rr { name, rtype, class, ttl, data })
    }
}

/// reads record data inside its own bytes: names without compression pointers
struct Sl<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Sl<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DnsErr> {
        let s = self.b.get(self.p..self.p + n).ok_or(DnsErr::BadRecord)?;
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, DnsErr> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, DnsErr> {
        let s = self.take(2)?;
        Ok(u16::from_be_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Result<u32, DnsErr> {
        let s = self.take(4)?;
        Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn rest(&mut self) -> &'a [u8] {
        let s = &self.b[self.p..];
        self.p = self.b.len();
        s
    }
    fn name(&mut self) -> Result<String, DnsErr> {
        let (n, e) = flat_name(self.b, self.p).ok_or(DnsErr::BadRecord)?;
        self.p = e;
        Ok(n)
    }
}

/// a name in record data that may not be compressed (RFC 3597 4, RFC 4034 3.1.7, RFC 9460 2.2)
fn flat_name(b: &[u8], off: usize) -> Option<(String, usize)> {
    let mut s = String::new();
    let (mut p, mut wire) = (off, 1usize);
    loop {
        let l = *b.get(p)? as usize;
        if l == 0 {
            return Some((s, p + 1));
        }
        if l & 0xC0 != 0 {
            return None;
        }
        let lab = b.get(p + 1..p + 1 + l)?;
        wire += l + 1;
        if wire > 255 {
            return None;
        }
        if !s.is_empty() {
            s.push('.');
        }
        push_label_text(&mut s, lab);
        p += 1 + l;
    }
}

/// a type bitmap (RFC 4034 4.1.2): windows in rising order, each of 1 to 32 bytes
fn read_types(d: &[u8]) -> Result<Vec<u16>, DnsErr> {
    let mut out = Vec::new();
    let (mut q, mut last) = (0usize, None::<u8>);
    while q < d.len() {
        let (win, len) = (d[q], *d.get(q + 1).ok_or(DnsErr::BadRecord)? as usize);
        if last.is_some_and(|l| win <= l) || len == 0 || len > 32 {
            return Err(DnsErr::BadRecord);
        }
        let bits = d.get(q + 2..q + 2 + len).ok_or(DnsErr::BadRecord)?;
        for (i, &b) in bits.iter().enumerate() {
            for j in 0..8 {
                if b & (0x80 >> j) != 0 {
                    out.push(u16::from(win) << 8 | (i * 8 + j) as u16);
                }
            }
        }
        last = Some(win);
        q += 2 + len;
    }
    Ok(out)
}

/// the data of the newer types, read inside their own bytes
fn typed(rtype: u16, d: &[u8]) -> Result<RData, DnsErr> {
    let mut s = Sl { b: d, p: 0 };
    let r = match rtype {
        TYPE_DNAME => {
            // the target and nothing after it
            let n = s.name()?;
            if s.p != d.len() {
                return Err(DnsErr::BadRecord);
            }
            RData::Dname(n)
        }
        TYPE_CAA => {
            let flags = s.u8()?;
            let l = s.u8()? as usize;
            let tag = s.take(l)?;
            if tag.is_empty() || !tag.iter().all(u8::is_ascii_alphanumeric) {
                return Err(DnsErr::BadRecord);
            }
            RData::Caa { flags, tag: tag.iter().map(|&c| c as char).collect(), value: s.rest().to_vec() }
        }
        TYPE_TLSA => {
            let (usage, selector, matching) = (s.u8()?, s.u8()?, s.u8()?);
            RData::Tlsa { usage, selector, matching, data: s.rest().to_vec() }
        }
        TYPE_SSHFP => {
            let (algorithm, fp_type) = (s.u8()?, s.u8()?);
            RData::Sshfp { algorithm, fp_type, fingerprint: s.rest().to_vec() }
        }
        TYPE_DS | TYPE_CDS => {
            let ds = Ds { key_tag: s.u16()?, algorithm: s.u8()?, digest_type: s.u8()?, digest: s.rest().to_vec() };
            if rtype == TYPE_DS { RData::Ds(ds) } else { RData::Cds(ds) }
        }
        TYPE_DNSKEY | TYPE_CDNSKEY => {
            let k = Dnskey { flags: s.u16()?, protocol: s.u8()?, algorithm: s.u8()?, key: s.rest().to_vec() };
            if rtype == TYPE_DNSKEY { RData::Dnskey(k) } else { RData::Cdnskey(k) }
        }
        TYPE_RRSIG => RData::Rrsig(Rrsig {
            type_covered: s.u16()?,
            algorithm: s.u8()?,
            labels: s.u8()?,
            original_ttl: s.u32()?,
            expiration: s.u32()?,
            inception: s.u32()?,
            key_tag: s.u16()?,
            signer: s.name()?,
            signature: s.rest().to_vec(),
        }),
        TYPE_NSEC => {
            let next = s.name()?;
            RData::Nsec { next, types: read_types(s.rest())? }
        }
        TYPE_NSEC3 => {
            let (hash, flags, iterations) = (s.u8()?, s.u8()?, s.u16()?);
            let l = s.u8()? as usize;
            let salt = s.take(l)?.to_vec();
            let l = s.u8()? as usize;
            if l == 0 {
                return Err(DnsErr::BadRecord);
            }
            let next = s.take(l)?.to_vec();
            RData::Nsec3(Nsec3 { hash, flags, iterations, salt, next, types: read_types(s.rest())? })
        }
        TYPE_NSEC3PARAM => {
            let (hash, flags, iterations) = (s.u8()?, s.u8()?, s.u16()?);
            let l = s.u8()? as usize;
            let salt = s.take(l)?.to_vec();
            if s.p != d.len() {
                return Err(DnsErr::BadRecord);
            }
            RData::Nsec3Param(Nsec3Param { hash, flags, iterations, salt })
        }
        TYPE_SVCB | TYPE_HTTPS => {
            let priority = s.u16()?;
            let target = s.name()?;
            let mut params = Vec::new();
            while s.p < d.len() {
                let key = s.u16()?;
                let l = s.u16()? as usize;
                params.push((key, s.take(l)?.to_vec()));
            }
            let v = Svcb { priority, target, params };
            // alias mode: the parameters are ignored (RFC 9460 2.4.2)
            if !v.is_alias() && !v.well_formed() {
                return Err(DnsErr::BadRecord);
            }
            if rtype == TYPE_SVCB { RData::Svcb(v) } else { RData::Https(v) }
        }
        _ => RData::Other(s.rest().to_vec()),
    };
    Ok(r)
}

// ---------------------------------------------------------------- writing

/// a name without compression (the newer types' data)
fn write_flat(out: &mut Vec<u8>, name: &str) -> bool {
    write_name(out, name, &mut Compressor { off: true, ..Compressor::default() })
}

/// a type bitmap: windows in rising order, each as short as its highest type allows
fn write_types(out: &mut Vec<u8>, types: &[u16]) {
    let mut ts = types.to_vec();
    ts.sort_unstable();
    ts.dedup();
    let mut i = 0;
    while i < ts.len() {
        let win = (ts[i] >> 8) as u8;
        let (mut bits, mut len) = ([0u8; 32], 0usize);
        while i < ts.len() && (ts[i] >> 8) as u8 == win {
            let lo = (ts[i] & 0xFF) as usize;
            bits[lo / 8] |= 0x80 >> (lo % 8);
            len = len.max(lo / 8 + 1);
            i += 1;
        }
        out.push(win);
        out.push(len as u8);
        out.extend_from_slice(&bits[..len]);
    }
}

/// a record's data on the wire with every name in full (no compression): what RFC 6762 8.2
/// compares; None when it cannot be written
pub fn rdata_wire(r: &Rr) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut c = Compressor { off: true, ..Compressor::default() };
    // the root as owner: one byte, then type, class, TTL and the length
    let root = Rr { name: String::new(), rtype: r.rtype, class: r.class, ttl: r.ttl, data: r.data.clone() };
    if !write_rr(&mut out, &root, &mut c) {
        return None;
    }
    out.get(11..).map(<[u8]>::to_vec)
}

fn write_rr(out: &mut Vec<u8>, r: &Rr, c: &mut Compressor) -> bool {
    if !write_name(out, &r.name, c) {
        return false;
    }
    out.extend_from_slice(&r.rtype.to_be_bytes());
    out.extend_from_slice(&r.class.to_be_bytes());
    out.extend_from_slice(&r.ttl.to_be_bytes());
    let lenpos = out.len();
    out.extend_from_slice(&[0, 0]);
    let ok = match &r.data {
        RData::A(a) => {
            out.extend_from_slice(&a.0);
            true
        }
        RData::Aaaa(a) => {
            out.extend_from_slice(&a.0);
            true
        }
        RData::Ns(n) | RData::Cname(n) | RData::Ptr(n) => write_name(out, n, c),
        RData::Mx { pref, host } => {
            out.extend_from_slice(&pref.to_be_bytes());
            write_name(out, host, c)
        }
        RData::Soa(s) => {
            let ok = write_name(out, &s.mname, c) && write_name(out, &s.rname, c);
            for v in [s.serial, s.refresh, s.retry, s.expire, s.minimum] {
                out.extend_from_slice(&v.to_be_bytes());
            }
            ok
        }
        RData::Txt(v) => {
            for s in v {
                let l = s.len().min(255);
                out.push(l as u8);
                out.extend_from_slice(&s[..l]);
            }
            true
        }
        RData::Srv { priority, weight, port, target } => {
            for v in [*priority, *weight, *port] {
                out.extend_from_slice(&v.to_be_bytes());
            }
            write_flat(out, target)
        }
        RData::Dname(n) => write_flat(out, n),
        RData::Caa { flags, tag, value } => {
            out.push(*flags);
            out.push(tag.len() as u8);
            out.extend_from_slice(tag.as_bytes());
            out.extend_from_slice(value);
            !tag.is_empty() && tag.len() <= 255
        }
        RData::Tlsa { usage, selector, matching, data } => {
            out.extend_from_slice(&[*usage, *selector, *matching]);
            out.extend_from_slice(data);
            true
        }
        RData::Sshfp { algorithm, fp_type, fingerprint } => {
            out.extend_from_slice(&[*algorithm, *fp_type]);
            out.extend_from_slice(fingerprint);
            true
        }
        RData::Ds(d) | RData::Cds(d) => {
            out.extend_from_slice(&d.key_tag.to_be_bytes());
            out.extend_from_slice(&[d.algorithm, d.digest_type]);
            out.extend_from_slice(&d.digest);
            true
        }
        RData::Dnskey(k) | RData::Cdnskey(k) => {
            out.extend_from_slice(&k.rdata());
            true
        }
        RData::Rrsig(r) => {
            out.extend_from_slice(&r.type_covered.to_be_bytes());
            out.extend_from_slice(&[r.algorithm, r.labels]);
            for v in [r.original_ttl, r.expiration, r.inception] {
                out.extend_from_slice(&v.to_be_bytes());
            }
            out.extend_from_slice(&r.key_tag.to_be_bytes());
            let ok = write_flat(out, &r.signer);
            out.extend_from_slice(&r.signature);
            ok
        }
        RData::Nsec { next, types } => {
            let ok = write_flat(out, next);
            write_types(out, types);
            ok
        }
        RData::Nsec3(n) => {
            out.extend_from_slice(&[n.hash, n.flags]);
            out.extend_from_slice(&n.iterations.to_be_bytes());
            out.push(n.salt.len() as u8);
            out.extend_from_slice(&n.salt);
            out.push(n.next.len() as u8);
            out.extend_from_slice(&n.next);
            write_types(out, &n.types);
            n.salt.len() <= 255 && (1..=255).contains(&n.next.len())
        }
        RData::Nsec3Param(n) => {
            out.extend_from_slice(&[n.hash, n.flags]);
            out.extend_from_slice(&n.iterations.to_be_bytes());
            out.push(n.salt.len() as u8);
            out.extend_from_slice(&n.salt);
            n.salt.len() <= 255
        }
        RData::Svcb(s) | RData::Https(s) => {
            out.extend_from_slice(&s.priority.to_be_bytes());
            let mut ok = write_flat(out, &s.target);
            for (k, v) in &s.params {
                out.extend_from_slice(&k.to_be_bytes());
                out.extend_from_slice(&(v.len() as u16).to_be_bytes());
                out.extend_from_slice(v);
                ok &= v.len() <= 0xFFFF;
            }
            ok
        }
        RData::Other(b) => {
            out.extend_from_slice(b);
            true
        }
    };
    let len = out.len() - lenpos - 2;
    if len > 0xFFFF {
        return false;
    }
    put16(out, lenpos, len as u16);
    ok
}

impl Message {
    /// a query for one name
    pub fn query(id: u16, name: &str, qtype: u16, rd: bool) -> Message {
        Message {
            header: Header { id, rd, ..Header::default() },
            questions: alloc::vec![Question { name: String::from(name), qtype, qclass: CLASS_IN }],
            ..Message::default()
        }
    }
    /// an empty response to a query: same id, opcode, question and recursion wish
    pub fn reply_to(q: &Message) -> Message {
        Message {
            header: Header { id: q.header.id, qr: true, opcode: q.header.opcode, rd: q.header.rd, cd: q.header.cd, ..Header::default() },
            questions: q.questions.clone(),
            ..Message::default()
        }
    }

    /// the EDNS(0) record of the additional section (None without one); several or a
    /// malformed one is an error (FORMERR, RFC 6891 6.1.1)
    pub fn edns(&self) -> Result<Option<Edns>, DnsErr> {
        let mut opts = self.additional.iter().filter(|r| r.rtype == TYPE_OPT);
        let Some(first) = opts.next() else { return Ok(None) };
        if opts.next().is_some() {
            return Err(DnsErr::BadRecord);
        }
        Edns::from_rr(first).map(Some).ok_or(DnsErr::BadRecord)
    }

    /// replaces the OPT record (None: removes it)
    pub fn set_edns(&mut self, e: Option<&Edns>) {
        self.additional.retain(|r| r.rtype != TYPE_OPT);
        if let Some(e) = e {
            self.additional.push(e.to_rr());
        }
    }

    /// the whole RCODE: the header's four bits and EDNS's upper eight (RFC 6891 6.1.3)
    pub fn rcode(&self) -> u16 {
        let ext = self.edns().ok().flatten().map_or(0, |e| e.ext_rcode as u16);
        ext << 4 | self.header.rcode as u16
    }

    pub fn parse(b: &[u8]) -> Result<Message, DnsErr> {
        if b.len() < DNS_HDR {
            return Err(DnsErr::Short);
        }
        let header = Header::from_flags(be16(b, 0), be16(b, 2));
        let (qd, an, ns, ar) = (be16(b, 4), be16(b, 6), be16(b, 8), be16(b, 10));
        let mut r = Rd { b, p: DNS_HDR };
        let mut questions = Vec::new();
        for _ in 0..qd {
            let name = r.name()?;
            let qtype = r.u16()?;
            let qclass = r.u16()?;
            questions.push(Question { name, qtype, qclass });
        }
        let mut sec = |n: u16| -> Result<Vec<Rr>, DnsErr> { (0..n).map(|_| r.rr()).collect() };
        let answers = sec(an)?;
        let authority = sec(ns)?;
        let additional = sec(ar)?;
        Ok(Message { header, questions, answers, authority, additional })
    }

    /// the message in wire form, names compressed
    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_bytes_max(usize::MAX).0
    }

    /// at most `limit` bytes: records that do not fit are left out whole and TC is set
    /// (RFC 2181 9: true when something was left out); a record with an invalid name is
    /// skipped
    pub fn to_bytes_max(&self, limit: usize) -> (Vec<u8>, bool) {
        let mut out = alloc::vec![0u8; DNS_HDR];
        let mut c = Compressor::new();
        let mut counts = [0u16; 4];
        let mut cut = false;
        for q in &self.questions {
            if counts[0] == u16::MAX {
                cut = true;
                break;
            }
            let mark = out.len();
            let ok = write_name(&mut out, &q.name, &mut c);
            out.extend_from_slice(&q.qtype.to_be_bytes());
            out.extend_from_slice(&q.qclass.to_be_bytes());
            if !ok || out.len() > limit {
                out.truncate(mark);
                c.forget_from(mark);
                if ok {
                    cut = true;
                    break;
                }
                continue;
            }
            counts[0] += 1;
        }
        for (i, sec) in [&self.answers, &self.authority, &self.additional].into_iter().enumerate() {
            if cut {
                break;
            }
            for r in sec {
                if counts[i + 1] == u16::MAX {
                    cut = true;
                    break;
                }
                let mark = out.len();
                let ok = write_rr(&mut out, r, &mut c);
                if !ok || out.len() > limit {
                    out.truncate(mark);
                    c.forget_from(mark);
                    if ok {
                        cut = true;
                        break;
                    }
                    continue;
                }
                counts[i + 1] += 1;
            }
        }
        let mut h = self.header;
        h.tc |= cut;
        put16(&mut out, 0, h.id);
        put16(&mut out, 2, h.flags());
        for (i, n) in counts.iter().enumerate() {
            put16(&mut out, 4 + 2 * i, *n);
        }
        (out, cut)
    }
}

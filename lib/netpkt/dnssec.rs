// dnssec -- DNSSEC's checks without I/O (RFC 4033-4035, 5155, 6840, 8624, 9276, 9824, 9905):
// records and names in canonical form, signatures over RRsets, DS digests, and the proofs of
// denial with NSEC and NSEC3.  netio::dns asks for the records and builds the chain of trust.
//
//   records(&msg) -> Signed { message, answers, authority, additional }: each Record with its
//     owner and RDATA in canonical form (RFC 4034 6.2 and RFC 6840 5.1), taken from the bytes
//     as they came: a record written again from its parsed form need not be the same bytes
//   rrset(section, owner, type) / sigs(section, owner, type): an RRset and its RRSIGs
//   verify_rrset(set, sigs, keys, now, &Policy, &mut budget) -> Checked { ttl, signer, wildcard }
//   signing_input(set, &Rrsig): the bytes an RRSIG signs (for a signer as for the check)
//   verify_sig(alg, key, data, sig, &Policy)   ds_matches(&Ds, &dnskey record)   key_usable
//   deny_nsec / deny_nsec3(qname, qtype, ..) -> Denial (NXDOMAIN, NODATA, an opt-out delegation)
//   deny_ds(name, ..) -> DsDenial: an unsigned delegation, no delegation there, opt-out
//   wildcard_nsec / wildcard_nsec3: that the name a wildcard answered does not exist
//   nsec3_hash(name, salt, iterations)    canonical_cmp(a, b) (RFC 4034 6.1)    wire(name)
//   unbase32hex(label): an NSEC3 owner's hash
//
// Algorithms: RSA/SHA-256 (8), RSA/SHA-512 (10), ECDSA P-256 / SHA-256 (13), P-384 / SHA-384
// (14), Ed25519 (15), Ed448 (16).  RSA/SHA-1 (5, and 7 for NSEC3) only with Policy::sha1: RFC
// 9905 has operators treat them as unsupported, which makes a zone signed only with them
// insecure.  DS digests: SHA-1 (1; RFC 9905 keeps it RECOMMENDED for validation), SHA-256 (2),
// SHA-384 (4).  Names here are wire bytes in lower case: labels with their lengths, the root's
// zero at the end.
//
// Limits against work an attacker can cause (KeyTrap, CVE-2023-50387; NSEC3 hashing,
// CVE-2023-50868): verify_rrset counts every signature it computes against the caller's
// budget; NSEC3 with more than NSEC3_MAX_ITERATIONS iterations gives Denial::Iterations (the
// answer is insecure, RFC 9276 3.2) without hashing; at most NSEC3_MAX_RECORDS are looked at.

use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::dns::{self, DnsErr, Ds, Message, Nsec3, RData, Rr, Rrsig};
use crate::dns::{TYPE_CNAME, TYPE_DNAME, TYPE_DS, TYPE_NS, TYPE_NSEC, TYPE_NSEC3, TYPE_RRSIG, TYPE_SOA};

/// DNSSEC algorithm numbers (IANA's registry): RSA/SHA-1 (RFC 3110; unsupported by default, RFC 9905)
pub const ALG_RSASHA1: u8 = 5;
/// RSA/SHA-1 for NSEC3 zones (RFC 5155; unsupported by default)
pub const ALG_RSASHA1_NSEC3_SHA1: u8 = 7;
/// RSA/SHA-256 (RFC 5702)
pub const ALG_RSASHA256: u8 = 8;
/// RSA/SHA-512 (RFC 5702)
pub const ALG_RSASHA512: u8 = 10;
/// ECDSA on P-256 with SHA-256 (RFC 6605)
pub const ALG_ECDSAP256SHA256: u8 = 13;
/// ECDSA on P-384 with SHA-384 (RFC 6605)
pub const ALG_ECDSAP384SHA384: u8 = 14;
/// Ed25519 (RFC 8080)
pub const ALG_ED25519: u8 = 15;
/// Ed448 (RFC 8080)
pub const ALG_ED448: u8 = 16;

/// DS digest types: SHA-1 (RFC 4034; still checked, RFC 9905)
pub const DIGEST_SHA1: u8 = 1;
/// SHA-256 (RFC 4509)
pub const DIGEST_SHA256: u8 = 2;
/// SHA-384 (RFC 6605)
pub const DIGEST_SHA384: u8 = 4;

/// RFC 9824's NXNAME: in an NSEC's types, the name does not exist (a compact answer)
pub const TYPE_NXNAME: u16 = 128;

/// DNSKEY flag: a zone key (RFC 4034 2.1.1); only zone keys verify signatures
pub const FLAG_ZONE: u16 = 0x0100;
/// DNSKEY flag: revoked (RFC 5011 3); such a key verifies nothing here
pub const FLAG_REVOKE: u16 = 0x0080;
/// DNSKEY flag: a secure entry point, a KSK (RFC 4034 2.1.1; a hint only)
pub const FLAG_SEP: u16 = 0x0001;

/// above this NSEC3 counts as insecure (RFC 9276 3.2; BIND's limit)
pub const NSEC3_MAX_ITERATIONS: u16 = 50;
/// NSEC3 records looked at in one answer
pub const NSEC3_MAX_RECORDS: usize = 32;

/// what a validator accepts
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Policy {
    /// RSA/SHA-1 (algorithms 5 and 7) counts as supported; RFC 9905 has operators treat it as
    /// unsupported (false: a zone signed only with it is insecure)
    pub sha1: bool,
}

impl Policy {
    /// RFC 9905's: RSA/SHA-1 unsupported
    pub const fn new() -> Policy {
        Policy { sha1: false }
    }
}

/// whether signatures of this algorithm are checked
pub fn alg_supported(alg: u8, p: &Policy) -> bool {
    matches!(alg, ALG_RSASHA256 | ALG_RSASHA512 | ALG_ECDSAP256SHA256 | ALG_ECDSAP384SHA384 | ALG_ED25519 | ALG_ED448)
        || (p.sha1 && matches!(alg, ALG_RSASHA1 | ALG_RSASHA1_NSEC3_SHA1))
}

/// whether DS records of this digest type are checked
pub fn digest_supported(d: u8) -> bool {
    matches!(d, DIGEST_SHA1 | DIGEST_SHA256 | DIGEST_SHA384)
}

// ---------------------------------------------------------------- names

/// a name in netpkt::dns's text form as wire bytes in lower case (None: not a valid name)
pub fn wire(name: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for l in dns::labels(name)? {
        if l.is_empty() || l.len() > 63 {
            return None;
        }
        out.push(l.len() as u8);
        out.extend(l.iter().map(u8::to_ascii_lowercase));
    }
    out.push(0);
    (out.len() <= 255).then_some(out)
}

/// a wire name as text (netpkt::dns's form: the root as ".", no final dot otherwise)
pub fn text(n: &[u8]) -> String {
    let mut ls: Vec<&[u8]> = Vec::new();
    let mut p = 0;
    while p < n.len() && n[p] != 0 {
        let l = n[p] as usize;
        ls.push(&n[p + 1..(p + 1 + l).min(n.len())]);
        p += 1 + l;
    }
    if ls.is_empty() {
        return String::from(".");
    }
    let mut s = String::new();
    for (i, l) in ls.iter().enumerate() {
        if i > 0 {
            s.push('.');
        }
        for &c in l.iter() {
            match c {
                b'.' | b'\\' => {
                    s.push('\\');
                    s.push(c as char);
                }
                0x21..=0x7e => s.push(c as char),
                _ => s.push_str(&alloc::format!("\\{:03}", c)),
            }
        }
    }
    s
}

/// the name at off in a message, pointers followed, as it came; and where its bytes there end
fn read_wire(msg: &[u8], mut off: usize) -> Option<(Vec<u8>, usize)> {
    let mut out = Vec::new();
    let mut end = None;
    let mut jumps = 0;
    loop {
        let l = *msg.get(off)? as usize;
        if l & 0xC0 == 0xC0 {
            let to = ((l & 0x3F) << 8) | *msg.get(off + 1)? as usize;
            end.get_or_insert(off + 2);
            jumps += 1;
            if jumps > 64 {
                return None;
            }
            off = to;
            continue;
        }
        if l & 0xC0 != 0 {
            return None;
        }
        out.push(l as u8);
        if l == 0 {
            return (out.len() <= 255).then(|| (out, end.unwrap_or(off + 1)));
        }
        out.extend_from_slice(msg.get(off + 1..off + 1 + l)?);
        if out.len() > 255 {
            return None;
        }
        off += 1 + l;
    }
}

/// lower case (the length bytes, at most 63, are no letters)
fn lower(n: &mut [u8]) {
    n.make_ascii_lowercase();
}

/// where each label of a wire name starts (the root not counted)
fn label_starts(n: &[u8]) -> Vec<usize> {
    let mut v = Vec::new();
    let mut p = 0;
    while p < n.len() && n[p] != 0 {
        v.push(p);
        p += 1 + n[p] as usize;
    }
    v
}

/// the labels of a name as an RRSIG counts them: without the root and a leading "*"
pub fn label_count(n: &[u8]) -> usize {
    let c = label_starts(n).len();
    if n.starts_with(b"\x01*") { c - 1 } else { c }
}

/// the name of the rightmost k labels (0: the root)
fn suffix(n: &[u8], k: usize) -> &[u8] {
    let s = label_starts(n);
    if k >= s.len() {
        return n;
    }
    if k == 0 {
        return &n[n.len().saturating_sub(1)..];
    }
    &n[s[s.len() - k]..]
}

/// the name without its leftmost label (the root's parent is the root)
pub fn parent_of(n: &[u8]) -> &[u8] {
    if n.first().is_none_or(|&l| l == 0) {
        return n;
    }
    &n[1 + n[0] as usize..]
}

/// n with a "*" label in front
fn wildcard_of(n: &[u8]) -> Vec<u8> {
    let mut w = Vec::from(&b"\x01*"[..]);
    w.extend_from_slice(n);
    w
}

/// whether n is zone or below it (wire names in lower case)
pub fn is_below_or_eq(n: &[u8], zone: &[u8]) -> bool {
    n.len() >= zone.len() && n.ends_with(zone) && label_starts(n).iter().any(|&s| s == n.len() - zone.len()) || zone == b"\x00"
}

/// the canonical order of names (RFC 4034 6.1): label by label from the right, each as bytes
/// in lower case, a shorter one first
pub fn canonical_cmp(a: &[u8], b: &[u8]) -> Ordering {
    let (sa, sb) = (label_starts(a), label_starts(b));
    let label = |n: &[u8], s: usize| -> Vec<u8> { n[s + 1..s + 1 + n[s] as usize].to_ascii_lowercase() };
    for (x, y) in sa.iter().rev().zip(sb.iter().rev()) {
        match label(a, *x).cmp(&label(b, *y)) {
            Ordering::Equal => {}
            o => return o,
        }
    }
    sa.len().cmp(&sb.len())
}

// ---------------------------------------------------------------- records in canonical form

/// a record as DNSSEC sees it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// the owner as netpkt::dns writes it
    pub name: String,
    /// the owner in wire form, lower case
    pub owner: Vec<u8>,
    pub rtype: u16,
    pub class: u16,
    pub ttl: u32,
    /// the RDATA in canonical form: names expanded, in lower case where RFC 4034 6.2 (with RFC
    /// 6840 5.1: not in NSEC, not in HINFO) says
    pub rdata: Vec<u8>,
    pub data: RData,
}

/// a message with its records in canonical form
#[derive(Clone, Debug)]
pub struct Signed {
    pub message: Message,
    pub answers: Vec<Record>,
    pub authority: Vec<Record>,
    pub additional: Vec<Record>,
}

#[derive(Clone, Copy)]
enum Part {
    Fixed(usize),
    Name,
    Strings(usize),
    Rest,
    A6,
}

/// where the names are in the RDATA of the types RFC 4034 6.2 lists (with RFC 6840 5.1)
fn layout(rtype: u16) -> Option<&'static [Part]> {
    use Part::*;
    Some(match rtype {
        // NS, MD, MF, CNAME, MB, MG, MR, PTR, DNAME
        2 | 3 | 4 | 5 | 7 | 8 | 9 | 12 | 39 => &[Name],
        6 => &[Name, Name, Fixed(20)],
        // MINFO, RP
        14 | 17 => &[Name, Name],
        // MX, AFSDB, RT, KX
        15 | 18 | 21 | 36 => &[Fixed(2), Name],
        26 => &[Fixed(2), Name, Name],
        33 => &[Fixed(6), Name],
        35 => &[Fixed(4), Strings(3), Name],
        // SIG, RRSIG
        24 | 46 => &[Fixed(18), Name, Rest],
        30 => &[Name, Rest],
        38 => &[A6],
        _ => return None,
    })
}

/// the RDATA at msg[start..start + len] in canonical form (None: its names do not fit)
fn canonical_rdata(msg: &[u8], rtype: u16, start: usize, len: usize) -> Option<Vec<u8>> {
    let end = start.checked_add(len)?;
    let raw = msg.get(start..end)?;
    let Some(parts) = layout(rtype) else { return Some(raw.to_vec()) };
    let mut out = Vec::with_capacity(len + 16);
    let mut p = start;
    let name = |p: &mut usize, out: &mut Vec<u8>| -> Option<()> {
        let (mut n, next) = read_wire(msg, *p)?;
        lower(&mut n);
        out.extend_from_slice(&n);
        *p = next;
        Some(())
    };
    for part in parts {
        match *part {
            Part::Fixed(n) => {
                out.extend_from_slice(msg.get(p..p + n)?);
                p += n;
            }
            Part::Name => name(&mut p, &mut out)?,
            Part::Strings(k) => {
                for _ in 0..k {
                    let l = *msg.get(p)? as usize;
                    out.extend_from_slice(msg.get(p..p + 1 + l)?);
                    p += 1 + l;
                }
            }
            Part::Rest => {
                out.extend_from_slice(msg.get(p..end)?);
                p = end;
            }
            Part::A6 => {
                let plen = *msg.get(p)? as usize;
                if plen > 128 {
                    return None;
                }
                let n = (128 - plen).div_ceil(8);
                out.extend_from_slice(msg.get(p..p + 1 + n)?);
                p += 1 + n;
                if plen > 0 {
                    name(&mut p, &mut out)?;
                }
            }
        }
        if p > end {
            return None;
        }
    }
    (p == end).then_some(out)
}

/// a message's records in canonical form, beside netpkt::dns's parse of it
pub fn records(msg: &[u8]) -> Result<Signed, DnsErr> {
    let m = Message::parse(msg)?;
    let be16 = |i: usize| u16::from_be_bytes([msg[i], msg[i + 1]]) as usize;
    let mut p = 12;
    for _ in 0..be16(4) {
        p = read_wire(msg, p).ok_or(DnsErr::BadName)?.1 + 4;
    }
    let mut section = |rrs: &[Rr]| -> Result<Vec<Record>, DnsErr> {
        let mut out = Vec::with_capacity(rrs.len());
        for r in rrs {
            let (mut owner, next) = read_wire(msg, p).ok_or(DnsErr::BadName)?;
            lower(&mut owner);
            let len = *msg.get(next + 8).ok_or(DnsErr::Short)? as usize * 256 + *msg.get(next + 9).ok_or(DnsErr::Short)? as usize;
            let start = next + 10;
            // a record whose names do not fit keeps its bytes: it then verifies nothing
            let rdata = canonical_rdata(msg, r.rtype, start, len).unwrap_or_else(|| msg[start..start + len].to_vec());
            out.push(Record { name: r.name.clone(), owner, rtype: r.rtype, class: r.class, ttl: r.ttl, rdata, data: r.data.clone() });
            p = start + len;
        }
        Ok(out)
    };
    let answers = section(&m.answers)?;
    let authority = section(&m.authority)?;
    let additional = section(&m.additional)?;
    Ok(Signed { message: m, answers, authority, additional })
}

/// the records of one RRset in a section (owner in wire form)
pub fn rrset<'a>(rs: &'a [Record], owner: &[u8], rtype: u16) -> Vec<&'a Record> {
    rs.iter().filter(|r| r.rtype == rtype && r.owner == owner).collect()
}

/// the RRSIGs in a section that cover an RRset
pub fn sigs<'a>(rs: &'a [Record], owner: &[u8], rtype: u16) -> Vec<(&'a Record, &'a Rrsig)> {
    rs.iter()
        .filter(|r| r.rtype == TYPE_RRSIG && r.owner == owner)
        .filter_map(|r| match &r.data {
            RData::Rrsig(s) if s.type_covered == rtype => Some((r, s)),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------- signatures

/// why an RRset or a denial does not count
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fail {
    /// no signature of a supported algorithm by one of the keys given
    NoKey,
    /// signatures by the keys, none of them valid
    Signature,
    /// the signatures are outside their time
    Time,
    /// an RRSIG that does not fit its RRset (labels, signer, owner, class)
    Malformed,
    /// more signatures than the budget allows (colliding key tags: KeyTrap)
    Budget,
    /// a denial without the proof it needs
    Proof,
}

/// what a valid signature tells
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// how long the RRset may be kept: its records' TTL, the RRSIG's original TTL and the time
    /// left of the signature, the lowest (RFC 4035 5.3.3)
    pub ttl: u32,
    /// the zone that signed (wire)
    pub signer: Vec<u8>,
    /// the owner was expanded from a wildcard: the wildcard's parent, the closest encloser
    /// (the caller must see the proof that the name itself does not exist)
    pub wildcard: Option<Vec<u8>>,
}

/// a <= b in serial number arithmetic (RFC 1982)
fn serial_le(a: u32, b: u32) -> bool {
    (b.wrapping_sub(a) as i32) >= 0
}

/// inside the signature's time, with a tenth of its span as skew (one hour to one day), as
/// Unbound
fn in_time(s: &Rrsig, now: u32) -> bool {
    let span = s.expiration.wrapping_sub(s.inception);
    if (span as i32) < 0 {
        return false;
    }
    let skew = (span / 10).clamp(3600, 86400);
    serial_le(s.inception.wrapping_sub(skew), now) && serial_le(now, s.expiration.wrapping_add(skew))
}

/// whether a DNSKEY record may verify signatures: a zone key of protocol 3, not revoked
pub fn key_usable(key: &Record) -> bool {
    matches!(&key.data, RData::Dnskey(k) if k.protocol == 3 && k.flags & FLAG_ZONE != 0 && k.flags & FLAG_REVOKE == 0)
}

/// the bytes an RRSIG over an RRset signs (RFC 4034 3.1.8.1): the RRSIG's RDATA without the
/// signature (its signer in lower case), then the RRset's records in canonical form and order,
/// each once, with the original TTL; a wildcard's owner as "*" and the RRSIG's labels (an
/// answer expanded from it).  What a signer signs and verify_rrset checks; None when the
/// signer is no name or the labels are more than the owner has
pub fn signing_input(set: &[&Record], s: &Rrsig) -> Option<Vec<u8>> {
    let first = set.first()?;
    let signer = wire(&s.signer)?;
    let labels = s.labels as usize;
    if labels > label_count(&first.owner) {
        return None;
    }
    let owner = if labels < label_count(&first.owner) { wildcard_of(suffix(&first.owner, labels)) } else { first.owner.clone() };
    let mut d = Vec::with_capacity(64 + set.len() * 64);
    d.extend_from_slice(&s.type_covered.to_be_bytes());
    d.push(s.algorithm);
    d.push(s.labels);
    for x in [s.original_ttl, s.expiration, s.inception] {
        d.extend_from_slice(&x.to_be_bytes());
    }
    d.extend_from_slice(&s.key_tag.to_be_bytes());
    d.extend_from_slice(&signer);
    let mut rd: Vec<&[u8]> = set.iter().map(|r| r.rdata.as_slice()).collect();
    rd.sort_unstable();
    rd.dedup();
    for r in rd {
        d.extend_from_slice(&owner);
        d.extend_from_slice(&first.rtype.to_be_bytes());
        d.extend_from_slice(&first.class.to_be_bytes());
        d.extend_from_slice(&s.original_ttl.to_be_bytes());
        d.extend_from_slice(&(r.len() as u16).to_be_bytes());
        d.extend_from_slice(r);
    }
    Some(d)
}

/// an RRset checked against its RRSIGs and the keys of the zone that signed it (validated
/// DNSKEY records): Ok with the first signature that verifies.  Each signature computed takes
/// one from budget
pub fn verify_rrset(set: &[&Record], sigs: &[(&Record, &Rrsig)], keys: &[&Record], now: u32, p: &Policy, budget: &mut u32) -> Result<Checked, Fail> {
    let Some(first) = set.first() else { return Err(Fail::Malformed) };
    if set.iter().any(|r| r.class != first.class || r.rtype != first.rtype || r.owner != first.owner) {
        return Err(Fail::Malformed);
    }
    let owner_labels = label_count(&first.owner);
    let mut why = Fail::NoKey;
    let worse = |why: &mut Fail, f: Fail| {
        // what to report: a bad signature over a time over a misfit over no key
        let rank = |f: Fail| match f {
            Fail::NoKey => 0,
            Fail::Malformed => 1,
            Fail::Time => 2,
            _ => 3,
        };
        if rank(f) > rank(*why) {
            *why = f;
        }
    };
    for (sr, s) in sigs {
        if !alg_supported(s.algorithm, p) {
            continue;
        }
        let Some(signer) = wire(&s.signer) else {
            worse(&mut why, Fail::Malformed);
            continue;
        };
        if s.type_covered != first.rtype || sr.class != first.class || sr.owner != first.owner || s.labels as usize > owner_labels || !is_below_or_eq(&first.owner, &signer) {
            worse(&mut why, Fail::Malformed);
            continue;
        }
        if !in_time(s, now) {
            worse(&mut why, Fail::Time);
            continue;
        }
        let expanded = (s.labels as usize) < owner_labels;
        let mut data = None;
        for k in keys {
            let RData::Dnskey(dk) = &k.data else { continue };
            if k.owner != signer || !key_usable(k) || dk.algorithm != s.algorithm || dk.key_tag() != s.key_tag {
                continue;
            }
            if *budget == 0 {
                return Err(Fail::Budget);
            }
            *budget -= 1;
            let Some(d) = data.get_or_insert_with(|| signing_input(set, s)) else { break };
            if verify_sig(s.algorithm, &dk.key, d, &s.signature, p) {
                let left = s.expiration.wrapping_sub(now);
                let left = if (left as i32) > 0 { left } else { 0 };
                // RFC 4035 5.3.3: the RRset's TTL, the RRSIG's own, its original TTL, its time left
                let ttl = set.iter().map(|r| r.ttl).min().unwrap_or(0).min(sr.ttl).min(s.original_ttl).min(left);
                let wildcard = expanded.then(|| suffix(&first.owner, s.labels as usize).to_vec());
                return Ok(Checked { ttl, signer, wildcard });
            }
            worse(&mut why, Fail::Signature);
        }
    }
    Err(why)
}

/// RFC 3110's RSA public key: (exponent, modulus)
fn rsa_key(k: &[u8]) -> Option<(&[u8], &[u8])> {
    let (elen, at) = match *k.first()? {
        0 => (u16::from_be_bytes([*k.get(1)?, *k.get(2)?]) as usize, 3),
        l => (l as usize, 1),
    };
    let e = k.get(at..at + elen)?;
    let n = k.get(at + elen..)?;
    (!e.is_empty() && !n.is_empty()).then_some((e, n))
}

/// one signature of a DNSSEC algorithm over data with a DNSKEY's public key
pub fn verify_sig(alg: u8, key: &[u8], data: &[u8], sig: &[u8], p: &Policy) -> bool {
    use crypto::ecdsa::{self, Curve};
    if !alg_supported(alg, p) {
        return false;
    }
    match alg {
        ALG_RSASHA1 | ALG_RSASHA1_NSEC3_SHA1 | ALG_RSASHA256 | ALG_RSASHA512 => {
            let Some((e, n)) = rsa_key(key) else { return false };
            let Some(pk) = crypto::rsa::PublicKey::new(n, e) else { return false };
            // the signature is as long as the modulus (RFC 3110 3); a shorter one lost its zeros
            let k = n.iter().position(|&b| b != 0).map_or(0, |i| n.len() - i);
            if sig.len() > k {
                return false;
            }
            let mut s = alloc::vec![0u8; k - sig.len()];
            s.extend_from_slice(sig);
            match alg {
                ALG_RSASHA256 => pk.verify_pkcs1(crypto::HashAlg::Sha256, &crypto::sha256(data), &s),
                ALG_RSASHA512 => pk.verify_pkcs1(crypto::HashAlg::Sha512, &crypto::sha512(data), &s),
                _ => pk.verify_pkcs1_sha1(&crypto::sha1(data), &s),
            }
        }
        ALG_ECDSAP256SHA256 | ALG_ECDSAP384SHA384 => {
            let (curve, n, digest) = if alg == ALG_ECDSAP256SHA256 {
                (Curve::P256, 32, crypto::sha256(data).to_vec())
            } else {
                (Curve::P384, 48, crypto::sha384(data).to_vec())
            };
            if key.len() != 2 * n || sig.len() != 2 * n {
                return false;
            }
            let mut point = alloc::vec![4u8];
            point.extend_from_slice(key);
            ecdsa::verify_p1363(curve, &point, &digest, sig)
        }
        ALG_ED25519 => match (<&[u8; 32]>::try_from(key), <&[u8; 64]>::try_from(sig)) {
            (Ok(k), Ok(s)) => crypto::ed25519::verify(k, data, s),
            _ => false,
        },
        ALG_ED448 => match (<&[u8; 57]>::try_from(key), <&[u8; 114]>::try_from(sig)) {
            (Ok(k), Ok(s)) => crypto::ed448::verify(k, data, s),
            _ => false,
        },
        _ => false,
    }
}

/// the digest a DS of this type holds for a DNSKEY (owner in wire form, the key's RDATA)
pub fn ds_digest(owner: &[u8], dnskey_rdata: &[u8], digest_type: u8) -> Option<Vec<u8>> {
    let mut input = owner.to_vec();
    input.extend_from_slice(dnskey_rdata);
    Some(match digest_type {
        DIGEST_SHA1 => crypto::sha1(&input).to_vec(),
        DIGEST_SHA256 => crypto::sha256(&input).to_vec(),
        DIGEST_SHA384 => crypto::sha384(&input).to_vec(),
        _ => return None,
    })
}

/// whether a DS names this DNSKEY record (tag, algorithm and digest; a digest type checked)
pub fn ds_matches(ds: &Ds, key: &Record) -> bool {
    let RData::Dnskey(k) = &key.data else { return false };
    k.algorithm == ds.algorithm && k.key_tag() == ds.key_tag && ds_digest(&key.owner, &key.rdata, ds.digest_type).is_some_and(|d| d == ds.digest)
}

// ---------------------------------------------------------------- denial: NSEC

/// what a proof of denial shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Denial {
    /// the name does not exist (NXDOMAIN; RFC 9824's compact answer: NXNAME)
    NoName,
    /// the name exists without records of the type (NODATA; an empty non-terminal too)
    NoData,
    /// NSEC3 opt-out covers the name: an unsigned delegation may be there, so what the answer
    /// says is insecure (RFC 5155 6, 8.6, 9.2)
    OptOut,
    /// NSEC3 with more iterations than NSEC3_MAX_ITERATIONS: insecure (RFC 9276 3.2)
    Iterations,
}

/// the NSEC records of a section (owner, next name, types)
fn nsecs(rs: &[&Record]) -> Vec<(Vec<u8>, Vec<u8>, Vec<u16>)> {
    rs.iter()
        .filter_map(|r| match &r.data {
            RData::Nsec { next, types } => Some((r.owner.clone(), wire(next)?, types.clone())),
            _ => None,
        })
        .collect()
}

/// owner < n < next in canonical order; the zone's last NSEC points back to the apex
fn nsec_covers(owner: &[u8], next: &[u8], n: &[u8]) -> bool {
    let after = canonical_cmp(owner, n) == Ordering::Less;
    if canonical_cmp(owner, next) == Ordering::Less {
        after && canonical_cmp(n, next) == Ordering::Less
    } else {
        // the last NSEC: names after it, or (in a zone of its own) before the apex
        after || canonical_cmp(n, next) == Ordering::Less
    }
}

/// a delegation's NSEC (NS without SOA) or a DNAME's: it proves nothing below its owner
fn cut(types: &[u16]) -> bool {
    (types.contains(&TYPE_NS) && !types.contains(&TYPE_SOA)) || types.contains(&TYPE_DNAME)
}

/// the NSEC that covers n, if one does, usable for names at that place (not from above a cut)
fn covering<'a>(ns: &'a [(Vec<u8>, Vec<u8>, Vec<u16>)], n: &[u8]) -> Option<&'a (Vec<u8>, Vec<u8>, Vec<u16>)> {
    ns.iter().find(|(o, nx, t)| nsec_covers(o, nx, n) && !(is_below_or_eq(n, o) && o.as_slice() != n && cut(t)))
}

/// the longest name that is an ancestor of n and of the owner or next name of the NSEC
fn common_ancestor(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut x = a;
    while !is_below_or_eq(b, x) {
        x = parent_of(x);
    }
    x.to_vec()
}

/// what validated NSEC records (owners and signatures checked by the caller, from the zone
/// whose apex is zone) prove about qname and qtype
pub fn deny_nsec(qname: &[u8], qtype: u16, rs: &[&Record], zone: &[u8]) -> Result<Denial, Fail> {
    let ns = nsecs(rs);
    if !is_below_or_eq(qname, zone) {
        return Err(Fail::Proof);
    }
    // the name exists: NODATA when the type and CNAME are not there; RFC 9824's NXNAME: none
    if let Some((_, _, t)) = ns.iter().find(|(o, _, _)| o.as_slice() == qname) {
        if t.contains(&TYPE_NXNAME) && !t.contains(&qtype) {
            return Ok(Denial::NoName);
        }
        // the parent's side of a delegation proves only DS away (RFC 6840 4.4)
        let parent_side = t.contains(&TYPE_NS) && !t.contains(&TYPE_SOA);
        if t.contains(&qtype) || t.contains(&TYPE_CNAME) || (parent_side && qtype != TYPE_DS) || (qtype == TYPE_DS && t.contains(&TYPE_SOA)) {
            return Err(Fail::Proof);
        }
        return Ok(Denial::NoData);
    }
    let Some((o, nx, _)) = covering(&ns, qname) else { return Err(Fail::Proof) };
    // an empty non-terminal: the next name is below qname
    if is_below_or_eq(nx, qname) {
        return Ok(Denial::NoData);
    }
    // the closest encloser, and the wildcard below it
    let ce = {
        let (a, b) = (common_ancestor(qname, o), common_ancestor(qname, nx));
        if a.len() >= b.len() { a } else { b }
    };
    if !is_below_or_eq(&ce, zone) {
        return Err(Fail::Proof);
    }
    let wc = wildcard_of(&ce);
    if let Some((_, _, t)) = ns.iter().find(|(o, _, _)| *o == wc) {
        // a wildcard that is there without the type: NODATA (RFC 4035 3.1.3.4)
        return if t.contains(&qtype) || t.contains(&TYPE_CNAME) { Err(Fail::Proof) } else { Ok(Denial::NoData) };
    }
    if covering(&ns, &wc).is_some() { Ok(Denial::NoName) } else { Err(Fail::Proof) }
}

/// what a DS query's NODATA answer (from the parent zone) proves about the name n
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DsDenial {
    /// n is a delegation without DS: the zone below is unsigned
    Delegation,
    /// n is a name inside the zone (or an empty non-terminal): no delegation there
    NoCut,
    /// NSEC3 opt-out covers n: an unsigned delegation may be there (RFC 5155 6)
    OptOut,
    /// NSEC3 with more iterations than NSEC3_MAX_ITERATIONS: insecure
    Iterations,
}

/// the proof of validated NSEC or NSEC3 records of the zone (its apex: zone) that n has no DS
pub fn deny_ds(n: &[u8], rs: &[&Record], zone: &[u8]) -> Result<DsDenial, Fail> {
    if !is_below_or_eq(n, zone) || n == zone {
        return Err(Fail::Proof);
    }
    let at = |t: &[u16]| {
        // the child's apex (SOA) answered, or a DS is there after all: no proof
        if t.contains(&TYPE_DS) || t.contains(&TYPE_SOA) || t.contains(&TYPE_CNAME) {
            Err(Fail::Proof)
        } else if t.contains(&TYPE_NS) {
            Ok(DsDenial::Delegation)
        } else {
            Ok(DsDenial::NoCut)
        }
    };
    if rs.iter().any(|r| r.rtype == TYPE_NSEC) {
        let ns = nsecs(rs);
        if let Some((_, _, t)) = ns.iter().find(|(o, _, _)| o.as_slice() == n) {
            return at(t);
        }
        // an empty non-terminal: covered, the next name below n
        return match covering(&ns, n) {
            Some((_, nx, _)) if is_below_or_eq(nx, n) => Ok(DsDenial::NoCut),
            _ => Err(Fail::Proof),
        };
    }
    let n3 = nsec3s(rs, zone)?;
    let Some(first) = n3.first() else { return Err(Fail::Proof) };
    if n3.iter().any(|x| x.rec.iterations > NSEC3_MAX_ITERATIONS) {
        return Ok(DsDenial::Iterations);
    }
    let (salt, iter) = (first.rec.salt.clone(), first.rec.iterations);
    let hash = |x: &[u8]| nsec3_hash(x, &salt, iter);
    let h = hash(n);
    if let Some(m) = n3.iter().find(|x| x.owner == h) {
        return at(&m.rec.types);
    }
    let (_, cover) = closest_encloser(n, zone, &n3, &hash)?;
    if cover.rec.flags & 1 == 1 { Ok(DsDenial::OptOut) } else { Err(Fail::Proof) }
}

/// that the name a wildcard answered for does not exist, nor any name between it and the
/// closest encloser ce (from the RRSIG's labels, Checked::wildcard; RFC 4035 5.3.4): an NSEC
/// covers the next closer name (one label below ce on the way to qname), and its next name is
/// not below it (that would make the next closer name an empty non-terminal, which the
/// wildcard does not answer for)
pub fn wildcard_nsec(qname: &[u8], ce: &[u8], rs: &[&Record]) -> Result<(), Fail> {
    if qname == ce || !is_below_or_eq(qname, ce) {
        return Err(Fail::Proof);
    }
    let nc = suffix(qname, label_count(ce) + 1);
    match covering(&nsecs(rs), nc) {
        Some((_, nx, _)) if !is_below_or_eq(nx, nc) => Ok(()),
        _ => Err(Fail::Proof),
    }
}

// ---------------------------------------------------------------- denial: NSEC3

/// base32hex without padding (RFC 4648 7), as an NSEC3 owner's first label holds the hash
pub fn unbase32hex(s: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for &c in s {
        let v = match c.to_ascii_lowercase() {
            b'0'..=b'9' => c - b'0',
            c @ b'a'..=b'v' => c - b'a' + 10,
            _ => return None,
        } as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    // the bits left over must be zero padding
    (acc & ((1 << bits) - 1) == 0).then_some(out)
}

/// NSEC3's hash of a name (RFC 5155 5): SHA-1 over the name and the salt, iterations times more
pub fn nsec3_hash(name: &[u8], salt: &[u8], iterations: u16) -> [u8; 20] {
    let mut h = crypto::Sha1::new();
    h.update(name);
    h.update(salt);
    let mut x = h.finalize();
    for _ in 0..iterations {
        let mut h = crypto::Sha1::new();
        h.update(&x);
        h.update(salt);
        x = h.finalize();
    }
    x
}

struct N3<'a> {
    owner: Vec<u8>,
    rec: &'a Nsec3,
}

/// whether hash h is strictly between an NSEC3's owner and next hash (with the wrap at the end)
fn n3_covers(n: &N3, h: &[u8]) -> bool {
    let (o, nx) = (n.owner.as_slice(), n.rec.next.as_slice());
    if o < nx { o < h && h < nx } else { o < h || h < nx }
}

/// what validated NSEC3 records of the zone whose apex is zone prove about qname and qtype
pub fn deny_nsec3(qname: &[u8], qtype: u16, rs: &[&Record], zone: &[u8]) -> Result<Denial, Fail> {
    let n3 = nsec3s(rs, zone)?;
    let Some(first) = n3.first() else { return Err(Fail::Proof) };
    if n3.iter().any(|n| n.rec.iterations > NSEC3_MAX_ITERATIONS) {
        return Ok(Denial::Iterations);
    }
    if !is_below_or_eq(qname, zone) {
        return Err(Fail::Proof);
    }
    let (salt, iter) = (first.rec.salt.clone(), first.rec.iterations);
    let hash = |n: &[u8]| nsec3_hash(n, &salt, iter);
    // a match: NODATA unless the type or CNAME is there
    let hq = hash(qname);
    if let Some(m) = n3.iter().find(|n| n.owner == hq) {
        let t = &m.rec.types;
        let parent_side = t.contains(&TYPE_NS) && !t.contains(&TYPE_SOA);
        if t.contains(&qtype) || t.contains(&TYPE_CNAME) || (parent_side && qtype != TYPE_DS) {
            return Err(Fail::Proof);
        }
        return Ok(Denial::NoData);
    }
    let (ce, nc_cover) = closest_encloser(qname, zone, &n3, &hash)?;
    let opt_out = nc_cover.rec.flags & 1 == 1;
    if qtype == TYPE_DS {
        // no NSEC3 for the delegation: opt-out must cover it (RFC 5155 8.6)
        return if opt_out { Ok(Denial::OptOut) } else { Err(Fail::Proof) };
    }
    let wc = wildcard_of(&ce);
    let hw = hash(&wc);
    if let Some(m) = n3.iter().find(|n| n.owner == hw) {
        // a wildcard there without the type: NODATA (8.7)
        let t = &m.rec.types;
        return if t.contains(&qtype) || t.contains(&TYPE_CNAME) { Err(Fail::Proof) } else if opt_out { Ok(Denial::OptOut) } else { Ok(Denial::NoData) };
    }
    if !n3.iter().any(|n| n3_covers(n, &hw)) {
        return Err(Fail::Proof);
    }
    // NXDOMAIN (8.4); with opt-out over the next closer name an unsigned delegation may be there
    Ok(if opt_out { Denial::OptOut } else { Denial::NoName })
}

/// that the name a wildcard answered for does not exist: the next closer name below the closest
/// encloser is covered (RFC 5155 8.8); Denial::OptOut when an opt-out NSEC3 covers it
pub fn wildcard_nsec3(qname: &[u8], ce: &[u8], rs: &[&Record], zone: &[u8]) -> Result<Option<Denial>, Fail> {
    let n3 = nsec3s(rs, zone)?;
    let Some(first) = n3.first() else { return Err(Fail::Proof) };
    if n3.iter().any(|n| n.rec.iterations > NSEC3_MAX_ITERATIONS) {
        return Ok(Some(Denial::Iterations));
    }
    if !is_below_or_eq(qname, ce) || qname == ce {
        return Err(Fail::Proof);
    }
    let nc = suffix(qname, label_starts(ce).len() + 1);
    let h = nsec3_hash(nc, &first.rec.salt, first.rec.iterations);
    match n3.iter().find(|n| n3_covers(n, &h)) {
        Some(n) if n.rec.flags & 1 == 1 => Ok(Some(Denial::OptOut)),
        Some(_) => Ok(None),
        None => Err(Fail::Proof),
    }
}

/// the usable NSEC3 records of the zone: SHA-1, flags 0 or 1, the owner one hash label below
/// the zone, all with the same salt and iterations (RFC 5155 8.1, 8.2)
fn nsec3s<'a>(rs: &[&'a Record], zone: &[u8]) -> Result<Vec<N3<'a>>, Fail> {
    let mut v: Vec<N3> = Vec::new();
    for r in rs.iter().filter(|r| r.rtype == TYPE_NSEC3).take(NSEC3_MAX_RECORDS) {
        let RData::Nsec3(n) = &r.data else { continue };
        if n.hash != 1 || n.flags > 1 || parent_of(&r.owner) != zone || r.owner.first().is_none_or(|&l| l == 0) {
            continue;
        }
        let Some(h) = unbase32hex(&r.owner[1..1 + r.owner[0] as usize]) else { continue };
        if h.len() != 20 || n.next.len() != 20 {
            continue;
        }
        if let Some(f) = v.first()
            && (f.rec.salt != n.salt || f.rec.iterations != n.iterations)
        {
            return Err(Fail::Proof);
        }
        v.push(N3 { owner: h, rec: n });
    }
    Ok(v)
}

/// RFC 5155 8.3: the closest encloser of qname and the NSEC3 that covers the next closer name
fn closest_encloser<'a, 'b>(qname: &[u8], zone: &[u8], n3: &'b [N3<'a>], hash: &dyn Fn(&[u8]) -> [u8; 20]) -> Result<(Vec<u8>, &'b N3<'a>), Fail> {
    let mut sname = qname;
    let mut covered: Option<&N3> = None;
    loop {
        let h = hash(sname);
        if let Some(m) = n3.iter().find(|n| n.owner == h) {
            let Some(c) = covered else { return Err(Fail::Proof) };
            // the closest encloser's NSEC3 is from this zone: no DNAME, NS only with SOA
            if cut(&m.rec.types) {
                return Err(Fail::Proof);
            }
            return Ok((sname.to_vec(), c));
        }
        covered = n3.iter().find(|n| n3_covers(n, &h));
        if sname == zone || sname.first().is_none_or(|&l| l == 0) {
            return Err(Fail::Proof);
        }
        sname = parent_of(sname);
    }
}

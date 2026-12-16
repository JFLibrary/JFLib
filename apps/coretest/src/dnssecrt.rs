// dnssecrt -- DNSSEC validation end to end: zones signed here (a test root with NSEC, a TLD
// with NSEC3 and opt-out, zones with NSEC and NSEC3; Ed25519 with a KSK and a ZSK, Ed448, ECDSA
// P-256, RSA/SHA-512) answered by a test server on loopback as a recursive resolver would
// (signatures, NSEC and NSEC3 proofs of NXDOMAIN, NODATA, wildcards and empty non-terminals,
// CNAME chains across zones, a DNAME), and the resolver with the test root's key as its only
// anchor: secure answers, insecure ones (no DS, opt-out, a DS of an unknown algorithm, NSEC3
// with 100 iterations), bogus ones (a signature changed, expired or left out, an NXDOMAIN
// without proof, a DS that names no key, a DS answer stripped of its proof, a wildcard's NSEC
// expanded to a name to deny its types); then DANE: TLSA records of these zones for a TLS
// server of its own (DANE-EE, DANE-TA, a mismatch, a wrong name, an insecure zone)

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crypto::ecdsa::{self, Curve};
use netio::dns::{Config, Dnssec, Resolver, BOGUS};
use netio::tls::{ClientConfig, Identity, ServerConfig, Trust};
use netio::x509::{Cert, CertBuilder};
use netpkt::dns::{self as wire, Dnskey, Ds, Edns, Message, Nsec3, RData, Rr, Rrsig, Soa};
use netpkt::dnssec::{self as sec, Record};
use plat::net::{IpAddr, NetErrorKind, SocketAddr, TcpListener};

use crate::dnssect::rec;
use crate::T;

const TTL: u32 = 300;

#[allow(clippy::large_enum_variant)]
enum Key {
    Ed25519(crypto::ed25519::Keypair),
    Ed448(crypto::ed448::Keypair),
    P256(Vec<u8>),
    Rsa(crypto::rsa::PrivateKey, Vec<u8>),
}

impl Key {
    fn alg(&self) -> u8 {
        match self {
            Key::Ed25519(_) => sec::ALG_ED25519,
            Key::Ed448(_) => sec::ALG_ED448,
            Key::P256(_) => sec::ALG_ECDSAP256SHA256,
            Key::Rsa(..) => sec::ALG_RSASHA512,
        }
    }
    fn public(&self) -> Vec<u8> {
        match self {
            Key::Ed25519(k) => k.public.to_vec(),
            Key::Ed448(k) => k.public.to_vec(),
            Key::P256(s) => ecdsa::public_key(Curve::P256, s).map(|p| p[1..].to_vec()).unwrap_or_default(),
            Key::Rsa(_, pk) => pk.clone(),
        }
    }
    fn sign(&self, data: &[u8]) -> Vec<u8> {
        match self {
            Key::Ed25519(k) => k.sign(data).to_vec(),
            Key::Ed448(k) => k.sign(data).to_vec(),
            Key::P256(s) => ecdsa::sign(Curve::P256, s, crypto::HashAlg::Sha256, &crypto::sha256(data), &[]).unwrap_or_default(),
            Key::Rsa(k, _) => k.sign_pkcs1(crypto::HashAlg::Sha512, &crypto::sha512(data)).unwrap_or_default(),
        }
    }
}

/// what a zone does wrong on purpose
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tweak {
    BadSig,
    Expired,
    NoSig,
    FakeNx,
    /// a signature that ends in 100 seconds
    Soon,
    /// NODATA with the NSEC of the wildcard above, its owner expanded to the name (as Unbound
    /// 1.24's auth-zone sends it): signed, but no proof for that name (RFC 4035 5.4)
    WildNsec,
    /// the name's signed records, and beside them a forged CNAME to evil.secure.test with a
    /// forged A there (which a reader following the CNAME takes)
    CnameMix,
    /// the name's signed records with RCODE NXDOMAIN
    NxPositive,
    /// RRSIGs that name the root as their signer
    SignerRoot,
    /// NXDOMAIN whose NSEC and SOA signatures name the root as their signer
    NxRootSigner,
    /// the A of the wildcard two labels up, expanded to the name, with the NSEC that covers
    /// the name (but not the next closer name, an empty non-terminal)
    WildEnt,
    /// signatures whose own TTL is 30 s (the RRset's 300)
    ShortSig,
}

struct Zone {
    apex: String,
    /// (key, flags): 257 a KSK, 256 a ZSK; none: an unsigned zone
    keys: Vec<(Key, u16)>,
    /// NSEC3 (iterations, opt-out); None: NSEC
    nsec3: Option<(u16, bool)>,
    rrs: Vec<Rr>,
    /// the parent publishes no DS / a DS with a wrong digest / of this algorithm / answers the
    /// DS query without signatures and proof
    no_ds: bool,
    bad_ds: bool,
    ds_alg: Option<u8>,
    strip_ds: bool,
    tweaks: Vec<(String, Tweak)>,
}

impl Zone {
    fn new(apex: &str, keys: Vec<(Key, u16)>, nsec3: Option<(u16, bool)>) -> Zone {
        let mut z = Zone { apex: String::from(apex), keys, nsec3, rrs: Vec::new(), no_ds: false, bad_ds: false, ds_alg: None, strip_ds: false, tweaks: Vec::new() };
        let ns = if apex == "." { String::from("ns.root") } else { format!("ns.{}", apex) };
        z.add(apex, RData::Soa(Soa { mname: ns.clone(), rname: String::from("admin.test"), serial: 1, refresh: 3600, retry: 600, expire: 86400, minimum: TTL }));
        z.add(apex, RData::Ns(ns));
        let dnskeys: Vec<RData> = z.keys.iter().map(|(k, f)| RData::Dnskey(Dnskey { flags: *f, protocol: 3, algorithm: k.alg(), key: k.public() })).collect();
        for d in dnskeys {
            z.add(apex, d);
        }
        if let Some((it, _)) = nsec3 {
            z.add(apex, RData::Nsec3Param(netpkt::dns::Nsec3Param { hash: 1, flags: 0, iterations: it, salt: Vec::new() }));
        }
        z
    }
    fn add(&mut self, owner: &str, d: RData) {
        self.rrs.push(Rr::new(owner, TTL, d));
    }
    fn signed(&self) -> bool {
        !self.keys.is_empty()
    }
    fn wire(&self) -> Vec<u8> {
        sec::wire(&self.apex).unwrap_or_default()
    }
    fn tweak(&self, owner: &[u8]) -> Option<Tweak> {
        self.tweaks.iter().find(|(n, _)| sec::wire(n).as_deref() == Some(owner)).map(|(_, t)| *t)
    }
    /// the names below a delegation (not the cut itself) are not this zone's
    fn cuts(&self) -> Vec<Vec<u8>> {
        let apex = self.wire();
        self.rrs.iter().filter(|r| r.rtype == wire::TYPE_NS).filter_map(|r| sec::wire(&r.name)).filter(|n| *n != apex).collect()
    }
    fn owners(&self) -> Vec<Vec<u8>> {
        let cuts = self.cuts();
        let mut v: Vec<Vec<u8>> = self.rrs.iter().filter_map(|r| sec::wire(&r.name)).filter(|n| !cuts.iter().any(|c| n != c && sec::is_below_or_eq(n, c))).collect();
        v.sort_by(|a, b| sec::canonical_cmp(a, b));
        v.dedup();
        v
    }
    /// every name that exists: the owners and the empty non-terminals between them and the apex
    fn names(&self) -> Vec<Vec<u8>> {
        let apex = self.wire();
        let mut v = self.owners();
        for o in self.owners() {
            let mut n = sec::parent_of(&o).to_vec();
            while n.len() > apex.len() {
                v.push(n.clone());
                n = sec::parent_of(&n).to_vec();
            }
        }
        v.sort_by(|a, b| sec::canonical_cmp(a, b));
        v.dedup();
        v
    }
    fn types_at(&self, n: &[u8]) -> Vec<u16> {
        let mut t: Vec<u16> = self.rrs.iter().filter(|r| sec::wire(&r.name).as_deref() == Some(n)).map(|r| r.rtype).collect();
        let cut = self.cuts().iter().any(|c| c == n);
        if self.signed() && !t.is_empty() && (!cut || t.contains(&wire::TYPE_DS)) {
            t.push(wire::TYPE_RRSIG);
        }
        t.sort_unstable();
        t.dedup();
        t
    }
    fn rrs_at(&self, n: &[u8], rtype: u16) -> Vec<Rr> {
        self.rrs.iter().filter(|r| r.rtype == rtype && sec::wire(&r.name).as_deref() == Some(n)).cloned().collect()
    }
}

struct Universe {
    zones: Vec<Zone>,
    now: u32,
}

impl Universe {
    /// the zone that answers for n: the deepest one it is in; a DS of a zone's apex is its parent's
    fn zone_for(&self, n: &[u8], rtype: u16) -> Option<&Zone> {
        self.zones
            .iter()
            .filter(|z| sec::is_below_or_eq(n, &z.wire()) && !(rtype == wire::TYPE_DS && z.wire() == n && z.apex != "."))
            .max_by_key(|z| z.wire().len())
    }

    /// RRSIGs over an RRset by the zone's keys (the DNSKEY RRset by the KSKs, the rest by the ZSK)
    fn sign(&self, z: &Zone, set: &[Rr], out: &mut Vec<Rr>) {
        if !z.signed() || set.is_empty() {
            return;
        }
        let owner = sec::wire(&set[0].name).unwrap_or_default();
        // the tweaks spoil the name's data, not the proofs that pass by it
        let tweak = if matches!(set[0].rtype, wire::TYPE_NSEC | wire::TYPE_NSEC3) { None } else { z.tweak(&owner) };
        if tweak == Some(Tweak::NoSig) {
            return;
        }
        let recs: Vec<Record> = set.iter().map(|r| rec(&r.name, r.ttl, r.data.clone())).collect();
        let refs: Vec<&Record> = recs.iter().collect();
        let dnskey = set[0].rtype == wire::TYPE_DNSKEY;
        let has_zsk = z.keys.iter().any(|(_, f)| *f == 256);
        for (k, f) in &z.keys {
            if (dnskey && *f != 257) || (!dnskey && has_zsk && *f != 256) {
                continue;
            }
            let (inc, exp) = match tweak {
                Some(Tweak::Expired) => (self.now - 10 * 86400, self.now - 3 * 86400),
                Some(Tweak::Soon) => (self.now - 86400, self.now + 100),
                _ => (self.now - 86400, self.now + 7 * 86400),
            };
            let tag = Dnskey { flags: *f, protocol: 3, algorithm: k.alg(), key: k.public() }.key_tag();
            // (a wildcard's records are signed as "*.ce": label_count leaves the "*" out)
            let labels = sec::label_count(&owner) as u8;
            let signer = if tweak == Some(Tweak::SignerRoot) { String::from(".") } else { z.apex.clone() };
            let mut s = Rrsig { type_covered: set[0].rtype, algorithm: k.alg(), labels, original_ttl: set[0].ttl, expiration: exp, inception: inc, key_tag: tag, signer, signature: Vec::new() };
            s.signature = k.sign(&sec::signing_input(&refs, &s).unwrap_or_default());
            if tweak == Some(Tweak::BadSig) {
                s.signature[3] ^= 0x40;
            }
            let ttl = if tweak == Some(Tweak::ShortSig) { 30 } else { set[0].ttl };
            out.push(Rr::new(&set[0].name, ttl, RData::Rrsig(s)));
        }
    }

    fn push(&self, z: &Zone, set: Vec<Rr>, out: &mut Vec<Rr>) {
        let mut sigs = Vec::new();
        self.sign(z, &set, &mut sigs);
        out.extend(set);
        out.extend(sigs);
    }

    fn nsec_chain(&self, z: &Zone) -> Vec<Rr> {
        let names = z.owners();
        let mut v = Vec::new();
        for (i, n) in names.iter().enumerate() {
            let next = &names[(i + 1) % names.len()];
            let mut types = z.types_at(n);
            types.push(wire::TYPE_NSEC);
            if !types.contains(&wire::TYPE_RRSIG) {
                types.push(wire::TYPE_RRSIG);
            }
            v.push(Rr::new(&sec::text(n), TTL, RData::Nsec { next: sec::text(next), types }));
        }
        v
    }

    /// (hash, record) of the zone's NSEC3 chain; with opt-out without the unsigned delegations
    fn nsec3_chain(&self, z: &Zone) -> Vec<([u8; 20], Rr)> {
        let Some((it, opt_out)) = z.nsec3 else { return Vec::new() };
        let cuts = z.cuts();
        let insecure: Vec<&Vec<u8>> = cuts.iter().filter(|c| !z.types_at(c).contains(&wire::TYPE_DS)).collect();
        let names: Vec<Vec<u8>> = z.names().into_iter().filter(|n| !(opt_out && insecure.contains(&n))).collect();
        let mut hashed: Vec<([u8; 20], Vec<u8>)> = names.into_iter().map(|n| (sec::nsec3_hash(&n, &[], it), n)).collect();
        hashed.sort();
        let mut v = Vec::new();
        for (i, (h, n)) in hashed.iter().enumerate() {
            let next = hashed[(i + 1) % hashed.len()].0;
            let n3 = Nsec3 { hash: 1, flags: opt_out as u8, iterations: it, salt: Vec::new(), next: next.to_vec(), types: z.types_at(n) };
            let owner = format!("{}.{}", wire::base32hex(h).to_ascii_lowercase(), z.apex);
            v.push((*h, Rr::new(&owner, TTL, RData::Nsec3(n3))));
        }
        v
    }

    /// the NSEC that covers n (its owner before n, its next name after)
    fn nsec_cover(&self, z: &Zone, n: &[u8]) -> Option<Rr> {
        let chain = self.nsec_chain(z);
        chain.iter().rev().find(|r| sec::canonical_cmp(&sec::wire(&r.name).unwrap_or_default(), n) == core::cmp::Ordering::Less).or(chain.last()).cloned()
    }

    fn n3_match(&self, z: &Zone, n: &[u8]) -> Option<Rr> {
        let it = z.nsec3?.0;
        let h = sec::nsec3_hash(n, &[], it);
        self.nsec3_chain(z).into_iter().find(|(x, _)| *x == h).map(|(_, r)| r)
    }

    fn n3_cover(&self, z: &Zone, n: &[u8]) -> Option<Rr> {
        let it = z.nsec3?.0;
        let h = sec::nsec3_hash(n, &[], it);
        let chain = self.nsec3_chain(z);
        chain.iter().rev().find(|(x, _)| *x < h).or(chain.last()).map(|(_, r)| r.clone())
    }

    /// the denial records (each signed) of a set of names to match or cover
    fn deny(&self, z: &Zone, matching: &[Vec<u8>], covering: &[Vec<u8>], out: &mut Vec<Rr>) {
        if !z.signed() {
            return;
        }
        let mut rs: Vec<Rr> = Vec::new();
        for n in matching {
            let r = if z.nsec3.is_some() { self.n3_match(z, n) } else { self.nsec_chain(z).into_iter().find(|r| sec::wire(&r.name).as_deref() == Some(n.as_slice())) };
            rs.extend(r);
        }
        for n in covering {
            rs.extend(if z.nsec3.is_some() { self.n3_cover(z, n) } else { self.nsec_cover(z, n) });
        }
        let mut seen: Vec<String> = Vec::new();
        for r in rs {
            if seen.contains(&r.name) {
                continue;
            }
            seen.push(r.name.clone());
            self.push(z, vec![r], out);
        }
    }

    fn soa(&self, z: &Zone, out: &mut Vec<Rr>) {
        let set = z.rrs_at(&z.wire(), wire::TYPE_SOA);
        self.push(z, set, out);
    }

    /// the answer to (qname, qtype) as a recursive resolver gives it
    fn resolve(&self, qname: &str, qtype: u16, m: &mut Message, depth: usize) {
        let Some(qn) = sec::wire(qname) else { return };
        let Some(z) = self.zone_for(&qn, qtype) else {
            m.header.rcode = 3;
            return;
        };
        let apex = z.wire();
        if qtype == wire::TYPE_DS && self.zones.iter().any(|c| c.wire() == qn && c.strip_ds) {
            self.soa_unsigned(z, m);
            return;
        }
        if z.tweak(&qn) == Some(Tweak::FakeNx) {
            m.header.rcode = 3;
            self.soa(z, &mut m.authority);
            return;
        }
        match z.tweak(&qn) {
            Some(Tweak::CnameMix) => {
                self.push(z, z.rrs_at(&qn, qtype), &mut m.answers);
                m.answers.push(Rr::new(qname, TTL, RData::Cname(String::from("evil.secure.test"))));
                m.answers.push(Rr::new("evil.secure.test", TTL, RData::A(netpkt::Ipv4([127, 0, 0, 99]))));
                return;
            }
            Some(Tweak::NxPositive) => {
                self.push(z, z.rrs_at(&qn, qtype), &mut m.answers);
                m.header.rcode = 3;
                self.soa(z, &mut m.authority);
                return;
            }
            Some(Tweak::NxRootSigner) => {
                m.header.rcode = 3;
                let mut auth = Vec::new();
                self.soa(z, &mut auth);
                self.deny(z, &[], &[qn.clone()], &mut auth);
                for r in auth.iter_mut() {
                    if let RData::Rrsig(x) = &mut r.data {
                        x.signer = String::from(".");
                    }
                }
                m.authority.extend(auth);
                return;
            }
            Some(Tweak::WildEnt) => {
                let mut wc = Vec::from(&b"\x01*"[..]);
                wc.extend_from_slice(sec::parent_of(sec::parent_of(&qn)));
                let set: Vec<Rr> = z.rrs_at(&wc, qtype);
                let mut sigs = Vec::new();
                self.sign(z, &set, &mut sigs);
                m.answers.extend(set.into_iter().map(|r| Rr { name: String::from(qname), ..r }));
                m.answers.extend(sigs.into_iter().map(|r| Rr { name: String::from(qname), ..r }));
                self.deny(z, &[], &[qn.clone()], &mut m.authority);
                return;
            }
            _ => {}
        }
        if z.tweak(&qn) == Some(Tweak::WildNsec) {
            let mut wc = Vec::from(&b"\x01*"[..]);
            wc.extend_from_slice(sec::parent_of(&qn));
            if let Some(r) = self.nsec_chain(z).into_iter().find(|r| sec::wire(&r.name).as_deref() == Some(wc.as_slice())) {
                let mut sigs = Vec::new();
                self.sign(z, core::slice::from_ref(&r), &mut sigs);
                self.soa(z, &mut m.authority);
                m.authority.push(Rr { name: String::from(qname), ..r });
                m.authority.extend(sigs.into_iter().map(|x| Rr { name: String::from(qname), ..x }));
            }
            return;
        }
        let names = z.names();
        if names.contains(&qn) {
            let set = z.rrs_at(&qn, qtype);
            if !set.is_empty() {
                self.push(z, set, &mut m.answers);
                return;
            }
            let cname = z.rrs_at(&qn, wire::TYPE_CNAME);
            if qtype != wire::TYPE_CNAME && !cname.is_empty() && depth < 8 {
                let RData::Cname(target) = &cname[0].data else { return };
                let target = target.clone();
                self.push(z, cname, &mut m.answers);
                self.resolve(&target, qtype, m, depth + 1);
                return;
            }
            // NODATA (an empty non-terminal: NSEC covers it, NSEC3 matches it; a delegation
            // that opt-out leaves out of the chain: the closest encloser's proof)
            self.soa(z, &mut m.authority);
            let owner = z.owners().contains(&qn);
            if z.nsec3.is_some() && self.n3_match(z, &qn).is_none() {
                let chain: Vec<Vec<u8>> = z.names().into_iter().filter(|n| self.n3_match(z, n).is_some()).collect();
                let mut ce = sec::parent_of(&qn).to_vec();
                while !chain.contains(&ce) && ce.len() > apex.len() {
                    ce = sec::parent_of(&ce).to_vec();
                }
                let mut nc = qn.clone();
                while sec::parent_of(&nc) != ce.as_slice() {
                    nc = sec::parent_of(&nc).to_vec();
                }
                self.deny(z, &[ce], &[nc], &mut m.authority);
            } else if owner || z.nsec3.is_some() {
                self.deny(z, &[qn], &[], &mut m.authority);
            } else {
                self.deny(z, &[], &[qn], &mut m.authority);
            }
            return;
        }
        // a DNAME above the name
        let mut a = sec::parent_of(&qn).to_vec();
        while a.len() >= apex.len() {
            let d = z.rrs_at(&a, wire::TYPE_DNAME);
            if let Some(RData::Dname(to)) = d.first().map(|r| r.data.clone()) {
                let prefix = sec::text(&qn[..qn.len() - a.len()].iter().copied().chain([0]).collect::<Vec<u8>>());
                let target = if to == "." { prefix } else { format!("{}.{}", prefix, to) };
                self.push(z, d, &mut m.answers);
                m.answers.push(Rr::new(qname, TTL, RData::Cname(target.clone())));
                self.resolve(&target, qtype, m, depth + 1);
                return;
            }
            if a == apex {
                break;
            }
            a = sec::parent_of(&a).to_vec();
        }
        // the closest encloser and its wildcard
        let mut ce = sec::parent_of(&qn).to_vec();
        while !names.contains(&ce) && ce.len() > apex.len() {
            ce = sec::parent_of(&ce).to_vec();
        }
        let mut nc = qn.clone();
        while sec::parent_of(&nc) != ce.as_slice() {
            nc = sec::parent_of(&nc).to_vec();
        }
        let mut wc = Vec::from(&b"\x01*"[..]);
        wc.extend_from_slice(&ce);
        if names.contains(&wc) {
            let set: Vec<Rr> = z.rrs_at(&wc, qtype).into_iter().map(|r| Rr { name: String::from(qname), ..r }).collect();
            if !set.is_empty() {
                // signed as the wildcard: the labels of "*.ce"
                let mut sigs = Vec::new();
                let as_wild: Vec<Rr> = set.iter().map(|r| Rr { name: sec::text(&wc), ..r.clone() }).collect();
                self.sign(z, &as_wild, &mut sigs);
                m.answers.extend(set);
                m.answers.extend(sigs.into_iter().map(|r| Rr { name: String::from(qname), ..r }));
                if z.nsec3.is_some() { self.deny(z, &[], &[nc], &mut m.authority) } else { self.deny(z, &[], &[qn], &mut m.authority) }
                return;
            }
            self.soa(z, &mut m.authority);
            if z.nsec3.is_some() { self.deny(z, &[ce, wc], &[nc], &mut m.authority) } else { self.deny(z, &[wc], &[qn], &mut m.authority) }
            return;
        }
        m.header.rcode = 3;
        self.soa(z, &mut m.authority);
        if z.nsec3.is_some() { self.deny(z, &[ce], &[nc, wc], &mut m.authority) } else { self.deny(z, &[], &[qn, wc], &mut m.authority) }
    }

    fn soa_unsigned(&self, z: &Zone, m: &mut Message) {
        m.authority.extend(z.rrs_at(&z.wire(), wire::TYPE_SOA));
    }

    fn answer(&self, q: &[u8]) -> Option<Vec<u8>> {
        let qm = Message::parse(q).ok()?;
        let question = qm.questions.first()?.clone();
        let mut m = Message::reply_to(&qm);
        m.header.ra = true;
        self.resolve(&question.name, question.qtype, &mut m, 0);
        if let Ok(Some(e)) = qm.edns() {
            let mut r = Edns::new(4096);
            r.dnssec_ok = e.dnssec_ok;
            m.set_edns(Some(&r));
        }
        let (b, _) = m.to_bytes_max(65_000);
        Some(b)
    }
}

/// DS records of a child zone's KSKs as its parent publishes them
fn ds_of(z: &Zone) -> Vec<Ds> {
    z.keys
        .iter()
        .filter(|(_, f)| *f == 257)
        .map(|(k, f)| {
            let key = rec(&z.apex, TTL, RData::Dnskey(Dnskey { flags: *f, protocol: 3, algorithm: k.alg(), key: k.public() }));
            let RData::Dnskey(dk) = &key.data else { unreachable!() };
            let mut digest = sec::ds_digest(&key.owner, &key.rdata, 2).unwrap_or_default();
            if z.bad_ds {
                digest[0] ^= 1;
            }
            Ds { key_tag: dk.key_tag(), algorithm: z.ds_alg.unwrap_or(k.alg()), digest_type: 2, digest }
        })
        .collect()
}

fn ed(seed: u8) -> Key {
    Key::Ed25519(crypto::ed25519::Keypair::from_seed(&[seed; 32]))
}

/// RFC 5702 6.2's RSA key (1024 bits) for RSA/SHA-512
fn rsa_key() -> Key {
    let b = |s: &str| crypto::b64::decode(s).unwrap_or_default();
    let n = b("0eg1M5b563zoq4k5ZEOnWmd2/BvpjzedJVdfIsDcMuuhE5SQ3pfQ7qmdaeMlC6Nf8DKGoUPGPXe06cP27/WRODtxXquSUytkO0kJDk8KX8PtA0+yBWwy7UnZDyCkynO00Uuk8HPVtZeMO1pHtlAGVnc8VjXZlNKdyit99waaE4s=");
    let d = b("rFS1IPbJllFFgFc33B5DDlC1egO8e81P4fFadODbp56V7sphKa6AZQCx8NYAew6VXFFPAKTw41QdHnK5kIYOwxvfFDjDcUGza88qbjyrDPSJenkeZbISMUSSqy7AMFzEolkk6WSn6k3thUVRgSlqDoOV3SEIAsrB043XzGrKIVE=");
    let p = b("8mbtsu9Tl9v7tKSHdCIeprLIQXQLzxlSZun5T1n/OjvXSUtvD7xnZJ+LHqaBj1dIgMbCq2U8O04QVcK3TS9GiQ==");
    let q = b("3a6gkfs74d0Jb7yL4j4adAif4fcp7ZrGt7G5NRVDDY/Mv4TERAKMa0TKN3okKE0A7X+Rv2K84mhT4QLDlllEcw==");
    let e = [1u8, 0, 1];
    let mut public = vec![3u8];
    public.extend_from_slice(&e);
    public.extend_from_slice(&n);
    Key::Rsa(crypto::rsa::PrivateKey::from_parts(&n, &e, &d, &p, &q).expect("RFC 5702's key"), public)
}

/// the zones, with TLSA records for a TLS server on `port` (leaf: its certificate, ca: its CA)
fn universe(port: u16, leaf: &Cert, ca: &Cert) -> (Universe, Vec<Ds>) {
    let now = (plat::unix_time_ns() / 1_000_000_000) as u32;
    let a = |x: u8| RData::A(netpkt::Ipv4([127, 0, 0, x]));
    let tlsa = |u: u8, s: u8, mt: u8, data: Vec<u8>| RData::Tlsa { usage: u, selector: s, matching: mt, data };
    let spki256 = crypto::sha256(&leaf.spki()).to_vec();

    let mut secure = Zone::new("secure.test", vec![(ed(11), 257), (ed(12), 256)], None);
    secure.add("host.secure.test", a(1));
    secure.add("host.secure.test", RData::Txt(vec![b"signed".to_vec()]));
    secure.add("www.secure.test", RData::Cname(String::from("host.secure.test")));
    secure.add("alias.secure.test", RData::Cname(String::from("host.nsec3.test")));
    secure.add("*.wild.secure.test", a(2));
    // a name below a wildcard that has an MX of its own, denied with the wildcard's NSEC
    secure.add("*.wc.secure.test", a(2));
    secure.add("real.wc.secure.test", RData::Mx { pref: 10, host: String::from("host.secure.test") });
    secure.tweaks.push((String::from("real.wc.secure.test"), Tweak::WildNsec));
    secure.tweaks.push((String::from("y.wild.secure.test"), Tweak::WildNsec));
    // what the review of #59 found: records an answer's reader and its validator saw apart
    for (n, tw) in [("mix", Tweak::CnameMix), ("nxpos", Tweak::NxPositive), ("rootsig", Tweak::SignerRoot), ("shortsig", Tweak::ShortSig)] {
        let name = format!("{}.secure.test", n);
        secure.add(&name, a(4));
        secure.tweaks.push((name, tw));
    }
    secure.tweaks.push((String::from("nxroot.secure.test"), Tweak::NxRootSigner));
    // a wildcard whose next closer name below is an empty non-terminal (b.w2, above c.b.w2):
    // it answers for x.w2, not for a.b.w2 (NXDOMAIN)
    secure.add("*.w2.secure.test", a(5));
    secure.add("c.b.w2.secure.test", a(6));
    secure.tweaks.push((String::from("a.b.w2.secure.test"), Tweak::WildEnt));
    secure.add("a.ent.secure.test", a(3));
    secure.add("dn.secure.test", RData::Dname(String::from("nsec3.test")));
    // more than 1232 bytes: truncated over UDP, asked again over TCP
    secure.add("big.secure.test", RData::Txt((0..6u8).map(|i| vec![b'a' + i; 250]).collect()));
    for (n, tw) in [("badsig", Tweak::BadSig), ("expired", Tweak::Expired), ("nosig", Tweak::NoSig), ("fakenx", Tweak::FakeNx), ("soon", Tweak::Soon)] {
        let name = format!("{}.secure.test", n);
        secure.add(&name, a(4));
        secure.tweaks.push((name, tw));
    }
    for n in ["dane", "ta", "tawrong", "badtlsa", "full", "sha512", "unusable"] {
        secure.add(&format!("{}.secure.test", n), a(1));
    }
    let t = |h: &str| format!("_{}._tcp.{}", port, h);
    secure.add(&t("dane.secure.test"), tlsa(3, 1, 1, spki256.clone()));
    secure.add(&t("ta.secure.test"), tlsa(2, 0, 1, crypto::sha256(&ca.der).to_vec()));
    secure.add(&t("tawrong.secure.test"), tlsa(2, 0, 1, crypto::sha256(&ca.der).to_vec()));
    secure.add(&t("badtlsa.secure.test"), tlsa(3, 1, 1, vec![0x55; 32]));
    secure.add(&t("full.secure.test"), tlsa(3, 0, 0, leaf.der.clone()));
    secure.add(&t("sha512.secure.test"), tlsa(3, 1, 2, crypto::sha512(&leaf.spki()).to_vec()));
    secure.add(&t("unusable.secure.test"), tlsa(7, 1, 1, spki256.clone()));
    // where a relative "dane.secure.test" with the search domain secure.test leads first
    secure.add(&t("dane.secure.test.secure.test"), tlsa(3, 1, 1, vec![0x66; 32]));

    let mut nsec3 = Zone::new("nsec3.test", vec![(ed(21), 257)], Some((0, false)));
    nsec3.add("host.nsec3.test", a(5));
    nsec3.add("x.nsec3.test", a(6));
    nsec3.add("*.wild.nsec3.test", a(7));
    nsec3.add("a.ent.nsec3.test", a(8));

    let mut unsigned = Zone::new("unsigned.test", Vec::new(), None);
    unsigned.add("host.unsigned.test", a(9));
    unsigned.add("dane.unsigned.test", a(1));
    unsigned.add(&t("dane.unsigned.test"), tlsa(3, 1, 1, spki256.clone()));

    let mut badds = Zone::new("badds.test", vec![(ed(31), 257)], None);
    badds.add("host.badds.test", a(10));
    badds.bad_ds = true;
    let mut island = Zone::new("island.test", vec![(ed(32), 257)], None);
    island.add("host.island.test", a(11));
    island.no_ds = true;
    // a signed zone below it with a signed DS there: insecure too (the island is)
    let mut kid = Zone::new("kid.island.test", vec![(ed(36), 257)], None);
    kid.add("host.kid.island.test", a(18));
    island.add("kid.island.test", RData::Ns(String::from("ns.kid.island.test")));
    for d in ds_of(&kid) {
        island.add("kid.island.test", RData::Ds(d));
    }
    let mut unknown = Zone::new("unknown-alg.test", vec![(ed(33), 257)], None);
    unknown.add("host.unknown-alg.test", a(12));
    unknown.ds_alg = Some(253);
    let mut strip = Zone::new("stripds.test", vec![(ed(34), 257)], None);
    strip.add("host.stripds.test", a(13));
    strip.strip_ds = true;
    let mut e448 = Zone::new("ed448.test", vec![(Key::Ed448(crypto::ed448::Keypair::from_seed(&[41; 57])), 257)], None);
    e448.add("host.ed448.test", a(14));
    let mut p256 = Zone::new("p256.test", vec![(Key::P256(vec![0x42; 32]), 257)], Some((0, false)));
    p256.add("host.p256.test", a(15));
    let mut rsa = Zone::new("rsa.test", vec![(rsa_key(), 257)], None);
    rsa.add("host.rsa.test", a(16));
    let mut iter = Zone::new("iter.test", vec![(ed(51), 257)], Some((100, false)));
    iter.add("host.iter.test", a(17));

    let children = [secure, nsec3, unsigned, badds, island, unknown, strip, e448, p256, rsa, iter];
    let mut tld = Zone::new("test", vec![(ed(2), 257)], Some((0, true)));
    for c in &children {
        tld.add(&c.apex, RData::Ns(format!("ns.{}", c.apex)));
        if c.signed() && !c.no_ds {
            for d in ds_of(c) {
                tld.add(&c.apex, RData::Ds(d));
            }
        }
    }
    let mut root = Zone::new(".", vec![(ed(1), 257)], None);
    root.add("test", RData::Ns(String::from("ns.test")));
    for d in ds_of(&tld) {
        root.add("test", RData::Ds(d));
    }
    let anchors = ds_of(&root);
    let mut zones = vec![root, tld];
    zones.extend(children);
    zones.push(kid);
    (Universe { zones, now }, anchors)
}

fn serve(u: Universe) -> Option<SocketAddr> {
    let u = alloc::sync::Arc::new(u);
    let (tcp, udp) = crate::dnst::bind_same_port(SocketAddr::new(IpAddr::LOCALHOST_V4, 0))?;
    let addr = tcp.local_addr().ok()?;
    let uu = u.clone();
    plat::thread_spawn(256 * 1024, Box::new(move || {
        let mut buf = [0u8; 4096];
        while let Ok((n, from)) = udp.recv_from(&mut buf, 120_000) {
            if let Some(a) = uu.answer(&buf[..n]) {
                // what a resolver does with a large answer over UDP: truncated, by bytes
                if a.len() > 1232 {
                    let mut cut = a[..1232].to_vec();
                    cut[2] |= 0x02;
                    let _ = udp.send_to(&cut, &from);
                } else {
                    let _ = udp.send_to(&a, &from);
                }
            }
        }
    }))?;
    plat::thread_spawn(256 * 1024, Box::new(move || {
        while let Ok(Some((s, _))) = tcp.accept_timeout(120_000) {
            s.set_read_timeout(Some(2000));
            let mut len = [0u8; 2];
            while netio::Stream::read(&s, &mut len).ok() == Some(2) {
                let mut q = vec![0u8; u16::from_be_bytes(len) as usize];
                let mut got = 0;
                while got < q.len() {
                    match netio::Stream::read(&s, &mut q[got..]) {
                        Ok(0) | Err(_) => return,
                        Ok(k) => got += k,
                    }
                }
                let Some(a) = u.answer(&q) else { break };
                let mut out = (a.len() as u16).to_be_bytes().to_vec();
                out.extend_from_slice(&a);
                if netio::Stream::write_all(&s, &out).is_err() {
                    break;
                }
            }
        }
    }))?;
    Some(addr)
}

/// a CA and a server certificate for ta.secure.test (sent with the CA) on a TLS server
fn tls_server() -> Option<(u16, Cert, Cert)> {
    use crypto::ed25519::Keypair;
    let now = (plat::unix_time_ns() / 1_000_000_000) as i64;
    let ca_key = Keypair::from_seed(&[70; 32]);
    let ca_der = CertBuilder { serial: [70; 16], cn: String::from("DANE test CA"), not_before: now - 86_400, not_after: now + 30 * 86_400, public_key: ca_key.public, is_ca: true, ..CertBuilder::default() }.sign(None, &ca_key);
    let ca = Cert::parse(&ca_der)?;
    let key = Keypair::from_seed(&[71; 32]);
    let der = CertBuilder { serial: [71; 16], cn: String::from("ta.secure.test"), not_before: now - 3600, not_after: now + 30 * 86_400, public_key: key.public, dns: vec![String::from("ta.secure.test")], server_auth: true, ..CertBuilder::default() }.sign(Some(&ca), &ca_key);
    let leaf = Cert::parse(&der)?;
    let id = Identity { chain: vec![der, ca_der], key: key.into() };
    let l = TcpListener::bind(&SocketAddr::new(IpAddr::LOCALHOST_V4, 0)).ok()?;
    let port = l.local_addr().ok()?.port;
    let scfg = ServerConfig::new(id);
    plat::thread_spawn(64 * 1024, Box::new(move || {
        while let Ok(Some((tcp, _))) = l.accept_timeout(120_000) {
            let scfg = scfg.clone();
            plat::thread_spawn(256 * 1024, Box::new(move || {
                if let Ok(s) = netio::tls::accept(Box::new(tcp), scfg) {
                    let _ = netio::Stream::write_all(&s, b"ok");
                }
            }));
        }
    }))?;
    Some((port, leaf, ca))
}

pub fn run(t: &mut T) {
    let Some((port, leaf, ca)) = tls_server() else {
        t.check("dnssec tls server", false);
        return;
    };
    let (u, anchors) = universe(port, &leaf, &ca);
    let secure_ds = u.zones.iter().find(|z| z.apex == "secure.test").map(ds_of).unwrap_or_default();
    let Some(addr) = serve(u) else {
        t.check("dnssec test server", false);
        return;
    };
    let mut d = Dnssec::none();
    for a in anchors {
        d = d.anchor(".", a);
    }
    let cfg = Config { nameservers: vec![addr], timeout_ms: 2000, dnssec: Some(d), ..Config::default() };
    let r = Resolver::new(cfg.clone());
    let look = |r: &Resolver, n: &str, ty: u16| -> String {
        match r.lookup(n, ty) {
            Ok(l) if l.records.is_empty() => format!("nodata {:?}", l.security),
            Ok(l) => format!("{} {:?}", l.records.len(), l.security),
            Err(e) if e.kind == NetErrorKind::NotFound => String::from("nxdomain"),
            Err(e) if e.code == BOGUS => String::from("bogus"),
            Err(e) => format!("error {:?}", e.kind),
        }
    };
    let (a, mx, txt, tlsa_t) = (wire::TYPE_A, wire::TYPE_MX, wire::TYPE_TXT, wire::TYPE_TLSA);
    for (n, ty, want) in [
        ("host.secure.test", a, "1 Secure"),
        ("host.secure.test", txt, "1 Secure"),
        ("host.secure.test", mx, "nodata Secure"),
        ("www.secure.test", a, "1 Secure"),
        ("alias.secure.test", a, "1 Secure"),
        ("foo.wild.secure.test", a, "1 Secure"),
        ("foo.wild.secure.test", mx, "nodata Secure"),
        ("ent.secure.test", a, "nodata Secure"),
        ("nx.secure.test", a, "nxdomain"),
        ("x.dn.secure.test", a, "1 Secure"),
        ("secure.test", wire::TYPE_DNSKEY, "2 Secure"),
        ("secure.test", wire::TYPE_DS, "1 Secure"),
        ("host.nsec3.test", a, "1 Secure"),
        ("host.nsec3.test", mx, "nodata Secure"),
        ("foo.wild.nsec3.test", a, "1 Secure"),
        ("foo.wild.nsec3.test", txt, "nodata Secure"),
        ("ent.nsec3.test", a, "nodata Secure"),
        ("nx.nsec3.test", a, "nxdomain"),
        ("host.ed448.test", a, "1 Secure"),
        ("host.p256.test", a, "1 Secure"),
        ("host.rsa.test", a, "1 Secure"),
        ("host.iter.test", a, "1 Secure"),
        ("host.iter.test", mx, "nodata Insecure"),
        ("host.unsigned.test", a, "1 Insecure"),
        ("unsigned.test", wire::TYPE_SOA, "1 Insecure"),
        ("nx.unsigned.test", a, "nxdomain"),
        ("host.island.test", a, "1 Insecure"),
        ("host.unknown-alg.test", a, "1 Insecure"),
        ("badsig.secure.test", a, "bogus"),
        ("expired.secure.test", a, "bogus"),
        ("nosig.secure.test", a, "bogus"),
        ("fakenx.secure.test", a, "bogus"),
        ("real.wc.secure.test", mx, "bogus"),
        ("y.wild.secure.test", mx, "bogus"),
        ("mix.secure.test", a, "bogus"),
        ("nxpos.secure.test", a, "bogus"),
        ("x.w2.secure.test", a, "1 Secure"),
        ("a.b.w2.secure.test", a, "bogus"),
        ("host.kid.island.test", a, "1 Insecure"),
        ("host.badds.test", a, "bogus"),
        ("host.stripds.test", a, "bogus"),
        (".", wire::TYPE_DNSKEY, "1 Secure"),
        ("test", wire::TYPE_SOA, "1 Secure"),
    ] {
        t.eq(&format!("dnssec {} {}", n, wire::type_name(ty)), look(&r, n, ty), String::from(want));
    }
    // kept no longer than its signature holds (RFC 4035 5.3.3): the record's TTL is 300
    t.check("dnssec TTL capped by the signature's end", r.lookup("soon.secure.test", a).is_ok_and(|l| l.ttl <= 100 && l.ttl > 0));
    t.check("dnssec TTL capped by the RRSIG's own TTL", r.lookup("shortsig.secure.test", a).is_ok_and(|l| l.ttl <= 30 && l.ttl > 0));
    // only secure.test as the anchor: a signer named above it (the root, which no anchor
    // covers) makes nothing below the anchor insecure
    let mut d2 = Dnssec::none();
    for x in &secure_ds {
        d2 = d2.anchor("secure.test", x.clone());
    }
    let r2 = Resolver::new(Config { dnssec: Some(d2), ..cfg.clone() });
    t.eq("dnssec anchored at secure.test: host", look(&r2, "host.secure.test", a), String::from("1 Secure"));
    t.eq("dnssec anchored at secure.test: a signer above the anchor", look(&r2, "rootsig.secure.test", a), String::from("bogus"));
    t.eq("dnssec anchored at secure.test: an NXDOMAIN signed above the anchor", look(&r2, "nxroot.secure.test", a), String::from("bogus"));
    // again from the cache: the same; a bogus answer again bogus
    t.eq("dnssec cached secure", look(&r, "host.secure.test", a), String::from("1 Secure"));
    t.eq("dnssec cached bogus", look(&r, "badsig.secure.test", a), String::from("bogus"));
    // an answer bigger than UDP: truncated by bytes, asked again over TCP
    t.eq("dnssec big TXT over TCP", look(&r, "big.secure.test", txt), String::from("1 Secure"));
    t.eq("dnssec TLSA of a whole certificate", look(&r, &format!("_{}._tcp.full.secure.test", port), tlsa_t), String::from("1 Secure"));
    // without DNSSEC the same names answer, the bogus ones too (nothing is checked)
    let plain = Resolver::new(Config { dnssec: None, ..cfg.clone() });
    t.eq("no dnssec: unchecked", look(&plain, "host.secure.test", a), String::from("1 Unchecked"));
    t.eq("no dnssec: a bad signature is not seen", look(&plain, "badsig.secure.test", a), String::from("1 Unchecked"));
    // RFC 9905's policy does not matter here; the work stays small: a fresh resolver's first
    // secure answer takes the root's, the TLD's and the zone's keys
    let fresh = Resolver::new(cfg.clone());
    let start = plat::time_us();
    t.eq("dnssec from nothing", look(&fresh, "foo.wild.nsec3.test", a), String::from("1 Secure"));
    t.check("dnssec from nothing in time", plat::time_us() - start < 5_000_000);

    // DANE against the TLS server
    let dane = |host: &str| -> String {
        let trust = match netio::dane::trust(&r, host, port) {
            Ok(t) => t,
            Err(e) if e.code == BOGUS => return String::from("bogus"),
            Err(e) => return format!("error {:?}", e.kind),
        };
        let kind = if matches!(trust, Trust::Dane(_)) { "dane" } else { "pkix" };
        let Ok(tcp) = plat::net::TcpStream::connect(&SocketAddr::new(IpAddr::LOCALHOST_V4, port), 3000) else { return String::from("no connection") };
        netio::Stream::set_timeouts(&tcp, Some(3000), Some(3000));
        match netio::tls::connect(Box::new(tcp), ClientConfig::new(trust, host)) {
            Ok(_) => format!("{} ok", kind),
            Err(_) => format!("{} refused", kind),
        }
    };
    for (h, want) in [
        // DANE-EE: the key, whatever name and CA the certificate has
        ("dane.secure.test", "dane ok"),
        ("full.secure.test", "dane ok"),
        ("sha512.secure.test", "dane ok"),
        // DANE-TA: the CA the server sent, and the name checked
        ("ta.secure.test", "dane ok"),
        ("tawrong.secure.test", "dane refused"),
        ("badtlsa.secure.test", "dane refused"),
        // no usable record (usage 7), and an insecure zone's records: the system's CAs, which
        // do not know the test CA
        ("unusable.secure.test", "pkix refused"),
        ("dane.unsigned.test", "pkix refused"),
        // no TLSA at all
        ("host.secure.test", "pkix refused"),
    ] {
        t.eq(&format!("dane {}", h), dane(h), String::from(want));
    }
    // dane::check without DNS: the leaf's SPKI matches; with the leaf alone DANE-TA has no CA
    let tl = netio::dane::Tlsa { usage: 3, selector: 1, matching: 1, data: crypto::sha256(&leaf.spki()).to_vec() };
    let now = (plat::unix_time_ns() / 1_000_000_000) as i64;
    use netio::dane::Match;
    t.check("dane check: DANE-EE", netio::dane::check(core::slice::from_ref(&tl), core::slice::from_ref(&leaf), "any.name", None, now) == Ok(Match::Record(3)));
    t.check("dane check: DANE-EE is not PKIX (no revocation)", !Match::Record(3).pkix() && !Match::Record(2).pkix() && Match::Record(1).pkix() && Match::System.pkix());
    t.check("dane check: DANE-EE expired too (RFC 7671 5.1)", netio::dane::check(core::slice::from_ref(&tl), core::slice::from_ref(&leaf), "x", None, now + 400 * 86_400).is_ok());
    let ta = netio::dane::Tlsa { usage: 2, selector: 0, matching: 1, data: crypto::sha256(&ca.der).to_vec() };
    t.check("dane check: DANE-TA without the CA in the chain", netio::dane::check(core::slice::from_ref(&ta), core::slice::from_ref(&leaf), "ta.secure.test", None, now).is_err());
    t.check("dane check: DANE-TA with it", netio::dane::check(core::slice::from_ref(&ta), &[leaf.clone(), ca.clone()], "ta.secure.test", None, now) == Ok(Match::Record(2)));
    let full_ca = netio::dane::Tlsa { usage: 2, selector: 0, matching: 0, data: ca.der.clone() };
    t.check("dane check: DANE-TA 2 0 0 brings its CA", netio::dane::check(core::slice::from_ref(&full_ca), core::slice::from_ref(&leaf), "ta.secure.test", None, now).is_ok());
    t.check("dane: PKIX may decide with a PKIX record or none usable, not with DANE-EE alone", netio::dane::may_use_pkix(&[]) && !netio::dane::may_use_pkix(core::slice::from_ref(&tl)) && netio::dane::may_use_pkix(&[tl.clone(), netio::dane::Tlsa { usage: 1, ..tl.clone() }]));
    // an absolute host name: its TLSA record without the search domains (with ndots 5 and the
    // search domain secure.test, a relative one is asked as NAME.secure.test first)
    let rs = Resolver::new(Config { search: vec![String::from("secure.test")], ndots: 5, ..cfg.clone() });
    let want = crypto::sha256(&leaf.spki()).to_vec();
    let got = |h: &str| netio::dane::lookup(&rs, h, port).ok().flatten().is_some_and(|v| v.iter().all(|t| t.data == want));
    t.check("dane lookup: an absolute host name, no search domain", got("dane.secure.test."));
    t.check("dane lookup: ... the relative one takes the search domain's record", !got("dane.secure.test"));
    let short = netio::dane::Tlsa { usage: 3, selector: 1, matching: 1, data: vec![1; 31] };
    t.check("dane check: a digest of the wrong length is not usable", !short.usable());
}

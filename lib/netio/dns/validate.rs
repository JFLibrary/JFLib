// DNSSEC validation (RFC 4035 5): the chain of trust from a trust anchor to the answer, the
// DNSKEY and DS records asked for as needed, the proofs of denial, and what is known of zones
// kept for their TTL.  netpkt::dnssec does the checks of single records.
//
// An answer is Secure when every RRset it is made of (the CNAMEs of the chain, the records or
// the proof of denial at its end) verifies with keys that chain to an anchor; Insecure when one
// of them lies below a delegation that is provably unsigned: a DS denied by the parent (NSEC,
// NSEC3, opt-out), DS records of no supported algorithm or digest only, NSEC3 with too many
// iterations, no anchor above the name; anything else is bogus (NetErrorKind::Other, code
// dns::BOGUS): a signature missing or wrong, out of its time, keys without a DS, a denial that
// does not prove, a DS record of a supported algorithm whose key signs nothing.  Unsigned
// data in a zone is checked from the anchor down, one DS query per label, until a delegation
// turns out insecure.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use netpkt::dns::{Ds, RData, TYPE_ANY, TYPE_CNAME, TYPE_DNAME, TYPE_DNSKEY, TYPE_DS, TYPE_NSEC, TYPE_NSEC3, TYPE_OPT, TYPE_RRSIG, TYPE_SOA};
use netpkt::dnssec::{self as sec, Denial, Record, Signed};
use plat::net::{NetError, NetErrorKind, NetResult};

use super::resolver::{Answer, Reply, Resolver};
use super::{Dnssec, Security, BOGUS};

/// zones and names the validator keeps what it learnt of
pub(super) const ZONE_ENTRIES: usize = 500;
/// how long a bogus answer is kept (seconds): asking again at once would find the same
pub(super) const BOGUS_TTL: u32 = 30;
/// what one lookup may cost: queries for keys and DS records, signatures computed (KeyTrap)
const MAX_QUERIES: u32 = 48;
const MAX_SIGNATURES: u32 = 64;
/// zones looked at below one another for one answer
const MAX_DEPTH: u32 = 40;
/// how long what is known of a zone is kept at most
const MAX_ZONE_TTL: u32 = 86_400;
/// CNAME and DNAME steps followed in an answer (as read_reply)
const MAX_CHAIN: usize = 8;

/// the error of an answer DNSSEC refuses
pub(super) fn bogus() -> NetError {
    NetError::new(NetErrorKind::Other, BOGUS)
}

/// what is known of a zone or a name
#[derive(Clone)]
pub(super) enum Known {
    /// a zone with these validated keys (its DNSKEY records that may verify)
    Keys(Vec<Record>),
    /// at or below an unsigned delegation (or no anchor above it)
    Insecure,
    /// what it said did not verify
    Bogus,
    /// a name inside its zone (no delegation there)
    NoCut,
}

/// what is known of zones and names, each until its time is up
pub(super) struct Zones {
    max: usize,
    map: BTreeMap<Vec<u8>, (Known, u64)>,
}

impl Zones {
    pub(super) fn new(max: usize) -> Zones {
        Zones { max, map: BTreeMap::new() }
    }

    pub(super) fn clear(&mut self) {
        self.map.clear();
    }

    /// what is known of n and for how many more seconds
    fn get(&mut self, n: &[u8], now: u64) -> Option<(Known, u32)> {
        match self.map.get(n) {
            Some((k, until)) if *until > now => Some((k.clone(), ((*until - now) / 1_000_000).min(u32::MAX as u64) as u32)),
            Some(_) => {
                self.map.remove(n);
                None
            }
            None => None,
        }
    }

    fn put(&mut self, n: &[u8], k: Known, ttl: u32, now: u64) {
        let ttl = ttl.min(MAX_ZONE_TTL);
        if ttl == 0 || self.max == 0 {
            return;
        }
        if self.map.len() >= self.max && !self.map.contains_key(n) {
            self.map.retain(|_, (_, until)| *until > now);
            if self.map.len() >= self.max {
                let first = self.map.iter().min_by_key(|(_, (_, until))| *until).map(|(k, _)| k.clone());
                if let Some(f) = first {
                    self.map.remove(&f);
                }
            }
        }
        self.map.insert(n.to_vec(), (k, now + ttl as u64 * 1_000_000));
    }
}

/// one lookup's validation: its settings and what it may still spend
pub(super) struct Work<'a> {
    d: &'a Dnssec,
    queries: u32,
    sigs: u32,
    depth: u32,
    now: u32,
    /// the shortest time a signature of the answer has left (RFC 4035 5.3.3: no longer kept)
    ttl: u32,
    /// the shortest time left of the zones' states looked at (what a state derived from them
    /// may be kept for)
    basis: u32,
}

impl<'a> Work<'a> {
    pub(super) fn new(d: &'a Dnssec) -> Work<'a> {
        Work { d, queries: MAX_QUERIES, sigs: MAX_SIGNATURES, depth: 0, now: (plat::unix_time_ns() / 1_000_000_000) as u32, ttl: u32::MAX, basis: u32::MAX }
    }
}

/// the weaker of two securities
fn and(a: Security, b: Security) -> Security {
    if a == Security::Secure && b == Security::Secure { Security::Secure } else { Security::Insecure }
}

/// the zone that signed the denial records of a section (the signer of its NSEC, NSEC3 or SOA
/// signatures)
fn denial_signer(rs: &[Record]) -> Option<Vec<u8>> {
    rs.iter().find_map(|r| match &r.data {
        RData::Rrsig(s) if matches!(s.type_covered, TYPE_NSEC | TYPE_NSEC3 | TYPE_SOA) => sec::wire(&s.signer),
        _ => None,
    })
}

impl Resolver {
    /// an answer to (qname, qtype) checked: the reply with its Lookup's security, or bogus
    pub(super) fn validate(&self, qname: &str, qtype: u16, a: Answer, w: &mut Work) -> NetResult<Reply> {
        let nxdomain = match &a.reply {
            Reply::Found(_) => false,
            Reply::NoName(_) => true,
            _ => return Ok(a.reply),
        };
        let s = sec::records(&a.raw).map_err(|_| bogus())?;
        let mut cur = sec::wire(qname).ok_or_else(bogus)?;
        let mut security = Security::Secure;
        let mut no_name = nxdomain;
        for step in 0..=MAX_CHAIN {
            // the chain as read_reply follows it: a CNAME first, then the records at its end;
            // a CNAME beside other data at its owner, or one of two targets, is no answer
            // (RFC 1034 3.6.2, RFC 2181 10.1): which of them a reader takes would decide what
            // was checked
            let cname = sec::rrset(&s.answers, &cur, TYPE_CNAME);
            if qtype != TYPE_CNAME && !cname.is_empty() {
                let other = s.answers.iter().any(|r| r.owner == cur && !matches!(r.rtype, TYPE_CNAME | TYPE_RRSIG | TYPE_NSEC | TYPE_NSEC3 | TYPE_OPT));
                if other || cname.len() > 1 {
                    return Err(bogus());
                }
                if step < MAX_CHAIN {
                    security = and(security, self.check_cname(&cname, &s, w)?);
                    let RData::Cname(t) = &cname[0].data else { return Err(bogus()) };
                    cur = sec::wire(t).ok_or_else(bogus)?;
                    continue;
                }
            }
            let sets = rrsets_at(&s.answers, &cur, qtype);
            if !sets.is_empty() {
                // records at the end of the chain and NXDOMAIN: a signed RRset with another
                // RCODE does not prove the name away
                if nxdomain {
                    return Err(bogus());
                }
                for set in sets {
                    security = and(security, self.check_set(&set, &s, w)?);
                }
                break;
            }
            // nothing at the end of the chain: the proof that there is nothing
            let (sv, nx) = self.check_denial(&cur, qtype, nxdomain, &s, w)?;
            security = and(security, sv);
            no_name = nx;
            break;
        }
        let cap = w.ttl;
        Ok(match a.reply {
            // RFC 9824's compact answer: NOERROR with NXNAME is no such name
            Reply::Found(l) if no_name && l.records.is_empty() => Reply::NoName(Some(l.ttl.min(cap))),
            Reply::Found(mut l) => {
                l.security = security;
                l.ttl = l.ttl.min(cap);
                Reply::Found(l)
            }
            Reply::NoName(t) => Reply::NoName(t.map(|t| t.min(cap))),
            r => r,
        })
    }

    /// one RRset of the answer section
    fn check_set(&self, set: &[&Record], s: &Signed, w: &mut Work) -> NetResult<Security> {
        let (owner, rtype) = (&set[0].owner, set[0].rtype);
        let sg = sec::sigs(&s.answers, owner, rtype);
        let Some(signer) = sg.first().and_then(|(_, x)| sec::wire(&x.signer)) else { return self.unsigned(owner, w) };
        if !sec::is_below_or_eq(owner, &signer) {
            return Err(bogus());
        }
        match self.zone_keys(&signer, w)? {
            Known::Keys(keys) => {
                let refs: Vec<&Record> = keys.iter().collect();
                let c = sec::verify_rrset(set, &sg, &refs, w.now, &w.d.policy, &mut w.sigs).map_err(|_| bogus())?;
                w.ttl = w.ttl.min(c.ttl);
                match &c.wildcard {
                    Some(ce) => self.wildcard_proof(owner, ce, &signer, &refs, s, w),
                    None => Ok(Security::Secure),
                }
            }
            // a signer that is insecure says nothing of the owner: one above the anchor the
            // owner lies under is anyone's to name; the owner's own path decides
            Known::Insecure => self.unsigned(owner, w),
            _ => Err(bogus()),
        }
    }

    /// a CNAME: signed, or made from a DNAME that is (RFC 6672 5.3.1: such a CNAME is unsigned)
    fn check_cname(&self, cname: &[&Record], s: &Signed, w: &mut Work) -> NetResult<Security> {
        if !sec::sigs(&s.answers, &cname[0].owner, TYPE_CNAME).is_empty() {
            return self.check_set(cname, s, w);
        }
        let owner = &cname[0].owner;
        for d in s.answers.iter().filter(|r| r.rtype == TYPE_DNAME && owner != &r.owner && sec::is_below_or_eq(owner, &r.owner)) {
            let (RData::Dname(to), RData::Cname(target)) = (&d.data, &cname[0].data) else { continue };
            // the CNAME's target is its owner with the DNAME's owner replaced by its target
            let (Some(to), Some(target)) = (sec::wire(to), sec::wire(target)) else { continue };
            let mut want = owner[..owner.len() - d.owner.len()].to_vec();
            want.extend_from_slice(&to);
            if want == target {
                return self.check_set(&sec::rrset(&s.answers, &d.owner, TYPE_DNAME), s, w);
            }
        }
        self.unsigned(owner, w)
    }

    /// the NSEC and NSEC3 records of a section that verify with a zone's keys, none expanded
    /// from a wildcard, and how long they hold (the shortest Checked::ttl of them)
    fn valid_denials(&self, rs: &[Record], zone: &[u8], keys: &[&Record], w: &mut Work) -> NetResult<(Vec<Record>, u32)> {
        let mut out: Vec<Record> = Vec::new();
        let mut held = u32::MAX;
        for r in rs.iter().filter(|r| matches!(r.rtype, TYPE_NSEC | TYPE_NSEC3)) {
            if out.iter().any(|o| o.owner == r.owner && o.rtype == r.rtype) {
                continue;
            }
            let set = sec::rrset(rs, &r.owner, r.rtype);
            let sg: Vec<_> = sec::sigs(rs, &r.owner, r.rtype).into_iter().filter(|(_, x)| sec::wire(&x.signer).as_deref() == Some(zone)).collect();
            match sec::verify_rrset(&set, &sg, keys, w.now, &w.d.policy, &mut w.sigs) {
                // an NSEC expanded from a wildcard ("*.w NSEC" sent as "x.w NSEC", the RRSIG's
                // labels fewer than the owner's) is the wildcard's and proves nothing of the
                // name it is sent as (RFC 4035 5.4): it would deny the types of any name below
                Ok(c) if c.wildcard.is_some() => {}
                Ok(c) => {
                    w.ttl = w.ttl.min(c.ttl);
                    held = held.min(c.ttl);
                    out.extend(set.into_iter().cloned());
                }
                Err(sec::Fail::Budget) => return Err(bogus()),
                Err(_) => {}
            }
        }
        let held = if out.is_empty() { 0 } else { held };
        Ok((out, held))
    }

    /// an answer from a wildcard: the proof that the name itself is not there
    fn wildcard_proof(&self, owner: &[u8], ce: &[u8], zone: &[u8], keys: &[&Record], s: &Signed, w: &mut Work) -> NetResult<Security> {
        let (v, _) = self.valid_denials(&s.authority, zone, keys, w)?;
        let refs: Vec<&Record> = v.iter().collect();
        if refs.iter().any(|r| r.rtype == TYPE_NSEC) {
            return sec::wildcard_nsec(owner, ce, &refs).map(|_| Security::Secure).map_err(|_| bogus());
        }
        match sec::wildcard_nsec3(owner, ce, &refs, zone) {
            Ok(None) => Ok(Security::Secure),
            Ok(Some(_)) => Ok(Security::Insecure),
            Err(_) => Err(bogus()),
        }
    }

    /// NXDOMAIN or NODATA at cur: its proof -> the security and whether the name does not exist
    fn check_denial(&self, cur: &[u8], qtype: u16, nxdomain: bool, s: &Signed, w: &mut Work) -> NetResult<(Security, bool)> {
        let Some(zone) = denial_signer(&s.authority) else { return Ok((self.unsigned(cur, w)?, nxdomain)) };
        if !sec::is_below_or_eq(cur, &zone) {
            return Err(bogus());
        }
        match self.zone_keys(&zone, w)? {
            Known::Keys(keys) => {
                let refs: Vec<&Record> = keys.iter().collect();
                let (v, _) = self.valid_denials(&s.authority, &zone, &refs, w)?;
                let rs: Vec<&Record> = v.iter().collect();
                let d = if rs.iter().any(|r| r.rtype == TYPE_NSEC) { sec::deny_nsec(cur, qtype, &rs, &zone) } else { sec::deny_nsec3(cur, qtype, &rs, &zone) };
                match d.map_err(|_| bogus())? {
                    Denial::NoName => Ok((Security::Secure, true)),
                    Denial::NoData if !nxdomain => Ok((Security::Secure, false)),
                    Denial::NoData => Err(bogus()),
                    _ => Ok((Security::Insecure, nxdomain)),
                }
            }
            // as in check_set: the name's own path decides, not a signer named above it
            Known::Insecure => Ok((self.unsigned(cur, w)?, nxdomain)),
            _ => Err(bogus()),
        }
    }

    /// unsigned data at name: insecure when a delegation above it is, else bogus
    fn unsigned(&self, name: &[u8], w: &mut Work) -> NetResult<Security> {
        // the deepest anchor above the name: none, nothing to check against
        let anchors: Vec<Vec<u8>> = w.d.anchors.iter().filter_map(|(z, _)| sec::wire(z)).collect();
        let Some(anchor) = anchors.into_iter().filter(|z| sec::is_below_or_eq(name, z)).max_by_key(|z| z.len()) else { return Ok(Security::Insecure) };
        let mut zone = anchor.clone();
        match self.zone_keys(&zone, w)? {
            Known::Keys(_) => {}
            Known::Insecure => return Ok(Security::Insecure),
            _ => return Err(bogus()),
        }
        // the names from below the anchor down to name, one label more each
        let mut below: Vec<&[u8]> = Vec::new();
        let mut n = name;
        while n.len() > anchor.len() {
            below.push(n);
            n = sec::parent_of(n);
        }
        for n in below.into_iter().rev() {
            match self.cut(n, &zone, w)? {
                Known::Keys(_) => zone = n.to_vec(),
                Known::NoCut => {}
                Known::Insecure => return Ok(Security::Insecure),
                Known::Bogus => return Err(bogus()),
            }
        }
        // in a signed zone, without a signature
        Err(bogus())
    }

    /// what is known of a zone: its validated keys, or insecure, or bogus
    fn zone_keys(&self, zone: &[u8], w: &mut Work) -> NetResult<Known> {
        let now = plat::time_us();
        let hit = self.zones.lock().get(zone, now);
        if let Some((k, left)) = hit {
            w.basis = w.basis.min(left);
            return Ok(match k {
                Known::NoCut => Known::Bogus,
                k => k,
            });
        }
        if w.depth >= MAX_DEPTH {
            return Err(bogus());
        }
        w.depth += 1;
        let r = self.find_keys(zone, w);
        w.depth -= 1;
        let (k, ttl) = r?;
        w.basis = w.basis.min(ttl);
        self.zones.lock().put(zone, k.clone(), ttl, plat::time_us());
        Ok(match k {
            Known::NoCut => Known::Bogus,
            k => k,
        })
    }

    fn find_keys(&self, zone: &[u8], w: &mut Work) -> NetResult<(Known, u32)> {
        let anchors: Vec<Ds> = w.d.anchors.iter().filter(|(z, _)| sec::wire(z).as_deref() == Some(zone)).map(|(_, d)| d.clone()).collect();
        if !anchors.is_empty() {
            return self.keys_from_ds(zone, &anchors, MAX_ZONE_TTL, w);
        }
        // no anchor at or above the zone: nothing to check against
        if !w.d.anchors.iter().any(|(z, _)| sec::wire(z).is_some_and(|z| sec::is_below_or_eq(zone, &z))) || zone == b"\x00" {
            return Ok((Known::Insecure, MAX_ZONE_TTL));
        }
        self.ds_state(zone, None, w)
    }

    /// a name below a zone known to be signed: a zone cut with keys, an insecure delegation, or
    /// a name inside the zone (kept as the zones are)
    fn cut(&self, n: &[u8], zone: &[u8], w: &mut Work) -> NetResult<Known> {
        let now = plat::time_us();
        let hit = self.zones.lock().get(n, now);
        if let Some((k, left)) = hit {
            w.basis = w.basis.min(left);
            return Ok(k);
        }
        if w.depth >= MAX_DEPTH {
            return Err(bogus());
        }
        w.depth += 1;
        let r = self.ds_state(n, Some(zone), w);
        w.depth -= 1;
        let (k, ttl) = r?;
        w.basis = w.basis.min(ttl);
        self.zones.lock().put(n, k.clone(), ttl, plat::time_us());
        Ok(k)
    }

    /// the DS records of name n from its parent (the zone that signs them; `parent` when it is
    /// known): their keys, or the proof there are none
    fn ds_state(&self, n: &[u8], parent: Option<&[u8]>, w: &mut Work) -> NetResult<(Known, u32)> {
        let a = self.fetch(n, TYPE_DS, w)?;
        let s = sec::records(&a.raw).map_err(|_| bogus())?;
        let set = sec::rrset(&s.answers, n, TYPE_DS);
        if !set.is_empty() {
            let sg = sec::sigs(&s.answers, n, TYPE_DS);
            let Some(p) = sg.first().and_then(|(_, x)| sec::wire(&x.signer)) else { return self.from_unsigned(n, parent, w) };
            if p == n || !sec::is_below_or_eq(n, &p) || parent.is_some_and(|q| q != p) {
                return Ok((Known::Bogus, BOGUS_TTL));
            }
            let pk = match self.zone_keys(&p, w)? {
                Known::Keys(pk) => pk,
                // a DS from a zone that is itself insecure: n is too, if n's own path says so
                // (the signer is the answer's to name, and one above an anchor proves nothing)
                Known::Insecure => return self.from_unsigned(n, parent, w),
                _ => return Ok((Known::Bogus, BOGUS_TTL)),
            };
            let refs: Vec<&Record> = pk.iter().collect();
            let Ok(c) = sec::verify_rrset(&set, &sg, &refs, w.now, &w.d.policy, &mut w.sigs) else { return Ok((Known::Bogus, BOGUS_TTL)) };
            let ds: Vec<Ds> = set.iter().filter_map(|r| match &r.data {
                RData::Ds(d) => Some(d.clone()),
                _ => None,
            }).collect();
            return self.keys_from_ds(n, &ds, c.ttl, w);
        }
        // no DS: the parent's proof says whether n is an unsigned delegation
        let Some(p) = denial_signer(&s.authority) else { return self.from_unsigned(n, parent, w) };
        if p == n || !sec::is_below_or_eq(n, &p) || parent.is_some_and(|q| q != p) {
            return Ok((Known::Bogus, BOGUS_TTL));
        }
        let pk = match self.zone_keys(&p, w)? {
            Known::Keys(pk) => pk,
            Known::Insecure => return self.from_unsigned(n, parent, w),
            _ => return Ok((Known::Bogus, BOGUS_TTL)),
        };
        let refs: Vec<&Record> = pk.iter().collect();
        // kept no longer than the proof holds (its signatures' time and TTLs, not the records')
        let (v, ttl) = self.valid_denials(&s.authority, &p, &refs, w)?;
        let rs: Vec<&Record> = v.iter().collect();
        Ok(match sec::deny_ds(n, &rs, &p) {
            Ok(sec::DsDenial::NoCut) if parent.is_some() => (Known::NoCut, ttl),
            Ok(sec::DsDenial::NoCut) => (Known::Bogus, BOGUS_TTL),
            Ok(_) => (Known::Insecure, ttl),
            Err(_) => (Known::Bogus, BOGUS_TTL),
        })
    }

    /// a DS answer without signatures: insecure when n's parent zone is
    fn from_unsigned(&self, n: &[u8], parent: Option<&[u8]>, w: &mut Work) -> NetResult<(Known, u32)> {
        if parent.is_some() {
            // the parent is signed: its answer must be too
            return Ok((Known::Bogus, BOGUS_TTL));
        }
        // kept no longer than what it rests on: the states of the zones above it
        let outer = core::mem::replace(&mut w.basis, u32::MAX);
        let r = self.unsigned(sec::parent_of(n), w);
        let basis = core::mem::replace(&mut w.basis, outer);
        w.basis = w.basis.min(basis);
        Ok(match r {
            Ok(_) => (Known::Insecure, basis.min(MAX_ZONE_TTL)),
            Err(_) => (Known::Bogus, BOGUS_TTL),
        })
    }

    /// a zone's DNSKEY RRset, valid when a key a DS names signs it -> its keys
    fn keys_from_ds(&self, zone: &[u8], ds: &[Ds], ttl: u32, w: &mut Work) -> NetResult<(Known, u32)> {
        let mut usable: Vec<&Ds> = ds.iter().filter(|d| sec::digest_supported(d.digest_type) && sec::alg_supported(d.algorithm, &w.d.policy)).collect();
        if usable.is_empty() {
            // only algorithms or digests not supported: insecure (RFC 4035 5.2, RFC 6840 5.2)
            return Ok((Known::Insecure, ttl));
        }
        // a SHA-1 DS does not count where one of SHA-256 or SHA-384 is there (RFC 4509 3)
        if usable.iter().any(|d| d.digest_type != sec::DIGEST_SHA1) {
            usable.retain(|d| d.digest_type != sec::DIGEST_SHA1);
        }
        let a = self.fetch(zone, TYPE_DNSKEY, w)?;
        let s = sec::records(&a.raw).map_err(|_| bogus())?;
        let keys = sec::rrset(&s.answers, zone, TYPE_DNSKEY);
        let sg = sec::sigs(&s.answers, zone, TYPE_DNSKEY);
        let entry: Vec<&Record> = keys.iter().copied().filter(|k| sec::key_usable(k) && usable.iter().any(|d| sec::ds_matches(d, k))).collect();
        if entry.is_empty() {
            return Ok((Known::Bogus, BOGUS_TTL));
        }
        match sec::verify_rrset(&keys, &sg, &entry, w.now, &w.d.policy, &mut w.sigs) {
            Ok(c) => Ok((Known::Keys(keys.iter().copied().filter(|k| sec::key_usable(k)).cloned().collect()), c.ttl.min(ttl))),
            Err(sec::Fail::Budget) => Err(bogus()),
            Err(_) => Ok((Known::Bogus, BOGUS_TTL)),
        }
    }

    /// a query the validator needs (keys, DS records), counted against the lookup's budget
    fn fetch(&self, n: &[u8], rtype: u16, w: &mut Work) -> NetResult<Answer> {
        if w.queries == 0 {
            return Err(bogus());
        }
        w.queries -= 1;
        self.ask_raw(&sec::text(n), rtype)
    }
}

/// the RRsets at a name of the type asked (ANY: all of them, signatures and OPT aside)
fn rrsets_at<'a>(rs: &'a [Record], owner: &[u8], qtype: u16) -> Vec<Vec<&'a Record>> {
    if qtype != TYPE_ANY {
        let set = sec::rrset(rs, owner, qtype);
        return if set.is_empty() { Vec::new() } else { alloc::vec![set] };
    }
    let mut types: Vec<u16> = rs.iter().filter(|r| r.owner == owner && !matches!(r.rtype, TYPE_RRSIG | TYPE_OPT)).map(|r| r.rtype).collect();
    types.sort_unstable();
    types.dedup();
    types.into_iter().map(|t| sec::rrset(rs, owner, t)).collect()
}

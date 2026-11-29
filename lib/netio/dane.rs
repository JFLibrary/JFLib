// dane -- TLS servers authenticated by TLSA records that DNSSEC vouches for (RFC 6698, 7671)
//
//   Tlsa { usage, selector, matching, data }   Tlsa::from_rr(&Rr)   usable()
//   lookup(&Resolver, host, port) -> NetResult<Option<Vec<Tlsa>>>   the TLSA RRset of
//                     _PORT._tcp.HOST when DNSSEC says it is secure; None when there is none
//                     (NODATA, NXDOMAIN) or it is insecure; bogus is an error (RFC 6698 4.1:
//                     the client must not connect)
//   trust(&Resolver, host, port) -> NetResult<Trust>   Trust::Dane with the usable records, or
//                     Trust::System without them (RFC 7671 4.1: then PKIX as usual)
//   check(&[Tlsa], chain, name, ocsp, now) -> Result<Match, String>   what Trust::Dane does in
//                     the handshake; Match says what decided (Match::pkix: the system's check,
//                     so the client's Revocation holds as for Trust::System)
//
// Usages (RFC 7671): DANE-EE (3) the server's certificate or key itself: neither its name nor
// its validity is checked (5.1); DANE-TA (2) a certificate of the chain the server sent (or the
// record's own, for 2 0 0) is the trust anchor: the chain up to it must hold, the server's name
// included (5.2); PKIX-TA (0) and PKIX-EE (1) as well as the system's check of the chain
// (crate::roots::verify_system_chain), the record then matching a CA of the PKIX path or the
// server's certificate: PKIX-TA a CA of the path the system built and trusts (the root the
// server left out included, from Windows' and Apple's own store as from the bundle: RFC 6698
// 2.1.1, RFC 7671 5.4), or one the server sent or of the bundle that the chain leads to.
// Selectors: 0 the whole certificate, 1 its SubjectPublicKeyInfo; matching: 0 exact, 1
// SHA-256, 2 SHA-512.  A record of an unknown usage, selector or matching type, or of a digest
// of the wrong length, is not usable and is passed over (RFC 7671 4.1); one usable record that
// matches is enough.  The resolver must validate (Config::dnssec): without it
// lookup finds no secure records.  A host name with a final dot is looked up as it is, without
// the search domains.  Revocation (tls::Revocation, a stapled OCSP response) counts where the
// system's check decides (PKIX-TA, PKIX-EE, no usable record), not for DANE-EE and DANE-TA,
// whose record is the trust (RFC 7671 5.1, 5.2).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use netpkt::dns::{RData, Rr, TYPE_TLSA};
use plat::net::{NetErrorKind, NetResult};

use crate::dns::{Resolver, Security};
use crate::tls::Trust;
use crate::x509::{self, Cert, Usage};

/// certificate usage: a CA of the chain, with the system's check (RFC 7218 names)
pub const USAGE_PKIX_TA: u8 = 0;
/// the server's certificate, with the system's check
pub const USAGE_PKIX_EE: u8 = 1;
/// a CA of the chain as the trust anchor
pub const USAGE_DANE_TA: u8 = 2;
/// the server's certificate or key itself
pub const USAGE_DANE_EE: u8 = 3;
/// selector: the whole certificate (DER)
pub const SELECTOR_CERT: u8 = 0;
/// selector: its SubjectPublicKeyInfo (DER)
pub const SELECTOR_SPKI: u8 = 1;
/// matching type: the selected bytes themselves
pub const MATCH_EXACT: u8 = 0;
/// matching type: their SHA-256
pub const MATCH_SHA256: u8 = 1;
/// matching type: their SHA-512
pub const MATCH_SHA512: u8 = 2;

/// a TLSA record's data (RFC 6698 2.1)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tlsa {
    pub usage: u8,
    pub selector: u8,
    pub matching: u8,
    pub data: Vec<u8>,
}

impl Tlsa {
    /// the data of a TLSA record (None for another type)
    pub fn from_rr(r: &Rr) -> Option<Tlsa> {
        match &r.data {
            RData::Tlsa { usage, selector, matching, data } => Some(Tlsa { usage: *usage, selector: *selector, matching: *matching, data: data.clone() }),
            _ => None,
        }
    }

    /// whether this side can use the record: a known usage, selector and matching type, a
    /// digest of its length
    pub fn usable(&self) -> bool {
        self.usage <= USAGE_DANE_EE
            && self.selector <= SELECTOR_SPKI
            && match self.matching {
                MATCH_EXACT => !self.data.is_empty(),
                MATCH_SHA256 => self.data.len() == 32,
                MATCH_SHA512 => self.data.len() == 64,
                _ => false,
            }
    }

    /// whether a certificate is the one the record names
    pub fn matches(&self, c: &Cert) -> bool {
        let sel = match self.selector {
            SELECTOR_CERT => c.der.clone(),
            SELECTOR_SPKI => c.spki(),
            _ => return false,
        };
        if sel.is_empty() {
            return false;
        }
        match self.matching {
            MATCH_EXACT => sel == self.data,
            MATCH_SHA256 => crypto::sha256(&sel)[..] == self.data[..],
            MATCH_SHA512 => crypto::sha512(&sel)[..] == self.data[..],
            _ => false,
        }
    }
}

/// the TLSA records of _port._tcp.host when DNSSEC says they are secure
pub fn lookup(r: &Resolver, host: &str, port: u16) -> NetResult<Option<Vec<Tlsa>>> {
    // an absolute host name stays absolute: no search domain in front of the TLSA lookup
    let (bare, absolute) = crate::dns::strip_root(host);
    let name = format!("_{}._tcp.{}{}", port, bare, if absolute { "." } else { "" });
    match r.lookup(&name, TYPE_TLSA) {
        Ok(l) if l.security == Security::Secure => Ok(Some(l.records.iter().filter_map(Tlsa::from_rr).collect::<Vec<_>>()).filter(|v| !v.is_empty())),
        Ok(_) => Ok(None),
        Err(e) if e.kind == NetErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// the trust for a TLS connection to host:port: DANE with the usable secure TLSA records, the
/// system's CAs without them
pub fn trust(r: &Resolver, host: &str, port: u16) -> NetResult<Trust> {
    Ok(match lookup(r, host, port)? {
        Some(v) if v.iter().any(Tlsa::usable) => Trust::Dane(v),
        _ => Trust::System(Vec::new()),
    })
}

/// what decided a chain in check
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Match {
    /// a record of this usage (USAGE_*) matched
    Record(u8),
    /// no usable record: the system's check (RFC 7671 4.1)
    System,
}

impl Match {
    /// the system's check decided (PKIX-TA, PKIX-EE, no usable record): revocation counts as
    /// for Trust::System
    pub fn pkix(self) -> bool {
        matches!(self, Match::System | Match::Record(USAGE_PKIX_TA | USAGE_PKIX_EE))
    }
}

/// whether records may let the system's check decide (a PKIX usage, or none usable): a client
/// then asks for a stapled OCSP response as with Trust::System
pub fn may_use_pkix(tlsa: &[Tlsa]) -> bool {
    let mut usable = tlsa.iter().filter(|t| t.usable()).peekable();
    usable.peek().is_none() || usable.any(|t| matches!(t.usage, USAGE_PKIX_TA | USAGE_PKIX_EE))
}

/// a server's chain (leaf first) against TLSA records; name is the server's name (DANE-TA and
/// the PKIX usages check it), ocsp the response the server stapled (for the system's check),
/// now Unix seconds.  Without a usable record the system's check decides (RFC 7671 4.1)
pub fn check(tlsa: &[Tlsa], chain: &[Cert], name: &str, ocsp: Option<&[u8]>, now: i64) -> Result<Match, String> {
    let usable: Vec<&Tlsa> = tlsa.iter().filter(|t| t.usable()).collect();
    let Some(leaf) = chain.first() else { return Err(String::from("no certificate")) };
    if usable.is_empty() {
        return crate::roots::verify_system(chain, name, &[], ocsp, now).map(|_| Match::System).map_err(|e| format!("{:?}", e.reason));
    }
    let mut why = String::from("no TLSA record matches the server's certificates");
    // the system's verdict and the path it trusts (None: it refuses), asked once and only for
    // a PKIX usage
    let mut pkix: Option<Option<Vec<Cert>>> = None;
    let ask = || crate::roots::verify_system_chain(chain, name, &[], ocsp, now).ok();
    for t in usable {
        match t.usage {
            USAGE_DANE_EE if t.matches(leaf) => return Ok(Match::Record(USAGE_DANE_EE)),
            USAGE_DANE_TA => {
                // the anchor: a certificate the server sent, or the record's own (2 0 0)
                let own = (t.selector == SELECTOR_CERT && t.matching == MATCH_EXACT).then(|| Cert::parse(&t.data)).flatten();
                let anchors: Vec<Cert> = chain.iter().skip(1).filter(|c| t.matches(c)).cloned().chain(own).collect();
                if anchors.is_empty() {
                    continue;
                }
                match x509::verify_chain(chain, &anchors, now, Some(name), Usage::Server) {
                    Ok(()) => return Ok(Match::Record(USAGE_DANE_TA)),
                    Err(e) => why = format!("DANE-TA: {}", e),
                }
            }
            USAGE_PKIX_EE if t.matches(leaf) => {
                if pkix.get_or_insert_with(ask).is_some() {
                    return Ok(Match::Record(USAGE_PKIX_EE));
                }
                why = String::from("PKIX-EE: the system does not trust the chain");
            }
            USAGE_PKIX_TA => {
                // a CA of the PKIX path (RFC 6698 2.1.1, RFC 7671 5.4): first of the path the
                // system built and trusts -- the root the server left out comes from the
                // system's store (Windows, Apple) or the bundle (Linux, Android); the system
                // checked that path, so a match there is enough
                let Some(path) = pkix.get_or_insert_with(ask) else {
                    // (no path then: whether the record names its root is not known)
                    why = String::from("PKIX-TA: the system does not trust the chain");
                    continue;
                };
                if path.iter().skip(1).any(|c| t.matches(c)) {
                    return Ok(Match::Record(USAGE_PKIX_TA));
                }
                // else a CA the server sent or of the bundle that the chain leads to on another
                // path than the system's
                let roots = crate::roots::system_anchors();
                let cas: Vec<Cert> = chain.iter().skip(1).chain(roots.iter()).filter(|c| t.matches(c)).cloned().collect();
                if cas.is_empty() {
                    continue;
                }
                if x509::verify_chain(chain, &cas, now, Some(name), Usage::Server).is_ok() {
                    return Ok(Match::Record(USAGE_PKIX_TA));
                }
                why = String::from("PKIX-TA: the chain does not lead to the CA of the record");
            }
            _ => {}
        }
    }
    Err(why)
}

// dane -- TLS servers authenticated by TLSA records that DNSSEC vouches for (RFC 6698, 7671)
//
//   Tlsa { usage, selector, matching, data }   Tlsa::from_rr(&Rr)   usable()
//   lookup(&Resolver, host, port) -> NetResult<Option<Vec<Tlsa>>>   the TLSA RRset of
//                     _PORT._tcp.HOST when DNSSEC says it is secure; None when there is none
//                     (NODATA, NXDOMAIN) or it is insecure; bogus is an error (RFC 6698 4.1:
//                     the client must not connect)
//   trust(&Resolver, host, port) -> NetResult<Trust>   Trust::Dane with the usable records, or
//                     Trust::System without them (RFC 7671 4.1: then PKIX as usual)
//   check(&[Tlsa], chain, name, now) -> Result<(), String>   what Trust::Dane does in the handshake
//
// Usages (RFC 7671): DANE-EE (3) the server's certificate or key itself: neither its name nor
// its validity is checked (5.1); DANE-TA (2) a certificate of the chain the server sent (or the
// record's own, for 2 0 0) is the trust anchor: the chain up to it must hold, the server's name
// included (5.2); PKIX-TA (0) and PKIX-EE (1) as well as the system's check of the chain
// (crate::roots::verify_system), the record then matching a CA of the chain or the server's
// certificate.  Selectors: 0 the whole certificate, 1 its SubjectPublicKeyInfo; matching: 0
// exact, 1 SHA-256, 2 SHA-512.  A record of an unknown usage, selector or matching type, or of
// a digest of the wrong length, is not usable and is passed over (RFC 7671 4.1); one usable
// record that matches is enough.  The resolver must validate (Config::dnssec): without it
// lookup finds no secure records.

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
    let name = format!("_{}._tcp.{}", port, host.trim_end_matches('.'));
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

/// a server's chain (leaf first) against TLSA records; name is the server's name (DANE-TA and
/// the PKIX usages check it), now Unix seconds.  Without a usable record the system's check
/// decides (RFC 7671 4.1)
pub fn check(tlsa: &[Tlsa], chain: &[Cert], name: &str, now: i64) -> Result<(), String> {
    let usable: Vec<&Tlsa> = tlsa.iter().filter(|t| t.usable()).collect();
    let Some(leaf) = chain.first() else { return Err(String::from("no certificate")) };
    if usable.is_empty() {
        return crate::roots::verify_system(chain, name, &[], None, now).map_err(|e| format!("{:?}", e.reason));
    }
    let mut why = String::from("no TLSA record matches the server's certificates");
    // the system's verdict, asked once and only for a PKIX usage
    let mut pkix: Option<bool> = None;
    let mut pkix_ok = || *pkix.get_or_insert_with(|| crate::roots::verify_system(chain, name, &[], None, now).is_ok());
    for t in usable {
        match t.usage {
            USAGE_DANE_EE if t.matches(leaf) => return Ok(()),
            USAGE_DANE_TA => {
                // the anchor: a certificate the server sent, or the record's own (2 0 0)
                let own = (t.selector == SELECTOR_CERT && t.matching == MATCH_EXACT).then(|| Cert::parse(&t.data)).flatten();
                let anchors: Vec<Cert> = chain.iter().skip(1).filter(|c| t.matches(c)).cloned().chain(own).collect();
                if anchors.is_empty() {
                    continue;
                }
                match x509::verify_chain(chain, &anchors, now, Some(name), Usage::Server) {
                    Ok(()) => return Ok(()),
                    Err(e) => why = format!("DANE-TA: {}", e),
                }
            }
            USAGE_PKIX_EE if t.matches(leaf) => {
                if pkix_ok() {
                    return Ok(());
                }
                why = String::from("PKIX-EE: the system does not trust the chain");
            }
            USAGE_PKIX_TA => {
                // a CA of the chain: one the server sent, or a root of the system's bundle it
                // leads to (servers leave the root out; RFC 7671 5.4); empty on Windows and iOS,
                // where only a CA the server sent can match
                let roots = crate::roots::system_anchors();
                let cas: Vec<Cert> = chain.iter().skip(1).chain(roots.iter()).filter(|c| t.matches(c)).cloned().collect();
                if cas.is_empty() {
                    continue;
                }
                if !pkix_ok() {
                    why = String::from("PKIX-TA: the system does not trust the chain");
                } else if x509::verify_chain(chain, &cas, now, Some(name), Usage::Server).is_ok() {
                    return Ok(());
                } else {
                    why = String::from("PKIX-TA: the chain does not lead to the CA of the record");
                }
            }
            _ => {}
        }
    }
    Err(why)
}

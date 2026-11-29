// roots -- the system's certificate authorities for TLS clients of public servers
//
//   verify_system(chain, host, extra, ocsp, now) -> Result<(), Refused>
//        Windows, macOS, iOS: the system checks the chain (plat::certs: its roots and policy,
//        the extra CAs under the same policy, the stapled OCSP response), then netio the leaf
//        once more (x509::check_leaf: its name, usage and extensions, and a key netio takes:
//        the same rules on every system); Linux: a path to one of the bundle's CAs
//        (verify_chain), else, where it finds none, to one of the extra CAs.  The stapled
//        response goes to Windows' and Apple's checks; verify_system itself does not check it
//        (Linux takes none): the TLS client does (tls/conn.rs check_staple, by
//        ClientConfig::revocation), another caller with x509::ocsp::check
//   verify_system_chain(chain, host, extra, ocsp, now) -> Result<Vec<Cert>, Refused>
//        verify_system, and the path the system trusts: the leaf first, up to the root or extra
//        CA (Windows' and Apple's own path, a root the server left out included -- what a TLSA
//        record of usage PKIX-TA may name, RFC 7671 5.4; Linux, Android: the path x509 builds
//        to the bundle, else to an extra CA).  netio's check of the leaf after the system's yes
//        as for verify_system; a certificate of the system's path netio cannot read is left out
//   verify_system_roots(chain, host, roots, now)
//        the same with only these CAs trusted, nothing fetched: the system's checks against a
//        PKI of one's own (tools/limbo_check.py --system); an empty host checks no name
//   system_anchors()
//        the bundle's CAs (Linux: plat::certs::root_bundle; macOS: /etc/ssl/cert.pem, where a
//        stapled response's issuer is looked for), parsed once and again when the bundle
//        changed (looked at once a minute at most); reload(): look again at the next check
//   Refused { reason, text }, Reason (UnknownCa, Expired, Name, Revoked, Usage, Other):
//        plat::certs's

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use plat::sync::Mutex;

use crate::x509::{check_leaf, verify_chain, verify_path, Cert, PubKey, Usage};

pub use plat::certs::{Reason, Refused};

struct Bundle {
    anchors: Arc<Vec<Cert>>,
    /// SHA-256 of the bundle's bytes
    hash: [u8; 32],
    /// when the bundle was last read (Unix ns)
    read_ns: i64,
}

static BUNDLE: Mutex<Option<Bundle>> = Mutex::new(None);

/// how long the bundle read last counts before it is read again (ns)
const LOOK_NS: i64 = 60_000_000_000;

/// read the bundle again at the next check, not only after a minute (a program that has just
/// set SSL_CERT_FILE or SSL_CERT_DIR, or updated the bundle itself)
pub fn reload() {
    if let Some(b) = BUNDLE.lock().as_mut() {
        b.read_ns = i64::MIN;
    }
}

/// the CA certificates of the system bundle (empty on Windows and iOS: the system decides there)
pub fn system_anchors() -> Arc<Vec<Cert>> {
    let now = plat::unix_time_ns();
    let mut g = BUNDLE.lock();
    if let Some(b) = g.as_ref() {
        // (a clock set back counts as a minute gone)
        if now >= b.read_ns && now.saturating_sub(b.read_ns) < LOOK_NS {
            return b.anchors.clone();
        }
    }
    let bytes = plat::certs::root_bundle().unwrap_or_default();
    let hash = crypto::sha256(&bytes);
    if let Some(b) = g.as_mut() {
        if b.hash == hash {
            b.read_ns = now;
            return b.anchors.clone();
        }
    }
    let text = String::from_utf8_lossy(&bytes);
    let anchors = Arc::new(crate::pem::decode_all(&text, "CERTIFICATE").iter().filter_map(|d| Cert::parse(d)).collect::<Vec<Cert>>());
    *g = Some(Bundle { anchors: anchors.clone(), hash, read_ns: now });
    anchors
}

/// a server chain (leaf first) against the system's trust for this host name and the extra
/// CAs (a company CA: the system's policy holds for them too; on Linux they count where the
/// bundle gives no path), with the stapled OCSP response the server sent.  Windows and Apple
/// read that response; this function does not check it -- the TLS client does
/// (tls/conn.rs check_staple), another caller with x509::ocsp::check
pub fn verify_system(chain: &[Cert], host: &str, extra: &[Cert], ocsp: Option<&[u8]>, now: i64) -> Result<(), Refused> {
    if host.is_empty() {
        return Err(Refused::new(Reason::Name, "no host name to check"));
    }
    system(chain, host, extra, ocsp, None, false, now).map(|_| ())
}

/// verify_system, and the path the system trusts (leaf first, up to the root or extra CA; a
/// root the server left out included): Windows' and Apple's own, on Linux the path to the
/// bundle (or to an extra CA)
pub fn verify_system_chain(chain: &[Cert], host: &str, extra: &[Cert], ocsp: Option<&[u8]>, now: i64) -> Result<Vec<Cert>, Refused> {
    if host.is_empty() {
        return Err(Refused::new(Reason::Name, "no host name to check"));
    }
    system(chain, host, extra, ocsp, None, true, now)
}

/// a server chain against only these CAs, with the system's checks (Linux: verify_chain's);
/// an empty host checks no name
pub fn verify_system_roots(chain: &[Cert], host: &str, roots: &[Cert], now: i64) -> Result<(), Refused> {
    system(chain, host, &[], None, Some(roots), false, now).map(|_| ())
}

/// the system's check; with `want` the path it trusts (else an empty one)
fn system(chain: &[Cert], host: &str, extra: &[Cert], ocsp: Option<&[u8]>, roots: Option<&[Cert]>, want: bool, now: i64) -> Result<Vec<Cert>, Refused> {
    let Some(leaf) = chain.first() else { return Err(Refused::new(Reason::Other, "no certificate")) };
    let ders: Vec<&[u8]> = chain.iter().map(|c| c.der.as_slice()).collect();
    let os = match roots {
        None => {
            let e: Vec<&[u8]> = extra.iter().map(|c| c.der.as_slice()).collect();
            if want {
                plat::certs::verify_tls_server_chain(&ders, host, ocsp, &e, now)
            } else {
                plat::certs::verify_tls_server(&ders, host, ocsp, &e, now).map(|r| r.map(|()| Vec::new()))
            }
        }
        Some(r) => {
            let r: Vec<&[u8]> = r.iter().map(|c| c.der.as_slice()).collect();
            plat::certs::verify_tls_server_roots(&ders, host, &r, now).map(|r| r.map(|()| Vec::new()))
        }
    };
    match os {
        // the leaf once more as netio checks it everywhere (x509::check_leaf): a system that
        // takes the subject's CN as a name, a CA's certificate as a server's, keyCertSign or
        // name constraints in a leaf, says the same here as on Linux
        Some(Ok(built)) => {
            if matches!(leaf.key, PubKey::Other) {
                return Err(Refused::new(Reason::Other, "a key netio does not take (netio's check after the system's)"));
            }
            check_leaf(leaf, now, Some(host).filter(|h| !h.is_empty()), Usage::Server).map_err(|text| Refused { reason: leaf_reason(leaf, host, now), text: format!("{} (netio's check after the system's)", text) })?;
            if !want {
                return Ok(Vec::new());
            }
            // the system's path as netio reads it; the leaf first even where the system hands
            // out none
            let mut path: Vec<Cert> = built.iter().filter_map(|d| Cert::parse(d)).collect();
            if path.first().is_none_or(|c| c.der != leaf.der) {
                path.insert(0, leaf.clone());
            }
            Ok(path)
        }
        Some(Err(e)) => Err(e),
        None => {
            let bundle;
            let anchors: &[Cert] = match roots {
                Some(r) => r,
                None => {
                    bundle = system_anchors();
                    &bundle
                }
            };
            let name = Some(host).filter(|h| !h.is_empty());
            // the path itself only when it is wanted (verify_path clones its certificates)
            let to = |anchors: &[Cert]| if want { verify_path(chain, anchors, now, name, Usage::Server) } else { verify_chain(chain, anchors, now, name, Usage::Server).map(|()| Vec::new()) };
            let r = to(anchors).map_err(|text| {
                let reason = match leaf_reason(leaf, host, now) {
                    Reason::Other => Reason::UnknownCa,
                    r => r,
                };
                Refused { reason, text }
            });
            // the extra CAs where the bundle gives no path (a company CA the program trusts)
            match r {
                Err(e) if roots.is_none() && e.reason == Reason::UnknownCa && !extra.is_empty() => to(extra).map_err(|_| e),
                r => r,
            }
        }
    }
}

/// the reason a leaf is refused for: expired, another name, another usage, else Other
fn leaf_reason(leaf: &Cert, host: &str, now: i64) -> Reason {
    if now < leaf.not_before || now > leaf.not_after {
        Reason::Expired
    } else if !host.is_empty() && !leaf.names(host) {
        Reason::Name
    } else if !leaf.eku_allows(Usage::Server) {
        Reason::Usage
    } else {
        Reason::Other
    }
}

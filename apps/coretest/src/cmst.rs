// cmst -- the group cms: x509's usages for documents and time stamps (Usage::Document,
// Usage::TimeStamp), CMS SignedData built, read and checked (the cms module of x509), RFC 3161 time stamps of
// a private TSA, PKCS #12 files (its pkcs12 module) written and read again, what OpenSSL makes
// (apps/coretest/tests/cms, from tools/cms_fixtures.py: CMS of EC and RSA keys, CAdES, BER, a
// time stamp request and reply), and hostile input.  PKCS #12 files of OpenSSL hold private keys,
// which the repository keeps out (.gitignore): tools/pdf_sign_check.py makes and reads them

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use ::crypto::HashAlg;
use netio::x509::cms::{self, Ess, SignedData, SignedDataBuilder, TimeStampBuilder, TimeStampResp, OID_DATA};
use netio::x509::{self as pkix, der, pkcs12, verify_chain, Cert, CertBuilder, PrivateKey, SigAlg, Usage};

use crate::tlsweb::{key, xorshift, Kind};
use crate::T;

const NOW: i64 = 1_791_000_000;
const OID_EKU: &[u64] = &[2, 5, 29, 37];
const OID_KU: &[u64] = &[2, 5, 29, 15];
const DOC_SIGNING: &[u64] = &[1, 3, 6, 1, 5, 5, 7, 3, 36];
const EMAIL: &[u64] = &[1, 3, 6, 1, 5, 5, 7, 3, 4];
const ADOBE: &[u64] = &[1, 2, 840, 113583, 1, 1, 5];
const ANY_EKU: &[u64] = &[2, 5, 29, 37, 0];
const SERVER_AUTH: &[u64] = &[1, 3, 6, 1, 5, 5, 7, 3, 1];
const TIME_STAMPING: &[u64] = &[1, 3, 6, 1, 5, 5, 7, 3, 8];

const F_CA: &[u8] = include_bytes!("../tests/cms/ca.der");
const F_EC: &[u8] = include_bytes!("../tests/cms/ec.der");
const F_RSA: &[u8] = include_bytes!("../tests/cms/rsa.der");
const F_DATA: &[u8] = include_bytes!("../tests/cms/data.bin");
const F_CMS_EC: &[u8] = include_bytes!("../tests/cms/cms_ec.p7s");
const F_CMS_RSA: &[u8] = include_bytes!("../tests/cms/cms_rsa.p7s");
const F_CMS_CADES: &[u8] = include_bytes!("../tests/cms/cms_cades.p7s");
const F_CMS_BER: &[u8] = include_bytes!("../tests/cms/cms_ber.p7s");
const F_TS_REQ: &[u8] = include_bytes!("../tests/cms/ts_req.tsq");
const F_TS_RESP: &[u8] = include_bytes!("../tests/cms/ts_resp.tsr");

pub fn run(t: &mut T) {
    usages(t);
    signed_data(t);
    openssl(t);
    timestamps(t);
    p12(t);
    hostile(t);
    review(t);
    review2(t);
}

/// the review's fourth round: a nonce that is no DER INTEGER refused by the TSA; what all the
/// key derivations of a PKCS #12 file may ask for together
fn review2(t: &mut T) {
    let ca_key = key(Kind::P256, 170);
    let ca = cert(&ca_key, "Review 2 CA", 170, None, true, &[]);
    let tsa_key = key(Kind::P256, 171);
    let tsa = cert(&tsa_key, "review 2 TSA", 171, Some((&ca, &ca_key)), false, &[eku(&[TIME_STAMPING], true)]);
    let digest = HashAlg::Sha256.digest(b"review 2");
    let with_nonce = |n: &[u8]| der::seq(&[&der::small_int(1), &der::seq(&[&cms::digest_alg_id(HashAlg::Sha256).unwrap_or_default(), &der::octets(&digest)]), &der::tlv(der::INTEGER, n)]);
    let cases: [(&str, &[u8], bool); 5] = [("empty", &[], false), ("of a needless zero byte", &[0, 1], false), ("of a needless 0xff", &[0xff, 0x80], false), ("negative", &[0xff, 0x7f], true), ("of a zero before a top bit set", &[0, 0x80], true)];
    for (name, n, granted) in cases {
        let resp = TimeStampBuilder::new(NOW, 10).respond(&with_nonce(n), &tsa, &[], &tsa_key, &[]);
        let r = TimeStampResp::parse(&resp);
        if granted {
            let echoed = r.and_then(|r| r.token).and_then(|tk| SignedData::parse(&tk)).and_then(|s| s.econtent).and_then(|e| cms::TstInfo::parse(&e)).and_then(|i| i.nonce);
            t.eq(&format!("review 2: a nonce {name}: granted, answered as it came"), echoed.as_deref(), Some(n));
        } else {
            // PKIFailureInfo badRequest (bit 2)
            t.check(&format!("review 2: a nonce {name}: rejected, badRequest"), r.is_some_and(|r| r.status == 2) && resp.windows(4).any(|w| w == [0x03, 0x02, 0x05, 0x20]));
        }
    }
    // PKCS #12 without a MAC: encrypted contents (PBES2, PBKDF2-HMAC-SHA-256, AES-128-CBC) of
    // these iterations
    let encrypted = |iter: u64| {
        let prf = der::seq(&[&der::oid(&[1, 2, 840, 113549, 2, 9]), &[der::NULL, 0]]);
        let kdf = der::seq(&[&der::oid(&[1, 2, 840, 113549, 1, 5, 12]), &der::seq(&[&der::octets(&[7; 8]), &der::small_int(iter), &prf])]);
        let enc = der::seq(&[&der::oid(&[2, 16, 840, 1, 101, 3, 4, 1, 2]), &der::octets(&[0; 16])]);
        let alg = der::seq(&[&der::oid(&[1, 2, 840, 113549, 1, 5, 13]), &der::seq(&[&kdf, &enc])]);
        let eci = der::seq(&[&der::oid(OID_DATA), &alg, &der::tlv(0x80, &[0; 16])]);
        der::seq(&[&der::oid(&[1, 2, 840, 113549, 1, 7, 6]), &der::tlv(0xa0, &der::seq(&[&der::small_int(0), &eci]))])
    };
    let pfx_of = |contents: &[Vec<u8>]| {
        let refs: Vec<&[u8]> = contents.iter().map(Vec::as_slice).collect();
        der::seq(&[&der::small_int(3), &der::seq(&[&der::oid(OID_DATA), &der::tlv(0xa0, &der::octets(&der::seq(&refs)))])])
    };
    // five of 2 000 000 each: refused before the first key is derived (no "wrong password")
    let five = pkcs12::parse(&pfx_of(&vec![encrypted(2_000_000); 5]), "pw");
    t.check(&format!("review 2: PKCS #12 of five contents of 2 000 000 iterations: refused for the work in all ({:?})", five.as_ref().err()), five.is_err_and(|e| e.contains("in all")));
    // one of a single iteration: decrypted (the wrong password is found), not refused for the work
    let one = pkcs12::parse(&pfx_of(&[encrypted(1)]), "pw");
    t.check(&format!("review 2: PKCS #12 of one content of 1 iteration: tried ({:?})", one.as_ref().err()), one.is_err_and(|e| !e.contains("in all")));
}

/// what the review of the CMS, time stamp and PKCS #12 code asked for
fn review(t: &mut T) {
    let ca_key = key(Kind::P256, 160);
    let ca = cert(&ca_key, "Review CA", 160, None, true, &[]);
    let k = key(Kind::P256, 161);
    let signer = cert(&k, "review signer", 161, Some((&ca, &ca_key)), false, &[]);
    let data = b"review";
    let digest = HashAlg::Sha256.digest(data);
    // digests without an OID here: no request, no AlgorithmIdentifier
    t.check("review: a TimeStampReq of SHA3-256 is none", cms::timestamp_request(HashAlg::Sha3_256, &[0; 32], None, true).is_none());
    t.check("review: no AlgorithmIdentifier of SHA-224", cms::digest_alg_id(HashAlg::Sha224).is_none());
    // the digest goes with the signature's algorithm; Ed25519 with SHA-512
    let b = SignedDataBuilder::new(HashAlg::Sha384, &HashAlg::Sha384.digest(data), &signer);
    t.check("review: SHA-384 with ECDSA-SHA-256 is not finished", b.sign(&k, Some(SigAlg::Ecdsa(HashAlg::Sha256)), &[], &[]).is_none());
    let ek = key(Kind::Ed25519, 162);
    let ed = cert(&ek, "review ed25519", 162, Some((&ca, &ca_key)), false, &[]);
    t.check("review: Ed25519 with SHA-256 is not finished", SignedDataBuilder::new(HashAlg::Sha256, &digest, &ed).sign(&ek, None, &[], &[]).is_none());
    let ed_sd = SignedDataBuilder::new(HashAlg::Sha512, &HashAlg::Sha512.digest(data), &ed).sign(&ek, None, &[], &[]).and_then(|d| SignedData::parse(&d));
    t.check("review: Ed25519 with SHA-512 is", ed_sd.is_some());
    if let Some(sd) = ed_sd {
        let mut si = sd.signers[0].clone();
        let id = cms::digest_alg_id(HashAlg::Sha256).unwrap_or_default();
        si.digest_alg = der::Der::new(&id).read(der::SEQUENCE).unwrap_or_default().to_vec();
        t.check("review: an Ed25519 signer that names SHA-256 is refused", si.alg().is_err());
    }
    // the certificates a SET OF in DER; signingTime of 2026 a UTCTime, of 2050 a GeneralizedTime
    let mut b = SignedDataBuilder::new(HashAlg::Sha256, &digest, &signer);
    b.certs.push(ca.der.clone());
    b.signing_time = Some(NOW);
    let sd = b.sign(&k, None, &[], &[]).and_then(|d| SignedData::parse(&d));
    t.check("review: the certificates sorted", sd.as_ref().is_some_and(|s| s.certs.len() == 2 && s.certs[0] <= s.certs[1]));
    t.check("review: a signingTime of 2026 is a UTCTime", sd.as_ref().is_some_and(|s| s.signers[0].attr(cms::OID_SIGNING_TIME).is_some_and(|v| v.first() == Some(&der::UTC_TIME)) && s.signers[0].signing_time() == Some(NOW)));
    t.eq("review: a time of 2050 is a GeneralizedTime", cms::time(2_524_608_000).first().copied(), Some(der::GEN_TIME));
    // a second messageDigest; an ESS v1 attribute naming another certificate beside a right v2
    let v1_other = der::seq(&[&der::seq(&[&der::seq(&[&der::octets(&::crypto::sha1(&ca.der))])])]);
    for (name, extra) in [("a second messageDigest", cms::attribute(cms::OID_MESSAGE_DIGEST, &[&der::octets(&digest)])), ("a signingCertificate of another certificate", cms::attribute(cms::OID_SIGNING_CERT, &[&v1_other]))] {
        let mut b = SignedDataBuilder::new(HashAlg::Sha256, &digest, &signer);
        b.extra.push(extra);
        let sd = b.sign(&k, None, &[], &[]).and_then(|d| SignedData::parse(&d));
        t.check(&format!("review: {name} refused"), sd.is_some_and(|s| s.signers[0].verify(&signer, OID_DATA, &digest, None).is_err()));
    }
    // the accuracy: microseconds rounded up to a millisecond, a millisecond stays one
    let tst = |acc: &[u8]| der::seq(&[&der::small_int(1), &der::oid(&[2, 999, 1]), &der::seq(&[&cms::digest_alg_id(HashAlg::Sha256).unwrap_or_default(), &der::octets(&digest)]), &der::small_int(5), &cms::gen_time(NOW), acc]);
    t.eq("review: an accuracy of 900 µs is 1 ms", cms::TstInfo::parse(&tst(&der::seq(&[&der::tlv(0x81, &[0x03, 0x84])]))).and_then(|i| i.accuracy_ms), Some(1));
    t.eq("review: an accuracy of 1 ms stays 1 ms", cms::TstInfo::parse(&tst(&der::seq(&[&der::tlv(0x80, &[1])]))).and_then(|i| i.accuracy_ms), Some(1));
    // the TSA: a policy not its own, an extension, certReq
    let tsa_key = key(Kind::P256, 163);
    let tsa = cert(&tsa_key, "review TSA", 163, Some((&ca, &ca_key)), false, &[eku(&[TIME_STAMPING], true)]);
    let request = |policy: Option<&[u64]>, cert_req: bool, ext: bool| {
        let mut b = Vec::new();
        b.extend(der::small_int(1));
        b.extend(der::seq(&[&cms::digest_alg_id(HashAlg::Sha256).unwrap_or_default(), &der::octets(&digest)]));
        if let Some(p) = policy {
            b.extend(der::oid(p));
        }
        if cert_req {
            b.extend(der::boolean(true));
        }
        if ext {
            b.extend(der::tlv(0xa0, &der::seq(&[&der::oid(&[2, 999, 9]), &der::octets(b"x")])));
        }
        der::tlv(der::SEQUENCE, &b)
    };
    let raw = |req: &[u8]| TimeStampBuilder::new(NOW, 9).respond(req, &tsa, &[ca.clone()], &tsa_key, &[]);
    let policy_other = raw(&request(Some(&[2, 999, 7]), true, false));
    t.check("review: a policy not the TSA's: rejected, unacceptedPolicy", TimeStampResp::parse(&policy_other).is_some_and(|r| r.status == 2) && policy_other.windows(5).any(|w| w == [0x03, 0x03, 0x00, 0x00, 0x01]));
    t.check("review: the TSA's own policy: granted", TimeStampResp::parse(&raw(&request(Some(&[2, 999, 1]), true, false))).is_some_and(|r| r.granted()));
    let ext = raw(&request(None, true, true));
    t.check("review: an extension: rejected, unacceptedExtension", TimeStampResp::parse(&ext).is_some_and(|r| r.status == 2) && ext.windows(6).any(|w| w == [0x03, 0x04, 0x07, 0x00, 0x00, 0x80]));
    let certs_of = |req: &[u8]| TimeStampResp::parse(&raw(req)).and_then(|r| r.token).and_then(|tk| SignedData::parse(&tk)).map(|s| s.certs.len());
    t.eq("review: certReq false: no certificates", certs_of(&request(None, false, false)), Some(0));
    t.eq("review: certReq true: the TSA's and its chain", certs_of(&request(None, true, false)), Some(2));
    // PKCS #12: something else where MacData stands, something after it; 254 and 255 chain
    // certificates; a name past 16 MiB
    let pk = key(Kind::P256, 164);
    let pc = cert(&pk, "review p12", 164, None, false, &[]);
    let p12 = pkcs12::build_with(&pk, &pc, &[], "pw", None, 1000, &mut xorshift(5)).unwrap_or_default();
    let mut parts: Vec<Vec<u8>> = Vec::new();
    if let Some(mut s) = der::Der::new(&p12).seq() {
        while let Some((_, _, w)) = s.next() {
            parts.push(w.to_vec());
        }
    }
    let pfx = |v: &[Vec<u8>]| -> Vec<u8> {
        let refs: Vec<&[u8]> = v.iter().map(Vec::as_slice).collect();
        der::seq(&refs)
    };
    t.check("review: our PKCS #12 as it is", parts.len() == 3 && pkcs12::parse(&pfx(&parts), "pw").is_ok());
    if parts.len() == 3 {
        let mut odd = parts.clone();
        odd[2] = der::small_int(5);
        t.check("review: an INTEGER where MacData stands refused", pkcs12::parse(&pfx(&odd), "pw").is_err());
        let mut more = parts.clone();
        more.push(der::small_int(5));
        t.check("review: something after MacData refused", pkcs12::parse(&pfx(&more), "pw").is_err());
    }
    let chain: Vec<Cert> = (0..255).map(|_| ca.clone()).collect();
    t.check("review: a chain of 255 not built", pkcs12::build_with(&pk, &pc, &chain, "pw", None, 1, &mut xorshift(6)).is_none());
    let b254 = pkcs12::build_with(&pk, &pc, &chain[..254], "pw", None, 1, &mut xorshift(6));
    t.check("review: a chain of 254 built and read", b254.is_some_and(|b| pkcs12::parse(&b, "pw").is_ok_and(|p| p.chain.len() == 254)));
    let big = "x".repeat(8_400_000);
    t.check("review: a name past 16 MiB not built", pkcs12::build_with(&pk, &pc, &[], "pw", Some(&big), 1, &mut xorshift(7)).is_none());
    t.check("review: OpenSSL's cms_ber.p7s is BER of indefinite length", F_CMS_BER.get(1) == Some(&0x80));
    // the second round: a negative nonce answered as it came; a file without a MAC says so
    let negative = der::seq(&[&der::small_int(1), &der::seq(&[&cms::digest_alg_id(HashAlg::Sha256).unwrap_or_default(), &der::octets(&digest)]), &der::tlv(der::INTEGER, &[0x80, 1, 2, 3]), &der::boolean(true)]);
    let nonce = TimeStampResp::parse(&raw(&negative)).and_then(|r| r.token).and_then(|tk| SignedData::parse(&tk)).and_then(|s| s.econtent).and_then(|e| cms::TstInfo::parse(&e)).and_then(|i| i.nonce);
    t.eq("review: a negative nonce answered with its sign", nonce, Some(vec![0x80, 1, 2, 3]));
    t.check("review: our PKCS #12 is authenticated", pkcs12::parse(&p12, "pw").is_ok_and(|p| p.authenticated));
    if parts.len() == 3 {
        t.check("review: without its MacData it is read, not authenticated", pkcs12::parse(&pfx(&parts[..2]), "pw").is_ok_and(|p| !p.authenticated));
    }
}

/// an extended key usage extension of these purposes
fn eku(oids: &[&[u64]], critical: bool) -> Vec<u8> {
    let parts: Vec<Vec<u8>> = oids.iter().map(|o| der::oid(o)).collect();
    let refs: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    pkix::extension(OID_EKU, critical, &der::seq(&refs))
}

/// a key usage extension of these bits (of the first byte)
fn ku(bits: u8) -> Vec<u8> {
    pkix::extension(OID_KU, true, &der::tlv(der::BIT_STRING, &[bits.trailing_zeros() as u8, bits]))
}

/// a certificate of `key` signed by `ca` (or itself), with these extensions
fn cert(k: &PrivateKey, cn: &str, serial: u8, ca: Option<(&Cert, &PrivateKey)>, is_ca: bool, extra: &[Vec<u8>]) -> Cert {
    let b = CertBuilder { serial: [serial; 16], cn: String::from(cn), org: String::from("JFLib"), not_before: NOW - 3600, not_after: NOW + 365 * 86_400, is_ca, spki: k.spki(), ..CertBuilder::default() };
    let (issuer, ik) = match ca {
        Some((c, ck)) => (Some(c), ck),
        None => (None, k),
    };
    b.sign_key(issuer, ik, extra).and_then(|d| Cert::parse(&d)).unwrap_or_default()
}

/// basic constraints of a CA without a path length (CertBuilder's CAs have 0)
fn any_path() -> Vec<u8> {
    pkix::extension(&[2, 5, 29, 19], true, &der::seq(&[&der::boolean(true)]))
}

fn usages(t: &mut T) {
    let ca_key = key(Kind::P256, 90);
    let ca = cert(&ca_key, "Usage CA", 90, None, true, &[any_path()]);
    let ok = |c: &Cert, u: Usage| verify_chain(&[c.clone()], &[ca.clone()], NOW, None, u).is_ok();
    let leaf = |serial: u8, extra: &[Vec<u8>]| cert(&key(Kind::P256, serial), "leaf", serial, Some((&ca, &ca_key)), false, extra);
    let doc = leaf(91, &[eku(&[DOC_SIGNING], false)]);
    t.check("usage: documentSigning for documents", ok(&doc, Usage::Document));
    t.check("usage: documentSigning not for a TLS server", !ok(&doc, Usage::Server));
    t.check("usage: no EKU for documents", ok(&leaf(92, &[]), Usage::Document));
    t.check("usage: emailProtection for documents", ok(&leaf(93, &[eku(&[EMAIL], false)]), Usage::Document));
    t.check("usage: Adobe's authenticDocumentsTrust for documents", ok(&leaf(94, &[eku(&[ADOBE], false)]), Usage::Document));
    t.check("usage: anyExtendedKeyUsage for documents", ok(&leaf(95, &[eku(&[ANY_EKU], false)]), Usage::Document));
    t.check("usage: serverAuth alone not for documents", !ok(&leaf(96, &[eku(&[SERVER_AUTH], false)]), Usage::Document));
    let nonrep = leaf(97, &[ku(pkix::KU_NON_REPUDIATION)]);
    t.check("usage: nonRepudiation alone signs documents", ok(&nonrep, Usage::Document));
    t.check("usage: nonRepudiation alone is no TLS server", !ok(&nonrep, Usage::Server));
    t.check("usage: keyEncipherment alone signs no documents", !ok(&leaf(98, &[ku(0x20)]), Usage::Document));
    // time stamps: exactly timeStamping, critical
    let tsa = leaf(99, &[eku(&[TIME_STAMPING], true)]);
    t.check("usage: a TSA (timeStamping, critical)", ok(&tsa, Usage::TimeStamp));
    t.check("usage: a TSA does not sign documents", !ok(&tsa, Usage::Document));
    t.check("usage: timeStamping not critical is no TSA", !ok(&leaf(100, &[eku(&[TIME_STAMPING], false)]), Usage::TimeStamp));
    t.check("usage: timeStamping with another purpose is no TSA", !ok(&leaf(101, &[eku(&[TIME_STAMPING, SERVER_AUTH], true)]), Usage::TimeStamp));
    t.check("usage: no EKU is no TSA", !ok(&leaf(102, &[]), Usage::TimeStamp));
    // the CA above: none, anyEKU or timeStamping
    for (name, ext, want) in [("serverAuth", Some(eku(&[SERVER_AUTH], false)), false), ("timeStamping", Some(eku(&[TIME_STAMPING], false)), true), ("anyEKU", Some(eku(&[ANY_EKU], false)), true), ("none", None, true)] {
        let ik = key(Kind::P256, 103);
        let extra: Vec<Vec<u8>> = ext.into_iter().collect();
        let inter = cert(&ik, "intermediate", 103, Some((&ca, &ca_key)), true, &extra);
        let l = cert(&key(Kind::P256, 104), "tsa below", 104, Some((&inter, &ik)), false, &[eku(&[TIME_STAMPING], true)]);
        let r = verify_chain(&[l, inter], &[ca.clone()], NOW, None, Usage::TimeStamp);
        t.eq(&format!("usage: a TSA below a CA with {name} ({:?})", r.as_ref().err()), r.is_ok(), want);
    }
    // TLS as before
    let srv = leaf(105, &[eku(&[SERVER_AUTH], false)]);
    t.check("usage: serverAuth for a TLS server as before", ok(&srv, Usage::Server) && !ok(&srv, Usage::Client));
}

fn signed_data(t: &mut T) {
    let ca_key = key(Kind::P256, 110);
    let ca = cert(&ca_key, "CMS CA", 110, None, true, &[]);
    let data = b"Der Inhalt, der signiert wird.";
    let mut rand = xorshift(7);
    let mut random = [0u8; 64];
    rand(&mut random);
    for (name, kind, hash) in [("p256", Kind::P256, HashAlg::Sha256), ("p384", Kind::P384, HashAlg::Sha384), ("ed25519", Kind::Ed25519, HashAlg::Sha512), ("rsa", Kind::Rsa, HashAlg::Sha256)] {
        let k = key(kind, 111);
        let signer = cert(&k, &format!("signer {name}"), 111, Some((&ca, &ca_key)), false, &[eku(&[DOC_SIGNING], false)]);
        let digest = hash.digest(data);
        let mut b = SignedDataBuilder::new(hash, &digest, &signer);
        b.certs.push(ca.der.clone());
        b.signing_time = Some(NOW);
        let Some(der_) = b.sign(&k, None, &random, &[]) else {
            t.check(&format!("{name}: signed"), false);
            continue;
        };
        let Some(sd) = SignedData::parse(&der_) else {
            t.check(&format!("{name}: parsed"), false);
            continue;
        };
        t.eq(&format!("{name}: one signer, two certificates"), (sd.signers.len(), sd.certs.len()), (1, 2));
        let si = &sd.signers[0];
        t.check(&format!("{name}: the signer found"), si.is_for(&signer) && !si.is_for(&ca));
        t.eq(&format!("{name}: verified (ESS v2)"), si.verify(&signer, OID_DATA, &digest, None), Ok(Ess::V2));
        t.eq(&format!("{name}: the signing time"), si.signing_time(), Some(NOW));
        let mut other = digest.clone();
        other[0] ^= 1;
        t.check(&format!("{name}: another digest refused"), si.verify(&signer, OID_DATA, &other, None).is_err());
        t.check(&format!("{name}: another certificate refused"), si.verify(&ca, OID_DATA, &digest, None).is_err());
        t.check(&format!("{name}: another content type refused"), si.verify(&signer, cms::OID_TST_INFO, &digest, None).is_err());
        let mut bad = si.clone();
        let n = bad.signature.len();
        bad.signature[n / 2] ^= 0x40;
        t.check(&format!("{name}: a changed signature refused"), bad.verify(&signer, OID_DATA, &digest, None).is_err());
        // a PDF's /Contents pads with zero bytes; anything else after it is no SignedData
        let mut padded = der_.clone();
        padded.extend_from_slice(&[0; 300]);
        t.check(&format!("{name}: zero bytes after it taken"), SignedData::parse(&padded).is_some());
        padded.push(1);
        t.check(&format!("{name}: other bytes after it refused"), SignedData::parse(&padded).is_none());
        if kind == Kind::Rsa {
            let pss = b.sign(&k, Some(SigAlg::RsaPss(HashAlg::Sha256, Some(32))), &random, &[]);
            let v = pss.as_deref().and_then(SignedData::parse).map(|s| (s.signers[0].alg(), s.signers[0].verify(&signer, OID_DATA, &digest, None)));
            t.eq("rsa: RSA-PSS", v, Some((Ok(SigAlg::RsaPss(HashAlg::Sha256, Some(32))), Ok(Ess::V2))));
        }
    }
    // attached content, no certificates, an unsigned attribute
    let k = key(Kind::P256, 112);
    let signer = cert(&k, "attached", 112, Some((&ca, &ca_key)), false, &[]);
    let mut b = SignedDataBuilder::attached(HashAlg::Sha256, OID_DATA, data, &signer);
    b.certs.clear();
    let extra = cms::attribute(&[2, 999, 2], &[&der::utf8("unsigned")]);
    let sd = b.sign(&k, None, &[], &[extra]).and_then(|d| SignedData::parse(&d));
    t.check("attached: the content in it", sd.as_ref().is_some_and(|s| s.econtent.as_deref() == Some(&data[..]) && s.certs.is_empty()));
    t.check("attached: verified", sd.as_ref().is_some_and(|s| s.signers[0].verify(&signer, OID_DATA, &HashAlg::Sha256.digest(data), None).is_ok()));
    t.check("attached: the unsigned attribute", sd.as_ref().is_some_and(|s| s.signers[0].unsigned_attr(&[2, 999, 2]).is_some()));
    // the signed attributes are DER: a SET OF sorted, the same each time
    let b2 = SignedDataBuilder::new(HashAlg::Sha256, &[7; 32], &signer);
    let attrs = b2.signed_attrs();
    t.check("attributes: a SET in DER", attrs.first() == Some(&der::SET) && attrs == b2.signed_attrs());
}

fn openssl(t: &mut T) {
    let (Some(ca), Some(ec), Some(rsa)) = (Cert::parse(F_CA), Cert::parse(F_EC), Cert::parse(F_RSA)) else {
        t.check("openssl: the certificates parse", false);
        return;
    };
    let digest = HashAlg::Sha256.digest(F_DATA);
    let at = ec.not_before + 86_400;
    t.check("openssl: the EC signer is for documents", verify_chain(&[ec.clone()], &[ca.clone()], at, None, Usage::Document).is_ok());
    for (name, f, signer, ess) in [("cms -sign (EC)", F_CMS_EC, &ec, Ess::None), ("cms -sign (RSA)", F_CMS_RSA, &rsa, Ess::None), ("cms -sign -cades", F_CMS_CADES, &ec, Ess::V2), ("cms -sign -stream (BER)", F_CMS_BER, &ec, Ess::None)] {
        let Some(sd) = SignedData::parse(f) else {
            t.check(&format!("openssl {name}: parsed"), false);
            continue;
        };
        let si = &sd.signers[0];
        t.check(&format!("openssl {name}: its certificate in it"), sd.certificates().iter().any(|c| c.der == signer.der) && si.is_for(signer));
        t.eq(&format!("openssl {name}: verified"), si.verify(signer, OID_DATA, &digest, None), Ok(ess));
        t.check(&format!("openssl {name}: a signing time"), si.signing_time().is_some_and(|s| s >= ec.not_before - 86_400));
        t.check(&format!("openssl {name}: other data refused"), si.verify(signer, OID_DATA, &HashAlg::Sha256.digest(b"x"), None).is_err());
    }
    // OpenSSL's time stamp reply, and our TSA answering OpenSSL's request
    let resp = TimeStampResp::parse(F_TS_RESP);
    t.check("openssl ts -reply: granted", resp.as_ref().is_some_and(TimeStampResp::granted));
    if let Some(token) = resp.and_then(|r| r.token) {
        let v = cms::verify_timestamp(&token, HashAlg::Sha256, &digest, &[], &[ca.clone()]);
        let what = v.as_ref().map(|v| (v.trust.clone(), v.info.accuracy_ms, v.info.gen_time - ec.not_before));
        t.check(&format!("openssl ts -reply: verified ({what:?})"), v.as_ref().is_ok_and(|v| v.trust.is_ok() && v.info.accuracy_ms == Some(1000) && v.info.gen_time >= ec.not_before));
        t.check("openssl ts -reply: other data refused", cms::verify_timestamp(&token, HashAlg::Sha256, &HashAlg::Sha256.digest(b"x"), &[], &[ca.clone()]).is_err());
    }
    let our_ca_key = key(Kind::P256, 119);
    let our_ca = cert(&our_ca_key, "our TSA CA", 119, None, true, &[]);
    let tsa_key = key(Kind::P256, 120);
    let tsa = cert(&tsa_key, "our TSA", 120, Some((&our_ca, &our_ca_key)), false, &[eku(&[TIME_STAMPING], true)]);
    let ours = TimeStampBuilder::new(NOW, 1).respond(F_TS_REQ, &tsa, &[], &tsa_key, &[]);
    let token = TimeStampResp::parse(&ours).and_then(|r| r.token);
    let v = token.as_deref().map(|tk| cms::verify_timestamp(tk, HashAlg::Sha256, &digest, &[], &[our_ca.clone()]));
    t.check(&format!("our TSA answers OpenSSL's request ({:?})", v.as_ref().and_then(|v| v.as_ref().err())), v.is_some_and(|v| v.is_ok_and(|v| v.trust.is_ok() && v.info.nonce.is_some())));
}

fn timestamps(t: &mut T) {
    let ca_key = key(Kind::P256, 130);
    let ca = cert(&ca_key, "TSA CA", 130, None, true, &[]);
    let tsa_key = key(Kind::P384, 131);
    let tsa = cert(&tsa_key, "TSA", 131, Some((&ca, &ca_key)), false, &[eku(&[TIME_STAMPING], true)]);
    let digest = HashAlg::Sha256.digest(b"signature value");
    let req = cms::timestamp_request(HashAlg::Sha256, &digest, Some(&[1, 2, 3, 4]), true).unwrap_or_default();
    let resp = TimeStampBuilder::new(NOW, 42).respond(&req, &tsa, &[ca.clone()], &tsa_key, &[]);
    let Some(r) = TimeStampResp::parse(&resp) else {
        t.check("tsa: the response parses", false);
        return;
    };
    t.check("tsa: granted", r.granted());
    let token = r.token.unwrap_or_default();
    match cms::verify_timestamp(&token, HashAlg::Sha256, &digest, &[], &[ca.clone()]) {
        Ok(v) => {
            t.eq("tsa: the time", v.info.gen_time, NOW);
            t.eq("tsa: the nonce", v.info.nonce, Some(vec![1, 2, 3, 4]));
            t.eq("tsa: the serial", v.info.serial, vec![42]);
            t.check("tsa: trusted", v.trust.is_ok() && v.signer.der == tsa.der);
        }
        Err(e) => t.check(&format!("tsa: verified ({e})"), false),
    }
    t.check("tsa: other data refused", cms::verify_timestamp(&token, HashAlg::Sha256, &HashAlg::Sha256.digest(b"x"), &[], &[ca.clone()]).is_err());
    t.check("tsa: no anchor, not trusted", cms::verify_timestamp(&token, HashAlg::Sha256, &digest, &[], &[]).is_ok_and(|v| v.trust.is_err()));
    // a TSA whose timeStamping is not critical: its stamps are not trusted
    let weak = cert(&tsa_key, "weak TSA", 132, Some((&ca, &ca_key)), false, &[eku(&[TIME_STAMPING], false)]);
    let tk = TimeStampBuilder::new(NOW, 1).token(HashAlg::Sha256, &digest, None, &weak, &[], &tsa_key, &[]).unwrap_or_default();
    t.check("tsa: timeStamping not critical, not trusted", cms::verify_timestamp(&tk, HashAlg::Sha256, &digest, &[], &[ca.clone()]).is_ok_and(|v| v.trust.is_err()));
    // a request it cannot read, an imprint of the wrong length
    let rej = TimeStampResp::parse(&TimeStampBuilder::new(NOW, 1).respond(b"\x30\x00", &tsa, &[], &tsa_key, &[]));
    t.check("tsa: a bad request rejected", rej.is_some_and(|r| r.status == 2 && !r.granted()));
    let short = cms::timestamp_request(HashAlg::Sha256, &[1, 2, 3], None, false).unwrap_or_default();
    let rej = TimeStampResp::parse(&TimeStampBuilder::new(NOW, 1).respond(&short, &tsa, &[], &tsa_key, &[]));
    t.check("tsa: a short imprint rejected", rej.is_some_and(|r| r.status == 2));
}

fn p12(t: &mut T) {
    // ours: written and read again, also with a chain and a password beyond ASCII
    let ca_key = key(Kind::P256, 140);
    let ca2 = cert(&ca_key, "P12 CA", 140, None, true, &[]);
    for (kname, kind) in [("p256", Kind::P256), ("ed25519", Kind::Ed25519), ("rsa", Kind::Rsa)] {
        let k = key(kind, 141);
        let c = cert(&k, "p12 signer", 141, Some((&ca2, &ca_key)), false, &[]);
        let mut rand = xorshift(9);
        let Some(b) = pkcs12::build_with(&k, &c, &[ca2.clone()], "pässwört", Some("Signierer"), 2048, &mut rand) else {
            t.check(&format!("p12 ours {kname}: built"), false);
            continue;
        };
        match pkcs12::parse(&b, "pässwört") {
            Ok(p) => t.check(&format!("p12 ours {kname}: read back"), p.cert.der == c.der && p.key.public_key() == k.public_key() && p.chain.len() == 1 && p.name.as_deref() == Some("Signierer")),
            Err(e) => t.check(&format!("p12 ours {kname}: read back ({e})"), false),
        }
        t.check(&format!("p12 ours {kname}: a wrong password refused"), pkcs12::parse(&b, "passwort").is_err());
    }
    let k = key(Kind::P256, 142);
    let other = cert(&key(Kind::P256, 143), "other", 143, None, false, &[]);
    t.check("p12 ours: a certificate of another key refused", pkcs12::build_with(&k, &other, &[], "x", None, 2048, &mut xorshift(1)).is_none());
    t.check("p12 ours: too many iterations refused", pkcs12::build_with(&k, &cert(&k, "c", 144, None, false, &[]), &[], "x", None, 2_000_001, &mut xorshift(1)).is_none());
}

fn hostile(t: &mut T) {
    // nesting, lengths, pieces
    let mut deep = Vec::new();
    for _ in 0..80 {
        deep.extend_from_slice(&[0x30, 0x80]);
    }
    deep.extend(core::iter::repeat_n(0u8, 160));
    t.check("hostile: 80 levels of indefinite lengths refused", cms::normalize(&deep).is_none());
    t.check("hostile: a length past the end refused", cms::normalize(&[0x30, 0x84, 0x7f, 0xff, 0xff, 0xff, 0x00]).is_none());
    t.check("hostile: indefinite length of a primitive refused", cms::normalize(&[0x04, 0x80, 0x00, 0x00]).is_none());
    t.check("hostile: pieces of another type refused", cms::normalize(&[0x24, 0x80, 0x02, 0x01, 0x05, 0x00, 0x00]).is_none());
    t.eq("hostile: pieces joined", cms::normalize(&[0x24, 0x80, 0x04, 0x01, 0x05, 0x04, 0x02, 0x06, 0x07, 0x00, 0x00]).map(|x| x.0), Some(vec![0x04, 0x03, 0x05, 0x06, 0x07]));
    // mutated inputs: no panic, in time
    let k = key(Kind::P256, 150);
    let own_p12 = pkcs12::build_with(&k, &cert(&k, "mutated", 150, None, false, &[]), &[], "geheim", Some("m"), 1000, &mut xorshift(3)).unwrap_or_default();
    let seeds: Vec<(&str, &[u8])> = vec![("cms", F_CMS_CADES), ("ber", F_CMS_BER), ("tsr", F_TS_RESP), ("p12", &own_p12)];
    let mut x: u64 = 0x2545_F491_4F6C_DD1D;
    let mut rnd = move |n: usize| -> usize {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n.max(1) as u64) as usize
    };
    let t0 = plat::time_us();
    let mut parsed = 0;
    for round in 0..1200 {
        let (kind, base) = seeds[round % seeds.len()];
        let mut d = base.to_vec();
        for _ in 0..1 + rnd(4) {
            if d.is_empty() {
                break;
            }
            let at = rnd(d.len());
            match rnd(4) {
                0 => d[at] = rnd(256) as u8,
                1 => d[at] ^= 1 << rnd(8),
                2 => d.insert(at, [0x80, 0x00, 0x30, 0x24][rnd(4)]),
                _ => d.truncate(at),
            }
        }
        let ok = match kind {
            "tsr" => TimeStampResp::parse(&d).is_some(),
            "p12" => pkcs12::parse(&d, "geheim").is_ok(),
            _ => SignedData::parse(&d).is_some_and(|s| {
                let _ = s.signers.first().map(|si| (si.alg(), si.signing_time(), si.timestamp_token()));
                true
            }),
        };
        parsed += ok as u32;
    }
    let ms = (plat::time_us() - t0) / 1000;
    t.check(&format!("hostile: 1200 mutated inputs without a panic ({parsed} parsed, {ms} ms)"), ms < 60_000);
}

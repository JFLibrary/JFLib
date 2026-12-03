// cms -- CMS SignedData (RFC 5652) over detached or attached content: what document signatures
// (PDF's adbe.pkcs7.detached and ETSI.CAdES.detached, PAdES) and time stamps (RFC 3161) are
// made of, with the ESS signing-certificate attributes (RFC 5035) that tie a signature to its
// certificate.
//
//   let mut b = SignedDataBuilder::new(HashAlg::Sha256, &digest, &signer);   // detached content
//   b.certs.push(intermediate.der.clone());                                   // signer's first
//   let tbs = b.signed_attrs();             // DER of the signed attributes, what is signed
//   let sig = key.sign(alg, &tbs, &rand)?;   // PrivateKey, or a smartcard, an HSM
//   let cms = b.finish(alg, &sig, &[signature_timestamp(&token)])?;   // ContentInfo DER
//
//   let sd = SignedData::parse(&cms)?;     // DER or BER (indefinite lengths, pieces), bounded;
//                                          // zero bytes after it are taken (PDF pads with them)
//   let si = &sd.signers[0];
//   si.verify(&cert, OID_DATA, &digest, None)?    // contentType, messageDigest, ESS, signature
//
//   timestamp_request(hash, &digest, nonce, cert_req) -> TimeStampReq DER (None: digest)
//   TimeStampResp::parse(der) -> status and token; TstInfo::parse(econtent)
//   verify_timestamp(token, hash, &digest, &extra_certs, &anchors) -> Verified { info, signer, trust, path }
//   TimeStampBuilder::new(now, serial).respond(req, &tsa, &chain, &key, rand)   a private TSA
//
// Digests: SHA-256, SHA-384, SHA-512 (SHA-1 is known and refused).  Signatures: RSA PKCS #1 v1.5
// (sha*WithRSAEncryption, or rsaEncryption with the digest algorithm), RSA-PSS, ECDSA (P-256,
// P-384; ecdsa-with-SHA*, or id-ecPublicKey with the digest algorithm), Ed25519 (RFC 8419: over
// the signed attributes themselves).  The signer is found by issuer and serial number or by
// subject key identifier.  Signed attributes are written as DER (SET OF sorted); a signature
// over them is checked over the bytes as the signer encoded them, made a SET.  What a parse
// takes is bounded: 16 signers, 256 certificates and CRLs, 64 attributes of 16 values each,
// nesting 48 deep, elements under 16 MiB.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crypto::HashAlg;

use crate::der::{self, Der};
use crate::{verify_path, Cert, PrivateKey, SigAlg, Usage};

pub const OID_DATA: &[u64] = &[1, 2, 840, 113549, 1, 7, 1];
pub const OID_SIGNED_DATA: &[u64] = &[1, 2, 840, 113549, 1, 7, 2];
pub const OID_TST_INFO: &[u64] = &[1, 2, 840, 113549, 1, 9, 16, 1, 4];
pub const OID_CONTENT_TYPE: &[u64] = &[1, 2, 840, 113549, 1, 9, 3];
pub const OID_MESSAGE_DIGEST: &[u64] = &[1, 2, 840, 113549, 1, 9, 4];
pub const OID_SIGNING_TIME: &[u64] = &[1, 2, 840, 113549, 1, 9, 5];
pub const OID_SIGNING_CERT: &[u64] = &[1, 2, 840, 113549, 1, 9, 16, 2, 12];
pub const OID_SIGNING_CERT_V2: &[u64] = &[1, 2, 840, 113549, 1, 9, 16, 2, 47];
pub const OID_SIGNATURE_TIMESTAMP: &[u64] = &[1, 2, 840, 113549, 1, 9, 16, 2, 14];
/// Adobe's revocation information in the signed attributes (crls, ocsp responses)
pub const OID_REVOCATION_INFO_ARCHIVAL: &[u64] = &[1, 2, 840, 113583, 1, 1, 8];
const OID_SHA1: &[u64] = &[1, 3, 14, 3, 2, 26];
const OID_SHA256: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 2, 1];
const OID_SHA384: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 2, 2];
const OID_SHA512: &[u64] = &[2, 16, 840, 1, 101, 3, 4, 2, 3];
const OID_RSA_ENCRYPTION: &[u64] = &[1, 2, 840, 113549, 1, 1, 1];
const OID_RSA_PSS: &[u64] = &[1, 2, 840, 113549, 1, 1, 10];
const OID_MGF1: &[u64] = &[1, 2, 840, 113549, 1, 1, 8];
const OID_EC_PUBLIC_KEY: &[u64] = &[1, 2, 840, 10045, 2, 1];
/// a placeholder policy of TimeStampBuilder: 2.999 is the arc of examples (ITU-T X.660)
const OID_EXAMPLE_POLICY: &[u64] = &[2, 999, 1];

const MAX_DEPTH: u32 = 48;
const MAX_SIGNERS: usize = 16;
const MAX_CERTS: usize = 256;
const MAX_ATTRS: usize = 64;
const MAX_VALUES: usize = 16;

// ---------------------------------------------------------------------- BER

/// what normalize writes at most (DER's elements are under 16 MiB)
const MAX_DER: usize = 16 << 20;

/// one BER element at the start of `b` in DER's form: definite lengths in their shortest form,
/// a constructed OCTET STRING as one; the length of the element in `b`.  None for what BER does
/// not allow, multi-byte tags, nesting deeper than MAX_DEPTH, a length of 16 MiB or more, an
/// output past MAX_DER.  The output is written in place (a length goes in front of its content
/// once that is known) and grows as it is written: what follows the element (a PDF's zeros
/// after a signature) costs nothing
pub fn normalize(b: &[u8]) -> Option<(Vec<u8>, usize)> {
    let mut out = Vec::new();
    let used = convert(b, 0, &mut out, 0)?;
    Some((out, used))
}

/// the DER length bytes of `len`
fn length(len: usize) -> Vec<u8> {
    if len < 0x80 {
        return vec![len as u8];
    }
    let bytes = len.to_be_bytes();
    let skip = bytes.iter().take_while(|&&x| x == 0).count();
    let mut v = vec![0x80 | (bytes.len() - skip) as u8];
    v.extend_from_slice(&bytes[skip..]);
    v
}

fn convert(b: &[u8], mut p: usize, out: &mut Vec<u8>, depth: u32) -> Option<usize> {
    if depth > MAX_DEPTH {
        return None;
    }
    let tag = *b.get(p)?;
    if tag & 0x1f == 0x1f {
        return None;
    }
    let constructed = tag & 0x20 != 0;
    let l0 = *b.get(p + 1)?;
    p += 2;
    out.push(if tag == 0x24 { der::OCTET_STRING } else { tag });
    let at = out.len();
    if l0 == 0x80 {
        if !constructed {
            return None;
        }
        loop {
            if b.get(p..p.checked_add(2)?)? == [0, 0] {
                p += 2;
                break;
            }
            p = convert(b, p, out, depth + 1)?;
        }
    } else {
        let len = if l0 < 0x80 {
            l0 as usize
        } else {
            let n = (l0 & 0x7f) as usize;
            if n > 3 {
                return None;
            }
            let mut len = 0usize;
            for i in 0..n {
                len = len << 8 | *b.get(p + i)? as usize;
            }
            p += n;
            len
        };
        let end = p.checked_add(len)?;
        if end > b.len() {
            return None;
        }
        if constructed {
            let mut q = p;
            while q < end {
                q = convert(&b[..end], q, out, depth + 1)?;
            }
        } else {
            if out.len() + len > MAX_DER {
                return None;
            }
            out.extend_from_slice(&b[p..end]);
        }
        p = end;
    }
    if tag == 0x24 {
        // a constructed OCTET STRING: its pieces joined
        let pieces = out.split_off(at);
        let mut d = Der::new(&pieces);
        while !d.is_empty() {
            let (t, c, _) = d.next()?;
            if t != der::OCTET_STRING {
                return None;
            }
            out.extend_from_slice(c);
        }
    }
    let len = length(out.len() - at);
    if out.len() + len.len() > MAX_DER {
        return None;
    }
    out.splice(at..at, len);
    Some(p)
}

// ---------------------------------------------------------------------- algorithms

/// the digest of an AlgorithmIdentifier's content
fn digest_of(alg: &[u8]) -> Result<HashAlg, &'static str> {
    let mut d = Der::new(alg);
    let o = d.read(der::OID).ok_or("a damaged digest algorithm")?;
    if crate::oid_is(o, OID_SHA1) {
        return Err("SHA-1 (not supported)");
    }
    let h = if crate::oid_is(o, OID_SHA256) {
        HashAlg::Sha256
    } else if crate::oid_is(o, OID_SHA384) {
        HashAlg::Sha384
    } else if crate::oid_is(o, OID_SHA512) {
        HashAlg::Sha512
    } else {
        return Err("a digest algorithm not supported");
    };
    d.optional(der::NULL);
    if d.is_empty() { Ok(h) } else { Err("a damaged digest algorithm") }
}

/// the OID of a digest this code names (SHA-256, SHA-384, SHA-512; None for the others: one
/// of the same length is not the same digest)
fn hash_oid(h: HashAlg) -> Option<&'static [u64]> {
    match h {
        HashAlg::Sha256 => Some(OID_SHA256),
        HashAlg::Sha384 => Some(OID_SHA384),
        HashAlg::Sha512 => Some(OID_SHA512),
        _ => None,
    }
}

/// a digest AlgorithmIdentifier (parameters absent, RFC 5754); None for a digest not named
pub fn digest_alg_id(h: HashAlg) -> Option<Vec<u8>> {
    Some(der::seq(&[&der::oid(hash_oid(h)?)]))
}

/// the signature algorithm of a SignerInfo: its own AlgorithmIdentifier, or a key algorithm
/// (rsaEncryption, id-ecPublicKey) with the digest algorithm
fn signer_alg(alg: &[u8], digest: HashAlg) -> Result<SigAlg, &'static str> {
    let named = crate::sig_alg(alg);
    let hash_of_alg = match named {
        SigAlg::RsaPkcs1(h) | SigAlg::RsaPss(h, _) | SigAlg::Ecdsa(h) => Some(h),
        // RFC 8419 3.1: SHA-512 with signed attributes
        SigAlg::Ed25519 if digest == HashAlg::Sha512 => return Ok(SigAlg::Ed25519),
        SigAlg::Ed25519 => return Err("Ed25519 with a digest other than SHA-512"),
        _ => None,
    };
    if let Some(h) = hash_of_alg {
        // the signed attributes are hashed with the digest algorithm
        return if h == digest { Ok(named) } else { Err("the digest and the signature algorithm disagree") };
    }
    let mut d = Der::new(alg);
    let o = d.read(der::OID).ok_or("a damaged signature algorithm")?;
    if crate::oid_is(o, OID_RSA_ENCRYPTION) {
        d.optional(der::NULL);
        return if d.is_empty() { Ok(SigAlg::RsaPkcs1(digest)) } else { Err("a damaged signature algorithm") };
    }
    if crate::oid_is(o, OID_EC_PUBLIC_KEY) {
        return Ok(SigAlg::Ecdsa(digest));
    }
    Err("a signature algorithm not supported")
}

/// the AlgorithmIdentifier a SignerInfo names its signature with
fn signer_alg_id(alg: SigAlg) -> Option<Vec<u8>> {
    match alg {
        SigAlg::RsaPss(h, salt) => {
            let hid = digest_alg_id(h)?;
            let mgf = der::seq(&[&der::oid(OID_MGF1), &hid]);
            let params = der::seq(&[&der::explicit(0, &hid), &der::explicit(1, &mgf), &der::explicit(2, &der::small_int(salt.unwrap_or(h.len()) as u64))]);
            Some(der::seq(&[&der::oid(OID_RSA_PSS), &params]))
        }
        _ => crate::alg_id(alg),
    }
}

// ---------------------------------------------------------------------- attributes

/// a SET OF in DER: its elements sorted by their encodings
pub fn set_of(mut parts: Vec<Vec<u8>>) -> Vec<u8> {
    parts.sort();
    der::tlv(der::SET, &parts.concat())
}

/// an Attribute: its type and values (each a DER element)
pub fn attribute(oid: &[u64], values: &[&[u8]]) -> Vec<u8> {
    der::seq(&[&der::oid(oid), &set_of(values.iter().map(|v| v.to_vec()).collect())])
}

/// the signatureTimeStampToken attribute of a token (unsigned, RFC 3161 Appendix A)
pub fn signature_timestamp(token: &[u8]) -> Vec<u8> {
    attribute(OID_SIGNATURE_TIMESTAMP, &[token])
}

/// a Time of Unix seconds as RFC 5280 and RFC 5652's signingTime want it: UTCTime from 1950 to
/// 2049, GeneralizedTime before and after
pub fn time(t: i64) -> Vec<u8> {
    let (y, m, d) = crate::civil_from_days(t.div_euclid(86_400));
    if !(1950..=2049).contains(&y) {
        return gen_time(t);
    }
    let s = t.rem_euclid(86_400);
    der::tlv(der::UTC_TIME, alloc::format!("{:02}{:02}{:02}{:02}{:02}{:02}Z", y % 100, m, d, s / 3600, s / 60 % 60, s % 60).as_bytes())
}

/// a GeneralizedTime of Unix seconds (Z)
pub fn gen_time(t: i64) -> Vec<u8> {
    let (y, m, d) = crate::civil_from_days(t.div_euclid(86_400));
    let s = t.rem_euclid(86_400);
    der::tlv(der::GEN_TIME, alloc::format!("{:04}{:02}{:02}{:02}{:02}{:02}Z", y, m, d, s / 3600, s / 60 % 60, s % 60).as_bytes())
}

/// a GeneralizedTime with or without fractions of a second (RFC 3161 allows them) -> Unix seconds
fn parse_gen_time(c: &[u8]) -> Option<i64> {
    if c.len() < 15 || c.last() != Some(&b'Z') {
        return None;
    }
    if c.len() > 15 && (c[14] != b'.' || c.len() < 17 || !c[15..c.len() - 1].iter().all(u8::is_ascii_digit)) {
        return None;
    }
    let mut base = c[..14].to_vec();
    base.push(b'Z');
    crate::parse_time(der::GEN_TIME, &base)
}

/// a time of an attribute value (UTCTime or GeneralizedTime)
fn parse_any_time(v: &[u8]) -> Option<i64> {
    let (t, c, _) = Der::new(v).next()?;
    match t {
        der::UTC_TIME => crate::parse_time(t, c),
        der::GEN_TIME => parse_gen_time(c),
        _ => None,
    }
}

/// ESSCertIDv2 of a certificate (SHA-256, the default, so without the algorithm) with its
/// issuer and serial number
fn ess_cert_id_v2(cert: &Cert) -> Vec<u8> {
    let issuer_serial = der::seq(&[&der::seq(&[&der::explicit(4, &cert.issuer)]), &der::tlv(der::INTEGER, &cert.serial)]);
    der::seq(&[&der::octets(&crypto::sha256(&cert.der)), &issuer_serial])
}

/// the signingCertificateV2 attribute of a certificate
pub fn signing_certificate_v2(cert: &Cert) -> Vec<u8> {
    let v = der::seq(&[&der::seq(&[&ess_cert_id_v2(cert)])]);
    attribute(OID_SIGNING_CERT_V2, &[&v])
}

// ---------------------------------------------------------------------- building

/// a SignedData with one signer: the signed attributes are built here, the signature comes from
/// the caller (`signed_attrs` is what to sign, `finish` puts it together)
#[derive(Clone, Debug)]
pub struct SignedDataBuilder {
    /// the digest algorithm (of the content and of the signed attributes; SHA-512 for Ed25519)
    pub hash: HashAlg,
    /// the digest of the content (detached), or of `econtent`
    pub digest: Vec<u8>,
    /// the signer's certificate (it names the signer and goes into the ESS attribute)
    pub signer: Cert,
    /// the certificates to include (DER), the signer's first; empty: none
    pub certs: Vec<Vec<u8>>,
    /// the content's type (id-data; id-ct-TSTInfo for a time stamp)
    pub content_type: Vec<u64>,
    /// attached content (a time stamp's TSTInfo); None: detached
    pub econtent: Option<Vec<u8>>,
    /// a signingTime attribute (PAdES leaves it out: the signature dictionary's /M has the time)
    pub signing_time: Option<i64>,
    /// a signingCertificateV2 attribute (true; CAdES and RFC 3161 want one)
    pub ess: bool,
    /// further signed attributes (each from attribute())
    pub extra: Vec<Vec<u8>>,
}

impl SignedDataBuilder {
    /// detached content of this digest, signed by `signer`, with its certificate
    pub fn new(hash: HashAlg, digest: &[u8], signer: &Cert) -> SignedDataBuilder {
        SignedDataBuilder { hash, digest: digest.to_vec(), signer: signer.clone(), certs: vec![signer.der.clone()], content_type: OID_DATA.to_vec(), econtent: None, signing_time: None, ess: true, extra: Vec::new() }
    }

    /// attached content of a type
    pub fn attached(hash: HashAlg, content_type: &[u64], econtent: &[u8], signer: &Cert) -> SignedDataBuilder {
        let mut b = SignedDataBuilder::new(hash, &hash.digest(econtent), signer);
        b.content_type = content_type.to_vec();
        b.econtent = Some(econtent.to_vec());
        b
    }

    fn attrs(&self) -> Vec<Vec<u8>> {
        let mut a = vec![attribute(OID_CONTENT_TYPE, &[&der::oid(&self.content_type)]), attribute(OID_MESSAGE_DIGEST, &[&der::octets(&self.digest)])];
        if let Some(t) = self.signing_time {
            a.push(attribute(OID_SIGNING_TIME, &[&time(t)]));
        }
        if self.ess {
            a.push(signing_certificate_v2(&self.signer));
        }
        a.extend(self.extra.iter().cloned());
        a
    }

    /// the signed attributes in DER (a SET OF Attribute): what the signer signs
    pub fn signed_attrs(&self) -> Vec<u8> {
        set_of(self.attrs())
    }

    /// the ContentInfo of the SignedData: `signature` over signed_attrs() with `alg`, the
    /// unsigned attributes (each from attribute(): a time stamp); None for an algorithm it
    /// cannot name, a digest it cannot name, or an algorithm whose digest is not `hash`
    /// (Ed25519: SHA-512, RFC 8419)
    pub fn finish(&self, alg: SigAlg, signature: &[u8], unsigned: &[Vec<u8>]) -> Option<Vec<u8>> {
        let agrees = match alg {
            SigAlg::RsaPkcs1(h) | SigAlg::RsaPss(h, _) | SigAlg::Ecdsa(h) => h == self.hash,
            SigAlg::Ed25519 => self.hash == HashAlg::Sha512,
            _ => false,
        };
        if !agrees {
            return None;
        }
        let digest_alg = digest_alg_id(self.hash)?;
        let signed = self.signed_attrs();
        let sid = der::seq(&[&self.signer.issuer, &der::tlv(der::INTEGER, &self.signer.serial)]);
        let mut si = Vec::new();
        si.extend_from_slice(&der::small_int(1));
        si.extend_from_slice(&sid);
        si.extend_from_slice(&digest_alg);
        // [0] IMPLICIT: the SET's content under the context tag
        si.extend_from_slice(&der::tlv(0xa0, Der::new(&signed).read(der::SET)?));
        si.extend_from_slice(&signer_alg_id(alg)?);
        si.extend_from_slice(&der::octets(signature));
        if !unsigned.is_empty() {
            let set = set_of(unsigned.to_vec());
            si.extend_from_slice(&der::tlv(0xa1, Der::new(&set).read(der::SET)?));
        }
        let si = der::tlv(der::SEQUENCE, &si);
        let version = if self.content_type == OID_DATA { 1 } else { 3 };
        let mut encap = der::oid(&self.content_type);
        if let Some(c) = &self.econtent {
            encap.extend_from_slice(&der::explicit(0, &der::octets(c)));
        }
        let mut sd = Vec::new();
        sd.extend_from_slice(&der::small_int(version));
        sd.extend_from_slice(&der::set(&[&digest_alg]));
        sd.extend_from_slice(&der::tlv(der::SEQUENCE, &encap));
        if !self.certs.is_empty() {
            // a SET OF in DER: sorted by the encodings (the signer is found by its sid)
            let mut certs = self.certs.clone();
            certs.sort();
            sd.extend_from_slice(&der::tlv(0xa0, &certs.concat()));
        }
        sd.extend_from_slice(&der::set(&[&si]));
        Some(der::seq(&[&der::oid(OID_SIGNED_DATA), &der::explicit(0, &der::tlv(der::SEQUENCE, &sd))]))
    }

    /// signed with a key of this program: its algorithm for certificates (key.cert_alg()), or
    /// `alg`; `random` for PSS salts and ECDSA's hedging (empty: deterministic ECDSA)
    pub fn sign(&self, key: &PrivateKey, alg: Option<SigAlg>, random: &[u8], unsigned: &[Vec<u8>]) -> Option<Vec<u8>> {
        let alg = alg.unwrap_or_else(|| key.cert_alg());
        let sig = key.sign(alg, &self.signed_attrs(), random)?;
        self.finish(alg, &sig, unsigned)
    }
}

// ---------------------------------------------------------------------- parsing

/// who signed: issuer and serial number, or the subject key identifier
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignerId {
    /// the issuer's Name (DER) and the serial number (INTEGER content)
    IssuerSerial(Vec<u8>, Vec<u8>),
    SubjectKeyId(Vec<u8>),
}

/// one attribute: its type (OID content) and values (DER elements)
pub type Attr = (Vec<u8>, Vec<Vec<u8>>);

/// which ESS attribute tied the signature to the certificate
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ess {
    /// none in the signed attributes
    None,
    /// signingCertificate (SHA-1 of the certificate)
    V1,
    /// signingCertificateV2
    V2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignerInfo {
    pub sid: SignerId,
    /// the digest algorithm's AlgorithmIdentifier content
    pub digest_alg: Vec<u8>,
    /// the signed attributes as a SET (what the signature is over), when there are any
    pub signed_der: Option<Vec<u8>>,
    pub signed: Vec<Attr>,
    /// the signature algorithm's AlgorithmIdentifier content
    pub sig_alg: Vec<u8>,
    pub signature: Vec<u8>,
    pub unsigned: Vec<Attr>,
}

/// a SignedData: the content's type and (when attached) the content, the certificates and
/// revocation data it carries, its signers
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedData {
    /// eContentType (OID content)
    pub content_type: Vec<u8>,
    pub econtent: Option<Vec<u8>>,
    /// the certificates (DER; other choices left out)
    pub certs: Vec<Vec<u8>>,
    /// CRLs and other revocation information (DER as it is)
    pub crls: Vec<Vec<u8>>,
    pub signers: Vec<SignerInfo>,
}

fn attrs_of(content: &[u8]) -> Option<Vec<Attr>> {
    let mut out = Vec::new();
    let mut d = Der::new(content);
    while !d.is_empty() {
        if out.len() >= MAX_ATTRS {
            return None;
        }
        let mut a = d.seq()?;
        let oid = a.read(der::OID)?.to_vec();
        let mut vals = Der::new(a.read(der::SET)?);
        let mut values = Vec::new();
        while !vals.is_empty() {
            if values.len() >= MAX_VALUES {
                return None;
            }
            let (_, _, whole) = vals.next()?;
            values.push(whole.to_vec());
        }
        if !a.is_empty() {
            return None;
        }
        out.push((oid, values));
    }
    Some(out)
}

fn signer_of(b: &[u8]) -> Option<SignerInfo> {
    let mut s = Der::new(b);
    let _version = s.u64()?;
    let sid = match s.peek_tag()? {
        der::SEQUENCE => {
            let mut ias = s.seq()?;
            let issuer = ias.read_raw(der::SEQUENCE)?.to_vec();
            let serial = ias.read(der::INTEGER)?.to_vec();
            if !ias.is_empty() {
                return None;
            }
            SignerId::IssuerSerial(issuer, serial)
        }
        0x80 => SignerId::SubjectKeyId(s.read(0x80)?.to_vec()),
        _ => return None,
    };
    let digest_alg = s.read(der::SEQUENCE)?.to_vec();
    let (signed_der, signed) = match s.optional(0xa0) {
        Some(c) => (Some(der::tlv(der::SET, c)), attrs_of(c)?),
        None => (None, Vec::new()),
    };
    let sig_alg = s.read(der::SEQUENCE)?.to_vec();
    let signature = s.read(der::OCTET_STRING)?.to_vec();
    let unsigned = match s.optional(0xa1) {
        Some(c) => attrs_of(c)?,
        None => Vec::new(),
    };
    s.is_empty().then_some(SignerInfo { sid, digest_alg, signed_der, signed, sig_alg, signature, unsigned })
}

impl SignedData {
    /// a ContentInfo with SignedData (DER or BER), the zero bytes after it taken
    pub fn parse(b: &[u8]) -> Option<SignedData> {
        let (d, used) = normalize(b)?;
        if b[used..].iter().any(|&x| x != 0) {
            return None;
        }
        SignedData::parse_der(&d)
    }

    fn parse_der(b: &[u8]) -> Option<SignedData> {
        let mut top = Der::new(b);
        let mut ci = top.seq()?;
        if !top.is_empty() || !crate::oid_is(ci.read(der::OID)?, OID_SIGNED_DATA) {
            return None;
        }
        let mut sd = Der::new(Der::new(ci.read(0xa0)?).read(der::SEQUENCE)?);
        let _version = sd.u64()?;
        let _digests = sd.read(der::SET)?;
        let mut encap = sd.seq()?;
        let content_type = encap.read(der::OID)?.to_vec();
        let econtent = match encap.optional(0xa0) {
            Some(c) => Some(Der::new(c).read(der::OCTET_STRING)?.to_vec()),
            None => None,
        };
        let mut certs = Vec::new();
        if let Some(c) = sd.optional(0xa0) {
            let mut d = Der::new(c);
            while !d.is_empty() {
                let (t, _, whole) = d.next()?;
                if t == der::SEQUENCE {
                    certs.push(whole.to_vec());
                }
                if certs.len() > MAX_CERTS {
                    return None;
                }
            }
        }
        let mut crls = Vec::new();
        if let Some(c) = sd.optional(0xa1) {
            let mut d = Der::new(c);
            while !d.is_empty() {
                let (_, _, whole) = d.next()?;
                crls.push(whole.to_vec());
                if crls.len() > MAX_CERTS {
                    return None;
                }
            }
        }
        let mut list = Der::new(sd.read(der::SET)?);
        let mut signers = Vec::new();
        while !list.is_empty() {
            if signers.len() >= MAX_SIGNERS {
                return None;
            }
            signers.push(signer_of(list.read(der::SEQUENCE)?)?);
        }
        sd.is_empty().then_some(SignedData { content_type, econtent, certs, crls, signers })
    }

    /// the certificates it carries, parsed (those that do not parse left out)
    pub fn certificates(&self) -> Vec<Cert> {
        self.certs.iter().filter_map(|c| Cert::parse(c)).collect()
    }
}

impl SignerInfo {
    /// whether `cert` is the signer's
    pub fn is_for(&self, cert: &Cert) -> bool {
        match &self.sid {
            SignerId::IssuerSerial(i, s) => *i == cert.issuer && *s == cert.serial,
            SignerId::SubjectKeyId(k) => !cert.ski.is_empty() && *k == cert.ski,
        }
    }

    /// the first value of a signed attribute
    pub fn attr(&self, oid: &[u64]) -> Option<&[u8]> {
        let want = der::oid_bytes(oid);
        self.signed.iter().find(|a| a.0 == want).and_then(|a| a.1.first()).map(Vec::as_slice)
    }

    /// the one value of a signed attribute that must be there once with one value (RFC 5652
    /// 5.3, 11): None when it is not, Err when it is there more than once or with more values
    fn single(&self, oid: &[u64]) -> Result<Option<&[u8]>, &'static str> {
        let want = der::oid_bytes(oid);
        let mut found = self.signed.iter().filter(|a| a.0 == want);
        let Some(first) = found.next() else { return Ok(None) };
        match (found.next(), first.1.as_slice()) {
            (None, [v]) => Ok(Some(v.as_slice())),
            _ => Err("a signed attribute more than once or with more than one value"),
        }
    }

    /// the first value of an unsigned attribute
    pub fn unsigned_attr(&self, oid: &[u64]) -> Option<&[u8]> {
        let want = der::oid_bytes(oid);
        self.unsigned.iter().find(|a| a.0 == want).and_then(|a| a.1.first()).map(Vec::as_slice)
    }

    /// the digest algorithm
    pub fn hash(&self) -> Result<HashAlg, &'static str> {
        digest_of(&self.digest_alg)
    }

    /// the signature algorithm
    pub fn alg(&self) -> Result<SigAlg, &'static str> {
        signer_alg(&self.sig_alg, self.hash()?)
    }

    /// the signingTime attribute
    pub fn signing_time(&self) -> Option<i64> {
        parse_any_time(self.attr(OID_SIGNING_TIME)?)
    }

    /// the time stamp token over the signature (signatureTimeStampToken), a ContentInfo
    pub fn timestamp_token(&self) -> Option<&[u8]> {
        self.unsigned_attr(OID_SIGNATURE_TIMESTAMP)
    }

    /// the signature checked with `cert`: with signed attributes, their contentType is
    /// `content_type` (OID arcs), their messageDigest `digest` (of the content, with hash()),
    /// an ESS attribute names `cert` (when there is one), and the signature is over them;
    /// without, the signature is over `data`, the content itself
    pub fn verify(&self, cert: &Cert, content_type: &[u64], digest: &[u8], data: Option<&[u8]>) -> Result<Ess, &'static str> {
        let hash = self.hash()?;
        let alg = self.alg()?;
        let Some(signed) = &self.signed_der else {
            let data = data.ok_or("no signed attributes and no content")?;
            if !crypto::ct_eq(&hash.digest(data), digest) {
                return Err("the digest of the content does not match");
            }
            return if cert.verify(alg, data, &self.signature) { Ok(Ess::None) } else { Err("the signature does not verify") };
        };
        let ct = self.single(OID_CONTENT_TYPE)?.ok_or("no contentType attribute")?;
        if Der::new(ct).read(der::OID) != Some(der::oid_bytes(content_type).as_slice()) {
            return Err("the contentType attribute does not match");
        }
        let md = self.single(OID_MESSAGE_DIGEST)?.ok_or("no messageDigest attribute")?;
        let md = Der::new(md).read(der::OCTET_STRING).ok_or("a damaged messageDigest attribute")?;
        if !crypto::ct_eq(md, digest) {
            return Err("the digest of the content does not match");
        }
        let ess = self.ess(cert)?;
        if !cert.verify(alg, signed, &self.signature) {
            return Err("the signature does not verify");
        }
        Ok(ess)
    }

    /// the ESS attributes' verdict on `cert`: the first certificate each names is this one
    /// (both checked when both are there, RFC 5035 5.4; each once with one value)
    fn ess(&self, cert: &Cert) -> Result<Ess, &'static str> {
        let serial_ok = |rest: &mut Der| -> Result<(), &'static str> {
            // issuerSerial: GeneralNames, serialNumber; the serial must match where it is given
            if let Some(is) = rest.optional(der::SEQUENCE) {
                let mut is = Der::new(is);
                let _names = is.read(der::SEQUENCE).ok_or("a damaged ESS attribute")?;
                let serial = is.read(der::INTEGER).ok_or("a damaged ESS attribute")?;
                if serial != cert.serial.as_slice() {
                    return Err("the ESS attribute names another certificate");
                }
            }
            Ok(())
        };
        let mut found = Ess::None;
        if let Some(v) = self.single(OID_SIGNING_CERT_V2)? {
            let mut sc = Der::new(v);
            let mut certs = sc.seq().and_then(|mut s| s.seq()).ok_or("a damaged ESS attribute")?;
            let mut id = certs.seq().ok_or("a damaged ESS attribute")?;
            let h = match id.peek_tag() {
                Some(der::SEQUENCE) => digest_of(id.read(der::SEQUENCE).ok_or("a damaged ESS attribute")?)?,
                _ => HashAlg::Sha256,
            };
            let hash = id.read(der::OCTET_STRING).ok_or("a damaged ESS attribute")?;
            if !crypto::ct_eq(hash, &h.digest(&cert.der)) {
                return Err("the ESS attribute names another certificate");
            }
            serial_ok(&mut id)?;
            found = Ess::V2;
        }
        if let Some(v) = self.single(OID_SIGNING_CERT)? {
            let mut sc = Der::new(v);
            let mut certs = sc.seq().and_then(|mut s| s.seq()).ok_or("a damaged ESS attribute")?;
            let mut id = certs.seq().ok_or("a damaged ESS attribute")?;
            let hash = id.read(der::OCTET_STRING).ok_or("a damaged ESS attribute")?;
            if !crypto::ct_eq(hash, &crypto::sha1(&cert.der)) {
                return Err("the ESS attribute names another certificate");
            }
            serial_ok(&mut id)?;
            if found == Ess::None {
                found = Ess::V1;
            }
        }
        Ok(found)
    }
}

/// Adobe's revocationInfoArchival value: (CRLs, OCSP responses), each DER
pub fn revocation_info_archival(v: &[u8]) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let mut crls = Vec::new();
    let mut ocsps = Vec::new();
    let Some(mut d) = Der::new(v).seq() else { return (crls, ocsps) };
    while let Some((t, c, _)) = d.next() {
        let list = match t {
            0xa0 => &mut crls,
            0xa1 => &mut ocsps,
            _ => continue,
        };
        if let Some(mut items) = Der::new(c).seq() {
            while let Some((_, _, whole)) = items.next() {
                if list.len() < MAX_CERTS {
                    list.push(whole.to_vec());
                }
            }
        }
    }
    (crls, ocsps)
}

// ---------------------------------------------------------------------- time stamps

/// whether an INTEGER's content is DER: not empty, no first byte that the next makes needless
/// (0x00 before a byte below 0x80, 0xff before one from 0x80)
fn int_minimal(c: &[u8]) -> bool {
    match c {
        [] => false,
        [0, b, ..] => b & 0x80 != 0,
        [0xff, b, ..] => b & 0x80 == 0,
        _ => true,
    }
}

/// a TimeStampReq (RFC 3161 2.4.1) for data of this digest; `nonce` (big-endian bytes) and
/// `cert_req` (the TSA puts its certificate into the token); None for a digest it cannot name
pub fn timestamp_request(hash: HashAlg, digest: &[u8], nonce: Option<&[u8]>, cert_req: bool) -> Option<Vec<u8>> {
    let mut b = Vec::new();
    b.extend_from_slice(&der::small_int(1));
    b.extend_from_slice(&der::seq(&[&digest_alg_id(hash)?, &der::octets(digest)]));
    if let Some(n) = nonce {
        b.extend_from_slice(&der::int_u(n));
    }
    if cert_req {
        b.extend_from_slice(&der::boolean(true));
    }
    Some(der::tlv(der::SEQUENCE, &b))
}

/// a TimeStampResp: the status (0 granted, 1 granted with modifications, 2 rejection, 3
/// waiting, 4 and 5 revocation), its text, and the token (a ContentInfo)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeStampResp {
    pub status: u64,
    pub text: Option<String>,
    pub token: Option<Vec<u8>>,
}

impl TimeStampResp {
    pub fn parse(b: &[u8]) -> Option<TimeStampResp> {
        let (d, used) = normalize(b)?;
        if used != b.len() {
            return None;
        }
        let mut top = Der::new(&d);
        let mut r = top.seq()?;
        let mut si = r.seq()?;
        let status = si.u64()?;
        let text = si.optional(der::SEQUENCE).and_then(|t| Der::new(t).read(der::UTF8)).map(|s| String::from_utf8_lossy(s).into_owned());
        let token = if r.is_empty() { None } else { Some(r.read_raw(der::SEQUENCE)?.to_vec()) };
        (r.is_empty() && top.is_empty()).then_some(TimeStampResp { status, text, token })
    }

    pub fn granted(&self) -> bool {
        self.status <= 1 && self.token.is_some()
    }
}

/// what a time stamp says (TSTInfo, RFC 3161 2.4.2)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TstInfo {
    /// the policy (OID content)
    pub policy: Vec<u8>,
    /// the imprint: of what data (its digest and the hash)
    pub hash: HashAlg,
    pub imprint: Vec<u8>,
    pub serial: Vec<u8>,
    /// Unix seconds (fractions dropped)
    pub gen_time: i64,
    /// the accuracy in milliseconds (microseconds rounded up: never less than it says)
    pub accuracy_ms: Option<u64>,
    pub nonce: Option<Vec<u8>>,
}

impl TstInfo {
    pub fn parse(b: &[u8]) -> Option<TstInfo> {
        let mut top = Der::new(b);
        let mut t = top.seq()?;
        if t.u64()? != 1 {
            return None;
        }
        let policy = t.read(der::OID)?.to_vec();
        let mut mi = t.seq()?;
        let hash = digest_of(mi.read(der::SEQUENCE)?).ok()?;
        let imprint = mi.read(der::OCTET_STRING)?.to_vec();
        let serial = t.read(der::INTEGER)?.to_vec();
        let gen_time = parse_gen_time(t.read(der::GEN_TIME)?)?;
        let mut accuracy_ms = None;
        if let Some(a) = t.optional(der::SEQUENCE) {
            let mut a = Der::new(a);
            let mut ms = 0u64;
            if a.peek_tag() == Some(der::INTEGER) {
                ms = a.u64()?.saturating_mul(1000);
            }
            let number = |m: &[u8]| m.iter().fold(0u64, |x, &y| x.saturating_mul(256).saturating_add(y as u64));
            if let Some(m) = a.optional(0x80) {
                ms = ms.saturating_add(number(m));
            }
            if let Some(us) = a.optional(0x81) {
                ms = ms.saturating_add(number(us).div_ceil(1000));
            }
            accuracy_ms = Some(ms);
        }
        if t.peek_tag() == Some(der::BOOLEAN) {
            t.bool()?;
        }
        let nonce = t.optional(der::INTEGER).map(<[u8]>::to_vec);
        Some(TstInfo { policy, hash, imprint, serial, gen_time, accuracy_ms, nonce })
    }
}

/// a time stamp checked: what it says, who signed it, and whether that TSA is trusted at the
/// time it names
#[derive(Clone, Debug)]
pub struct Verified {
    pub info: TstInfo,
    pub signer: Cert,
    /// verify_chain(.., Usage::TimeStamp) at the time stamp's time
    pub trust: Result<(), String>,
    /// the path it found (verify_path: the TSA, the CAs, the anchor); empty when not trusted
    pub path: Vec<Cert>,
}

/// a time stamp token (a ContentInfo) over data of this digest: a SignedData of a TSTInfo whose
/// imprint is `digest` with `hash`, signed by a certificate it carries or of `extra`, with an
/// ESS attribute naming it (RFC 3161 2.4.2); its chain to `anchors` at its time.  Err for a
/// token that is not one of this data; trust tells whether the TSA is one of the anchors'
pub fn verify_timestamp(token: &[u8], hash: HashAlg, digest: &[u8], extra: &[Cert], anchors: &[Cert]) -> Result<Verified, String> {
    let sd = SignedData::parse(token).ok_or("not a time stamp token")?;
    if sd.content_type != der::oid_bytes(OID_TST_INFO) {
        return Err(String::from("not a time stamp token (no TSTInfo)"));
    }
    let econtent = sd.econtent.as_deref().ok_or("a time stamp token without its TSTInfo")?;
    let info = TstInfo::parse(econtent).ok_or("a damaged TSTInfo")?;
    if info.hash != hash || !crypto::ct_eq(&info.imprint, digest) {
        return Err(String::from("the time stamp is of other data"));
    }
    let [si] = sd.signers.as_slice() else { return Err(String::from("a time stamp token of more or less than one signer")) };
    let mut certs = sd.certificates();
    certs.extend(extra.iter().cloned());
    let signer = certs.iter().find(|c| si.is_for(c)).cloned().ok_or("the time stamp's signer is not known")?;
    let h = si.hash()?;
    let ess = si.verify(&signer, OID_TST_INFO, &h.digest(econtent), Some(econtent))?;
    if ess == Ess::None {
        return Err(String::from("a time stamp without an ESS signing certificate"));
    }
    let mut chain = vec![signer.clone()];
    chain.extend(certs.into_iter().filter(|c| c.der != signer.der));
    let (trust, path) = match verify_path(&chain, anchors, info.gen_time, None, Usage::TimeStamp) {
        Ok(p) => (Ok(()), p),
        Err(e) => (Err(e), Vec::new()),
    };
    Ok(Verified { info, signer, trust, path })
}

/// a private time-stamping authority: what its tokens say
#[derive(Clone, Debug)]
pub struct TimeStampBuilder {
    /// the policy (2.999.1, the arc of examples, unless set)
    pub policy: Vec<u64>,
    /// the serial number of the next token (big-endian)
    pub serial: Vec<u8>,
    pub gen_time: i64,
    /// the accuracy in seconds
    pub accuracy_s: Option<u64>,
}

impl TimeStampBuilder {
    pub fn new(now: i64, serial: u64) -> TimeStampBuilder {
        TimeStampBuilder { policy: OID_EXAMPLE_POLICY.to_vec(), serial: serial.to_be_bytes().to_vec(), gen_time: now, accuracy_s: Some(1) }
    }

    /// the TSTInfo of an imprint; `nonce` big-endian, unsigned (None for a digest it cannot
    /// name)
    pub fn tst_info(&self, hash: HashAlg, imprint: &[u8], nonce: Option<&[u8]>) -> Option<Vec<u8>> {
        self.tst_info_der(hash, imprint, nonce.map(der::int_u).as_deref())
    }

    /// tst_info with the nonce as an INTEGER element (a request's, its sign kept)
    fn tst_info_der(&self, hash: HashAlg, imprint: &[u8], nonce: Option<&[u8]>) -> Option<Vec<u8>> {
        let mut b = Vec::new();
        b.extend_from_slice(&der::small_int(1));
        b.extend_from_slice(&der::oid(&self.policy));
        b.extend_from_slice(&der::seq(&[&digest_alg_id(hash)?, &der::octets(imprint)]));
        b.extend_from_slice(&der::int_u(&self.serial));
        b.extend_from_slice(&gen_time(self.gen_time));
        if let Some(a) = self.accuracy_s {
            b.extend_from_slice(&der::seq(&[&der::small_int(a)]));
        }
        if let Some(n) = nonce {
            b.extend_from_slice(n);
        }
        Some(der::tlv(der::SEQUENCE, &b))
    }

    /// a token over an imprint, signed by `tsa` (its certificate and `chain` in it) with `key`;
    /// `nonce` big-endian, unsigned
    pub fn token(&self, hash: HashAlg, imprint: &[u8], nonce: Option<&[u8]>, tsa: &Cert, chain: &[Cert], key: &PrivateKey, random: &[u8]) -> Option<Vec<u8>> {
        self.token_with(hash, imprint, nonce.map(der::int_u).as_deref(), Some((tsa, chain)), tsa, key, random)
    }

    /// a token; `nonce` an INTEGER element; `certs`: the TSA's certificate and chain to put
    /// in, None: none
    #[allow(clippy::too_many_arguments)]
    fn token_with(&self, hash: HashAlg, imprint: &[u8], nonce: Option<&[u8]>, certs: Option<(&Cert, &[Cert])>, tsa: &Cert, key: &PrivateKey, random: &[u8]) -> Option<Vec<u8>> {
        let alg = key.cert_alg();
        let h = match alg {
            SigAlg::Ed25519 => HashAlg::Sha512,
            SigAlg::RsaPkcs1(h) | SigAlg::RsaPss(h, _) | SigAlg::Ecdsa(h) => h,
            _ => return None,
        };
        let mut b = SignedDataBuilder::attached(h, OID_TST_INFO, &self.tst_info_der(hash, imprint, nonce)?, tsa);
        match certs {
            Some((_, chain)) => b.certs.extend(chain.iter().map(|c| c.der.clone())),
            None => b.certs.clear(),
        }
        b.sign(key, Some(alg), random, &[])
    }

    /// the answer to a TimeStampReq (RFC 3161 2.4): granted with a token, its certificates in
    /// it when certReq asks for them; or a rejection with its failInfo: badRequest for one it
    /// cannot read, badAlg for a digest it does not take, unacceptedPolicy for a reqPolicy other
    /// than its own, unacceptedExtension for any extension (it knows none)
    pub fn respond(&self, req: &[u8], tsa: &Cert, chain: &[Cert], key: &PrivateKey, random: &[u8]) -> Vec<u8> {
        const BAD_ALG: usize = 0;
        const BAD_REQUEST: usize = 2;
        const UNACCEPTED_POLICY: usize = 15;
        const UNACCEPTED_EXTENSION: usize = 16;
        const SYSTEM_FAILURE: usize = 25;
        let reject = |text: &str, bit: usize| {
            // PKIFailureInfo: a named BIT STRING, as short as its last bit set
            let mut bits = vec![0u8; bit / 8 + 1];
            bits[bit / 8] = 0x80 >> (bit % 8);
            let mut bs = vec![(7 - bit % 8) as u8];
            bs.extend_from_slice(&bits);
            der::seq(&[&der::seq(&[&der::small_int(2), &der::seq(&[&der::utf8(text)]), &der::tlv(der::BIT_STRING, &bs)])])
        };
        struct Req {
            hash: Result<HashAlg, &'static str>,
            imprint: Vec<u8>,
            policy: Option<Vec<u8>>,
            nonce: Option<Vec<u8>>,
            cert_req: bool,
            extensions: bool,
        }
        let parsed = (|| -> Option<Req> {
            let mut top = Der::new(req);
            let mut r = top.seq()?;
            if !top.is_empty() || r.u64()? != 1 {
                return None;
            }
            let mut mi = r.seq()?;
            let hash = digest_of(mi.read(der::SEQUENCE)?);
            let imprint = mi.read(der::OCTET_STRING)?.to_vec();
            if !mi.is_empty() {
                return None;
            }
            let policy = r.optional(der::OID).map(<[u8]>::to_vec);
            let nonce = r.optional(der::INTEGER).map(<[u8]>::to_vec);
            let cert_req = if r.peek_tag() == Some(der::BOOLEAN) { r.bool()? } else { false };
            let extensions = r.optional(0xa0).is_some();
            r.is_empty().then_some(Req { hash, imprint, policy, nonce, cert_req, extensions })
        })();
        let Some(q) = parsed else { return reject("bad request", BAD_REQUEST) };
        let Ok(hash) = q.hash else { return reject("a digest algorithm not taken", BAD_ALG) };
        if q.imprint.len() != hash.len() {
            return reject("bad request", BAD_REQUEST);
        }
        if q.policy.as_ref().is_some_and(|p| *p != der::oid_bytes(&self.policy)) {
            return reject("a policy not taken", UNACCEPTED_POLICY);
        }
        if q.extensions {
            return reject("an extension not taken", UNACCEPTED_EXTENSION);
        }
        // a nonce that is no DER INTEGER (no content, a needless first byte) would make a token
        // a reader cannot read
        if q.nonce.as_deref().is_some_and(|n| !int_minimal(n)) {
            return reject("bad request", BAD_REQUEST);
        }
        // the nonce as it came: the same INTEGER, its sign too (RFC 3161 2.4.2)
        let nonce = q.nonce.map(|n| der::tlv(der::INTEGER, &n));
        let certs = q.cert_req.then_some((tsa, chain));
        match self.token_with(hash, &q.imprint, nonce.as_deref(), certs, tsa, key, random) {
            Some(t) => der::seq(&[&der::seq(&[&der::small_int(0)]), &t]),
            None => reject("no token", SYSTEM_FAILURE),
        }
    }
}

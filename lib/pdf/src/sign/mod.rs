// pdf::sign -- signing PDF documents (ISO 32000-2, 12.8; PAdES, ETSI EN 319 142-1) in an
// incremental update, and checking their signatures (verify.rs, diff.rs)
//
//   let signer = KeySigner::from_pkcs12(&p12, "password")?;      // or KeySigner::new(key, cert, chain)
//   let doc = read::Document::open(bytes)?;
//   let up = edit::Update::new(&doc);                           // set_field etc. first, if any
//   let signed = up.sign(&signer, &SignOptions { field: "Signature1", reason: Some("approved"),
//                        timestamp: Some(&tsa), ..SignOptions::default() })?;
//   // B-LT and B-LTA, in a later update:
//   let signed = read::Document::open(signed)?;
//   let mut up = edit::Update::new(&signed);
//   up.add_dss(&Dss { certs, ocsps, crls })?;
//   let archived = up.timestamp(&tsa, &TimestampOptions::default())?;
//
//   Signer         certs, alg, sign: a key here (KeySigner), a smartcard, an HSM, a service
//   SignOptions    field (an empty signature field, or a new one), visible (page, rect, text),
//                  reason, location, contact, name, time, hash (None: the signer's algorithm's),
//                  format (Pades: ETSI.CAdES.detached, Pkcs7: adbe.pkcs7.detached), certify
//                  (DocMDP), lock (FieldMDP), timestamp (a function that sends a TimeStampReq to
//                  a TSA and gives its TimeStampResp), reserve
//   Update::prepare(opts, certs) -> Prepared: digest(), to_sign(), finish(signature, alg, token),
//                  finish_cms(cms): signing in two steps (a remote signer, a smartcard later)
//   Update::add_dss(Dss), Update::timestamp(tsa, opts)  the document security store and a
//                  document time stamp (ETSI.RFC3161)
//   dss_needs(&doc) -> Needs { certs, pairs }   what the signatures need for B-LT
//
// The signature dictionary is written last in the update with a /ByteRange of fixed width and a
// /Contents of `reserve` zero bytes (in hex); the ranges then cover the whole file but that hex
// string, their digest is signed in a CMS SignedData (x509::cms: contentType, messageDigest,
// signingCertificateV2; signingTime only in the Pkcs7 format, PAdES has /M), and the CMS goes
// into /Contents.  A time stamp is over the signature's value (signatureTimeStampToken).  A
// certification (DocMDP: Mdp::NoChanges, FormFill, Annotate) must be the first signature and
// goes into the catalog's /Perms; a FieldMDP lock goes into the field's /Lock and the signature's
// /Reference.  In an encrypted file the signature's strings are encrypted, its /Contents not.
// PAdES in a file below PDF 2.0 adds the ESIC extension (level 1) to the catalog.

mod diff;
mod verify;

pub use verify::{verify, Change, Report, Revocation, SigKind, SignatureCheck, Status, Timestamp, Trust, CLOCK_SKEW};
/// the hash, certificate, key and algorithm types the options name (crypto, x509)
pub use crypto::HashAlg;
pub use x509::{Cert, PrivateKey, SigAlg};

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use x509::cms::{self, SignedDataBuilder, TimeStampResp};

use crate::edit::form::SigLook;
use crate::edit::{Slot, Update, MAX_RESERVE};
use crate::read::{Dict, Document, Error, Object};

/// what signs: the certificates (the signer's first, then the chain to put into the signature),
/// the algorithm, and the signature over the DER it is given (the signed attributes)
pub trait Signer {
    fn certs(&self) -> &[Cert];
    fn alg(&self) -> SigAlg;
    /// None when it could not sign
    fn sign(&self, data: &[u8]) -> Option<Vec<u8>>;
}

/// a private key of this program as a Signer
pub struct KeySigner {
    key: PrivateKey,
    certs: Vec<Cert>,
    alg: SigAlg,
    seed: Option<[u8; 32]>,
}

impl KeySigner {
    /// the key, its certificate and the chain above it; Error::Invalid when the certificate is
    /// not of the key
    pub fn new(key: PrivateKey, cert: Cert, chain: Vec<Cert>) -> Result<KeySigner, Error> {
        if key.public_key() != cert.key {
            return Err(Error::Invalid("the certificate is not of the key"));
        }
        let alg = key.cert_alg();
        let mut certs = vec![cert];
        certs.extend(chain);
        Ok(KeySigner { key, certs, alg, seed: None })
    }

    /// the key and certificates of a PKCS #12 file (x509::pkcs12); the error says why not.  A
    /// file without a MAC is refused: its certificates are not protected (x509::pkcs12::parse
    /// and KeySigner::new take it, for whoever has checked them otherwise)
    pub fn from_pkcs12(bytes: &[u8], password: &str) -> Result<KeySigner, String> {
        let p = x509::pkcs12::parse(bytes, password)?;
        if !p.authenticated {
            return Err(String::from("a PKCS #12 file without a MAC: its certificates are not protected (pkcs12::parse and KeySigner::new take it)"));
        }
        KeySigner::new(p.key, p.cert, p.chain).map_err(|e| format!("{e}"))
    }

    /// another algorithm the key makes (RSA-PSS, ECDSA with another hash)
    pub fn with_alg(mut self, alg: SigAlg) -> KeySigner {
        self.alg = alg;
        self
    }

    /// the random bytes of RSA-PSS's salt and ECDSA's hedging from this seed and the data (the
    /// same signature each time); without one the system's random numbers (in the browser,
    /// which has none: deterministic ECDSA, no PSS)
    pub fn with_seed(mut self, seed: [u8; 32]) -> KeySigner {
        self.seed = Some(seed);
        self
    }
}

impl Signer for KeySigner {
    fn certs(&self) -> &[Cert] {
        &self.certs
    }

    fn alg(&self) -> SigAlg {
        self.alg
    }

    fn sign(&self, data: &[u8]) -> Option<Vec<u8>> {
        let random: Vec<u8> = match self.seed {
            Some(s) => {
                let mut h = crypto::Sha512::new();
                h.update(&s);
                h.update(data);
                h.finalize().to_vec()
            }
            None => system_random(),
        };
        self.key.sign(self.alg, data, &random)
    }
}

#[cfg(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android"))]
fn system_random() -> Vec<u8> {
    plat::random_bytes::<64>().to_vec()
}

#[cfg(not(any(windows, target_os = "linux", target_vendor = "apple", target_os = "android")))]
fn system_random() -> Vec<u8> {
    Vec::new()
}

/// the format of the signature
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// ETSI.CAdES.detached (PAdES): an ESS signing certificate, no signingTime
    #[default]
    Pades,
    /// adbe.pkcs7.detached: for readers older than PDF 2.0's, with signingTime
    Pkcs7,
}

/// what a certification allows after it (DocMDP /P)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mdp {
    NoChanges = 1,
    /// filling in forms, instantiating templates, signing
    FormFill = 2,
    /// and annotations
    Annotate = 3,
}

/// which fields a signature locks (FieldMDP); a name stands for that field and the fields below
/// it (verify reads "grp" as "grp" and "grp.kid")
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock<'a> {
    All,
    Include(&'a [&'a str]),
    Exclude(&'a [&'a str]),
}

/// the widget of a new signature field that shows: page (from 0), rectangle in the page's space,
/// its text (None: who signed, when, the reason)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visible<'a> {
    pub page: usize,
    pub rect: [f64; 4],
    pub text: Option<&'a str>,
}

/// a time-stamping authority: gets a TimeStampReq (DER) and gives its TimeStampResp (DER), e.g.
/// posted over HTTP as application/timestamp-query (netio::http)
pub type Tsa<'a> = &'a dyn Fn(&[u8]) -> Result<Vec<u8>, String>;

/// how a document is signed
#[derive(Clone, Copy)]
pub struct SignOptions<'a> {
    /// the signature field: an empty one of this full name, or a new one at the top of the form
    /// (a name without a period; else Error::Invalid)
    pub field: &'a str,
    /// a new field's widget that shows (None: one of no size on the first page)
    pub visible: Option<Visible<'a>>,
    pub reason: Option<&'a str>,
    pub location: Option<&'a str>,
    pub contact: Option<&'a str>,
    /// /Name (None: the certificate's common name)
    pub name: Option<&'a str>,
    /// Unix seconds (None: now)
    pub time: Option<i64>,
    /// the digest: SHA-256, SHA-384 or SHA-512 (another is Error::Invalid); None: the signer's
    /// algorithm's (sign), else that of the certificate's key (prepare: SHA-384 for P-384,
    /// SHA-256 otherwise).  One named must be the digest of the signer's algorithm (ECDSA with
    /// SHA-256 and Some(Sha384): sign is Error::Invalid without calling the signer).  With an
    /// Ed25519 key always SHA-512, as RFC 8419 wants (one named is not used)
    pub hash: Option<HashAlg>,
    pub format: Format,
    pub certify: Option<Mdp>,
    pub lock: Option<Lock<'a>>,
    pub timestamp: Option<Tsa<'a>>,
    /// bytes kept for the CMS in /Contents (0: enough for the certificates and a time stamp; at
    /// most 64 MiB, more is Error::Limit)
    pub reserve: usize,
}

impl Default for SignOptions<'_> {
    fn default() -> Self {
        SignOptions { field: "Signature1", visible: None, reason: None, location: None, contact: None, name: None, time: None, hash: None, format: Format::Pades, certify: None, lock: None, timestamp: None, reserve: 0 }
    }
}

/// a document time stamp
#[derive(Clone, Copy)]
pub struct TimestampOptions<'a> {
    /// a new signature field of this name, at the top of the form (no period in it)
    pub field: &'a str,
    /// SHA-256, SHA-384 or SHA-512 (another is Error::Invalid)
    pub hash: HashAlg,
    /// bytes kept for the token (0: 16 KiB; at most 64 MiB)
    pub reserve: usize,
}

impl Default for TimestampOptions<'_> {
    fn default() -> Self {
        TimestampOptions { field: "DocTimeStamp1", hash: HashAlg::Sha256, reserve: 0 }
    }
}

/// the document security store's additions (DER): certificates, OCSP responses, CRLs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dss {
    pub certs: Vec<Vec<u8>>,
    pub ocsps: Vec<Vec<u8>>,
    pub crls: Vec<Vec<u8>>,
}

/// a signature prepared: the file with the placeholder, the digest of its byte ranges, the
/// signed attributes to sign
pub struct Prepared {
    bytes: Vec<u8>,
    slot: Slot,
    digest: Vec<u8>,
    builder: SignedDataBuilder,
}

impl Prepared {
    /// the digest of the byte ranges (of SignOptions::hash, or the one of the key)
    pub fn digest(&self) -> &[u8] {
        &self.digest
    }

    /// the DER the signer signs (the signed attributes)
    pub fn to_sign(&self) -> Vec<u8> {
        self.builder.signed_attrs()
    }

    /// the file signed: the signature over to_sign() with `alg`, a time stamp token of it
    pub fn finish(self, signature: &[u8], alg: SigAlg, token: Option<&[u8]>) -> Result<Vec<u8>, Error> {
        let unsigned: Vec<Vec<u8>> = token.map(cms::signature_timestamp).into_iter().collect();
        let der = self.builder.finish(alg, signature, &unsigned).ok_or(Error::Invalid("a signature algorithm a CMS cannot name, or one of another digest than the prepared one"))?;
        self.finish_cms(&der)
    }

    /// the file signed with a CMS (ContentInfo DER) made elsewhere
    pub fn finish_cms(mut self, der: &[u8]) -> Result<Vec<u8>, Error> {
        embed(&mut self.bytes, &self.slot, der)?;
        Ok(self.bytes)
    }
}

/// the hex of `der` into the placeholder of /Contents
fn embed(bytes: &mut [u8], slot: &Slot, der: &[u8]) -> Result<(), Error> {
    if 2 * der.len() > slot.contents_len - 2 {
        return Err(Error::Limit("a signature larger than the bytes reserved for it (SignOptions::reserve)"));
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let at = slot.contents_at + 1;
    for (i, &b) in der.iter().enumerate() {
        bytes[at + 2 * i] = HEX[(b >> 4) as usize];
        bytes[at + 2 * i + 1] = HEX[(b & 15) as usize];
    }
    Ok(())
}

/// the byte ranges (start, length) of a signature: all but the hex string of /Contents
fn ranges(slot: &Slot, total: usize) -> [(usize, usize); 2] {
    let b = slot.contents_at + slot.contents_len;
    [(0, slot.contents_at), (b, total - b)]
}

/// the digest of byte ranges: SHA-256, SHA-384 or SHA-512 (None for another, which a CMS here
/// does not name)
pub(crate) fn digest_ranges(h: HashAlg, bytes: &[u8], ranges: &[(usize, usize)]) -> Option<Vec<u8>> {
    Some(match h {
        HashAlg::Sha256 => {
            let mut x = crypto::Sha256::new();
            ranges.iter().for_each(|&(s, l)| x.update(&bytes[s..s + l]));
            x.finalize().to_vec()
        }
        HashAlg::Sha384 => {
            let mut x = crypto::Sha384::new();
            ranges.iter().for_each(|&(s, l)| x.update(&bytes[s..s + l]));
            x.finalize().to_vec()
        }
        HashAlg::Sha512 => {
            let mut x = crypto::Sha512::new();
            ranges.iter().for_each(|&(s, l)| x.update(&bytes[s..s + l]));
            x.finalize().to_vec()
        }
        _ => return None,
    })
}

/// a digest the byte ranges can be signed with
fn supported(h: HashAlg) -> Result<HashAlg, Error> {
    match h {
        HashAlg::Sha256 | HashAlg::Sha384 | HashAlg::Sha512 => Ok(h),
        _ => Err(Error::Invalid("a digest other than SHA-256, SHA-384 and SHA-512")),
    }
}

/// /ByteRange into its placeholder (four numbers, spaces after)
fn patch_ranges(bytes: &mut [u8], slot: &Slot) -> Result<[(usize, usize); 2], Error> {
    let r = ranges(slot, bytes.len());
    let text = format!("[{} {} {} {}]", r[0].0, r[0].1, r[1].0, r[1].1);
    if text.len() > slot.range_len {
        return Err(Error::Limit("a file too large for /ByteRange"));
    }
    let dst = &mut bytes[slot.range_at..slot.range_at + slot.range_len];
    dst.fill(b' ');
    dst[..text.len()].copy_from_slice(text.as_bytes());
    Ok(r)
}

/// now, Unix seconds
fn now() -> i64 {
    plat::unix_time_ns().div_euclid(1_000_000_000)
}

/// a PDF date in UTC: D:YYYYMMDDHHmmSSZ; Error::Invalid for a year that has not four digits
pub(crate) fn pdf_date(t: i64) -> Result<String, Error> {
    let days = t.div_euclid(86_400);
    let s = t.rem_euclid(86_400);
    // civil from days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    if !(0..=9999).contains(&y) {
        return Err(Error::Invalid("a time whose year a PDF date cannot write"));
    }
    Ok(format!("D:{y:04}{m:02}{d:02}{:02}{:02}{:02}Z", s / 3600, s / 60 % 60, s % 60))
}

fn text(s: &str) -> Object {
    crate::edit::form::text_obj(s)
}

fn names_array(list: &[&str]) -> Object {
    Object::Array(list.iter().map(|n| text(n)).collect())
}

/// a time stamp token over `data`'s digest from the TSA (its nonce answered, its imprint ours)
fn token_for(tsa: Tsa, hash: HashAlg, digest: &[u8]) -> Result<Vec<u8>, Error> {
    let mut seed = crypto::Sha256::new();
    seed.update(digest);
    seed.update(&plat::unix_time_ns().to_le_bytes());
    let nonce = seed.finalize()[..8].to_vec();
    let req = cms::timestamp_request(hash, digest, Some(&nonce), true).ok_or(Error::Invalid("a digest a time stamp request cannot name"))?;
    let resp = tsa(&req).map_err(|_| Error::Invalid("the time-stamping authority gave no answer"))?;
    let r = TimeStampResp::parse(&resp).ok_or(Error::Invalid("the time-stamping authority's answer is no TimeStampResp"))?;
    let token = r.token.filter(|_| r.status <= 1).ok_or(Error::Invalid("the time-stamping authority refused"))?;
    let v = cms::verify_timestamp(&token, hash, digest, &[], &[]).map_err(|_| Error::Invalid("a time stamp that is not of this signature"))?;
    // the INTEGER's content as the request has it (a zero byte before a top bit set: a positive
    // number), not its bytes without zeros: a negative nonce of the same bytes is another one
    let asked = x509::der::int_u(&nonce);
    if v.info.nonce.as_deref() != asked.get(2..) {
        return Err(Error::Invalid("a time stamp that does not answer the nonce"));
    }
    Ok(token)
}

/// a guess of the bytes a CMS needs: the certificates, a signature, a time stamp with its chain
fn estimate(certs: &[Cert], timestamp: bool) -> usize {
    let c: usize = certs.iter().map(|c| c.der.len()).sum();
    let n = 4096 + c + if timestamp { 12_288 } else { 0 };
    n.div_ceil(1024) * 1024
}

/// the signature dictionary's /Reference entry of a transform (DocMDP, FieldMDP)
/// a signature reference dictionary; `data`: the object the analysis is about (FieldMDP wants
/// the catalog, ISO 32000-1 Table 253)
fn sig_ref(method: &str, params: Dict, data: Option<crate::read::Ref>) -> Object {
    let mut d = Dict::new();
    d.insert("Type", Object::name("SigRef"));
    d.insert("TransformMethod", Object::name(method));
    if let Some(r) = data {
        d.insert("Data", Object::Ref(r));
    }
    let mut p = params;
    p.insert("Type", Object::name("TransformParams"));
    p.insert("V", Object::name("1.2"));
    d.insert("TransformParams", Object::Dict(p));
    Object::Dict(d)
}

fn lock_dict(lock: &Lock) -> Dict {
    let mut d = Dict::new();
    match lock {
        Lock::All => d.insert("Action", Object::name("All")),
        Lock::Include(f) => {
            d.insert("Action", Object::name("Include"));
            d.insert("Fields", names_array(f));
        }
        Lock::Exclude(f) => {
            d.insert("Action", Object::name("Exclude"));
            d.insert("Fields", names_array(f));
        }
    }
    d
}

/// what B-LT needs of the signatures and time stamps of a document: their certificates (the
/// signers', the chains in their CMS, the TSAs') and each that has its issuer among them
#[derive(Clone, Debug, Default)]
pub struct Needs {
    pub certs: Vec<Cert>,
    /// (certificate, its issuer): ask the issuer's OCSP responder about it (netio::ocsp)
    pub pairs: Vec<(Cert, Cert)>,
}

pub fn dss_needs(doc: &Document) -> Needs {
    let mut certs: Vec<Cert> = Vec::new();
    let add = |c: Cert, certs: &mut Vec<Cert>| {
        if !certs.iter().any(|x| x.der == c.der) {
            certs.push(c);
        }
    };
    for f in doc.fields() {
        let Some(s) = f.signature else { continue };
        let Some(sd) = cms::SignedData::parse(&s.contents) else { continue };
        for c in sd.certificates() {
            add(c, &mut certs);
        }
        for si in &sd.signers {
            if let Some(tsd) = si.timestamp_token().and_then(cms::SignedData::parse) {
                for c in tsd.certificates() {
                    add(c, &mut certs);
                }
            }
        }
    }
    let pairs = certs.iter().filter(|c| !c.self_signed()).filter_map(|c| certs.iter().find(|i| i.subject == c.issuer && c.signed_by(i)).map(|i| (c.clone(), i.clone()))).collect();
    Needs { certs, pairs }
}

impl Update<'_> {
    /// the document signed (see pdf::sign): the update's changes, a signature field and the
    /// signature, in one incremental update
    pub fn sign(self, signer: &dyn Signer, opts: &SignOptions) -> Result<Vec<u8>, Error> {
        // the digest of the signer's algorithm (ECDSA with SHA-384 for a P-384 key): the CMS
        // names one for both
        let alg = signer.alg();
        let of_alg = match alg {
            SigAlg::RsaPkcs1(h) | SigAlg::RsaPss(h, _) | SigAlg::Ecdsa(h) => Some(h),
            _ => None,
        };
        if let (Some(h), Some(a)) = (opts.hash, of_alg) {
            if h != a {
                return Err(Error::Invalid("SignOptions::hash is not the digest of the signer's algorithm"));
            }
        }
        let p = self.prepare(&SignOptions { hash: opts.hash.or(of_alg), ..*opts }, signer.certs())?;
        let sig = signer.sign(&p.to_sign()).ok_or(Error::Invalid("the signer made no signature"))?;
        let token = match opts.timestamp {
            Some(tsa) => Some(token_for(tsa, HashAlg::Sha256, &crypto::sha256(&sig))?),
            None => None,
        };
        p.finish(&sig, alg, token.as_deref())
    }

    /// the document with the signature's place kept (see pdf::sign); `certs`: the signer's
    /// certificate first, then those to put into the signature
    pub fn prepare(mut self, opts: &SignOptions, certs: &[Cert]) -> Result<Prepared, Error> {
        let signer = certs.first().ok_or(Error::Invalid("no signer's certificate"))?.clone();
        let doc = self.document();
        if opts.certify.is_some() && doc.fields().iter().any(|f| f.signature.is_some()) {
            return Err(Error::Invalid("a certification signature that is not the first signature"));
        }
        if opts.reserve > MAX_RESERVE {
            return Err(Error::Limit("more bytes kept for a signature than 64 MiB"));
        }
        // the digest, before anything is written: one the ranges can be signed with
        let hash = supported(match (&signer.key, opts.hash) {
            (x509::PubKey::Ed25519(_), _) => HashAlg::Sha512,
            (_, Some(h)) => h,
            (x509::PubKey::Ec { curve: crypto::ecdsa::Curve::P384, .. }, None) => HashAlg::Sha384,
            _ => HashAlg::Sha256,
        })?;
        let time = opts.time.unwrap_or_else(now);
        let date = pdf_date(time)?;
        let mut d = Dict::new();
        d.insert("Type", Object::name("Sig"));
        d.insert("Filter", Object::name("Adobe.PPKLite"));
        d.insert("SubFilter", Object::name(if opts.format == Format::Pades { "ETSI.CAdES.detached" } else { "adbe.pkcs7.detached" }));
        d.insert("M", text(&date));
        let cn = if signer.subject_cn.is_empty() { None } else { Some(signer.subject_cn.as_str()) };
        if let Some(n) = opts.name.or(cn) {
            d.insert("Name", text(n));
        }
        for (k, v) in [("Reason", opts.reason), ("Location", opts.location), ("ContactInfo", opts.contact)] {
            if let Some(v) = v {
                d.insert(k, text(v));
            }
        }
        let mut refs = Vec::new();
        if let Some(m) = opts.certify {
            let mut p = Dict::new();
            p.insert("P", Object::Int(m as i64));
            refs.push(sig_ref("DocMDP", p, None));
        }
        if let Some(l) = &opts.lock {
            let root = doc.trailer().get("Root").and_then(Object::as_ref).ok_or(Error::Damaged("no catalog to name"))?;
            refs.push(sig_ref("FieldMDP", lock_dict(l), Some(root)));
        }
        if !refs.is_empty() {
            d.insert("Reference", Object::Array(refs));
        }
        let look = opts.visible.map(|v| SigLook {
            page: v.page,
            rect: v.rect,
            text: match v.text {
                Some(t) => String::from(t),
                None => {
                    let mut s = format!("Digitally signed by {}\nDate: {}", opts.name.or(cn).unwrap_or("?"), &date[2..]);
                    if let Some(r) = opts.reason {
                        s.push_str(&format!("\nReason: {r}"));
                    }
                    s
                }
            },
        });
        let lock = opts.lock.as_ref().map(|l| {
            let mut d = lock_dict(l);
            d.insert("Type", Object::name("SigFieldLock"));
            d
        });
        let pades = opts.format == Format::Pades;
        let certify = opts.certify.is_some();
        let field = opts.field;
        let sig = self.transaction(|u| {
            let sig = u.add(Object::Dict(d))?;
            u.sig_field(field, sig, look.as_ref(), lock)?;
            let root = u.document().trailer().get("Root").and_then(Object::as_ref).ok_or(Error::Damaged("no catalog to change"))?;
            let mut cat = u.dict(&Object::Ref(root));
            let mut changed = false;
            if certify {
                let mut perms = u.dict(cat.get("Perms").unwrap_or(&Object::Null));
                perms.insert("DocMDP", Object::Ref(sig));
                cat.insert("Perms", Object::Dict(perms));
                changed = true;
            }
            if pades && u.document().version() < (2, 0) {
                let mut ext = u.dict(cat.get("Extensions").unwrap_or(&Object::Null));
                if !ext.contains("ESIC") {
                    let mut esic = Dict::new();
                    esic.insert("BaseVersion", Object::name("1.7"));
                    esic.insert("ExtensionLevel", Object::Int(1));
                    ext.insert("ESIC", Object::Dict(esic));
                    cat.insert("Extensions", Object::Dict(ext));
                    changed = true;
                }
            }
            if changed {
                u.set(root, Object::Dict(cat))?;
            }
            Ok(sig)
        })?;
        let reserve = if opts.reserve > 0 { opts.reserve } else { estimate(certs, opts.timestamp.is_some()) };
        self.sig = Some((sig, reserve));
        let (mut bytes, slot) = self.save_slot()?;
        let slot = slot.ok_or(Error::Invalid("the signature was not written"))?;
        let r = patch_ranges(&mut bytes, &slot)?;
        let digest = digest_ranges(hash, &bytes, &r).ok_or(Error::Invalid("a digest other than SHA-256, SHA-384 and SHA-512"))?;
        let mut builder = SignedDataBuilder::new(hash, &digest, &signer);
        builder.certs = certs.iter().map(|c| c.der.clone()).collect();
        if opts.format == Format::Pkcs7 {
            builder.signing_time = Some(time);
        }
        Ok(Prepared { bytes, slot, digest, builder })
    }

    /// the document security store gets these (catalog /DSS: /Certs, /OCSPs, /CRLs as streams;
    /// what it has already is not added again)
    pub fn add_dss(&mut self, dss: &Dss) -> Result<(), Error> {
        let root = self.document().trailer().get("Root").and_then(Object::as_ref).ok_or(Error::Damaged("no catalog to change"))?;
        self.transaction(|u| {
            let mut cat = u.dict(&Object::Ref(root));
            let mut store = u.dict(cat.get("DSS").unwrap_or(&Object::Null));
            for (key, items) in [("Certs", &dss.certs), ("OCSPs", &dss.ocsps), ("CRLs", &dss.crls)] {
                let mut list = match store.get(key).map(|o| u.resolve(o)) {
                    Some(Object::Array(a)) => a,
                    _ => Vec::new(),
                };
                // what the store has, this update's own streams too (add_dss twice before save)
                let have: Vec<[u8; 32]> = list.iter().filter_map(|o| o.as_ref()).filter_map(|r| u.stream_data(r)).map(|d| crypto::sha256(&d)).collect();
                let mut added = Vec::new();
                for item in items {
                    let h = crypto::sha256(item);
                    if have.contains(&h) || added.contains(&h) {
                        continue;
                    }
                    added.push(h);
                    list.push(Object::Ref(u.add_stream(Dict::new(), item)?));
                }
                if !list.is_empty() {
                    store.insert(key, Object::Array(list));
                }
            }
            store.insert("Type", Object::name("DSS"));
            cat.insert("DSS", Object::Dict(store));
            u.set(root, Object::Dict(cat))
        })
    }

    /// the document with a document time stamp (ETSI.RFC3161, PAdES B-LTA) in a new invisible
    /// field, over the update's changes too
    pub fn timestamp(mut self, tsa: Tsa, opts: &TimestampOptions) -> Result<Vec<u8>, Error> {
        if opts.reserve > MAX_RESERVE {
            return Err(Error::Limit("more bytes kept for a time stamp than 64 MiB"));
        }
        supported(opts.hash)?;
        let mut d = Dict::new();
        d.insert("Type", Object::name("DocTimeStamp"));
        d.insert("Filter", Object::name("Adobe.PPKLite"));
        d.insert("SubFilter", Object::name("ETSI.RFC3161"));
        let field = opts.field;
        let sig = self.transaction(|u| {
            let sig = u.add(Object::Dict(d))?;
            u.sig_field(field, sig, None, None)?;
            Ok(sig)
        })?;
        self.sig = Some((sig, if opts.reserve > 0 { opts.reserve } else { 16_384 }));
        let (mut bytes, slot) = self.save_slot()?;
        let slot = slot.ok_or(Error::Invalid("the time stamp was not written"))?;
        let r = patch_ranges(&mut bytes, &slot)?;
        let digest = digest_ranges(opts.hash, &bytes, &r).ok_or(Error::Invalid("a digest other than SHA-256, SHA-384 and SHA-512"))?;
        let token = token_for(tsa, opts.hash, &digest)?;
        embed(&mut bytes, &slot, &token)?;
        Ok(bytes)
    }
}

// rsign -- the check group of signatures (sign): documents signed by pdf::sign (PAdES and PKCS #7,
// P-256, P-384, RSA, RSA-PSS and Ed25519 keys, visible and invisible, into the writer's empty
// field and into new ones, encrypted files, two signatures, external signing in two steps, time
// stamps of a private TSA, the DSS with OCSP responses, document time stamps) and checked by
// sign::verify; certifications (DocMDP 1 to 3) and FieldMDP locks with the changes they allow and
// forbid; the attacks of Mladenov et al. 2019 (universal signature forgery, incremental saving,
// signature wrapping) and the shadow attacks of Mainka et al. 2021 (hide, replace, hide and
// replace); expired and revoked certificates, unknown roots; hostile signatures.  And --sign and
// --verify for tools/pdf_sign_check.py.
//
//   build/win/pdftest.exe --sign IN --out OUT --p12 FILE --p12-password PW [--password PW]
//       [--field NAME] [--format pades|pkcs7] [--certify 1|2|3] [--reason R] [--visible]
//       [--tsa-p12 FILE]                    IN signed (a private TSA of that PKCS #12 stamps it)
//   build/win/pdftest.exe --verify IN [--password PW] [--anchor CERT.der ...]
//                                          a line per signature: field, kind, status, changes
//   build/win/pdftest.exe --p12-make OUT --password PW    a PKCS #12 of a fresh key and a
//                                          self-signed certificate (pkcs12::build)
//   build/win/pdftest.exe --ts-reply REQ --out RESP --tsa-p12 FILE --p12-password PW [--serial N]
//                                          a TimeStampReq answered by a private TSA (its serial
//                                          number random unless given; --sign takes it too)

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crypto::ecdsa::Curve;
use crypto::ed25519::Keypair;
use pdf::edit::{FieldValue, Update};
use pdf::read::{Dict, Document, Object, Options, Ref};
use pdf::sign::{self, Change, Dss, Format, KeySigner, Lock, Mdp, Revocation, SigKind, SignOptions, Signer, Status, TimestampOptions, Trust, Visible};
use x509::cms::TimeStampBuilder;
use x509::ocsp::{ResponseBuilder, Status as OcspStatus};
use x509::{der, Cert, CertBuilder, PrivateKey, SigAlg};

use crate::T;

pub const GROUPS: &[(&str, fn(&mut T))] = &[("sign", sign_group)];

const NOW: i64 = 1_791_000_000;
const DOC_SIGNING: &[u64] = &[1, 3, 6, 1, 5, 5, 7, 3, 36];
const TIME_STAMPING: &[u64] = &[1, 3, 6, 1, 5, 5, 7, 3, 8];

fn rand(seed: u8) -> impl FnMut(&mut [u8]) {
    let mut st = 0x9e37_79b9_7f4a_7c15u64 ^ ((seed as u64) << 32) | 1;
    move |b: &mut [u8]| {
        for x in b.iter_mut() {
            st ^= st << 13;
            st ^= st >> 7;
            st ^= st << 17;
            *x = st as u8;
        }
    }
}

fn ec(seed: u8) -> PrivateKey {
    PrivateKey::generate_ecdsa(Curve::P256, &mut rand(seed))
}

fn eku(oid: &[u64], critical: bool) -> Vec<u8> {
    x509::extension(&[2, 5, 29, 37], critical, &der::seq(&[&der::oid(oid)]))
}

/// a certificate of `key` signed by `ca` (or itself), valid from..to
fn cert(k: &PrivateKey, cn: &str, serial: u8, ca: Option<(&Cert, &PrivateKey)>, is_ca: bool, extra: &[Vec<u8>], from: i64, to: i64) -> Cert {
    let b = CertBuilder { serial: [serial; 16], cn: String::from(cn), org: String::from("JFLib"), not_before: from, not_after: to, is_ca, spki: k.spki(), ..CertBuilder::default() };
    let (issuer, ik) = match ca {
        Some((c, ck)) => (Some(c), ck),
        None => (None, k),
    };
    b.sign_key(issuer, ik, extra).and_then(|d| Cert::parse(&d)).unwrap_or_default()
}

/// a private CA with a signer (the key of ec(2)) and a TSA
struct Pki {
    ca: Cert,
    ca_key: PrivateKey,
    signer: Cert,
    tsa: Cert,
    tsa_key: PrivateKey,
}

fn pki() -> Pki {
    let ca_key = ec(1);
    let ca = cert(&ca_key, "JFLib Sign Test CA", 1, None, true, &[], NOW - 86_400, NOW + 3650 * 86_400);
    let signer_key = ec(2);
    let signer = cert(&signer_key, "Jakob Prüfer", 2, Some((&ca, &ca_key)), false, &[eku(DOC_SIGNING, false)], NOW - 86_400, NOW + 365 * 86_400);
    let tsa_key = ec(3);
    let tsa = cert(&tsa_key, "JFLib Test TSA", 3, Some((&ca, &ca_key)), false, &[eku(TIME_STAMPING, true)], NOW - 86_400, NOW + 3650 * 86_400);
    Pki { ca, ca_key, signer, tsa, tsa_key }
}

impl Pki {
    /// the signer, its key made again from its seed
    fn key_signer(&self) -> Result<KeySigner, String> {
        KeySigner::new(ec(2), self.signer.clone(), vec![self.ca.clone()]).map(|s| s.with_seed([5; 32])).map_err(|e| format!("{e}"))
    }

    /// a TSA answering at `at`
    fn tsa_at(&self, at: i64) -> impl Fn(&[u8]) -> Result<Vec<u8>, String> + '_ {
        move |req: &[u8]| Ok(TimeStampBuilder::new(at, 7).respond(req, &self.tsa, &[self.ca.clone()], &self.tsa_key, &[]))
    }

    fn trust(&self) -> [Cert; 1] {
        [self.ca.clone()]
    }
}

fn open(b: &[u8]) -> Result<Document, String> {
    Document::open(b.to_vec()).map_err(|e| format!("{e}"))
}

fn check_at(doc: &Document, p: &Pki, now: i64) -> sign::Report {
    let anchors = p.trust();
    sign::verify(doc, &Trust { anchors: &anchors, now: Some(now), ..Trust::default() })
}

fn opts<'a>(field: &'a str) -> SignOptions<'a> {
    SignOptions { field, time: Some(NOW), ..SignOptions::default() }
}

fn sign_bytes(data: &[u8], signer: &dyn Signer, o: &SignOptions, edit: impl FnOnce(&mut Update) -> Result<(), pdf::read::Error>) -> Result<Vec<u8>, String> {
    let doc = open(data)?;
    let mut up = Update::new(&doc);
    edit(&mut up).map_err(|e| format!("{e}"))?;
    up.sign(signer, o).map_err(|e| format!("{e}"))
}

fn update(data: &[u8], f: impl FnOnce(&mut Update) -> Result<(), pdf::read::Error>) -> Result<Vec<u8>, String> {
    let doc = open(data)?;
    let mut up = Update::new(&doc);
    f(&mut up).map_err(|e| format!("{e}"))?;
    up.save().map_err(|e| format!("{e}"))
}

fn valid(s: &sign::SignatureCheck) -> bool {
    s.status == Status::Valid
}

/// the verdict in a word: a check that wants Invalid does not take Unknown for it
fn verdict(s: &sign::SignatureCheck) -> &'static str {
    match s.status {
        Status::Valid => "valid",
        Status::Invalid(_) => "invalid",
        Status::Unknown(_) => "unknown",
    }
}

/// the sample document (three pages)
fn sample() -> Result<Vec<u8>, String> {
    crate::sample::build().map_err(|e| format!("{e:?}"))
}

fn sign_group(t: &mut T) {
    let p = pki();
    let Some(form) = t.ok("the writer's form", crate::rform::writer_form_doc(None).and_then(|d| d.write().map_err(|e| format!("{e:?}")))) else { return };
    basics(t, &p, &form);
    keys(t, &p);
    timestamps(t, &p, &form);
    certify(t, &p, &form);
    attacks(t, &p, &form);
    long_term(t, &p, &form);
    hostile(t, &p, &form);
    review(t, &p, &form);
}

fn basics(t: &mut T, p: &Pki, form: &[u8]) {
    let Some(s) = t.ok("basics: the signer", p.key_signer()) else { return };
    // into the writer's empty field "sig", visible
    let o = SignOptions { reason: Some("Freigabe"), location: Some("Wien"), visible: None, ..opts("sig") };
    let Some(signed) = t.ok("basics: signed into the empty field", sign_bytes(form, &s, &o, |_| Ok(()))) else { return };
    t.check("basics: the file before is a prefix", signed.starts_with(form));
    let Some(doc) = t.ok("basics: opens", open(&signed)) else { return };
    let r = check_at(&doc, p, NOW + 3600);
    t.eq("basics: one signature", r.signatures.len(), 1);
    if let Some(s0) = r.signatures.first() {
        t.check(&format!("basics: valid ({:?})", s0.status), valid(s0));
        t.eq("basics: the field", s0.field.as_str(), "sig");
        t.eq("basics: an approval", s0.kind, SigKind::Approval);
        t.eq("basics: PAdES", s0.sub_filter.as_str(), "ETSI.CAdES.detached");
        t.check("basics: the whole file", s0.covers_file && s0.changes.is_empty());
        t.eq("basics: the signer", s0.signer.as_ref().map(|c| c.subject_cn.clone()), Some(String::from("Jakob Prüfer")));
        t.eq("basics: the revision", (s0.revision, s0.revisions), (2, 2));
    }
    let f = doc.fields().into_iter().find(|f| f.name == "sig").and_then(|f| f.signature);
    t.check("basics: the reason read back", f.as_ref().is_some_and(|g| g.reason.as_deref() == Some("Freigabe") && g.location.as_deref() == Some("Wien")));
    // no anchor: unknown; another time: still valid (no time stamp: the chain at now)
    let none = sign::verify(&doc, &Trust { now: Some(NOW + 3600), ..Trust::default() });
    t.check("basics: without the root unknown", none.signatures.first().is_some_and(|s| matches!(s.status, Status::Unknown(_))));
    // a new invisible field in the sample, PKCS #7
    if let Some(sample) = t.ok("basics: the sample", sample()) {
        let o = SignOptions { format: Format::Pkcs7, ..opts("Unterschrift") };
        if let Some(b) = t.ok("basics: the sample signed (PKCS #7)", sign_bytes(&sample, &s, &o, |_| Ok(()))) {
            let r = open(&b).map(|d| check_at(&d, p, NOW + 60));
            t.check("basics: PKCS #7 valid", r.as_ref().is_ok_and(|r| r.signatures.len() == 1 && valid(&r.signatures[0]) && r.signatures[0].sub_filter == "adbe.pkcs7.detached"));
        }
        // visible with a text of its own
        let o = SignOptions { visible: Some(Visible { page: 0, rect: [40.0, 40.0, 240.0, 100.0], text: Some("Geprüft und freigegeben") }), ..opts("Sichtbar") };
        if let Some(b) = t.ok("basics: visible", sign_bytes(&sample, &s, &o, |_| Ok(()))) {
            let d = open(&b);
            t.check("basics: visible valid", d.as_ref().is_ok_and(|d| check_at(d, p, NOW + 60).signatures.first().is_some_and(valid)));
            t.check("basics: visible drawn", d.as_ref().is_ok_and(|d| d.fields().iter().any(|f| f.name == "Sichtbar" && f.widgets.first().is_some_and(|w| w.1[2] > 200.0))));
        }
    }
    // a byte changed in the signed part: invalid
    let mut bad = signed.clone();
    let i = form.len() / 2;
    bad[i] ^= 0x01;
    let r = open(&bad).map(|d| check_at(&d, p, NOW + 60));
    t.check("basics: a byte changed in the signed part is invalid", r.is_ok_and(|r| r.signatures.first().is_some_and(|s| matches!(s.status, Status::Invalid(_)))));
    // an encrypted document
    if let Some(mut d) = t.ok("basics: the form to encrypt", crate::rform::writer_form_doc(None)) {
        d.set_encryption(Some(pdf::Encryption::aes256("u", "o").with_seed([3; 32])));
        if let Some(enc) = t.ok("basics: the form encrypted", d.write().map_err(|e| format!("{e:?}"))) {
            let signed = Document::open_with(enc.clone(), &Options { password: "u".into(), ..Options::default() }).map_err(|e| format!("{e}")).and_then(|doc| Update::new(&doc).sign(&s, &opts("sig")).map_err(|e| format!("{e}")));
            if let Some(b) = t.ok("basics: an encrypted document signed", signed) {
                let d = Document::open_with(b.clone(), &Options { password: "u".into(), ..Options::default() });
                t.check("basics: encrypted, valid", d.as_ref().is_ok_and(|d| d.is_encrypted() && check_at(d, p, NOW + 60).signatures.first().is_some_and(valid)));
            }
        }
    }
    // two steps: prepare, sign elsewhere, finish
    if let Some(doc) = t.ok("basics: the form opens", open(form)) {
        let certs = s.certs().to_vec();
        match Update::new(&doc).prepare(&opts("sig"), &certs) {
            Ok(prep) => {
                let sig = s.sign(&prep.to_sign());
                let out = sig.ok_or(String::from("no signature")).and_then(|sig| prep.finish(&sig, s.alg(), None).map_err(|e| format!("{e}")));
                t.check("basics: prepared and finished, valid", out.is_ok_and(|b| open(&b).is_ok_and(|d| check_at(&d, p, NOW + 60).signatures.first().is_some_and(valid))));
            }
            Err(e) => t.check(&format!("basics: prepared ({e})"), false),
        }
    }
    // too little room
    let o = SignOptions { reserve: 100, ..opts("sig") };
    t.check("basics: too little reserved is an error", sign_bytes(form, &s, &o, |_| Ok(())).is_err_and(|e| e.contains("reserve")));
    // a field that is no signature field, a signed one
    t.check("basics: a text field refused", sign_bytes(form, &s, &opts("person.name"), |_| Ok(())).is_err());
    if let Some(once) = t.ok("basics: signed once", sign_bytes(form, &s, &opts("sig"), |_| Ok(()))) {
        t.check("basics: a signed field refused", sign_bytes(&once, &s, &opts("sig"), |_| Ok(())).is_err());
        // two signatures, the second in a new field: both valid
        if let Some(twice) = t.ok("basics: a second signature", sign_bytes(&once, &s, &opts("zweite"), |_| Ok(()))) {
            let r = open(&twice).map(|d| check_at(&d, p, NOW + 60));
            t.check("basics: two signatures, both valid", r.as_ref().is_ok_and(|r| r.signatures.len() == 2 && r.signatures.iter().all(valid)));
            t.check("basics: the first sees the second as a signature", r.as_ref().is_ok_and(|r| r.signatures[0].changes.iter().all(|c| matches!(c, Change::Signature(_))) && !r.signatures[0].changes.is_empty()));
        }
    }
}

fn keys(t: &mut T, p: &Pki) {
    let Some(sample) = t.ok("keys: the sample", sample()) else { return };
    let rsa = crypto::rsa::PrivateKey::generate(2048, &mut rand(11)).and_then(PrivateKey::rsa);
    // the digest: None takes the signer's (ECDSA with SHA-384 for a P-384 key)
    let p384 = || Some(PrivateKey::generate_ecdsa(Curve::P384, &mut rand(12)));
    let cases: Vec<(&str, Option<PrivateKey>, Option<SigAlg>, Option<crypto::HashAlg>)> = vec![
        ("p384", p384(), None, None),
        ("p384, SHA-384 named", p384(), None, Some(crypto::HashAlg::Sha384)),
        ("ed25519", Some(PrivateKey::from(Keypair::from_seed(&[13; 32]))), None, Some(crypto::HashAlg::Sha256)),
        ("rsa", rsa.clone(), None, None),
        ("rsa-pss", rsa, Some(SigAlg::RsaPss(crypto::HashAlg::Sha256, Some(32))), None),
    ];
    for (name, k, alg, hash) in cases {
        let Some(k) = k else {
            t.check(&format!("keys {name}: made"), false);
            continue;
        };
        let c = cert(&k, &format!("signer {name}"), 20, Some((&p.ca, &p.ca_key)), false, &[eku(DOC_SIGNING, false)], NOW - 86_400, NOW + 86_400);
        let Ok(mut s) = KeySigner::new(k, c, vec![p.ca.clone()]) else {
            t.check(&format!("keys {name}: a signer"), false);
            continue;
        };
        s = s.with_seed([1; 32]);
        if let Some(a) = alg {
            s = s.with_alg(a);
        }
        let o = SignOptions { hash, ..opts("S") };
        let r = sign_bytes(&sample, &s, &o, |_| Ok(())).and_then(|b| open(&b)).map(|d| check_at(&d, p, NOW + 60));
        t.check(&format!("keys {name}: valid ({:?})", r.as_ref().map(|r| r.signatures.first().map(|s| s.status.clone()))), r.is_ok_and(|r| r.signatures.first().is_some_and(valid)));
    }
    // a P-384 key: a digest named that is not its algorithm's is refused before signing;
    // prepared for its certificate, the digest is SHA-384 (48 bytes) and ECDSA with SHA-384
    // finishes it
    let k = PrivateKey::generate_ecdsa(Curve::P384, &mut rand(12));
    let c = cert(&k, "signer p384", 21, Some((&p.ca, &p.ca_key)), false, &[eku(DOC_SIGNING, false)], NOW - 86_400, NOW + 86_400);
    if let Some(s) = t.ok("keys p384: a signer", KeySigner::new(k, c, vec![p.ca.clone()]).map(|s| s.with_seed([1; 32])).map_err(|e| format!("{e}"))) {
        let o = SignOptions { hash: Some(crypto::HashAlg::Sha256), ..opts("S") };
        t.check("keys p384: SHA-256 named, refused", sign_bytes(&sample, &s, &o, |_| Ok(())).is_err_and(|e| e.contains("digest of the signer")));
        match open(&sample).and_then(|doc| Update::new(&doc).prepare(&opts("S"), s.certs()).map_err(|e| format!("{e}"))) {
            Ok(prep) => {
                t.eq("keys p384: prepared with SHA-384", prep.digest().len(), 48);
                let out = s.sign(&prep.to_sign()).ok_or(String::from("no signature")).and_then(|sig| prep.finish(&sig, s.alg(), None).map_err(|e| format!("{e}")));
                t.check("keys p384: prepared and finished, valid", out.is_ok_and(|b| open(&b).is_ok_and(|d| check_at(&d, p, NOW + 60).signatures.first().is_some_and(valid))));
            }
            Err(e) => t.check(&format!("keys p384: prepared ({e})"), false),
        }
    }
}

fn timestamps(t: &mut T, p: &Pki, form: &[u8]) {
    let tsa = p.tsa_at(NOW + 30);
    let Some(s) = t.ok("time stamp: the signer", p.key_signer()) else { return };
    let o = SignOptions { timestamp: Some(&tsa), ..opts("sig") };
    let Some(b) = t.ok("time stamp: signed with one", sign_bytes(form, &s, &o, |_| Ok(()))) else { return };
    let Some(doc) = t.ok("time stamp: opens", open(&b)) else { return };
    let r = check_at(&doc, p, NOW + 60);
    let s0 = r.signatures.first();
    t.check("time stamp: valid", s0.is_some_and(valid));
    t.check("time stamp: read and trusted", s0.is_some_and(|s| s.timestamp.as_ref().is_some_and(|ts| ts.time == NOW + 30 && ts.trust.is_ok())));
    // the signer's certificate expired since: the time stamp's time counts
    let k = ec(30);
    let short = cert(&k, "short-lived", 30, Some((&p.ca, &p.ca_key)), false, &[eku(DOC_SIGNING, false)], NOW - 3600, NOW + 3600);
    if let Some(sk) = t.ok("time stamp: a short-lived signer", KeySigner::new(k, short, vec![p.ca.clone()]).map_err(|e| format!("{e}"))) {
        let with = sign_bytes(form, &sk, &o, |_| Ok(())).and_then(|b| open(&b)).map(|d| check_at(&d, p, NOW + 30 * 86_400));
        t.check("time stamp: an expired certificate with one: valid", with.is_ok_and(|r| r.signatures.first().is_some_and(valid)));
        let without = sign_bytes(form, &sk, &opts("sig"), |_| Ok(())).and_then(|b| open(&b)).map(|d| check_at(&d, p, NOW + 30 * 86_400));
        t.check("time stamp: an expired certificate without: unknown", without.is_ok_and(|r| r.signatures.first().is_some_and(|s| matches!(s.status, Status::Unknown(_)))));
    }
    // a TSA that answers another imprint is refused when signing
    let wrong = |_: &[u8]| Ok(TimeStampBuilder::new(NOW, 1).respond(&x509::cms::timestamp_request(crypto::HashAlg::Sha256, &[0; 32], None, true).unwrap_or_default(), &p.tsa, &[], &p.tsa_key, &[]));
    let o2 = SignOptions { timestamp: Some(&wrong), ..opts("sig") };
    t.check("time stamp: another imprint refused", sign_bytes(form, &s, &o2, |_| Ok(())).is_err());
}

fn certify(t: &mut T, p: &Pki, form: &[u8]) {
    let Some(s) = t.ok("certify: the signer", p.key_signer()) else { return };
    for (mdp, n) in [(Mdp::NoChanges, 1u8), (Mdp::FormFill, 2), (Mdp::Annotate, 3)] {
        let o = SignOptions { certify: Some(mdp), ..opts("sig") };
        let Some(b) = t.ok(&format!("certify {n}: signed"), sign_bytes(form, &s, &o, |_| Ok(()))) else { continue };
        let first = |b: &[u8]| open(b).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
        t.check(&format!("certify {n}: a certification, valid"), first(&b).is_ok_and(|s| s.is_some_and(|s| s.kind == SigKind::Certification(n) && valid(&s))));
        // a field filled in after it
        let filled = update(&b, |u| u.set_field("person.city", FieldValue::Text("Graz")));
        let r = filled.and_then(|f| first(&f));
        t.eq(&format!("certify {n}: a field filled in"), r.ok().flatten().map(|s| verdict(&s)), Some(if n >= 2 { "valid" } else { "invalid" }));
        // an annotation added after it
        let annotated = update(&b, |u| add_annotation(u));
        let r = annotated.and_then(|f| first(&f));
        t.eq(&format!("certify {n}: an annotation added"), r.ok().flatten().map(|s| verdict(&s)), Some(if n >= 3 { "valid" } else { "invalid" }));
        // the DSS: always allowed
        let dss = (|| -> Result<Vec<u8>, String> {
            let doc = open(&b)?;
            let mut up = Update::new(&doc);
            up.add_dss(&Dss { certs: vec![p.ca.der.clone()], ..Dss::default() }).map_err(|e| format!("{e}"))?;
            up.save().map_err(|e| format!("{e}"))
        })();
        t.check(&format!("certify {n}: the DSS added after it, valid"), dss.and_then(|f| first(&f)).is_ok_and(|s| s.is_some_and(|s| valid(&s))));
    }
    // a certification only as the first signature
    if let Some(once) = t.ok("certify: signed once", sign_bytes(form, &s, &opts("sig"), |_| Ok(()))) {
        let o = SignOptions { certify: Some(Mdp::FormFill), ..opts("zweite") };
        t.check("certify: not as the second signature", sign_bytes(&once, &s, &o, |_| Ok(())).is_err());
    }
    // FieldMDP: a locked field filled in after it is a change not allowed, another one is
    let names = ["person.name"];
    let o = SignOptions { lock: Some(Lock::Include(&names)), ..opts("sig") };
    if let Some(b) = t.ok("lock: signed", sign_bytes(form, &s, &o, |_| Ok(()))) {
        let first = |b: &[u8]| open(b).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
        let locked = update(&b, |u| u.set_field("person.name", FieldValue::Text("Anders"))).and_then(|f| first(&f));
        t.eq("lock: the locked field filled in: invalid", locked.ok().flatten().map(|s| verdict(&s)), Some("invalid"));
        let free = update(&b, |u| u.set_field("person.city", FieldValue::Text("Linz"))).and_then(|f| first(&f));
        t.eq("lock: another field filled in: valid", free.ok().flatten().map(|s| verdict(&s)), Some("valid"));
    }
}

/// a text annotation on page 1
fn add_annotation(u: &mut Update) -> Result<(), pdf::read::Error> {
    let page = u.document().pages()[0].obj.ok_or(pdf::read::Error::Damaged("page"))?;
    let mut a = Dict::new();
    a.insert("Type", Object::name("Annot"));
    a.insert("Subtype", Object::name("Text"));
    a.insert("Rect", Object::Array(vec![Object::Int(5), Object::Int(5), Object::Int(25), Object::Int(25)]));
    a.insert("Contents", Object::String(b"Kommentar".to_vec()));
    let ar = u.add(Object::Dict(a))?;
    let mut pd = match u.get(page) {
        Object::Dict(d) => d,
        _ => Dict::new(),
    };
    let mut annots = match pd.get("Annots").map(|o| u.resolve(o)) {
        Some(Object::Array(a)) => a,
        _ => Vec::new(),
    };
    annots.push(Object::Ref(ar));
    pd.insert("Annots", Object::Array(annots));
    u.set(page, Object::Dict(pd))
}

fn attacks(t: &mut T, p: &Pki, form: &[u8]) {
    let Some(s) = t.ok("attack: the signer", p.key_signer()) else { return };
    let Some(b) = t.ok("attack: signed", sign_bytes(form, &s, &opts("sig"), |_| Ok(()))) else { return };
    let status = |data: &[u8]| open(data).ok().and_then(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next()).map(|s| s.status);
    let invalid = |data: &[u8]| matches!(status(data), Some(Status::Invalid(_)));
    // incremental saving: the page's content replaced after signing (an approval)
    let isa = update(&b, |u| {
        let page = u.document().pages()[0].obj.ok_or(pdf::read::Error::Damaged("page"))?;
        let c = u.add_stream(Dict::new(), b"0 0 1 rg 0 0 200 200 re f")?;
        let mut pd = match u.get(page) {
            Object::Dict(d) => d,
            _ => Dict::new(),
        };
        pd.insert("Contents", Object::Ref(c));
        u.set(page, Object::Dict(pd))
    });
    t.check("attack: incremental saving (new page content) is invalid", isa.is_ok_and(|x| invalid(&x)));
    // shadow "hide": an object of the signed file shown by changing a reference to it
    let hide = update(&b, |u| {
        let root = u.document().trailer().get("Root").and_then(Object::as_ref).ok_or(pdf::read::Error::Damaged("root"))?;
        let mut cat = match u.get(root) {
            Object::Dict(d) => d,
            _ => Dict::new(),
        };
        cat.insert("OpenAction", Object::Array(vec![Object::Ref(u.document().pages()[0].obj.unwrap_or(Ref { num: 1, generation: 0 })), Object::name("Fit")]));
        u.set(root, Object::Dict(cat))
    });
    t.check("attack: shadow hide (a catalog key changed) is invalid", hide.is_ok_and(|x| invalid(&x)));
    // shadow "replace": a font of the page's resources replaced
    let replace = update(&b, |u| {
        let page = u.document().pages()[0].obj.ok_or(pdf::read::Error::Damaged("page"))?;
        let mut pd = match u.get(page) {
            Object::Dict(d) => d,
            _ => Dict::new(),
        };
        let mut res = Dict::new();
        res.insert("ProcSet", Object::Array(vec![Object::name("PDF")]));
        pd.insert("Resources", Object::Dict(res));
        u.set(page, Object::Dict(pd))
    });
    t.check("attack: shadow replace (resources replaced) is invalid", replace.is_ok_and(|x| invalid(&x)));
    // shadow "hide and replace": a new catalog with other pages
    let hr = update(&b, |u| {
        let mut pages = Dict::new();
        pages.insert("Type", Object::name("Pages"));
        pages.insert("Count", Object::Int(0));
        pages.insert("Kids", Object::Array(Vec::new()));
        let pr = u.add(Object::Dict(pages))?;
        let root = u.document().trailer().get("Root").and_then(Object::as_ref).ok_or(pdf::read::Error::Damaged("root"))?;
        let mut cat = match u.get(root) {
            Object::Dict(d) => d,
            _ => Dict::new(),
        };
        cat.insert("Pages", Object::Ref(pr));
        u.set(root, Object::Dict(cat))
    });
    let got = hr.as_ref().map(|x| status(x));
    t.check(&format!("attack: shadow hide-and-replace (other pages) is invalid ({got:?})"), hr.is_ok_and(|x| invalid(&x)));
    // universal signature forgery and wrapping: the signature dictionary edited in the bytes
    let at = |needle: &[u8]| b.windows(needle.len()).rposition(|w| w == needle);
    if let Some(i) = at(b"/ByteRange [") {
        let j = i + b"/ByteRange ".len();
        let end = j + b[j..].iter().position(|&c| c == b']').unwrap_or(0) + 1;
        for (name, repl) in [("an empty /ByteRange", &b"[]"[..]), ("one range", b"[0 10]"), ("a range from 1", b"[1 100 200 300]"), ("overlapping ranges", b"[0 5000 4000 100]"), ("a negative range", b"[0 -1 2 3]")] {
            let mut x = b[..j].to_vec();
            x.extend_from_slice(repl);
            x.resize(end, b' ');
            x.extend_from_slice(&b[end..]);
            t.check(&format!("attack: USF, {name}, is invalid"), invalid(&x));
        }
    }
    if let Some(i) = at(b"/Contents <") {
        // the signature emptied: zeros
        let mut x = b.clone();
        let j = i + b"/Contents <".len();
        let end = j + x[j..].iter().position(|&c| c == b'>').unwrap_or(0);
        x[j..end].fill(b'0');
        t.check("attack: USF, /Contents zeroed, is invalid", invalid(&x));
        // a signature moved: the gap no longer the dictionary's /Contents
        let mut y = b.clone();
        y[j] = if y[j] == b'0' { b'1' } else { b'0' };
        t.check("attack: wrapping, the hex changed, is invalid", invalid(&y));
    }
}

fn long_term(t: &mut T, p: &Pki, form: &[u8]) {
    let Some(s) = t.ok("B-LT: the signer", p.key_signer()) else { return };
    let tsa = p.tsa_at(NOW + 10);
    let o = SignOptions { timestamp: Some(&tsa), certify: Some(Mdp::NoChanges), ..opts("sig") };
    let Some(b) = t.ok("B-LT: signed (B-T, certified 1)", sign_bytes(form, &s, &o, |_| Ok(()))) else { return };
    let Some(doc) = t.ok("B-LT: opens", open(&b)) else { return };
    let needs = sign::dss_needs(&doc);
    t.check(&format!("B-LT: what it needs ({} certificates, {} pairs)", needs.certs.len(), needs.pairs.len()), needs.certs.len() >= 3 && needs.pairs.iter().any(|(c, _)| c.der == p.signer.der));
    let good = ResponseBuilder::good(NOW + 20).sign(&p.signer, &p.ca, None, &p.ca_key).unwrap_or_default();
    let revoked = ResponseBuilder { status: OcspStatus::Revoked { time: NOW - 100, reason: None }, ..ResponseBuilder::good(NOW + 20) }.sign(&p.signer, &p.ca, None, &p.ca_key).unwrap_or_default();
    for (name, ocsp, want) in [("good", good, true), ("revoked", revoked, false)] {
        let lt = (|| -> Result<Vec<u8>, String> {
            let mut up = Update::new(&doc);
            up.add_dss(&Dss { certs: needs.certs.iter().map(|c| c.der.clone()).collect(), ocsps: vec![ocsp.clone()], crls: Vec::new() }).map_err(|e| format!("{e}"))?;
            up.timestamp(&tsa, &TimestampOptions::default()).map_err(|e| format!("{e}"))
        })();
        let Some(lta) = t.ok(&format!("B-LTA {name}: DSS and a document time stamp"), lt) else { continue };
        let Some(d) = t.ok(&format!("B-LTA {name}: opens"), open(&lta)) else { continue };
        let r = check_at(&d, p, NOW + 60);
        t.eq(&format!("B-LTA {name}: two"), r.signatures.len(), 2);
        let first = r.signatures.iter().find(|s| s.field == "sig");
        let doc_ts = r.signatures.iter().find(|s| s.kind == SigKind::DocTimeStamp);
        t.eq(&format!("B-LTA {name}: the signature (P1, DSS and a time stamp after it)"), first.map(verdict), Some(if want { "valid" } else { "invalid" }));
        t.check(&format!("B-LTA {name}: its revocation"), first.is_some_and(|s| matches!((s.revocation, want), (Revocation::Good(_), true) | (Revocation::Revoked(_), false))));
        t.check(&format!("B-LTA {name}: the document time stamp valid"), doc_ts.is_some_and(valid));
    }
}

fn hostile(t: &mut T, p: &Pki, form: &[u8]) {
    let Some(s) = t.ok("hostile: the signer", p.key_signer()) else { return };
    let Some(b) = t.ok("hostile: signed", sign_bytes(form, &s, &opts("sig"), |_| Ok(()))) else { return };
    let start = b.windows(11).rposition(|w| w == b"/Contents <").map_or(0, |i| i + 11);
    let mut x: u64 = 0x2545_F491_4F6C_DD1D;
    let mut rnd = move |n: usize| -> usize {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n.max(1) as u64) as usize
    };
    let t0 = plat::time_us();
    let mut invalid = 0;
    for _ in 0..300 {
        let mut d = b.clone();
        for _ in 0..1 + rnd(3) {
            // the hex of the CMS mutated, or any byte
            let at = if rnd(2) == 0 { start + rnd(1200) } else { rnd(d.len()) };
            if at < d.len() {
                d[at] = b"0123456789abcdef"[rnd(16)];
            }
        }
        if let Ok(doc) = open(&d) {
            let r = check_at(&doc, p, NOW + 60);
            invalid += r.signatures.iter().filter(|s| !valid(s)).count();
        }
    }
    // the time is a measurement, not a verdict (a busy machine is slow; a hang the runner stops)
    let ms = (plat::time_us() - t0) / 1000;
    plat::write_stdout(format!("sign: 300 mutated signed files checked in {ms} ms\n").as_bytes());
    t.check(&format!("hostile: 300 mutated signed files without a panic ({invalid} not valid)"), invalid > 100);
}

// ---------------------------------------------------------------------- the review's cases

/// the last signature of `b` made again over its bytes as they are now (after an edit of
/// them): /ByteRange as `range(l0, s1, l1)` writes it, from where /Contents stands, and a CMS
/// of the PKI's signer (the key of ec(2)) in /Contents
fn resign(mut b: Vec<u8>, p: &Pki, range: impl Fn(usize, usize, usize) -> String) -> Result<Vec<u8>, String> {
    let find = |b: &[u8], n: &[u8]| b.windows(n.len()).rposition(|w| w == n).ok_or_else(|| String::from("no signature to make again"));
    let ri = find(&b, b"/ByteRange [")? + b"/ByteRange ".len();
    // the placeholder: up to its ] and the spaces after it
    let mut rend = ri + b[ri..].iter().position(|&c| c == b']').ok_or("no ]")? + 1;
    while b.get(rend) == Some(&b' ') {
        rend += 1;
    }
    let ci = find(&b, b"/Contents <")? + b"/Contents ".len();
    let cend = ci + b[ci..].iter().position(|&c| c == b'>').ok_or("no >")? + 1;
    let (l0, s1, l1) = (ci, cend, b.len() - cend);
    let text = range(l0, s1, l1);
    if text.len() > rend - ri {
        return Err(String::from("a /ByteRange longer than its place"));
    }
    b[ri..rend].fill(b' ');
    b[ri..ri + text.len()].copy_from_slice(text.as_bytes());
    let mut h = crypto::Sha256::new();
    h.update(&b[..l0]);
    h.update(&b[s1..]);
    let digest = h.finalize();
    let mut builder = x509::cms::SignedDataBuilder::new(crypto::HashAlg::Sha256, &digest, &p.signer);
    builder.certs = vec![p.signer.der.clone(), p.ca.der.clone()];
    let der = builder.sign(&ec(2), None, &[7; 64], &[]).ok_or("no CMS")?;
    if 2 * der.len() > cend - ci - 2 {
        return Err(String::from("a CMS larger than its place"));
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    b[ci + 1..cend - 1].fill(b'0');
    for (i, x) in der.iter().enumerate() {
        b[ci + 1 + 2 * i] = HEX[(x >> 4) as usize];
        b[ci + 2 + 2 * i] = HEX[(x & 15) as usize];
    }
    Ok(b)
}

fn dict_of(u: &Update, r: Ref) -> Dict {
    match u.get(r) {
        Object::Dict(d) => d,
        _ => Dict::new(),
    }
}

fn damaged(what: &'static str) -> pdf::read::Error {
    pdf::read::Error::Damaged(what)
}

/// the writer's AcroForm (an indirect one) and its /Fields
fn acroform(u: &Update) -> Result<(Ref, Dict, Vec<Object>), pdf::read::Error> {
    let root = u.document().trailer().get("Root").and_then(Object::as_ref).ok_or(damaged("root"))?;
    let ar = dict_of(u, root).get("AcroForm").and_then(Object::as_ref).ok_or(damaged("an indirect AcroForm"))?;
    let form = dict_of(u, ar);
    let fields = match form.get("Fields").map(|o| u.resolve(o)) {
        Some(Object::Array(a)) => a,
        _ => Vec::new(),
    };
    Ok((ar, form, fields))
}

/// a field put first into the AcroForm's /Fields (walked first)
fn add_field_first(u: &mut Update, f: Ref) -> Result<(), pdf::read::Error> {
    let (ar, mut form, mut fields) = acroform(u)?;
    fields.insert(0, Object::Ref(f));
    form.insert("Fields", Object::Array(fields));
    u.set(ar, Object::Dict(form))
}

/// a top-level field of the AcroForm by its name
fn field_named(u: &Update, name: &str) -> Option<Ref> {
    let (_, _, fields) = acroform(u).ok()?;
    fields.iter().filter_map(Object::as_ref).find(|&r| dict_of(u, r).get("T").is_some_and(|t| u.resolve(t).as_bytes() == Some(name.as_bytes())))
}

/// `levels` parent fields above a text field "leaf" of value `v`: the top and the leaf
fn deep_branch(u: &mut Update, levels: usize, v: &str) -> Result<(Ref, Ref), pdf::read::Error> {
    let mut leaf = Dict::new();
    leaf.insert("FT", Object::name("Tx"));
    leaf.insert("T", Object::String(b"leaf".to_vec()));
    leaf.insert("V", Object::String(v.as_bytes().to_vec()));
    let leaf_ref = u.add(Object::Dict(leaf))?;
    let mut top = leaf_ref;
    for i in 0..levels {
        let mut d = Dict::new();
        d.insert("T", Object::String(format!("d{i}").into_bytes()));
        d.insert("Kids", Object::Array(vec![Object::Ref(top)]));
        top = u.add(Object::Dict(d))?;
    }
    Ok((top, leaf_ref))
}

/// a page with two empty signature fields, "eins" and "zwei"
fn two_sig_fields() -> Result<Vec<u8>, String> {
    let mut d = pdf::Document::new();
    let pg = d.add_page(200.0, 200.0);
    {
        let mut c = d.canvas(pg, pdf::Origin::BottomLeft);
        c.signature_field(10.0, 10.0, 80.0, 30.0, "eins");
        c.signature_field(100.0, 10.0, 80.0, 30.0, "zwei");
    }
    d.write().map_err(|e| format!("{e:?}"))
}

fn with_dss(data: &[u8], dss: &Dss) -> Result<Vec<u8>, String> {
    let doc = open(data)?;
    let mut up = Update::new(&doc);
    up.add_dss(dss).map_err(|e| format!("{e}"))?;
    up.save().map_err(|e| format!("{e}"))
}

fn ocsp_revoked(p: &Pki, at: i64) -> Vec<u8> {
    ResponseBuilder { status: OcspStatus::Revoked { time: at, reason: None }, ..ResponseBuilder::good(NOW + 20) }.sign(&p.signer, &p.ca, None, &p.ca_key).unwrap_or_default()
}

fn review(t: &mut T, p: &Pki, form: &[u8]) {
    let Some(s) = t.ok("review: the signer", p.key_signer()) else { return };
    let Some(b) = t.ok("review: signed", sign_bytes(form, &s, &opts("sig"), |_| Ok(()))) else { return };
    let first = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
    let word = |r: Result<Option<sign::SignatureCheck>, String>| r.ok().flatten().map(|s| verdict(&s));
    let plain = |l0: usize, s1: usize, l1: usize| format!("[0 {l0} {s1} {l1}]");

    // the structure: made again as it was (the helper), a fifth number, an end at %%EOF
    t.eq("review: a signature made again is valid", word(resign(b.clone(), p, plain).and_then(|x| first(&x))), Some("valid"));
    let five = resign(b.clone(), p, |l0, s1, l1| format!("[0 {l0} {s1} {l1} 7]"));
    t.eq("review: a /ByteRange of five numbers is invalid", word(five.and_then(|x| first(&x))), Some("invalid"));
    if b.ends_with(b"%%EOF\n") {
        if let Some(cut) = t.ok("review: signed up to %%EOF", resign(b[..b.len() - 1].to_vec(), p, plain)) {
            t.eq("review: signed up to %%EOF: valid", word(first(&cut)), Some("valid"));
            let later = update(&cut, |u| u.set_field("person.city", FieldValue::Text("Graz")));
            t.check("review: the update after it puts the end of line first", later.as_ref().is_ok_and(|x| x.get(cut.len()) == Some(&b'\n')));
            t.eq("review: signed up to %%EOF, an update after it: valid", word(later.and_then(|x| first(&x))), Some("valid"));
        }
    } else {
        t.check("review: our signed file ends with %%EOF and a line feed", false);
    }
    // a signature dictionary without /ByteRange: reported invalid, not left out
    let bare = update(form, |u| {
        let mut sd = Dict::new();
        sd.insert("Type", Object::name("Sig"));
        sd.insert("Filter", Object::name("Adobe.PPKLite"));
        sd.insert("SubFilter", Object::name("ETSI.CAdES.detached"));
        sd.insert("Contents", Object::String(vec![0; 8]));
        let sr = u.add(Object::Dict(sd))?;
        let f = field_named(u, "sig").ok_or(damaged("no field sig"))?;
        let mut fd = dict_of(u, f);
        fd.insert("V", Object::Ref(sr));
        u.set(f, Object::Dict(fd))
    });
    let r = bare.and_then(|x| open(&x)).map(|d| check_at(&d, p, NOW + 60));
    t.check("review: a signature without /ByteRange is reported invalid", r.is_ok_and(|r| r.signatures.len() == 1 && matches!(&r.signatures[0].status, Status::Invalid(w) if w.contains("ByteRange"))));

    // a stream that the document information and the page's resources share, changed after the
    // signature: a change of the page (it was compared once as information)
    let shared = (|| -> Result<Vec<u8>, String> {
        let base = update(form, |u| {
            let sr = u.add_stream(Dict::new(), b"0 g 0 0 1 1 re f")?;
            let ir = u.document().trailer().get("Info").and_then(Object::as_ref).ok_or(damaged("no indirect /Info"))?;
            let mut info = dict_of(u, ir);
            info.insert("Shared", Object::Ref(sr));
            u.set(ir, Object::Dict(info))?;
            let pg = u.document().pages()[0].obj.ok_or(damaged("page"))?;
            let mut pd = dict_of(u, pg);
            let mut res = match pd.get("Resources").map(|o| u.resolve(o)) {
                Some(Object::Dict(d)) => d,
                _ => Dict::new(),
            };
            let mut xo = Dict::new();
            xo.insert("Shared", Object::Ref(sr));
            res.insert("XObject", Object::Dict(xo));
            pd.insert("Resources", Object::Dict(res));
            u.set(pg, Object::Dict(pd))
        })?;
        let signed = sign_bytes(&base, &s, &opts("sig"), |_| Ok(()))?;
        update(&signed, |u| {
            let ir = u.document().trailer().get("Info").and_then(Object::as_ref).ok_or(damaged("no indirect /Info"))?;
            let sr = dict_of(u, ir).get("Shared").and_then(Object::as_ref).ok_or(damaged("no shared stream"))?;
            u.set_stream(sr, Dict::new(), b"1 0 0 rg 0 0 1 1 re f")
        })
    })();
    t.eq("review: a stream of the information and the page changed: invalid", word(shared.and_then(|x| first(&x))), Some("invalid"));

    // a branch of the form 40 deep before the signature field: the field still found, the report
    // and the comparison incomplete
    let mut leaf = None;
    let deep = update(form, |u| {
        let (top, l) = deep_branch(u, 40, "alt")?;
        leaf = Some(l);
        add_field_first(u, top)
    })
    .and_then(|x| sign_bytes(&x, &s, &opts("sig"), |_| Ok(())));
    if let (Some(signed), Some(leaf)) = (t.ok("review: a form 40 deep, signed", deep), leaf) {
        let r = open(&signed).map(|d| check_at(&d, p, NOW + 60));
        t.check("review: a signature field after a branch too deep is found, the report incomplete", r.is_ok_and(|r| !r.complete && r.signatures.len() == 1 && valid(&r.signatures[0])));
        let changed = update(&signed, |u| {
            let mut d = dict_of(u, leaf);
            d.insert("V", Object::String(b"neu".to_vec()));
            u.set(leaf, Object::Dict(d))
        });
        t.eq("review: a field too deep to compare changed: unknown", word(changed.and_then(|x| first(&x))), Some("unknown"));
    }

    // a list box's selection (/V and /I) under DocMDP 2
    let o = SignOptions { certify: Some(Mdp::FormFill), ..opts("sig") };
    if let Some(c2) = t.ok("review: certified with 2", sign_bytes(form, &s, &o, |_| Ok(()))) {
        let picked = update(&c2, |u| u.set_field("colours", FieldValue::Choice(&["red"])));
        t.eq("review: a list box's selection under DocMDP 2: valid", word(picked.and_then(|x| first(&x))), Some("valid"));
    }

    // FieldMDP over a signature field
    if let Some(two) = t.ok("review: two empty signature fields", two_sig_fields()) {
        for (locks, want) in [(&["zwei"][..], "invalid"), (&["eins"][..], "valid")] {
            let o = SignOptions { lock: Some(Lock::Include(locks)), ..opts("eins") };
            let r = sign_bytes(&two, &s, &o, |_| Ok(())).and_then(|x| sign_bytes(&x, &s, &opts("zwei"), |_| Ok(()))).and_then(|x| first(&x));
            t.eq(&format!("review: zwei signed after eins locked {locks:?}"), word(r), Some(want));
        }
    }

    // a time stamp after the time of the check: not trusted, the certificate counts at that time
    let k = ec(31);
    let later = cert(&k, "not yet", 31, Some((&p.ca, &p.ca_key)), false, &[eku(DOC_SIGNING, false)], NOW + 1000, NOW + 365 * 86_400);
    if let Some(sk) = t.ok("review: a signer valid from later", KeySigner::new(k, later, vec![p.ca.clone()]).map(|s| s.with_seed([8; 32])).map_err(|e| format!("{e}"))) {
        let tsa = p.tsa_at(NOW + 2000);
        let o = SignOptions { timestamp: Some(&tsa), ..opts("sig") };
        let r = sign_bytes(form, &sk, &o, |_| Ok(())).and_then(|x| first(&x)).ok().flatten();
        t.check("review: a time stamp after the check's time is not trusted", r.as_ref().is_some_and(|s| s.timestamp.as_ref().is_some_and(|ts| ts.trust.is_err())));
        t.eq("review: so a certificate not yet valid then: unknown", r.as_ref().map(verdict), Some("unknown"));
    }

    // revocation: the issuer only an anchor (the signature without its chain); the earliest of
    // two revocation times
    if let Some(lone) = t.ok("review: a signer without its chain", KeySigner::new(ec(2), p.signer.clone(), Vec::new()).map(|s| s.with_seed([6; 32])).map_err(|e| format!("{e}"))) {
        let r = sign_bytes(form, &lone, &opts("sig"), |_| Ok(())).and_then(|x| with_dss(&x, &Dss { ocsps: vec![ocsp_revoked(p, NOW - 100)], ..Dss::default() })).and_then(|x| first(&x));
        t.eq("review: revoked, its issuer only an anchor: invalid", word(r), Some("invalid"));
    }
    let r = with_dss(&b, &Dss { ocsps: vec![ocsp_revoked(p, NOW + 100_000), ocsp_revoked(p, NOW - 100)], ..Dss::default() }).and_then(|x| first(&x));
    t.eq("review: two revocation times, the earlier before the signature: invalid", word(r), Some("invalid"));

    // a document time stamp with revocation information required: its TSA's too
    let tsa = p.tsa_at(NOW + 10);
    let o = SignOptions { timestamp: Some(&tsa), ..opts("sig") };
    if let Some(bt) = t.ok("review: B-T", sign_bytes(form, &s, &o, |_| Ok(()))) {
        let signer_ok = ResponseBuilder::good(NOW + 20).sign(&p.signer, &p.ca, None, &p.ca_key).unwrap_or_default();
        let tsa_ok = ResponseBuilder::good(NOW + 20).sign(&p.tsa, &p.ca, None, &p.ca_key).unwrap_or_default();
        for (name, ocsps, want) in [("without", vec![signer_ok.clone()], "unknown"), ("with", vec![signer_ok.clone(), tsa_ok], "valid")] {
            let lta = (|| -> Result<Vec<u8>, String> {
                let doc = open(&bt)?;
                let mut up = Update::new(&doc);
                up.add_dss(&Dss { certs: vec![p.ca.der.clone(), p.tsa.der.clone()], ocsps, crls: Vec::new() }).map_err(|e| format!("{e}"))?;
                up.timestamp(&tsa, &TimestampOptions::default()).map_err(|e| format!("{e}"))
            })();
            let anchors = p.trust();
            let r = lta.and_then(|x| open(&x)).map(|d| sign::verify(&d, &Trust { anchors: &anchors, now: Some(NOW + 60), require_revocation: true, ..Trust::default() }));
            let ts = r.ok().and_then(|r| r.signatures.into_iter().find(|s| s.kind == SigKind::DocTimeStamp));
            t.eq(&format!("review: a document time stamp {name} an OCSP answer about its TSA (required)"), ts.as_ref().map(verdict), Some(want));
        }
    }

    // the signer's side: the DSS twice in one update, a year past 9999, a reserve past 64 MiB
    let twice = (|| -> Result<usize, String> {
        let doc = open(&b)?;
        let mut up = Update::new(&doc);
        for _ in 0..2 {
            up.add_dss(&Dss { certs: vec![p.ca.der.clone()], ..Dss::default() }).map_err(|e| format!("{e}"))?;
        }
        let d = open(&up.save().map_err(|e| format!("{e}"))?)?;
        let dss = d.catalog().get("DSS").map(|o| d.resolve(o)).and_then(|o| o.as_dict().cloned()).unwrap_or_default();
        Ok(match dss.get("Certs").map(|o| d.resolve(o)) {
            Some(Object::Array(a)) => a.len(),
            _ => 0,
        })
    })();
    t.eq("review: a certificate added to the DSS twice in one update: once", twice, Ok(1));
    let o = SignOptions { time: Some(253_402_300_800), ..opts("sig") };
    t.check("review: a time in the year 10000 is refused", sign_bytes(form, &s, &o, |_| Ok(())).is_err());
    let o = SignOptions { reserve: usize::MAX / 2 + 1, ..opts("sig") };
    t.check("review: a reserve past 64 MiB is refused", sign_bytes(form, &s, &o, |_| Ok(())).is_err_and(|e| e.contains("64 MiB")));

    // the widget's place: /Annots two pages share, /Annots that is no array, a direct widget
    if let Some(sample) = t.ok("review: the sample", sample()) {
        let shared = update(&sample, |u| {
            let a = u.add(Object::Array(Vec::new()))?;
            for i in 0..2 {
                let pg = u.document().pages()[i].obj.ok_or(damaged("page"))?;
                let mut pd = dict_of(u, pg);
                pd.insert("Annots", Object::Ref(a));
                u.set(pg, Object::Dict(pd))?;
            }
            Ok(())
        });
        let o = SignOptions { visible: Some(Visible { page: 0, rect: [40.0, 40.0, 240.0, 100.0], text: None }), ..opts("Neu") };
        let r = shared.and_then(|x| sign_bytes(&x, &s, &o, |_| Ok(()))).and_then(|x| open(&x));
        t.check("review: a widget into /Annots two pages share: on its page alone", r.is_ok_and(|d| d.annotations(0).map_or(0, |a| a.len()) == 1 && d.annotations(1).map_or(9, |a| a.len()) == 0));
        let odd = update(&sample, |u| {
            let x = u.add(Object::Dict(Dict::new()))?;
            let pg = u.document().pages()[0].obj.ok_or(damaged("page"))?;
            let mut pd = dict_of(u, pg);
            pd.insert("Annots", Object::Ref(x));
            u.set(pg, Object::Dict(pd))
        });
        if let Some(odd) = t.ok("review: a page whose /Annots is a dictionary", odd) {
            t.check("review: /Annots that is no array: an error", sign_bytes(&odd, &s, &o, |_| Ok(())).is_err_and(|e| e.contains("no array")));
        }
    }
    let kid = update(form, |u| {
        let pg = u.document().pages()[0].obj.ok_or(damaged("page"))?;
        let mut w = Dict::new();
        w.insert("Type", Object::name("Annot"));
        w.insert("Subtype", Object::name("Widget"));
        w.insert("Rect", Object::Array(vec![Object::Int(10), Object::Int(10), Object::Int(110), Object::Int(60)]));
        w.insert("P", Object::Ref(pg));
        let mut f = Dict::new();
        f.insert("FT", Object::name("Sig"));
        f.insert("T", Object::String(b"kind".to_vec()));
        f.insert("Kids", Object::Array(vec![Object::Dict(w)]));
        let fr = u.add(Object::Dict(f))?;
        add_field_first(u, fr)
    });
    let o = SignOptions { visible: Some(Visible { page: 0, rect: [10.0, 10.0, 110.0, 60.0], text: Some("Kind") }), ..opts("kind") };
    let r = kid.and_then(|x| sign_bytes(&x, &s, &o, |_| Ok(()))).and_then(|x| open(&x));
    let has_ap = r.as_ref().ok().and_then(|d| {
        let form = d.catalog().get("AcroForm").map(|o| d.resolve(o))?;
        let Object::Array(fields) = d.resolve(form.as_dict()?.get("Fields")?) else { return None };
        let fd = d.resolve(fields.first()?);
        let Object::Array(kids) = d.resolve(fd.as_dict()?.get("Kids")?) else { return None };
        Some(d.resolve(kids.first()?).as_dict()?.contains("AP"))
    });
    t.eq("review: a signature field's direct widget gets its appearance", has_ap, Some(true));
    t.check("review: and the signature is valid", r.is_ok_and(|d| check_at(&d, p, NOW + 60).signatures.iter().any(|s| s.field == "kind" && valid(s))));
    review2(t, p, form, &s, &b);
}

/// basic constraints of a CA without a path length (CertBuilder's CAs have 0)
fn any_path() -> Vec<u8> {
    x509::extension(&[2, 5, 29, 19], true, &der::seq(&[&der::boolean(true)]))
}

/// the review's second round
fn review2(t: &mut T, p: &Pki, form: &[u8], s: &KeySigner, b: &[u8]) {
    let first = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
    let word = |r: Result<Option<sign::SignatureCheck>, String>| r.ok().flatten().map(|s| verdict(&s));
    // /ByteRange of a real, the hex of /Contents with a NUL (PDF's white space) and an odd digit
    let real = resign(b.to_vec(), p, |l0, s1, l1| format!("[0.0 {l0} {s1} {l1}]"));
    t.eq("review 2: a /ByteRange that begins with 0.0 is invalid", word(real.and_then(|x| first(&x))), Some("invalid"));
    if let Some(ci) = b.windows(11).rposition(|w| w == b"/Contents <") {
        let gt = ci + 10 + b[ci + 10..].iter().position(|&c| c == b'>').unwrap_or(0);
        let mut x = b.to_vec();
        x[gt - 1] = 0;
        t.eq("review 2: a NUL in the hex of /Contents is white space", word(first(&x)), Some("valid"));
        x[gt - 1] = b'g';
        t.eq("review 2: a g in the hex of /Contents is invalid", word(first(&x)), Some("invalid"));
    }
    // a parent field with /FT /Sig and /V, its kid without: the kid is the signature field
    let parent = update(b, |u| {
        let sig = field_named(u, "sig").ok_or(damaged("no field sig"))?;
        let v = dict_of(u, sig).get("V").cloned().ok_or(damaged("no /V"))?;
        let mut kid = Dict::new();
        kid.insert("T", Object::String(b"freigabe".to_vec()));
        let kr = u.add(Object::Dict(kid))?;
        let mut d = Dict::new();
        d.insert("FT", Object::name("Sig"));
        d.insert("T", Object::String(b"gruppe".to_vec()));
        d.insert("V", v);
        d.insert("Kids", Object::Array(vec![Object::Ref(kr)]));
        let pr = u.add(Object::Dict(d))?;
        add_field_first(u, pr)
    });
    let names: Vec<String> = parent.and_then(|x| open(&x)).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().map(|s| s.field).collect()).unwrap_or_default();
    t.check(&format!("review 2: an inherited /V is the terminal field's ({names:?})"), names.iter().any(|n| n == "gruppe.freigabe") && !names.iter().any(|n| n == "gruppe"));
    // a field changed and a clone of it as it was appended to /Fields: two of one name
    let o1 = SignOptions { certify: Some(Mdp::NoChanges), ..opts("sig") };
    if let Some(c1) = t.ok("review 2: certified with 1", sign_bytes(form, s, &o1, |_| Ok(()))) {
        let twin = update(&c1, |u| {
            let f = field_named(u, "code").ok_or(damaged("no field code"))?;
            let old = dict_of(u, f);
            let clone = u.add(Object::Dict(old.clone()))?;
            let mut changed = old;
            changed.insert("V", Object::String(b"XY".to_vec()));
            u.set(f, Object::Dict(changed))?;
            let (ar, mut acro, mut fields) = acroform(u)?;
            fields.push(Object::Ref(clone));
            acro.insert("Fields", Object::Array(fields));
            u.set(ar, Object::Dict(acro))
        });
        t.eq("review 2: a field changed behind a clone of one name: unknown", word(twin.and_then(|x| first(&x))), Some("unknown"));
    }
    // a CA between the signer and the anchor: revoked is invalid, whatever the signer's answer;
    // required, its answer too
    let root_key = ec(40);
    let root = cert(&root_key, "JFLib Path Root", 40, None, true, &[any_path()], NOW - 86_400, NOW + 3650 * 86_400);
    let inter_key = ec(41);
    let inter = cert(&inter_key, "JFLib Path CA", 41, Some((&root, &root_key)), true, &[], NOW - 86_400, NOW + 3650 * 86_400);
    let leaf_key = ec(42);
    let leaf = cert(&leaf_key, "Path Signer", 42, Some((&inter, &inter_key)), false, &[eku(DOC_SIGNING, false)], NOW - 86_400, NOW + 365 * 86_400);
    if let Some(ls) = t.ok("review 2: a signer below a CA", KeySigner::new(leaf_key, leaf.clone(), vec![inter.clone()]).map(|s| s.with_seed([9; 32])).map_err(|e| format!("{e}"))) {
        let leaf_good = ResponseBuilder::good(NOW + 20).sign(&leaf, &inter, None, &inter_key).unwrap_or_default();
        let inter_revoked = ResponseBuilder { status: OcspStatus::Revoked { time: NOW - 100, reason: None }, ..ResponseBuilder::good(NOW + 20) }.sign(&inter, &root, None, &root_key).unwrap_or_default();
        let anchors = [root.clone()];
        let at = |x: &[u8], require: bool| open(x).map(|d| sign::verify(&d, &Trust { anchors: &anchors, now: Some(NOW + 60), require_revocation: require, ..Trust::default() }).signatures.into_iter().next());
        if let Some(signed) = t.ok("review 2: signed below a CA", sign_bytes(form, &ls, &opts("sig"), |_| Ok(()))) {
            t.eq("review 2: below a CA, nothing known: valid", word(at(&signed, false)), Some("valid"));
            let revoked = with_dss(&signed, &Dss { ocsps: vec![leaf_good.clone(), inter_revoked], ..Dss::default() });
            t.eq("review 2: the signer good, its CA revoked: invalid", word(revoked.and_then(|x| at(&x, false))), Some("invalid"));
            let only_leaf = with_dss(&signed, &Dss { ocsps: vec![leaf_good], ..Dss::default() });
            t.eq("review 2: the signer good, its CA unknown, revocation required: unknown", word(only_leaf.and_then(|x| at(&x, true))), Some("unknown"));
        }
    }
    review3(t, p, form, s);
}

/// the review's third round
fn review3(t: &mut T, p: &Pki, form: &[u8], s: &KeySigner) {
    let first = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
    // the catalog: /Lang changed (proven), then /ZZ, unchanged but nested past what is
    // compared: the comparison runs out after the proof, so the change still decides
    let mut nested = Object::Int(1);
    for _ in 0..45 {
        nested = Object::Array(vec![nested]);
    }
    let deep = update(form, |u| {
        let root = u.document().trailer().get("Root").and_then(Object::as_ref).ok_or(damaged("root"))?;
        let mut cat = dict_of(u, root);
        cat.insert("ZZ", nested);
        u.set(root, Object::Dict(cat))
    })
    .and_then(|x| sign_bytes(&x, s, &opts("sig"), |_| Ok(())))
    .and_then(|x| {
        update(&x, |u| {
            let root = u.document().trailer().get("Root").and_then(Object::as_ref).ok_or(damaged("root"))?;
            let mut cat = dict_of(u, root);
            cat.insert("Lang", Object::String(b"de".to_vec()));
            u.set(root, Object::Dict(cat))
        })
    });
    let r = deep.and_then(|x| first(&x)).ok().flatten();
    t.check(&format!("review 3: /Lang changed before a comparison that runs out: invalid ({:?})", r.as_ref().map(|s| &s.status)), r.is_some_and(|s| matches!(&s.status, Status::Invalid(w) if w.contains("Lang"))));
    // a document time stamp into a signature field the first signature locked: invalid for
    // that lock (the reason names zwei); without the lock the same step leaves it valid
    if let Some(two) = t.ok("review 3: two empty signature fields", two_sig_fields()) {
        let tsa = p.tsa_at(NOW + 10);
        let names = ["zwei"];
        for locked in [true, false] {
            let o = SignOptions { lock: locked.then_some(Lock::Include(&names)), ..opts("eins") };
            let stamped = sign_bytes(&two, s, &o, |_| Ok(())).and_then(|x| {
                let doc = open(&x)?;
                Update::new(&doc).timestamp(&tsa, &TimestampOptions { field: "zwei", ..TimestampOptions::default() }).map_err(|e| format!("{e}"))
            });
            let r = stamped.and_then(|x| first(&x)).ok().flatten();
            let status = r.as_ref().map(|s| &s.status);
            if locked {
                t.check(&format!("review 3: a document time stamp in the locked field zwei: invalid, naming it ({status:?})"), matches!(status, Some(Status::Invalid(w)) if w.contains("locked signature field zwei")));
            } else {
                t.eq("review 3: a document time stamp in zwei without a lock: valid", r.as_ref().map(verdict), Some("valid"));
            }
        }
    }
    // a /Lock only on the field, behind more than 100 000 entries of /Fields in the signed
    // revision (the field moved to the front later): its lock is not known, a change of the
    // field it locks leaves the signature Unknown, not Valid
    let base = update(form, |u| {
        let f = field_named(u, "sig").ok_or(damaged("no field sig"))?;
        let mut fd = dict_of(u, f);
        let mut lock = Dict::new();
        lock.insert("Type", Object::name("SigFieldLock"));
        lock.insert("Action", Object::name("Include"));
        lock.insert("Fields", Object::Array(vec![Object::String(b"person.name".to_vec())]));
        fd.insert("Lock", Object::Dict(lock));
        u.set(f, Object::Dict(fd))?;
        let (ar, mut acro, fields) = acroform(u)?;
        let mut many = vec![Object::Int(0); 100_001];
        many.extend(fields);
        acro.insert("Fields", Object::Array(many));
        u.set(ar, Object::Dict(acro))
    });
    let later = base.and_then(|x| sign_bytes(&x, s, &opts("sig"), |_| Ok(()))).and_then(|x| {
        update(&x, |u| {
            let f = field_named(u, "sig").ok_or(damaged("no field sig"))?;
            let (ar, mut acro, fields) = acroform(u)?;
            let mut front = vec![Object::Ref(f)];
            front.extend(fields.into_iter().filter(|o| o.as_ref() != Some(f)));
            acro.insert("Fields", Object::Array(front));
            u.set(ar, Object::Dict(acro))?;
            u.set_field("person.name", FieldValue::Text("Anders"))
        })
    });
    let r = later.and_then(|x| first(&x)).ok().flatten();
    t.check(&format!("review 3: a /Lock behind 100 001 entries, its field changed: unknown ({:?})", r.as_ref().map(|s| &s.status)), r.is_some_and(|s| matches!(&s.status, Status::Unknown(w) if w.contains("/Lock"))));
    review4(t, p, form, s);
}

/// the review's fourth round: a reason names proven keys only, a parent's /V set later and a
/// lock on its kid, the nonce as an INTEGER, a TSA revoked when it stamped
fn review4(t: &mut T, p: &Pki, form: &[u8], s: &KeySigner) {
    let first = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
    // a field of /TU and /ZZ (unchanged, nested past what is compared): /TU changed later is
    // proven, /ZZ is not and stays out of the reason
    let mut nested = Object::Int(1);
    for _ in 0..45 {
        nested = Object::Array(vec![nested]);
    }
    let tu = |v: &[u8]| {
        let mut d = Dict::new();
        d.insert("FT", Object::name("Tx"));
        d.insert("T", Object::String(b"tf".to_vec()));
        d.insert("TU", Object::String(v.to_vec()));
        d.insert("ZZ", nested.clone());
        d
    };
    let changed = update(form, |u| {
        let f = u.add(Object::Dict(tu(b"vorher")))?;
        add_field_first(u, f)
    })
    .and_then(|x| sign_bytes(&x, s, &opts("sig"), |_| Ok(())))
    .and_then(|x| {
        update(&x, |u| {
            let f = field_named(u, "tf").ok_or(damaged("no field tf"))?;
            u.set(f, Object::Dict(tu(b"nachher")))
        })
    });
    let r = changed.and_then(|x| first(&x)).ok().flatten();
    t.check(&format!("review 4: /TU proven, /ZZ not: the reason names /TU alone ({:?})", r.as_ref().map(|s| &s.status)), r.is_some_and(|s| matches!(&s.status, Status::Invalid(w) if w.contains("/TU") && !w.contains("ZZ"))));

    // a parent field "grp" without /V over a text field "kid" without one; a lock on grp.kid,
    // then grp's /V set: the value grp.kid holds changed
    let parent = update(form, |u| {
        let mut kid = Dict::new();
        kid.insert("FT", Object::name("Tx"));
        kid.insert("T", Object::String(b"kid".to_vec()));
        let k = u.add(Object::Dict(kid))?;
        let mut grp = Dict::new();
        grp.insert("T", Object::String(b"grp".to_vec()));
        grp.insert("Kids", Object::Array(vec![Object::Ref(k)]));
        let g = u.add(Object::Dict(grp))?;
        add_field_first(u, g)
    });
    if let Some(base) = t.ok("review 4: a parent field over a text field", parent) {
        for (lock, want) in [("grp.kid", "invalid"), ("person.name", "valid")] {
            let names = [lock];
            let o = SignOptions { lock: Some(Lock::Include(&names)), ..opts("sig") };
            let set = sign_bytes(&base, s, &o, |_| Ok(())).and_then(|x| {
                update(&x, |u| {
                    let g = field_named(u, "grp").ok_or(damaged("no field grp"))?;
                    let mut d = dict_of(u, g);
                    d.insert("V", Object::String(b"geerbt".to_vec()));
                    u.set(g, Object::Dict(d))
                })
            });
            let r = set.and_then(|x| first(&x)).ok().flatten();
            t.eq(&format!("review 4: the parent's /V set, a lock on {lock}"), r.as_ref().map(verdict), Some(want));
        }
    }

    // a TSA that answers the nonce's bytes as a negative INTEGER (the zero before a top bit set
    // taken off) is refused; tried until a nonce has its top bit set
    let flipped = core::cell::Cell::new(false);
    let tsa = |req: &[u8]| -> Result<Vec<u8>, String> {
        let mut top = der::Der::new(req);
        let mut q = top.seq().ok_or("no request")?;
        q.u64().ok_or("no version")?;
        let imprint = q.read_raw(der::SEQUENCE).ok_or("no imprint")?;
        let nonce = q.read(der::INTEGER).ok_or("no nonce")?;
        // (0xff after the zero: without it, no DER INTEGER, which the TSA refuses)
        let req = if nonce.first() == Some(&0) && nonce.get(1) != Some(&0xff) {
            flipped.set(true);
            der::seq(&[&der::small_int(1), imprint, &der::tlv(der::INTEGER, &nonce[1..]), &der::boolean(true)])
        } else {
            req.to_vec()
        };
        Ok(TimeStampBuilder::new(NOW + 10, 11).respond(&req, &p.tsa, &[p.ca.clone()], &p.tsa_key, &[]))
    };
    let o = SignOptions { timestamp: Some(&tsa), ..opts("sig") };
    let mut refused = false;
    for _ in 0..32 {
        let r = sign_bytes(form, s, &o, |_| Ok(()));
        if flipped.get() {
            refused = r.is_err_and(|e| e.contains("nonce"));
            break;
        }
    }
    t.check("review 4: a nonce answered as a negative INTEGER of its bytes: refused", flipped.get() && refused);

    // a signer expired since, a time stamp of a TSA revoked before it stamped: its time is no
    // proof, the signature is judged now; revoked after it stamped, the time holds (with
    // revocation information required too: a revocation after it is an answer about then)
    let k = ec(40);
    let short = cert(&k, "short-lived 4", 40, Some((&p.ca, &p.ca_key)), false, &[eku(DOC_SIGNING, false)], NOW - 3600, NOW + 3600);
    let tsa = p.tsa_at(NOW + 30);
    let o = SignOptions { timestamp: Some(&tsa), ..opts("sig") };
    let signed = KeySigner::new(k, short.clone(), vec![p.ca.clone()]).map_err(|e| format!("{e}")).and_then(|sk| sign_bytes(form, &sk, &o, |_| Ok(())));
    let checked_at = NOW + 30 * 86_400;
    // an OCSP answer of the CA about `c`, current at the time of the check, its thisUpdate not
    // before what it says; only one that ocsp::check takes as it says
    let answer = |c: &Cert, status: OcspStatus| -> Option<Vec<u8>> {
        let since = match status {
            OcspStatus::Revoked { time, .. } => time.max(NOW),
            _ => NOW,
        } + 20;
        let o = ResponseBuilder { status, this_update: since, produced_at: since, next_update: Some(NOW + 60 * 86_400), ..ResponseBuilder::good(NOW) }.sign(c, &p.ca, None, &p.ca_key)?;
        (x509::ocsp::check(&o, c, &p.ca, checked_at).ok()?.status == status).then_some(o)
    };
    let before = answer(&p.tsa, OcspStatus::Revoked { time: NOW - 100, reason: None });
    let after = answer(&p.tsa, OcspStatus::Revoked { time: NOW + 1000, reason: None });
    let signer_good = answer(&short, OcspStatus::Good);
    t.check("review 4: the OCSP answers (the TSA revoked before and after it stamped, the signer good) taken as they say", before.is_some() && after.is_some() && signer_good.is_some());
    if let (Some(b), Some(before), Some(after), Some(signer_good)) = (t.ok("review 4: a short-lived signer with a time stamp", signed), before, after, signer_good) {
        let anchors = p.trust();
        let cases = [
            ("revoked before it stamped", vec![before], false, "unknown", false),
            ("revoked after it stamped", vec![after.clone()], false, "valid", true),
            ("no answer", Vec::new(), false, "valid", true),
            ("revoked after it stamped, required", vec![after, signer_good.clone()], true, "valid", true),
            ("no answer, required", vec![signer_good], true, "unknown", false),
        ];
        for (name, ocsps, require, want, ts_ok) in cases {
            let r = open(&b).map(|d| sign::verify(&d, &Trust { anchors: &anchors, ocsp: &ocsps, now: Some(checked_at), require_revocation: require, ..Trust::default() }).signatures.into_iter().next()).ok().flatten();
            t.eq(&format!("review 4: an expired signer, its TSA {name}"), r.as_ref().map(verdict), Some(want));
            t.eq(&format!("review 4: an expired signer, its TSA {name}: the time stamp trusted"), r.as_ref().and_then(|s| s.timestamp.as_ref()).map(|ts| ts.trust.is_ok()), Some(ts_ok));
        }
    }
    // revocation information required: the TSA's too, else its time is no proof
    let tsa = p.tsa_at(NOW + 10);
    let o = SignOptions { timestamp: Some(&tsa), ..opts("sig") };
    if let Some(b) = t.ok("review 4: B-T", sign_bytes(form, s, &o, |_| Ok(()))) {
        let anchors = p.trust();
        let signer_ok = ResponseBuilder::good(NOW + 20).sign(&p.signer, &p.ca, None, &p.ca_key).unwrap_or_default();
        let tsa_ok = ResponseBuilder::good(NOW + 20).sign(&p.tsa, &p.ca, None, &p.ca_key).unwrap_or_default();
        for (name, ocsps, ts_ok) in [("without", vec![signer_ok.clone()], false), ("with", vec![signer_ok.clone(), tsa_ok], true)] {
            let r = open(&b).map(|d| sign::verify(&d, &Trust { anchors: &anchors, ocsp: &ocsps, now: Some(NOW + 60), require_revocation: true, ..Trust::default() }).signatures.into_iter().next()).ok().flatten();
            t.eq(&format!("review 4: required, {name} an answer about the TSA: the time stamp trusted"), r.as_ref().and_then(|s| s.timestamp.as_ref()).map(|ts| ts.trust.is_ok()), Some(ts_ok));
            t.eq(&format!("review 4: required, {name} an answer about the TSA: the signature"), r.as_ref().map(verdict), Some("valid"));
        }
    }

    // a document time stamp whose widget is a field of /T alone, its /FT and /V from its parent:
    // a DSS update (allowed under DocMDP 1), not a signature widget
    let sig_of = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().find(|s| s.field == "sig"));
    let certified = sign_bytes(form, s, &SignOptions { certify: Some(Mdp::NoChanges), ..opts("sig") }, |_| Ok(()));
    let stamped = certified.and_then(|x| {
        update(&x, |u| {
            let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
            let mut v = Dict::new();
            v.insert("Type", Object::name("DocTimeStamp"));
            v.insert("SubFilter", Object::name("ETSI.RFC3161"));
            let vr = u.add(Object::Dict(v))?;
            let mut parent = Dict::new();
            parent.insert("FT", Object::name("Sig"));
            parent.insert("T", Object::String(b"stempel".to_vec()));
            parent.insert("V", Object::Ref(vr));
            let pr = u.add(Object::Dict(parent.clone()))?;
            let mut w = Dict::new();
            w.insert("Type", Object::name("Annot"));
            w.insert("Subtype", Object::name("Widget"));
            w.insert("T", Object::String(b"w".to_vec()));
            w.insert("Rect", Object::Array(vec![Object::Int(0); 4]));
            w.insert("P", Object::Ref(page));
            w.insert("Parent", Object::Ref(pr));
            let wr = u.add(Object::Dict(w))?;
            parent.insert("Kids", Object::Array(vec![Object::Ref(wr)]));
            u.set(pr, Object::Dict(parent))?;
            add_field_first(u, pr)?;
            let mut pd = dict_of(u, page);
            let mut annots = match pd.get("Annots").map(|o| u.resolve(o)) {
                Some(Object::Array(a)) => a,
                _ => Vec::new(),
            };
            annots.push(Object::Ref(wr));
            pd.insert("Annots", Object::Array(annots));
            u.set(page, Object::Dict(pd))
        })
    });
    let r = stamped.and_then(|x| sig_of(&x)).ok().flatten();
    t.eq(&format!("review 4: a document time stamp whose widget inherits /FT and /V, under DocMDP 1 ({:?})", r.as_ref().map(|s| &s.changes)), r.as_ref().map(verdict), Some("valid"));

    // a new text field whose value is a /DocTimeStamp dictionary: a new field, not a DSS update
    let fake = sign_bytes(form, s, &opts("sig"), |_| Ok(())).and_then(|x| {
        update(&x, |u| {
            let mut v = Dict::new();
            v.insert("Type", Object::name("DocTimeStamp"));
            let vr = u.add(Object::Dict(v))?;
            let mut f = Dict::new();
            f.insert("FT", Object::name("Tx"));
            f.insert("T", Object::String(b"falsch".to_vec()));
            f.insert("V", Object::Ref(vr));
            let fr = u.add(Object::Dict(f))?;
            add_field_first(u, fr)
        })
    });
    let r = fake.and_then(|x| sig_of(&x)).ok().flatten();
    t.check(&format!("review 4: a text field of a /DocTimeStamp value added: invalid, a new field ({:?})", r.as_ref().map(|s| &s.status)), r.is_some_and(|s| matches!(&s.status, Status::Invalid(w) if w.contains("a new field falsch"))));
    review5(t, p, form, s);
}

/// page 1's /Annots changed by `f`
fn page_annots(u: &mut Update, f: impl FnOnce(&Update, &mut Vec<Object>)) -> Result<(), pdf::read::Error> {
    let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
    let mut pd = dict_of(u, page);
    let mut annots = match pd.get("Annots").map(|o| u.resolve(o)) {
        Some(Object::Array(a)) => a,
        _ => Vec::new(),
    };
    f(u, &mut annots);
    pd.insert("Annots", Object::Array(annots));
    u.set(page, Object::Dict(pd))
}

/// an annotation put last on page 1
fn put_annot(u: &mut Update, d: Dict) -> Result<Ref, pdf::read::Error> {
    let r = u.add(Object::Dict(d))?;
    page_annots(u, |_, a| a.push(Object::Ref(r)))?;
    Ok(r)
}

/// an annotation dictionary of a subtype, its rectangle
fn annot(subtype: &str, rect: [i64; 4]) -> Dict {
    let mut a = Dict::new();
    a.insert("Type", Object::name("Annot"));
    a.insert("Subtype", Object::name(subtype));
    a.insert("Rect", Object::Array(rect.iter().map(|&n| Object::Int(n)).collect()));
    a
}

/// the AcroForm changed by `f`
fn change_form(u: &mut Update, f: impl FnOnce(&mut Update, &mut Dict) -> Result<(), pdf::read::Error>) -> Result<(), pdf::read::Error> {
    let (ar, mut form, _) = acroform(u)?;
    f(u, &mut form)?;
    u.set(ar, Object::Dict(form))
}

fn review5(t: &mut T, p: &Pki, form: &[u8], s: &KeySigner) {
    let first = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
    let sig_of = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().find(|s| s.field == "sig"));
    let certified = |mdp: Mdp| SignOptions { certify: Some(mdp), ..opts("sig") };
    let subtype = |u: &Update, o: &Object| u.resolve(o).as_dict().and_then(|d| d.name("Subtype").map(<[u8]>::to_vec)).unwrap_or_default();

    // two annotations drawn the other way round after signing (the one on top changes): an
    // annotation change; a widget of the form and an annotation the other way round: a widget's
    let two = update(form, |u| {
        put_annot(u, annot("Text", [5, 5, 25, 25]))?;
        put_annot(u, annot("Text", [10, 10, 30, 30])).map(|_| ())
    });
    if let Some(base) = t.ok("review 5: two annotations", two) {
        for (name, mdp, kinds, want) in [
            ("two annotations swapped, DocMDP 1", Mdp::NoChanges, ["Text", "Text"], "invalid"),
            ("two annotations swapped, DocMDP 3", Mdp::Annotate, ["Text", "Text"], "valid"),
            ("a widget and an annotation swapped, DocMDP 3", Mdp::Annotate, ["Widget", "Text"], "invalid"),
        ] {
            let swapped = sign_bytes(&base, s, &certified(mdp), |_| Ok(())).and_then(|x| {
                update(&x, |u| {
                    page_annots(u, |u, a| {
                        let i = a.iter().position(|o| subtype(u, o) == kinds[0].as_bytes());
                        let j = a.iter().rposition(|o| subtype(u, o) == kinds[1].as_bytes());
                        if let (Some(i), Some(j)) = (i, j) {
                            a.swap(i, j);
                        }
                    })
                })
            });
            let r = swapped.and_then(|x| sig_of(&x)).ok().flatten();
            t.eq(&format!("review 5: {name} ({:?})", r.as_ref().map(|s| &s.changes)), r.as_ref().map(verdict), Some(want));
        }
    }

    // a document time stamp under DocMDP 1 whose widget shows (it may cover what was signed): a
    // signature widget; one of no size: a DSS update.  And one whose field is not in the form
    for (name, rect, in_form, want) in [("it shows", [0, 0, 400, 400], true, "invalid"), ("no size", [0; 4], true, "valid"), ("no size, its field not in the form", [0; 4], false, "invalid")] {
        let stamped = sign_bytes(form, s, &certified(Mdp::NoChanges), |_| Ok(())).and_then(|x| {
            update(&x, |u| {
                let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
                let mut v = Dict::new();
                v.insert("Type", Object::name("DocTimeStamp"));
                v.insert("SubFilter", Object::name("ETSI.RFC3161"));
                let vr = u.add(Object::Dict(v))?;
                let mut f = annot("Widget", rect);
                f.insert("FT", Object::name("Sig"));
                f.insert("T", Object::String(b"stempel5".to_vec()));
                f.insert("V", Object::Ref(vr));
                f.insert("P", Object::Ref(page));
                let fr = put_annot(u, f)?;
                if in_form {
                    add_field_first(u, fr)?;
                }
                Ok(())
            })
        });
        let r = stamped.and_then(|x| sig_of(&x)).ok().flatten();
        t.eq(&format!("review 5: a document time stamp's widget, {name}, DocMDP 1 ({:?})", r.as_ref().map(|s| &s.changes)), r.as_ref().map(verdict), Some(want));
    }

    // a widget of no field, there when it was signed: its appearance changed later
    let orphan = update(form, |u| {
        let n = u.add_stream(Dict::new(), b"0 0 1 rg 0 0 20 20 re f")?;
        let mut ap = Dict::new();
        ap.insert("N", Object::Ref(n));
        let mut w = annot("Widget", [300, 300, 320, 320]);
        w.insert("NM", Object::String(b"waise".to_vec()));
        w.insert("AP", Object::Dict(ap));
        put_annot(u, w).map(|_| ())
    });
    let changed = orphan.and_then(|x| sign_bytes(&x, s, &opts("sig"), |_| Ok(()))).and_then(|x| {
        update(&x, |u| {
            let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
            let annots = match dict_of(u, page).get("Annots").map(|o| u.resolve(o)) {
                Some(Object::Array(a)) => a,
                _ => Vec::new(),
            };
            let w = annots.iter().filter_map(Object::as_ref).find(|&r| dict_of(u, r).get("NM").is_some_and(|n| u.resolve(n).as_bytes() == Some(b"waise"))).ok_or(damaged("no widget waise"))?;
            let n = u.add_stream(Dict::new(), b"1 0 0 rg 0 0 600 800 re f")?;
            let mut ap = Dict::new();
            ap.insert("N", Object::Ref(n));
            let mut d = dict_of(u, w);
            d.insert("AP", Object::Dict(ap));
            u.set(w, Object::Dict(d))
        })
    });
    let r = changed.and_then(|x| first(&x)).ok().flatten();
    t.eq(&format!("review 5: a widget of no field, its appearance changed ({:?})", r.as_ref().map(|s| &s.changes)), r.as_ref().map(verdict), Some("invalid"));

    // what makes the appearances (/NeedAppearances, /DA) changed while a text field is locked:
    // it may look otherwise; without a lock it is form filling
    for (lock, key, want) in [(Some("person.name"), "NeedAppearances", "invalid"), (Some("person.name"), "DA", "invalid"), (None, "NeedAppearances", "valid")] {
        let names = [lock.unwrap_or("")];
        let o = SignOptions { lock: lock.map(|_| Lock::Include(&names)), ..opts("sig") };
        let set = sign_bytes(form, s, &o, |_| Ok(())).and_then(|x| {
            update(&x, |u| {
                change_form(u, |_, f| {
                    match key {
                        "DA" => f.insert("DA", Object::String(b"/Helv 30 Tf 1 0 0 rg".to_vec())),
                        _ => f.insert("NeedAppearances", Object::Bool(true)),
                    }
                    Ok(())
                })
            })
        });
        let r = set.and_then(|x| first(&x)).ok().flatten();
        t.eq(&format!("review 5: the AcroForm's /{key} changed, locked: {lock:?}"), r.as_ref().map(verdict), Some(want));
    }

    // XFA under DocMDP 2: added or replaced later, invalid; dropped, form filling
    let xfa = |u: &mut Update, text: &[u8]| u.add_stream(Dict::new(), text).map(Object::Ref);
    let with_xfa = update(form, |u| change_form(u, |u, f| xfa(u, b"<xdp:xdp/>").map(|x| f.insert("XFA", x))));
    if let Some(with_xfa) = t.ok("review 5: a form with XFA", with_xfa) {
        let add = |u: &mut Update| change_form(u, |u, f| xfa(u, b"<xdp:xdp>anders</xdp:xdp>").map(|x| f.insert("XFA", x)));
        let drop = |u: &mut Update| change_form(u, |_, f| {
            f.remove("XFA");
            Ok(())
        });
        for (name, base, dropped, want) in [("added", form, false, "invalid"), ("replaced", &with_xfa[..], false, "invalid"), ("dropped", &with_xfa[..], true, "valid")] {
            let r = sign_bytes(base, s, &certified(Mdp::FormFill), |_| Ok(())).and_then(|x| update(&x, |u| if dropped { drop(u) } else { add(u) })).and_then(|x| first(&x)).ok().flatten();
            t.eq(&format!("review 5: XFA {name} after DocMDP 2"), r.as_ref().map(verdict), Some(want));
        }
    }

    // a lock naming a parent field covers the fields below it; an exclusion as well
    for (name, include, want) in [("Include", true, "invalid"), ("Exclude", false, "valid")] {
        let names = ["person"];
        let lock = if include { Lock::Include(&names) } else { Lock::Exclude(&names) };
        let r = sign_bytes(form, s, &SignOptions { lock: Some(lock), ..opts("sig") }, |_| Ok(())).and_then(|x| update(&x, |u| u.set_field("person.city", FieldValue::Text("Graz")))).and_then(|x| first(&x)).ok().flatten();
        t.eq(&format!("review 5: {name} person, person.city filled"), r.as_ref().map(verdict), Some(want));
    }

    // a DSS stream without a filter, larger than the DSS may decode: not read whole
    let big = sign_bytes(form, s, &opts("sig"), |_| Ok(())).and_then(|x| {
        update(&x, |u| {
            let st = u.add_stream_raw(Dict::new(), vec![0u8; (32 << 20) + 1])?;
            let root = u.document().trailer().get("Root").and_then(Object::as_ref).ok_or(damaged("root"))?;
            let mut cat = dict_of(u, root);
            let mut dss = Dict::new();
            dss.insert("Certs", Object::Array(vec![Object::Ref(st)]));
            cat.insert("DSS", Object::Dict(dss));
            u.set(root, Object::Dict(cat))
        })
    });
    let r = big.and_then(|x| first(&x)).ok().flatten();
    t.check(&format!("review 5: a DSS stream without a filter past what the DSS may decode: unknown ({:?})", r.as_ref().map(|s| &s.status)), r.is_some_and(|s| matches!(&s.status, Status::Unknown(w) if w.contains("DSS holds more"))));

    // B-LTA: OCSP answers fetched a day after signing (not current when it was signed), checked a
    // month on (expired since), revocation information required: a document time stamp over
    // them proves they existed while current; the DSS alone, or a time stamp of a TSA not
    // trusted, does not
    let day = NOW + 86_400;
    let checked = NOW + 30 * 86_400;
    let ocsp_of = |c: &Cert, at: i64, until: i64| ResponseBuilder { this_update: at, produced_at: at, next_update: Some(until), ..ResponseBuilder::good(at) }.sign(c, &p.ca, None, &p.ca_key).unwrap_or_default();
    let tsa = p.tsa_at(NOW + 10);
    let later = p.tsa_at(day + 10);
    let rk = ec(41);
    let rogue = cert(&rk, "Fremder TSA", 41, None, false, &[eku(TIME_STAMPING, true)], NOW - 86_400, NOW + 3650 * 86_400);
    let rogue_tsa = |req: &[u8]| -> Result<Vec<u8>, String> { Ok(TimeStampBuilder::new(day + 10, 9).respond(req, &rogue, &[], &rk, &[])) };
    if let Some(b) = t.ok("review 5: B-T", sign_bytes(form, s, &SignOptions { timestamp: Some(&tsa), ..opts("sig") }, |_| Ok(()))) {
        let dss = Dss { certs: vec![p.ca.der.clone(), p.signer.der.clone(), p.tsa.der.clone()], ocsps: vec![ocsp_of(&p.signer, day, day + 7 * 86_400), ocsp_of(&p.tsa, day, day + 7 * 86_400)], crls: Vec::new() };
        let stamped = |stamp: sign::Tsa| {
            open(&b).and_then(|doc| {
                let mut up = Update::new(&doc);
                up.add_dss(&dss).map_err(|e| format!("{e}"))?;
                up.timestamp(stamp, &TimestampOptions::default()).map_err(|e| format!("{e}"))
            })
        };
        let fresh = vec![ocsp_of(&p.tsa, checked - 100, checked + 10 * 86_400)];
        let anchors = p.trust();
        for (name, file, want) in [("the DSS alone", with_dss(&b, &dss), "unknown"), ("a document time stamp over it", stamped(&later), "valid"), ("a document time stamp of a TSA not trusted over it", stamped(&rogue_tsa), "unknown")] {
            let r = file.and_then(|x| open(&x)).map(|d| sign::verify(&d, &Trust { anchors: &anchors, ocsp: &fresh, now: Some(checked), require_revocation: true, ..Trust::default() }).signatures.into_iter().find(|s| s.field == "sig")).ok().flatten();
            t.eq(&format!("review 5: OCSP answers fetched after signing, expired since, required: {name} ({:?})", r.as_ref().map(|s| &s.status)), r.as_ref().map(verdict), Some(want));
        }
    }
    review6(t, p, form, s);
}

/// the first top-level field's kid of a name (and the field)
fn kid_named(u: &Update, top: &str, name: &str) -> Option<(Ref, Ref)> {
    let f = field_named(u, top)?;
    let kids = match dict_of(u, f).get("Kids").map(|o| u.resolve(o)) {
        Some(Object::Array(a)) => a,
        _ => Vec::new(),
    };
    kids.iter().filter_map(Object::as_ref).find(|&r| dict_of(u, r).get("T").is_some_and(|t| u.resolve(t).as_bytes() == Some(name.as_bytes()))).map(|k| (f, k))
}

/// an appearance (/AP) of a stream drawing `ops`
fn appearance(u: &mut Update, ops: &[u8]) -> Result<Object, pdf::read::Error> {
    let n = u.add_stream(Dict::new(), ops)?;
    let mut ap = Dict::new();
    ap.insert("N", Object::Ref(n));
    Ok(Object::Dict(ap))
}

fn review6(t: &mut T, p: &Pki, form: &[u8], s: &KeySigner) {
    let first = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
    let sig_of = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().find(|s| s.field == "sig"));
    let certified = |mdp: Mdp| SignOptions { certify: Some(mdp), ..opts("sig") };
    let say = |r: &Option<sign::SignatureCheck>| format!("{:?}", r.as_ref().map(|s| (&s.status, &s.changes)));

    // streams that decode to far more than they hold (8 MiB of zeros in 8 KiB each), there
    // when it was signed: compared after a later update, 20 of them would decode 320 MiB; past
    // 256 MiB the comparison stops, unknown.  4 of them are compared
    let zeros = compress::zlib::compress(&vec![0u8; 8 << 20], 6);
    for (n, want) in [(20, "unknown"), (4, "valid")] {
        let many = update(form, |u| {
            let mut list = Vec::new();
            for _ in 0..n {
                let mut d = Dict::new();
                d.insert("Filter", Object::name("FlateDecode"));
                list.push(Object::Ref(u.add_stream_raw(d, zeros.clone())?));
            }
            let root = u.document().trailer().get("Root").and_then(Object::as_ref).ok_or(damaged("root"))?;
            let mut cat = dict_of(u, root);
            cat.insert("Nullen", Object::Array(list));
            u.set(root, Object::Dict(cat))
        });
        let r = many.and_then(|x| sign_bytes(&x, s, &opts("sig"), |_| Ok(()))).and_then(|x| update(&x, |u| u.set_field("person.city", FieldValue::Text("Graz")))).and_then(|x| first(&x)).ok().flatten();
        t.eq(&format!("review 6: {n} streams of 8 MiB of zeros compared ({})", say(&r)), r.as_ref().map(verdict), Some(want));
    }

    // a document time stamp's widget of 400 x 400 under DocMDP 1, /F: shown on the screen or on
    // paper, a signature widget; neither, a DSS update
    for (name, flags, want) in [("/NoView, printed", 32 | 4, "invalid"), ("/NoView, /ToggleNoView", 32 | 256, "invalid"), ("/NoView", 32, "valid"), ("/Hidden, printed", 2 | 4, "valid")] {
        let stamped = sign_bytes(form, s, &certified(Mdp::NoChanges), |_| Ok(())).and_then(|x| {
            update(&x, |u| {
                let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
                let mut v = Dict::new();
                v.insert("Type", Object::name("DocTimeStamp"));
                v.insert("SubFilter", Object::name("ETSI.RFC3161"));
                let vr = u.add(Object::Dict(v))?;
                let mut f = annot("Widget", [0, 0, 400, 400]);
                f.insert("FT", Object::name("Sig"));
                f.insert("T", Object::String(b"stempel6".to_vec()));
                f.insert("V", Object::Ref(vr));
                f.insert("P", Object::Ref(page));
                f.insert("F", Object::Int(flags));
                let fr = put_annot(u, f)?;
                add_field_first(u, fr)
            })
        });
        let r = stamped.and_then(|x| sig_of(&x)).ok().flatten();
        t.eq(&format!("review 6: a document time stamp's widget, {name}, DocMDP 1 ({})", say(&r)), r.as_ref().map(verdict), Some(want));
    }

    // a direct widget in /Annots (of no field: no /Kids can name it) whose appearance changed
    // later under DocMDP 3: a widget's change; a direct text annotation's: an annotation's
    for (subtype, want) in [("Widget", "invalid"), ("Text", "valid")] {
        let with = update(form, |u| {
            let mut a = annot(subtype, [300, 300, 320, 320]);
            a.insert("NM", Object::String(b"direkt".to_vec()));
            a.insert("AP", appearance(u, b"0 0 1 rg 0 0 20 20 re f")?);
            page_annots(u, |_, list| list.push(Object::Dict(a)))
        });
        let changed = with.and_then(|x| sign_bytes(&x, s, &certified(Mdp::Annotate), |_| Ok(()))).and_then(|x| {
            update(&x, |u| {
                let ap = appearance(u, b"1 0 0 rg 0 0 600 800 re f")?;
                page_annots(u, |u, list| {
                    for o in list.iter_mut() {
                        if let Object::Dict(d) = o {
                            if d.get("NM").is_some_and(|n| u.resolve(n).as_bytes() == Some(b"direkt")) {
                                d.insert("AP", ap.clone());
                            }
                        }
                    }
                })
            })
        });
        let r = changed.and_then(|x| sig_of(&x)).ok().flatten();
        t.eq(&format!("review 6: a direct {subtype} annotation's appearance changed, DocMDP 3 ({})", say(&r)), r.as_ref().map(verdict), Some(want));
    }

    // a signature field added below a field the signature locks: that field's /Kids changed.
    // At the top of the form (Lock::All), or below a field not locked, a new signature field
    let all: [&str; 0] = [];
    let person = ["person"];
    for (name, lock, below, want) in [("below person, Include person", Lock::Include(&person), true, "invalid"), ("below person, Exclude person", Lock::Exclude(&person), true, "valid"), ("at the top, All", Lock::All, false, "valid"), ("at the top, Include none", Lock::Include(&all), false, "valid")] {
        let added = sign_bytes(form, s, &SignOptions { lock: Some(lock), ..opts("sig") }, |_| Ok(())).and_then(|x| {
            update(&x, |u| {
                let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
                let parent = field_named(u, "person").ok_or(damaged("no field person"))?;
                let mut f = annot("Widget", [0, 0, 0, 0]);
                f.insert("FT", Object::name("Sig"));
                f.insert("T", Object::String(b"zeuge".to_vec()));
                f.insert("P", Object::Ref(page));
                if below {
                    f.insert("Parent", Object::Ref(parent));
                }
                let fr = put_annot(u, f)?;
                if !below {
                    return add_field_first(u, fr);
                }
                let mut pd = dict_of(u, parent);
                let mut kids = match pd.get("Kids").map(|o| u.resolve(o)) {
                    Some(Object::Array(a)) => a,
                    _ => Vec::new(),
                };
                kids.push(Object::Ref(fr));
                pd.insert("Kids", Object::Array(kids));
                u.set(parent, Object::Dict(pd))
            })
        });
        let r = added.and_then(|x| sig_of(&x)).ok().flatten();
        t.eq(&format!("review 6: a signature field added {name} ({})", say(&r)), r.as_ref().map(verdict), Some(want));
    }

    // person.name locked, its /Parent turned to person.city filled later (a viewer that makes
    // its appearance again shows person.city's value); person.city filled alone
    for (name, turn, want) in [("person.name's /Parent turned to person.city", true, "invalid"), ("person.city filled alone", false, "valid")] {
        let names = ["person.name"];
        let r = sign_bytes(form, s, &SignOptions { lock: Some(Lock::Include(&names)), ..opts("sig") }, |_| Ok(()))
            .and_then(|x| {
                update(&x, |u| {
                    u.set_field("person.city", FieldValue::Text("Mallory"))?;
                    if turn {
                        let (_, kid) = kid_named(u, "person", "name").ok_or(damaged("no person.name"))?;
                        let (_, city) = kid_named(u, "person", "city").ok_or(damaged("no person.city"))?;
                        let mut d = dict_of(u, kid);
                        d.insert("Parent", Object::Ref(city));
                        u.set(kid, Object::Dict(d))?;
                    }
                    Ok(())
                })
            })
            .and_then(|x| first(&x))
            .ok()
            .flatten();
        t.eq(&format!("review 6: {name}, person.name locked ({})", say(&r)), r.as_ref().map(verdict), Some(want));
    }

    // the appearance of a signature field signed before, replaced under DocMDP 2: the field its
    // own widget, a field with a widget of its own
    let signed_ap = sign_bytes(form, s, &certified(Mdp::FormFill), |_| Ok(())).and_then(|x| {
        update(&x, |u| {
            let f = field_named(u, "sig").ok_or(damaged("no field sig"))?;
            let ap = appearance(u, b"1 0 0 rg 0 0 600 800 re f")?;
            let mut d = dict_of(u, f);
            d.insert("AP", ap);
            u.set(f, Object::Dict(d))
        })
    });
    let r = signed_ap.and_then(|x| sig_of(&x)).ok().flatten();
    t.eq(&format!("review 6: a signed field's appearance replaced, DocMDP 2 ({})", say(&r)), r.as_ref().map(verdict), Some("invalid"));
    let separate = update(form, |u| {
        let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
        let mut f = Dict::new();
        f.insert("FT", Object::name("Sig"));
        f.insert("T", Object::String(b"getrennt".to_vec()));
        let fr = u.add(Object::Dict(f.clone()))?;
        let mut w = annot("Widget", [400, 400, 500, 450]);
        w.insert("P", Object::Ref(page));
        w.insert("Parent", Object::Ref(fr));
        w.insert("AP", appearance(u, b"0 0 1 rg 0 0 100 50 re f")?);
        let wr = put_annot(u, w)?;
        f.insert("Kids", Object::Array(vec![Object::Ref(wr)]));
        u.set(fr, Object::Dict(f))?;
        add_field_first(u, fr)
    });
    for (name, key, want) in [("its widget's /AP replaced", "AP", "invalid"), ("its widget's /AS set", "AS", "invalid")] {
        let changed = separate.clone().and_then(|x| sign_bytes(&x, s, &SignOptions { certify: Some(Mdp::FormFill), ..opts("getrennt") }, |_| Ok(()))).and_then(|x| {
            update(&x, |u| {
                let f = field_named(u, "getrennt").ok_or(damaged("no field getrennt"))?;
                let w = match dict_of(u, f).get("Kids").map(|o| u.resolve(o)) {
                    Some(Object::Array(a)) => a.first().and_then(Object::as_ref),
                    _ => None,
                }
                .ok_or(damaged("no widget of getrennt"))?;
                let v = if key == "AP" { appearance(u, b"1 0 0 rg 0 0 600 800 re f")? } else { Object::name("Off") };
                let mut d = dict_of(u, w);
                d.insert(key, v);
                u.set(w, Object::Dict(d))
            })
        });
        let r = changed.and_then(|x| open(&x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().find(|s| s.field == "getrennt"))).ok().flatten();
        t.eq(&format!("review 6: a signed field of a widget of its own, {name}, DocMDP 2 ({})", say(&r)), r.as_ref().map(verdict), Some(want));
    }
    review7(t, p, form, s);
}

/// a Signer that counts the signatures it was asked for
struct Counting<'a> {
    inner: &'a KeySigner,
    calls: core::cell::Cell<u32>,
}

impl Signer for Counting<'_> {
    fn certs(&self) -> &[Cert] {
        self.inner.certs()
    }

    fn alg(&self) -> SigAlg {
        self.inner.alg()
    }

    fn sign(&self, data: &[u8]) -> Option<Vec<u8>> {
        self.calls.set(self.calls.get() + 1);
        self.inner.sign(data)
    }
}

/// the catalog changed by `f`
fn change_catalog(u: &mut Update, f: impl FnOnce(&mut Update, &mut Dict) -> Result<(), pdf::read::Error>) -> Result<(), pdf::read::Error> {
    let root = u.document().trailer().get("Root").and_then(Object::as_ref).ok_or(damaged("root"))?;
    let mut cat = dict_of(u, root);
    f(u, &mut cat)?;
    u.set(root, Object::Dict(cat))
}

fn review7(t: &mut T, p: &Pki, form: &[u8], s: &KeySigner) {
    let first = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
    let sig_of = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().find(|s| s.field == "sig"));
    let certified = |mdp: Mdp| SignOptions { certify: Some(mdp), ..opts("sig") };
    let say = |r: &Option<sign::SignatureCheck>| format!("{:?}", r.as_ref().map(|s| (&s.status, &s.changes)));
    let unknown_filter = |u: &mut Update, bytes: &[u8]| {
        let mut d = Dict::new();
        d.insert("Filter", Object::name("JFLibUnbekannt"));
        u.add_stream_raw(d, bytes.to_vec())
    };

    // a stream of a filter not supported, there when it was signed: as it was, the same (its
    // encoded bytes); other bytes may still decode alike: unknown
    let with = update(form, |u| change_catalog(u, |u, cat| unknown_filter(u, b"abc").map(|r| cat.insert("Fremd", Object::Ref(r)))));
    for (name, replace, want) in [("as it was", false, "valid"), ("other bytes", true, "unknown")] {
        let r = with
            .clone()
            .and_then(|x| sign_bytes(&x, s, &opts("sig"), |_| Ok(())))
            .and_then(|x| {
                update(&x, |u| {
                    u.set_field("person.city", FieldValue::Text("Graz"))?;
                    if replace {
                        change_catalog(u, |u, cat| unknown_filter(u, b"xyz").map(|r| cat.insert("Fremd", Object::Ref(r))))?;
                    }
                    Ok(())
                })
            })
            .and_then(|x| first(&x))
            .ok()
            .flatten();
        t.eq(&format!("review 7: a stream of a filter not supported, {name}, a field filled ({})", say(&r)), r.as_ref().map(verdict), Some(want));
    }

    // the order of direct annotations: one added under DocMDP 3 moves no widget; a direct widget
    // and a direct text annotation swapped, a widget's; two annotations around the widgets
    // swapped (one below them is above them now), a widget's
    let direct = |u: &mut Update, subtype: &str, nm: &[u8]| -> Result<Object, pdf::read::Error> {
        let mut a = annot(subtype, [300, 300, 320, 320]);
        a.insert("NM", Object::String(nm.to_vec()));
        a.insert("AP", appearance(u, b"0 0 1 rg 0 0 20 20 re f")?);
        Ok(Object::Dict(a))
    };
    let one = update(form, |u| {
        let a = direct(u, "Text", b"eins")?;
        page_annots(u, |_, list| list.push(a))
    });
    let r = one
        .and_then(|x| sign_bytes(&x, s, &certified(Mdp::Annotate), |_| Ok(())))
        .and_then(|x| {
            update(&x, |u| {
                let a = direct(u, "Text", b"zwei")?;
                page_annots(u, |_, list| list.push(a))
            })
        })
        .and_then(|x| sig_of(&x))
        .ok()
        .flatten();
    t.eq(&format!("review 7: a direct text annotation added, DocMDP 3 ({})", say(&r)), r.as_ref().map(verdict), Some("valid"));
    let pair = update(form, |u| {
        let (w, a) = (direct(u, "Widget", b"w")?, direct(u, "Text", b"a")?);
        page_annots(u, |_, list| {
            list.push(w);
            list.push(a);
        })
    });
    let r = pair
        .and_then(|x| sign_bytes(&x, s, &certified(Mdp::Annotate), |_| Ok(())))
        .and_then(|x| {
            update(&x, |u| {
                page_annots(u, |_, list| {
                    let n = list.len();
                    list.swap(n - 2, n - 1);
                })
            })
        })
        .and_then(|x| sig_of(&x))
        .ok()
        .flatten();
    t.eq(&format!("review 7: a direct widget and a direct text annotation swapped, DocMDP 3 ({})", say(&r)), r.as_ref().map(verdict), Some("invalid"));
    let around = update(form, |u| {
        let (a, b) = (u.add(Object::Dict(annot("Text", [5, 5, 25, 25])))?, u.add(Object::Dict(annot("Text", [10, 10, 30, 30])))?);
        page_annots(u, |_, list| {
            list.insert(0, Object::Ref(a));
            list.push(Object::Ref(b));
        })
    });
    let r = around
        .and_then(|x| sign_bytes(&x, s, &certified(Mdp::Annotate), |_| Ok(())))
        .and_then(|x| {
            update(&x, |u| {
                page_annots(u, |_, list| {
                    let n = list.len();
                    list.swap(0, n - 1);
                })
            })
        })
        .and_then(|x| sig_of(&x))
        .ok()
        .flatten();
    t.eq(&format!("review 7: two annotations around the widgets swapped, DocMDP 3 ({})", say(&r)), r.as_ref().map(verdict), Some("invalid"));

    // direct annotations matched by what they hold, also when one is added: one below the
    // widgets moved above them with another added, a widget's; one added after them, an
    // annotation's; two around the widgets swapped, a widget's
    let below = |second: bool| {
        update(form, |u| {
            let a = direct(u, "Text", b"a")?;
            let b = if second { Some(direct(u, "Text", b"b")?) } else { None };
            page_annots(u, |_, list| {
                list.insert(0, a);
                list.extend(b);
            })
        })
    };
    // (and matched wherever they stand now: the one after the widgets put first, below them, a
    // widget's; one changed in its place, an annotation's; one changed and moved above them, a
    // widget's)
    for (name, second, want) in [
        ("one below the widgets moved above them, another added", false, "invalid"),
        ("one below the widgets, another added after them", false, "valid"),
        ("two around the widgets swapped", true, "invalid"),
        ("the one after the widgets put first", true, "invalid"),
        ("one changed in its place", false, "valid"),
        ("one changed and moved above the widgets", false, "invalid"),
    ] {
        let r = below(second)
            .and_then(|x| sign_bytes(&x, s, &certified(Mdp::Annotate), |_| Ok(())))
            .and_then(|x| {
                update(&x, |u| {
                    let b = direct(u, "Text", b"b")?;
                    let changed = direct(u, "Text", b"a, anders")?;
                    page_annots(u, |_, list| {
                        let n = list.len();
                        match name {
                            "two around the widgets swapped" => list.swap(0, n - 1),
                            "the one after the widgets put first" => {
                                let b = list.remove(n - 1);
                                list.insert(0, b);
                            }
                            "one below the widgets moved above them, another added" => {
                                let a = list.remove(0);
                                list.push(a);
                                list.push(b);
                            }
                            "one changed in its place" => list[0] = changed,
                            "one changed and moved above the widgets" => {
                                list.remove(0);
                                list.push(changed);
                            }
                            _ => list.push(b),
                        }
                    })
                })
            })
            .and_then(|x| sig_of(&x))
            .ok()
            .flatten();
        t.eq(&format!("review 7: direct annotations, {name}, DocMDP 3 ({})", say(&r)), r.as_ref().map(verdict), Some(want));
    }

    // a comment with the word startxref before the keyword, in the signature's own revision:
    // short, after 5000 spaces, and after more tokens than the lexer looks at (the search
    // through the bytes then)
    let spaces = " ".repeat(5000);
    for (name, insert) in [("short", String::from("% a comment: startxref\n")), ("after 5000 spaces", format!("%{spaces}startxref x\n")), ("after an array of 12 tokens", format!("[1 2 3 4 5 6 7 8 9 10]\n%{spaces}startxref x\n"))] {
        let commented = sign_bytes(form, s, &opts("sig"), |_| Ok(())).and_then(|mut b| {
            let at = b.windows(9).rposition(|w| w == b"startxref").ok_or("no startxref")?;
            b.splice(at..at, insert.bytes());
            resign(b, p, |l0, s1, l1| format!("[0 {l0} {s1} {l1}]"))
        });
        let r = commented.and_then(|x| first(&x)).ok().flatten();
        t.eq(&format!("review 7: a startxref in a comment before the keyword, {name} ({})", say(&r)), r.as_ref().map(verdict), Some("valid"));
    }

    // a digest the byte ranges cannot be signed with (SHA-224): refused before the signer signs
    let rsa = crypto::rsa::PrivateKey::generate(2048, &mut rand(11)).and_then(PrivateKey::rsa);
    if let Some(k) = rsa {
        let c = cert(&k, "signer sha224", 22, Some((&p.ca, &p.ca_key)), false, &[eku(DOC_SIGNING, false)], NOW - 86_400, NOW + 86_400);
        if let Ok(rs) = KeySigner::new(k, c, vec![p.ca.clone()]).map(|s| s.with_seed([1; 32]).with_alg(SigAlg::RsaPkcs1(crypto::HashAlg::Sha224))) {
            let counting = Counting { inner: &rs, calls: core::cell::Cell::new(0) };
            let o = SignOptions { hash: Some(crypto::HashAlg::Sha224), ..opts("sig") };
            let refused = sign_bytes(form, &counting, &o, |_| Ok(()));
            t.check(&format!("review 7: SHA-224 refused before signing ({refused:?}, {} signatures asked)", counting.calls.get()), refused.is_err_and(|e| e.contains("SHA-256, SHA-384")) && counting.calls.get() == 0);
            let prepared = open(form).and_then(|doc| Update::new(&doc).prepare(&o, rs.certs()).map(|_| ()).map_err(|e| format!("{e}")));
            t.check(&format!("review 7: SHA-224 refused by prepare ({prepared:?})"), prepared.is_err());
        }
    }

    // a document time stamp whose TSA was revoked before it stamped: Invalid, and its time not
    // proven either
    let tsa = p.tsa_at(NOW + 100);
    let stamped = open(form).and_then(|doc| Update::new(&doc).timestamp(&tsa, &TimestampOptions::default()).map_err(|e| format!("{e}")));
    let revoked = ResponseBuilder { status: OcspStatus::Revoked { time: NOW + 50, reason: None }, ..ResponseBuilder::good(NOW + 60) }.sign(&p.tsa, &p.ca, None, &p.ca_key).unwrap_or_default();
    let anchors = p.trust();
    let ocsps = [revoked];
    let r = stamped.and_then(|x| open(&x)).map(|d| sign::verify(&d, &Trust { anchors: &anchors, ocsp: &ocsps, now: Some(NOW + 120), ..Trust::default() }).signatures.into_iter().next()).ok().flatten();
    t.check(&format!("review 7: a document time stamp of a revoked TSA: invalid, its time not trusted ({:?})", r.as_ref().map(|s| (&s.status, s.timestamp.as_ref().map(|ts| &ts.trust)))), r.is_some_and(|s| matches!(s.status, Status::Invalid(_)) && s.timestamp.is_some_and(|ts| ts.trust.is_err())));

    // the DSS of the revision a document time stamp signs, larger than may be read (taken out
    // of the DSS later): a response there may lack its proof, the signature before is unknown
    let dts = p.tsa_at(NOW + 30);
    let big = sign_bytes(form, s, &opts("sig"), |_| Ok(()))
        .and_then(|x| {
            open(&x).and_then(|doc| {
                let mut up = Update::new(&doc);
                up.add_dss(&Dss { certs: Vec::new(), ocsps: vec![vec![0u8; 33 << 20]], crls: Vec::new() }).map_err(|e| format!("{e}"))?;
                up.timestamp(&dts, &TimestampOptions::default()).map_err(|e| format!("{e}"))
            })
        })
        .and_then(|x| {
            update(&x, |u| {
                change_catalog(u, |_, cat| {
                    let mut d = Dict::new();
                    d.insert("Type", Object::name("DSS"));
                    cat.insert("DSS", Object::Dict(d));
                    Ok(())
                })
            })
        });
    let r = big.and_then(|x| open(&x)).map(|d| check_at(&d, p, NOW + 60).signatures).ok();
    let (sig, ts) = (r.as_ref().and_then(|l| l.iter().find(|s| s.field == "sig")), r.as_ref().and_then(|l| l.iter().find(|s| s.kind == SigKind::DocTimeStamp)));
    t.check(&format!("review 7: the DSS a document time stamp signs read in part: the signature before unknown ({:?})", sig.map(|s| &s.status)), sig.is_some_and(|s| matches!(&s.status, Status::Unknown(w) if w.contains("a revision a document time stamp signs"))));
    t.check(&format!("review 7: the document time stamp itself valid ({:?})", ts.map(|s| &s.status)), ts.is_some_and(valid));

    // a response saying the signer was revoked, in the DSS a document time stamp signs and
    // taken out of the DSS later: still checked, the signature invalid; with the DSS kept, the
    // same
    for (name, drop, want) in [("taken out later", true, "invalid"), ("kept", false, "invalid")] {
        let file = sign_bytes(form, s, &opts("sig"), |_| Ok(()))
            .and_then(|x| {
                open(&x).and_then(|doc| {
                    let mut up = Update::new(&doc);
                    up.add_dss(&Dss { certs: Vec::new(), ocsps: vec![ocsp_revoked(p, NOW - 100)], crls: Vec::new() }).map_err(|e| format!("{e}"))?;
                    up.timestamp(&dts, &TimestampOptions::default()).map_err(|e| format!("{e}"))
                })
            })
            .and_then(|x| {
                if !drop {
                    return Ok(x);
                }
                update(&x, |u| {
                    change_catalog(u, |_, cat| {
                        let mut d = Dict::new();
                        d.insert("Type", Object::name("DSS"));
                        cat.insert("DSS", Object::Dict(d));
                        Ok(())
                    })
                })
            });
        let r = file.and_then(|x| sig_of(&x)).ok().flatten();
        t.eq(&format!("review 7: a response of the signer revoked in the DSS a document time stamp signs, {name} ({})", say(&r)), r.as_ref().map(verdict), Some(want));
    }
    review8(t, p, form, s);
}

/// a text field's dictionary that is its own widget on page 1 (no /Parent)
fn text_widget(u: &Update, name: &str, rect: [i64; 4]) -> Result<Dict, pdf::read::Error> {
    let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
    let mut f = annot("Widget", rect);
    f.insert("FT", Object::name("Tx"));
    f.insert("T", Object::String(name.as_bytes().to_vec()));
    f.insert("P", Object::Ref(page));
    Ok(f)
}

fn review8(t: &mut T, p: &Pki, form: &[u8], s: &KeySigner) {
    let first = |x: &[u8]| open(x).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
    let certified = |mdp: Mdp| SignOptions { certify: Some(mdp), ..opts("sig") };
    let say = |r: &Option<sign::SignatureCheck>| format!("{:?}", r.as_ref().map(|s| (&s.status, &s.changes)));
    let fill = |x: &[u8]| update(x, |u| u.set_field("person.city", FieldValue::Text("Graz")));

    // 1000 fields sharing one /Kids of 300 widgets, there when it was signed: walking them all
    // would keep 300 000 widgets; the form is walked in part, the comparison unknown
    let shared = update(form, |u| {
        let mut ws = Vec::new();
        for _ in 0..300 {
            ws.push(Object::Ref(u.add(Object::Dict(annot("Widget", [0, 0, 1, 1])))?));
        }
        let kids = u.add(Object::Array(ws))?;
        let mut list = Vec::new();
        for i in 0..1000 {
            let mut f = Dict::new();
            f.insert("T", Object::String(format!("viele{i}").into_bytes()));
            f.insert("FT", Object::name("Tx"));
            f.insert("Kids", Object::Ref(kids));
            list.push(Object::Ref(u.add(Object::Dict(f))?));
        }
        change_form(u, |u, f| {
            let mut fields = match f.get("Fields").map(|o| u.resolve(o)) {
                Some(Object::Array(a)) => a,
                _ => Vec::new(),
            };
            fields.extend(list);
            f.insert("Fields", Object::Array(fields));
            Ok(())
        })
    });
    let r = shared.and_then(|x| sign_bytes(&x, s, &opts("sig"), |_| Ok(()))).and_then(|x| fill(&x)).and_then(|x| first(&x)).ok().flatten();
    t.check(&format!("review 8: 1000 fields sharing a /Kids of 300 widgets: unknown ({:?})", r.as_ref().map(|s| &s.status)), r.is_some_and(|s| matches!(s.status, Status::Unknown(_))));

    // a widget of no field without an appearance, its /Parent a field outside the form whose
    // /V changes later (a viewer shows the new value): a change of the widget
    let mut ext = None;
    let orphan = update(form, |u| {
        let mut x = Dict::new();
        x.insert("FT", Object::name("Tx"));
        x.insert("V", Object::String(b"Alt".to_vec()));
        let xr = u.add(Object::Dict(x))?;
        ext = Some(xr);
        let mut w = annot("Widget", [300, 300, 400, 320]);
        w.insert("Parent", Object::Ref(xr));
        put_annot(u, w).map(|_| ())
    });
    let r = orphan
        .and_then(|x| sign_bytes(&x, s, &opts("sig"), |_| Ok(())))
        .and_then(|x| {
            update(&x, |u| {
                let xr = ext.ok_or(damaged("no parent"))?;
                let mut d = dict_of(u, xr);
                d.insert("V", Object::String(b"Neu".to_vec()));
                u.set(xr, Object::Dict(d))
            })
        })
        .and_then(|x| first(&x))
        .ok()
        .flatten();
    t.eq(&format!("review 8: a widget of no field, its /Parent's /V changed ({})", say(&r)), r.as_ref().map(verdict), Some("invalid"));

    // page 1's /Parent turned to a new node with /Rotate 90 (the tree's /Kids as they were): a
    // reader going up rotates it, even under DocMDP 1
    let r = sign_bytes(form, s, &certified(Mdp::NoChanges), |_| Ok(()))
        .and_then(|x| {
            update(&x, |u| {
                let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
                let mut pd = dict_of(u, page);
                let mut node = Dict::new();
                node.insert("Type", Object::name("Pages"));
                node.insert("Kids", Object::Array(vec![Object::Ref(page)]));
                node.insert("Count", Object::Int(1));
                node.insert("Rotate", Object::Int(90));
                if let Some(up) = pd.get("Parent").cloned() {
                    node.insert("Parent", up);
                }
                pd.insert("Parent", Object::Ref(u.add(Object::Dict(node))?));
                u.set(page, Object::Dict(pd))
            })
        })
        .and_then(|x| first(&x))
        .ok()
        .flatten();
    t.eq(&format!("review 8: page 1's /Parent turned to a node with /Rotate 90, DocMDP 1 ({})", say(&r)), r.as_ref().map(verdict), Some("invalid"));

    // a widget of no field made a /Stamp, its appearance replaced: still a widget's change
    let orphan = update(form, |u| {
        let mut w = annot("Widget", [300, 300, 320, 320]);
        w.insert("NM", Object::String(b"waise8".to_vec()));
        w.insert("AP", appearance(u, b"0 0 1 rg 0 0 20 20 re f")?);
        put_annot(u, w).map(|_| ())
    });
    let r = orphan
        .and_then(|x| sign_bytes(&x, s, &opts("sig"), |_| Ok(())))
        .and_then(|x| {
            update(&x, |u| {
                let page = u.document().pages()[0].obj.ok_or(damaged("page"))?;
                let annots = match dict_of(u, page).get("Annots").map(|o| u.resolve(o)) {
                    Some(Object::Array(a)) => a,
                    _ => Vec::new(),
                };
                let w = annots.iter().filter_map(Object::as_ref).find(|&r| dict_of(u, r).get("NM").is_some_and(|n| u.resolve(n).as_bytes() == Some(b"waise8"))).ok_or(damaged("no widget waise8"))?;
                let ap = appearance(u, b"1 0 0 rg 0 0 600 800 re f")?;
                let mut d = dict_of(u, w);
                d.insert("Subtype", Object::name("Stamp"));
                d.insert("AP", ap);
                u.set(w, Object::Dict(d))
            })
        })
        .and_then(|x| first(&x))
        .ok()
        .flatten();
    t.eq(&format!("review 8: a widget of no field made a /Stamp, its appearance replaced ({})", say(&r)), r.as_ref().map(verdict), Some("invalid"));

    // 1500 direct annotations replaced by 1500 others whose keys differ (a key missing decides
    // each comparison): every attempt to match them costs, past the budget unknown
    let many = |key: &str| -> Vec<Object> {
        (0..1500)
            .map(|i| {
                let mut a = annot("Text", [5, 5, 10, 10]);
                a.insert(key, Object::Int(i));
                Object::Dict(a)
            })
            .collect()
    };
    let before = update(form, |u| page_annots(u, |_, list| list.extend(many("Alt"))));
    let r = before
        .and_then(|x| sign_bytes(&x, s, &certified(Mdp::Annotate), |_| Ok(())))
        .and_then(|x| {
            update(&x, |u| {
                page_annots(u, |_, list| {
                    list.retain(|o| o.as_ref().is_some());
                    list.extend(many("Neu"));
                })
            })
        })
        .and_then(|x| first(&x))
        .ok()
        .flatten();
    t.check(&format!("review 8: 1500 direct annotations replaced by 1500 others: unknown ({:?})", r.as_ref().map(|s| &s.status)), r.is_some_and(|s| matches!(s.status, Status::Unknown(_))));

    // a field whose /Parent was a dictionary outside the form already, locked: that parent's /V
    // changed later (a viewer shows it)
    let mut ext = None;
    let base = update(form, |u| {
        let mut x = Dict::new();
        x.insert("FT", Object::name("Tx"));
        x.insert("V", Object::String(b"Alt".to_vec()));
        let xr = u.add(Object::Dict(x))?;
        ext = Some(xr);
        let mut f = text_widget(u, "fremd", [300, 300, 400, 320])?;
        f.insert("Parent", Object::Ref(xr));
        let fr = put_annot(u, f)?;
        add_field_first(u, fr)
    });
    let names = ["fremd"];
    let r = base
        .and_then(|x| sign_bytes(&x, s, &SignOptions { lock: Some(Lock::Include(&names)), ..opts("sig") }, |_| Ok(())))
        .and_then(|x| {
            update(&x, |u| {
                let xr = ext.ok_or(damaged("no parent"))?;
                let mut d = dict_of(u, xr);
                d.insert("V", Object::String(b"Neu".to_vec()));
                u.set(xr, Object::Dict(d))
            })
        })
        .and_then(|x| first(&x))
        .ok()
        .flatten();
    t.eq(&format!("review 8: a field of a /Parent outside the form, locked, that parent's /V changed ({})", say(&r)), r.as_ref().map(verdict), Some("invalid"));

    // a locked field put below a new parent without a name (its full name stays) that gives it
    // another /DA
    let base = update(form, |u| {
        let mut f = text_widget(u, "solo", [300, 330, 400, 350])?;
        f.insert("V", Object::String(b"a".to_vec()));
        let fr = put_annot(u, f)?;
        add_field_first(u, fr)
    });
    let names = ["solo"];
    let r = base
        .and_then(|x| sign_bytes(&x, s, &SignOptions { lock: Some(Lock::Include(&names)), ..opts("sig") }, |_| Ok(())))
        .and_then(|x| {
            update(&x, |u| {
                let solo = field_named(u, "solo").ok_or(damaged("no field solo"))?;
                let mut pd = Dict::new();
                pd.insert("Kids", Object::Array(vec![Object::Ref(solo)]));
                pd.insert("DA", Object::String(b"/Helv 40 Tf 1 0 0 rg".to_vec()));
                let pr = u.add(Object::Dict(pd))?;
                let mut d = dict_of(u, solo);
                d.insert("Parent", Object::Ref(pr));
                u.set(solo, Object::Dict(d))?;
                change_form(u, |u, f| {
                    let fields = match f.get("Fields").map(|o| u.resolve(o)) {
                        Some(Object::Array(a)) => a,
                        _ => Vec::new(),
                    };
                    let fields = fields.into_iter().map(|o| if o.as_ref() == Some(solo) { Object::Ref(pr) } else { o }).collect();
                    f.insert("Fields", Object::Array(fields));
                    Ok(())
                })
            })
        })
        .and_then(|x| first(&x))
        .ok()
        .flatten();
    t.eq(&format!("review 8: a locked field put below a new parent without a name ({})", say(&r)), r.as_ref().map(verdict), Some("invalid"));

    // what the signer writes: a field's /Lock an indirect object (ISO 32000-1, Table 232), a
    // FieldMDP reference with /Data the catalog (Table 253); a new field's name without a period
    let all = Lock::All;
    if let Some(b) = t.ok("review 8: signed with a lock", sign_bytes(form, s, &SignOptions { lock: Some(all), ..opts("sig") }, |_| Ok(()))) {
        let found = open(&b).map(|doc| {
            let u = Update::new(&doc);
            let f = field_named(&u, "sig").map(|r| dict_of(&u, r)).unwrap_or_default();
            let lock_indirect = matches!(f.get("Lock"), Some(Object::Ref(_)));
            let root = doc.trailer().get("Root").and_then(Object::as_ref);
            let sig = f.get("V").map(|v| u.resolve(v)).and_then(|v| v.as_dict().cloned()).unwrap_or_default();
            let data = match sig.get("Reference").map(|r| u.resolve(r)) {
                Some(Object::Array(a)) => a.iter().filter_map(|r| u.resolve(r).as_dict().cloned()).find(|r| r.is("TransformMethod", "FieldMDP")).and_then(|r| r.get("Data").and_then(Object::as_ref)),
                _ => None,
            };
            (lock_indirect, data.is_some() && data == root)
        });
        t.check(&format!("review 8: the field's /Lock indirect, FieldMDP's /Data the catalog ({found:?})"), found.as_ref().is_ok_and(|&(l, d)| l && d));
    }
    for name in ["grp.neu", ""] {
        t.check(&format!("review 8: a new signature field named {name:?} refused"), sign_bytes(form, s, &opts(name), |_| Ok(())).is_err_and(|e| e.contains("period")));
    }
    let tsa = p.tsa_at(NOW + 30);
    let dotted = open(form).and_then(|doc| Update::new(&doc).timestamp(&tsa, &TimestampOptions { field: "a.b", ..TimestampOptions::default() }).map_err(|e| format!("{e}")));
    t.check(&format!("review 8: a document time stamp into a new field \"a.b\" refused ({:?})", dotted.as_ref().err()), dotted.is_err_and(|e| e.contains("period")));
}

// ---------------------------------------------------------------------- --sign, --verify, --p12-make

fn args_all(name: &str) -> Vec<String> {
    let a = plat::args();
    let mut out = Vec::new();
    let mut i = 1;
    while i + 1 < a.len() {
        if a[i] == name {
            out.push(a[i + 1].clone());
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

fn say(r: Result<String, String>) -> i32 {
    match r {
        Ok(s) => {
            plat::write_stdout(s.as_bytes());
            0
        }
        Err(e) => {
            plat::write_stdout(format!("pdftest: {e}\n").as_bytes());
            1
        }
    }
}

/// --sign IN --out OUT --p12 FILE --p12-password PW
pub fn sign_cli(path: &str) -> i32 {
    say((|| -> Result<String, String> {
        let out = plat::arg_value("--out").ok_or("--out is missing")?;
        let data = plat::read_file(path).ok_or(format!("cannot read {path}"))?;
        let p12 = plat::read_file(&plat::arg_value("--p12").ok_or("--p12 is missing")?).ok_or("cannot read the PKCS #12 file")?;
        let s = KeySigner::from_pkcs12(&p12, &plat::arg_value("--p12-password").unwrap_or_default())?;
        let tsa = match plat::arg_value("--tsa-p12") {
            Some(f) => {
                let b = plat::read_file(&f).ok_or("cannot read the TSA's PKCS #12 file")?;
                Some(x509::pkcs12::parse(&b, &plat::arg_value("--p12-password").unwrap_or_default())?)
            }
            None => None,
        };
        let now = plat::unix_time_ns().div_euclid(1_000_000_000);
        let serial = serial_arg()?;
        let stamp = |req: &[u8]| -> Result<Vec<u8>, String> {
            let t = tsa.as_ref().ok_or("no TSA")?;
            Ok(TimeStampBuilder::new(now, serial).respond(req, &t.cert, &t.chain, &t.key, &[]))
        };
        let field = plat::arg_value("--field").unwrap_or_else(|| String::from("Signature1"));
        let reason = plat::arg_value("--reason");
        let certify = match plat::arg_value("--certify").as_deref() {
            Some("1") => Some(Mdp::NoChanges),
            Some("2") => Some(Mdp::FormFill),
            Some("3") => Some(Mdp::Annotate),
            None => None,
            Some(x) => return Err(format!("--certify {x}: 1, 2 or 3")),
        };
        let format = match plat::arg_value("--format").as_deref() {
            None | Some("pades") => Format::Pades,
            Some("pkcs7") => Format::Pkcs7,
            Some(x) => return Err(format!("--format {x}: pades or pkcs7")),
        };
        let visible = plat::args().iter().any(|a| a == "--visible").then_some(Visible { page: 0, rect: [36.0, 36.0, 236.0, 96.0], text: None });
        let o = SignOptions { field: &field, reason: reason.as_deref(), certify, format, visible, timestamp: if tsa.is_some() { Some(&stamp) } else { None }, ..SignOptions::default() };
        let doc = Document::open_with(data, &Options { password: plat::arg_value("--password").unwrap_or_default(), ..Options::default() }).map_err(|e| format!("{e}"))?;
        let b = Update::new(&doc).sign(&s, &o).map_err(|e| format!("{e}"))?;
        if !plat::write_file(&out, &b) {
            return Err(format!("cannot write {out}"));
        }
        Ok(format!("pdftest: {} bytes -> {out}\n", b.len()))
    })())
}

/// a text column of --verify: a tab, a line feed, a carriage return and the backslash as `\t`,
/// `\n`, `\r` and `\\` (tools/pdf_sign_cases.py unescapes them)
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out
}

/// --serial N, else a random one of 63 bits: each token of a TSA has a serial number of its own
/// (RFC 3161 2.4.2).  This is a test TSA that keeps no count across runs: a given --serial is
/// the caller's to keep unique (pdf_sign_cases.py takes the random one)
fn serial_arg() -> Result<u64, String> {
    match plat::arg_value("--serial") {
        Some(n) => n.parse().map_err(|_| format!("--serial {n}: a number")),
        None => Ok(u64::from_be_bytes(plat::random_bytes::<8>()) >> 1),
    }
}

/// --verify IN: a line per signature, tab-separated: field, kind, sub filter, status, signer,
/// revision/revisions, time stamp, changes (text columns escaped: esc).  A search for the
/// signature fields that stopped early (Report::complete false) adds a last line that begins
/// with "#" and has no tab, and the exit code is 2
pub fn verify_cli(path: &str) -> i32 {
    let mut incomplete = false;
    let code = say((|| -> Result<String, String> {
        let data = plat::read_file(path).ok_or(format!("cannot read {path}"))?;
        let doc = Document::open_with(data, &Options { password: plat::arg_value("--password").unwrap_or_default(), ..Options::default() }).map_err(|e| format!("{e}"))?;
        let mut anchors = Vec::new();
        for f in args_all("--anchor") {
            let b = plat::read_file(&f).ok_or(format!("cannot read {f}"))?;
            anchors.push(Cert::parse(&b).ok_or(format!("{f} is no DER certificate"))?);
        }
        let r = sign::verify(&doc, &Trust { anchors: &anchors, ..Trust::default() });
        let mut out = String::new();
        for s in &r.signatures {
            let status = match &s.status {
                Status::Valid => String::from("valid"),
                Status::Invalid(w) => format!("invalid: {w}"),
                Status::Unknown(w) => format!("unknown: {w}"),
            };
            let kind = match s.kind {
                SigKind::Approval => String::from("approval"),
                SigKind::Certification(p) => format!("certification {p}"),
                SigKind::DocTimeStamp => String::from("doctimestamp"),
            };
            let ts = s.timestamp.as_ref().map_or(String::from("-"), |t| format!("{}{}", t.time, if t.trust.is_ok() { "" } else { " (untrusted)" }));
            let changes: Vec<String> = s.changes.iter().map(|c| format!("{c:?}")).collect();
            out.push_str(&format!("{}\t{kind}\t{}\t{}\t{}\t{}/{}\t{ts}\t{}\n", esc(&s.field), esc(&s.sub_filter), esc(&status), esc(s.signer.as_ref().map_or("-", |c| c.subject_cn.as_str())), s.revision, s.revisions, esc(&changes.join("; "))));
        }
        if !r.complete {
            incomplete = true;
            out.push_str("# incomplete: the form is deeper or larger than is walked, signatures may be left out\n");
        }
        Ok(out)
    })());
    if code == 0 && incomplete { 2 } else { code }
}

/// --ts-reply REQ --out RESP --tsa-p12 FILE --p12-password PW: the TSA of that PKCS #12 answers
pub fn ts_reply_cli(path: &str) -> i32 {
    say((|| -> Result<String, String> {
        let out = plat::arg_value("--out").ok_or("--out is missing")?;
        let req = plat::read_file(path).ok_or(format!("cannot read {path}"))?;
        let f = plat::arg_value("--tsa-p12").ok_or("--tsa-p12 is missing")?;
        let b = plat::read_file(&f).ok_or("cannot read the TSA's PKCS #12 file")?;
        let tsa = x509::pkcs12::parse(&b, &plat::arg_value("--p12-password").unwrap_or_default())?;
        let now = plat::unix_time_ns().div_euclid(1_000_000_000);
        let resp = TimeStampBuilder::new(now, serial_arg()?).respond(&req, &tsa.cert, &tsa.chain, &tsa.key, &[]);
        if !plat::write_file(&out, &resp) {
            return Err(format!("cannot write {out}"));
        }
        Ok(format!("pdftest: {} bytes -> {out}\n", resp.len()))
    })())
}

/// --p12-make OUT --password PW: a fresh P-256 key with a self-signed certificate for documents;
/// the key, the salts and the IV from the system's random numbers
pub fn p12_make_cli(path: &str) -> i32 {
    say((|| -> Result<String, String> {
        let k = PrivateKey::generate_ecdsa(Curve::P256, &mut |b: &mut [u8]| plat::fill_random(b));
        let now = plat::unix_time_ns().div_euclid(1_000_000_000);
        let c = cert(&k, "JFLib p12 test", 40, None, false, &[eku(DOC_SIGNING, false)], now - 3600, now + 30 * 86_400);
        let b = x509::pkcs12::build(&k, &c, &[], &plat::arg_value("--password").unwrap_or_default(), Some("JFLib p12 test"), &mut |b: &mut [u8]| plat::fill_random(b)).ok_or("not built")?;
        if !plat::write_file(path, &b) {
            return Err(format!("cannot write {path}"));
        }
        Ok(format!("pdftest: {} bytes -> {path}\n", b.len()))
    })())
}

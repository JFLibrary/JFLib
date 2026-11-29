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
//   build/win/pdftest.exe --ts-reply REQ --out RESP --tsa-p12 FILE --p12-password PW
//                                          a TimeStampReq answered by a private TSA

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
    if let Ok(sample) = crate::sample::build() {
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
    if let Ok(mut d) = crate::rform::writer_form_doc(None) {
        d.set_encryption(Some(pdf::Encryption::aes256("u", "o").with_seed([3; 32])));
        if let Ok(enc) = d.write() {
            let signed = Document::open_with(enc.clone(), &Options { password: "u".into(), ..Options::default() }).map_err(|e| format!("{e}")).and_then(|doc| Update::new(&doc).sign(&s, &opts("sig")).map_err(|e| format!("{e}")));
            if let Some(b) = t.ok("basics: an encrypted document signed", signed) {
                let d = Document::open_with(b.clone(), &Options { password: "u".into(), ..Options::default() });
                t.check("basics: encrypted, valid", d.as_ref().is_ok_and(|d| d.is_encrypted() && check_at(d, p, NOW + 60).signatures.first().is_some_and(valid)));
            }
        }
    }
    // two steps: prepare, sign elsewhere, finish
    if let Ok(doc) = open(form) {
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
    if let Ok(once) = sign_bytes(form, &s, &opts("sig"), |_| Ok(())) {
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
    let Ok(sample) = crate::sample::build() else { return };
    let rsa = crypto::rsa::PrivateKey::generate(2048, &mut rand(11)).and_then(PrivateKey::rsa);
    let cases: Vec<(&str, Option<PrivateKey>, Option<SigAlg>, crypto::HashAlg)> = vec![
        ("p384", Some(PrivateKey::generate_ecdsa(Curve::P384, &mut rand(12))), None, crypto::HashAlg::Sha384),
        ("ed25519", Some(PrivateKey::from(Keypair::from_seed(&[13; 32]))), None, crypto::HashAlg::Sha256),
        ("rsa", rsa.clone(), None, crypto::HashAlg::Sha256),
        ("rsa-pss", rsa, Some(SigAlg::RsaPss(crypto::HashAlg::Sha256, Some(32))), crypto::HashAlg::Sha256),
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
}

fn timestamps(t: &mut T, p: &Pki, form: &[u8]) {
    let tsa = p.tsa_at(NOW + 30);
    let Some(s) = t.ok("time stamp: the signer", p.key_signer()) else { return };
    let o = SignOptions { timestamp: Some(&tsa), ..opts("sig") };
    let Some(b) = t.ok("time stamp: signed with one", sign_bytes(form, &s, &o, |_| Ok(()))) else { return };
    let Ok(doc) = open(&b) else { return };
    let r = check_at(&doc, p, NOW + 60);
    let s0 = r.signatures.first();
    t.check("time stamp: valid", s0.is_some_and(valid));
    t.check("time stamp: read and trusted", s0.is_some_and(|s| s.timestamp.as_ref().is_some_and(|ts| ts.time == NOW + 30 && ts.trust.is_ok())));
    // the signer's certificate expired since: the time stamp's time counts
    let k = ec(30);
    let short = cert(&k, "short-lived", 30, Some((&p.ca, &p.ca_key)), false, &[eku(DOC_SIGNING, false)], NOW - 3600, NOW + 3600);
    if let Ok(sk) = KeySigner::new(k, short, vec![p.ca.clone()]) {
        let with = sign_bytes(form, &sk, &o, |_| Ok(())).and_then(|b| open(&b)).map(|d| check_at(&d, p, NOW + 30 * 86_400));
        t.check("time stamp: an expired certificate with one: valid", with.is_ok_and(|r| r.signatures.first().is_some_and(valid)));
        let without = sign_bytes(form, &sk, &opts("sig"), |_| Ok(())).and_then(|b| open(&b)).map(|d| check_at(&d, p, NOW + 30 * 86_400));
        t.check("time stamp: an expired certificate without: unknown", without.is_ok_and(|r| r.signatures.first().is_some_and(|s| matches!(s.status, Status::Unknown(_)))));
    }
    // a TSA that answers another imprint is refused when signing
    let wrong = |_: &[u8]| Ok(TimeStampBuilder::new(NOW, 1).respond(&x509::cms::timestamp_request(crypto::HashAlg::Sha256, &[0; 32], None, true), &p.tsa, &[], &p.tsa_key, &[]));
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
        t.eq(&format!("certify {n}: a field filled in"), r.ok().flatten().map(|s| valid(&s)), Some(n >= 2));
        // an annotation added after it
        let annotated = update(&b, |u| add_annotation(u));
        let r = annotated.and_then(|f| first(&f));
        t.eq(&format!("certify {n}: an annotation added"), r.ok().flatten().map(|s| valid(&s)), Some(n >= 3));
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
    if let Ok(once) = sign_bytes(form, &s, &opts("sig"), |_| Ok(())) {
        let o = SignOptions { certify: Some(Mdp::FormFill), ..opts("zweite") };
        t.check("certify: not as the second signature", sign_bytes(&once, &s, &o, |_| Ok(())).is_err());
    }
    // FieldMDP: a locked field filled in after it is a change not allowed, another one is
    let names = ["person.name"];
    let o = SignOptions { lock: Some(Lock::Include(&names)), ..opts("sig") };
    if let Some(b) = t.ok("lock: signed", sign_bytes(form, &s, &o, |_| Ok(()))) {
        let first = |b: &[u8]| open(b).map(|d| check_at(&d, p, NOW + 60).signatures.into_iter().next());
        let locked = update(&b, |u| u.set_field("person.name", FieldValue::Text("Anders"))).and_then(|f| first(&f));
        t.eq("lock: the locked field filled in: invalid", locked.ok().flatten().map(|s| valid(&s)), Some(false));
        let free = update(&b, |u| u.set_field("person.city", FieldValue::Text("Linz"))).and_then(|f| first(&f));
        t.eq("lock: another field filled in: valid", free.ok().flatten().map(|s| valid(&s)), Some(true));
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
    let Ok(b) = sign_bytes(form, &s, &opts("sig"), |_| Ok(())) else { return };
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
    let Ok(doc) = open(&b) else { return };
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
        let Ok(d) = open(&lta) else { continue };
        let r = check_at(&d, p, NOW + 60);
        t.eq(&format!("B-LTA {name}: two"), r.signatures.len(), 2);
        let first = r.signatures.iter().find(|s| s.field == "sig");
        let doc_ts = r.signatures.iter().find(|s| s.kind == SigKind::DocTimeStamp);
        t.eq(&format!("B-LTA {name}: the signature (P1, DSS and a time stamp after it)"), first.map(valid), Some(want));
        t.check(&format!("B-LTA {name}: its revocation"), first.is_some_and(|s| matches!((s.revocation, want), (Revocation::Good(_), true) | (Revocation::Revoked(_), false))));
        t.check(&format!("B-LTA {name}: the document time stamp valid"), doc_ts.is_some_and(valid));
    }
}

fn hostile(t: &mut T, p: &Pki, form: &[u8]) {
    let Some(s) = t.ok("hostile: the signer", p.key_signer()) else { return };
    let Ok(b) = sign_bytes(form, &s, &opts("sig"), |_| Ok(())) else { return };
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
    let ms = (plat::time_us() - t0) / 1000;
    t.check(&format!("hostile: 300 mutated signed files without a panic ({invalid} not valid, {ms} ms)"), ms < 60_000 && invalid > 100);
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
        let stamp = |req: &[u8]| -> Result<Vec<u8>, String> {
            let t = tsa.as_ref().ok_or("no TSA")?;
            Ok(TimeStampBuilder::new(now, 1).respond(req, &t.cert, &t.chain, &t.key, &[]))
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

/// --verify IN: a line per signature, tab-separated: field, kind, sub filter, status, signer,
/// revision/revisions, time stamp, changes
pub fn verify_cli(path: &str) -> i32 {
    say((|| -> Result<String, String> {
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
            out.push_str(&format!("{}\t{kind}\t{}\t{status}\t{}\t{}/{}\t{ts}\t{}\n", s.field, s.sub_filter, s.signer.as_ref().map_or("-", |c| c.subject_cn.as_str()), s.revision, s.revisions, changes.join("; ")));
        }
        Ok(out)
    })())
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
        let resp = TimeStampBuilder::new(now, 3).respond(&req, &tsa.cert, &tsa.chain, &tsa.key, &[]);
        if !plat::write_file(&out, &resp) {
            return Err(format!("cannot write {out}"));
        }
        Ok(format!("pdftest: {} bytes -> {out}\n", resp.len()))
    })())
}

/// --p12-make OUT --password PW: a fresh P-256 key with a self-signed certificate for documents
pub fn p12_make_cli(path: &str) -> i32 {
    say((|| -> Result<String, String> {
        let mut seed = [0u8; 1];
        plat::fill_random(&mut seed);
        let k = ec(seed[0] | 1);
        let now = plat::unix_time_ns().div_euclid(1_000_000_000);
        let c = cert(&k, "JFLib p12 test", 40, None, false, &[eku(DOC_SIGNING, false)], now - 3600, now + 30 * 86_400);
        let mut r = rand(seed[0]);
        let b = x509::pkcs12::build(&k, &c, &[], &plat::arg_value("--password").unwrap_or_default(), Some("JFLib p12 test"), &mut r).ok_or("not built")?;
        if !plat::write_file(path, &b) {
            return Err(format!("cannot write {path}"));
        }
        Ok(format!("pdftest: {} bytes -> {path}\n", b.len()))
    })())
}

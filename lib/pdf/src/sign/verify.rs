// sign::verify -- the signatures of a document checked (ISO 32000-2, 12.8; PAdES)
//
//   let report = sign::verify(&doc, &Trust { anchors: &roots, ..Trust::default() });
//   for s in &report.signatures { s.field, s.kind, s.status, s.signer, s.timestamp, s.changes .. }
//
// Each signature, in this order (the first failure decides):
//
//   structure    two byte ranges from 0, in order, not overlapping, within the file; the gap
//                between them exactly the hex string of this dictionary's /Contents, the
//                dictionary inside the signed bytes, the ranges ending where a revision ends
//                (against universal signature forgery and signature wrapping, Mladenov et al.
//                2019).  Failing: Invalid
//   format       adbe.pkcs7.detached, ETSI.CAdES.detached (a CMS SignedData of one signer),
//                ETSI.RFC3161 (a document time stamp); adbe.pkcs7.sha1, adbe.x509.rsa_sha1 and
//                SHA-1 digests: Unknown (not supported)
//   content      the digest of the ranges, the signer's certificate (in the CMS, the DSS or
//                Trust::extra), the signature over the signed attributes, the ESS attribute
//                naming that certificate (CAdES requires one): Invalid when wrong
//   time stamp   signatureTimeStampToken over the signature's value: its imprint, the TSA's
//                signature and ESS, its chain to the anchors (Usage::TimeStamp)
//   chain        x509::verify_chain(.., Usage::Document) at the time stamp's time when it holds,
//                else at Trust::now; no path to an anchor: Unknown
//   revocation   OCSP responses of the DSS, of Adobe's revocationInfoArchival attribute and of
//                Trust::ocsp, checked with x509::ocsp::check: revoked before that time: Invalid;
//                none: reported (Unknown with Trust::require_revocation); CRLs are reported, not
//                checked
//   changes      the revision it signs against the document now (diff.rs); a change above what
//                the document's certification allows (approval signatures without one: 3,
//                annotations) or touching a field its FieldMDP lock covers: Invalid
//
// Valid: all of that holds.  The claimed time (/M) is reported, not trusted.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crypto::HashAlg;
use x509::cms::{self, Ess, SignedData, OID_DATA};
use x509::{ocsp, verify_chain, Cert, Usage};

use super::diff;
use crate::read::{Dict, Document, FieldKind, Object, Ref};
use crate::Date;

/// what the signatures are checked against
#[derive(Clone, Copy, Debug, Default)]
pub struct Trust<'a> {
    /// the trusted roots
    pub anchors: &'a [Cert],
    /// more intermediate certificates
    pub extra: &'a [Cert],
    /// more OCSP responses (DER)
    pub ocsp: &'a [Vec<u8>],
    /// Unix seconds (None: now)
    pub now: Option<i64>,
    /// no revocation information makes a signature Unknown
    pub require_revocation: bool,
}

/// the verdict of a check
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Valid,
    /// a signature that does not hold: why
    Invalid(String),
    /// one that cannot be decided (no trusted root, an algorithm not supported, ...): why
    Unknown(String),
}

/// what kind of signature
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigKind {
    Approval,
    /// a certification with its DocMDP permission (1 to 3)
    Certification(u8),
    DocTimeStamp,
}

/// what was learned of the signer's certificate being revoked
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Revocation {
    /// an OCSP response said good (its thisUpdate)
    Good(i64),
    /// revoked since
    Revoked(i64),
    /// no OCSP response about it
    Unknown,
    /// only CRLs, which are not checked
    CrlsOnly,
}

/// a change after a signature (diff.rs)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Dss,
    FormFill(String),
    Signature(String),
    Annotation(String),
    Other(String),
}

impl Change {
    /// the DocMDP permission that allows it (0: always)
    pub fn level(&self) -> u8 {
        match self {
            Change::Dss => 0,
            Change::FormFill(_) | Change::Signature(_) => 2,
            Change::Annotation(_) => 3,
            Change::Other(_) => 4,
        }
    }
}

/// a time stamp checked
#[derive(Clone, Debug)]
pub struct Timestamp {
    /// Unix seconds
    pub time: i64,
    pub tsa: Cert,
    /// whether the TSA's chain reaches an anchor
    pub trust: Result<(), String>,
}

#[derive(Clone, Debug)]
pub struct SignatureCheck {
    pub field: String,
    pub kind: SigKind,
    pub sub_filter: String,
    pub status: Status,
    pub signer: Option<Cert>,
    /// /M as the file says (not checked)
    pub claimed_time: Option<Date>,
    pub timestamp: Option<Timestamp>,
    /// the signer's chain at the time it was checked
    pub chain: Result<(), String>,
    pub revocation: Revocation,
    /// the revision it signs (1: the first) and how many the file has
    pub revision: usize,
    pub revisions: usize,
    /// the whole file is signed (no revision after it)
    pub covers_file: bool,
    pub changes: Vec<Change>,
}

/// the signatures of a document checked, in the order of their revisions
#[derive(Clone, Debug)]
pub struct Report {
    pub signatures: Vec<SignatureCheck>,
}

/// the signature dictionary of a field: its reference (when indirect) and itself
fn sig_dict(doc: &Document, field: &Dict) -> (Option<Ref>, Dict) {
    let v = field.get("V").cloned().unwrap_or_default();
    let d = match doc.resolve(&v) {
        Object::Dict(d) => d,
        _ => Dict::new(),
    };
    (v.as_ref(), d)
}

fn hex_value(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// the structure of a signature's byte ranges: the ranges, or why not
fn structure(data: &[u8], br: &[(u64, u64)], contents: &[u8], at: Option<usize>, ends: &[usize]) -> Result<[(usize, usize); 2], String> {
    let [(s0, l0), (s1, l1)] = br else { return Err(String::from("a /ByteRange that is not two ranges")) };
    let (s0, l0, s1, l1) = (*s0 as usize, *l0 as usize, *s1 as usize, *l1 as usize);
    if s0 != 0 || l0 == 0 || s1 < l0 || s1.checked_add(l1).is_none_or(|e| e > data.len()) {
        return Err(String::from("a /ByteRange that does not lie in the file in order"));
    }
    // the gap: < hex > of exactly /Contents
    let gap = &data[l0..s1];
    if gap.len() < 2 || gap[0] != b'<' || gap[gap.len() - 1] != b'>' {
        return Err(String::from("the gap of /ByteRange is not the signature's hex string"));
    }
    let digits: Vec<u8> = gap[1..gap.len() - 1].iter().copied().filter(|c| !c.is_ascii_whitespace()).collect();
    if digits.len() % 2 != 0 || digits.chunks(2).any(|p| hex_value(p[0]).is_none() || hex_value(p[1]).is_none()) {
        return Err(String::from("the gap of /ByteRange is not a hex string"));
    }
    let value: Vec<u8> = digits.chunks(2).map(|p| hex_value(p[0]).unwrap_or(0) << 4 | hex_value(p[1]).unwrap_or(0)).collect();
    if value != contents {
        return Err(String::from("the gap of /ByteRange is not this signature's /Contents"));
    }
    // the dictionary begins in the first range
    if at.is_some_and(|a| a >= l0) {
        return Err(String::from("the signature dictionary is not in the signed bytes"));
    }
    let end = s1 + l1;
    if !ends.contains(&end) {
        return Err(String::from("the signed bytes do not end where a revision ends"));
    }
    Ok([(0, l0), (s1, l1)])
}

/// the DocMDP permission of the document's certification, from /Perms
fn certification(doc: &Document) -> Option<(Ref, u8)> {
    let perms = match doc.catalog().get("Perms").map(|p| doc.resolve(p)) {
        Some(Object::Dict(d)) => d,
        _ => return None,
    };
    let r = perms.get("DocMDP").and_then(Object::as_ref)?;
    let d = match doc.get(r) {
        Object::Dict(d) => d,
        _ => return None,
    };
    Some((r, mdp_of(doc, &d).unwrap_or(2)))
}

/// the /P of a signature's DocMDP reference
fn mdp_of(doc: &Document, sig: &Dict) -> Option<u8> {
    let Object::Array(refs) = doc.resolve(sig.get("Reference")?) else { return None };
    refs.iter().map(|r| doc.resolve(r)).filter_map(|r| r.as_dict().cloned()).find(|r| r.is("TransformMethod", "DocMDP")).map(|r| {
        let p = r.get("TransformParams").map(|p| doc.resolve(p)).and_then(|p| p.as_dict().and_then(|p| p.int("P"))).unwrap_or(2);
        p.clamp(1, 3) as u8
    })
}

/// which fields a field's /Lock covers (None: no lock)
fn lock_of(doc: &Document, field: &Dict) -> Option<(String, Vec<String>)> {
    let l = match doc.resolve(field.get("Lock")?) {
        Object::Dict(d) => d,
        _ => return None,
    };
    let action = l.name("Action").map(|a| String::from_utf8_lossy(a).into_owned()).unwrap_or_default();
    let names = match l.get("Fields").map(|f| doc.resolve(f)) {
        Some(Object::Array(a)) => a.iter().filter_map(|o| doc.resolve(o).as_bytes().map(crate::read::text_string)).collect(),
        _ => Vec::new(),
    };
    Some((action, names))
}

/// the field dictionaries of the signature fields, by name (fields() gives no dictionaries)
fn sig_fields(doc: &Document) -> Vec<(String, Dict)> {
    let mut out = Vec::new();
    let form = match doc.catalog().get("AcroForm").map(|f| doc.resolve(f)) {
        Some(Object::Dict(d)) => d,
        _ => return out,
    };
    let Object::Array(roots) = doc.resolve(form.get("Fields").unwrap_or(&Object::Null)) else { return out };
    let mut stack: Vec<(Object, String, u32)> = roots.into_iter().rev().map(|o| (o, String::new(), 0)).collect();
    let mut seen = alloc::collections::BTreeSet::new();
    let mut work = 0;
    while let Some((o, parent, depth)) = stack.pop() {
        work += 1;
        if depth > 32 || work > 100_000 {
            break;
        }
        if let Object::Ref(r) = o {
            if !seen.insert(r) {
                continue;
            }
        }
        let Object::Dict(d) = doc.resolve(&o) else { continue };
        let name = match d.get("T").map(|t| doc.resolve(t)) {
            Some(Object::String(s)) => {
                let t = crate::read::text_string(&s);
                if parent.is_empty() { t } else { format!("{parent}.{t}") }
            }
            _ => parent.clone(),
        };
        if let Some(Object::Array(kids)) = d.get("Kids").map(|k| doc.resolve(k)) {
            for k in kids.into_iter().rev() {
                stack.push((k, name.clone(), depth + 1));
            }
        }
        if d.contains("V") && doc.resolve(d.get("V").unwrap_or(&Object::Null)).as_dict().is_some_and(|v| v.contains("ByteRange")) {
            out.push((name, d));
        }
    }
    out
}

/// the streams of the DSS under a key, decoded
fn dss_items(doc: &Document, key: &str) -> Vec<Vec<u8>> {
    let dss = match doc.catalog().get("DSS").map(|d| doc.resolve(d)) {
        Some(Object::Dict(d)) => d,
        _ => return Vec::new(),
    };
    match dss.get(key).map(|k| doc.resolve(k)) {
        Some(Object::Array(a)) => a.iter().take(10_000).filter_map(|o| doc.resolve(o).as_stream().and_then(|s| doc.decode(s).ok())).collect(),
        _ => Vec::new(),
    }
}

pub fn verify(doc: &Document, trust: &Trust) -> Report {
    let now = trust.now.unwrap_or_else(super::now);
    let data = doc.data();
    let ends = doc.revision_ends();
    let dss_certs: Vec<Cert> = dss_items(doc, "Certs").iter().filter_map(|c| Cert::parse(c)).collect();
    let dss_ocsps = dss_items(doc, "OCSPs");
    let dss_crls = !dss_items(doc, "CRLs").is_empty();
    let cert_mdp = certification(doc);
    let mut out = Vec::new();
    // fields() names each signature; sig_fields gives their dictionaries
    let named: Vec<(String, Dict)> = sig_fields(doc);
    let read_sigs = doc.fields();
    for (name, field) in named {
        let Some(info) = read_sigs.iter().find(|f| f.name == name && f.kind == FieldKind::Signature).and_then(|f| f.signature.clone()) else { continue };
        let (sref, sd) = sig_dict(doc, &field);
        let doc_ts = sd.is("Type", "DocTimeStamp") || info.sub_filter == "ETSI.RFC3161";
        let kind = if doc_ts {
            SigKind::DocTimeStamp
        } else if let (Some((cr, p)), Some(r)) = (cert_mdp, sref) {
            if cr == r { SigKind::Certification(p) } else { SigKind::Approval }
        } else {
            SigKind::Approval
        };
        let at = sref.and_then(|r| match doc.xref_entries().get(&r.num) {
            Some(&(crate::read::xref::Entry::At(o), _)) => Some(o),
            _ => None,
        });
        let mut check = SignatureCheck {
            field: name.clone(),
            kind,
            sub_filter: info.sub_filter.clone(),
            status: Status::Valid,
            signer: None,
            claimed_time: info.time,
            timestamp: None,
            chain: Err(String::from("not checked")),
            revocation: Revocation::Unknown,
            revision: 0,
            revisions: ends.len(),
            covers_file: info.covers_file,
            changes: Vec::new(),
        };
        let r = match structure(data, &info.byte_range, &info.contents, at, &ends) {
            Ok(r) => r,
            Err(e) => {
                check.status = Status::Invalid(e);
                out.push(check);
                continue;
            }
        };
        let end = r[1].0 + r[1].1;
        check.revision = ends.iter().position(|&e| e == end).map_or(0, |i| i + 1);
        check.covers_file = end >= data.len() || data[end..].iter().all(u8::is_ascii_whitespace);
        let locked = lock_of(doc, &field);
        let status = if doc_ts { doc_timestamp(doc, &info.contents, &r, trust, &dss_certs, &mut check) } else { signature(doc, &info.contents, &info.sub_filter, &r, trust, now, &dss_certs, &dss_ocsps, dss_crls, &mut check) };
        check.status = status;
        // the changes after it
        if !check.covers_file && !matches!(check.status, Status::Invalid(_)) {
            match doc.revision(end) {
                Ok(old) => {
                    let lock = locked.clone();
                    let is_locked = |n: &str| match &lock {
                        Some((a, _)) if a == "All" => true,
                        Some((a, names)) if a == "Include" => names.iter().any(|x| x == n),
                        Some((a, names)) if a == "Exclude" => !names.iter().any(|x| x == n),
                        _ => false,
                    };
                    check.changes = diff::changes(&old, doc, &is_locked);
                    let allowed = match (kind, cert_mdp) {
                        (SigKind::Certification(p), _) => p,
                        (_, Some((_, p))) => p,
                        _ => 3,
                    };
                    let bad: Vec<String> = check
                        .changes
                        .iter()
                        .filter(|c| c.level() > allowed && !(kind == SigKind::DocTimeStamp && c.level() <= 3))
                        .map(|c| match c {
                            Change::Other(s) | Change::FormFill(s) | Change::Signature(s) | Change::Annotation(s) => s.clone(),
                            Change::Dss => String::from("the DSS"),
                        })
                        .collect();
                    if !bad.is_empty() && matches!(check.status, Status::Valid | Status::Unknown(_)) {
                        check.status = Status::Invalid(format!("changed after signing: {}", bad.join("; ")));
                    }
                }
                Err(_) => {
                    if check.status == Status::Valid {
                        check.status = Status::Unknown(String::from("the signed revision does not open"));
                    }
                }
            }
        }
        out.push(check);
    }
    out.sort_by_key(|c| c.revision);
    Report { signatures: out }
}

/// a CMS signature (adbe.pkcs7.detached, ETSI.CAdES.detached)
#[allow(clippy::too_many_arguments)]
fn signature(doc: &Document, contents: &[u8], sub_filter: &str, r: &[(usize, usize); 2], trust: &Trust, now: i64, dss_certs: &[Cert], dss_ocsps: &[Vec<u8>], dss_crls: bool, check: &mut SignatureCheck) -> Status {
    match sub_filter {
        "adbe.pkcs7.detached" | "ETSI.CAdES.detached" => {}
        "adbe.pkcs7.sha1" | "adbe.x509.rsa_sha1" => return Status::Unknown(format!("{sub_filter} (SHA-1, not supported)")),
        _ => return Status::Unknown(format!("a /SubFilter not supported: {sub_filter}")),
    }
    let Some(sd) = SignedData::parse(contents) else { return Status::Invalid(String::from("/Contents is no CMS SignedData")) };
    let [si] = sd.signers.as_slice() else { return Status::Invalid(String::from("a CMS of more or less than one signer")) };
    let hash = match si.hash() {
        Ok(h) => h,
        Err(e) => return Status::Unknown(String::from(e)),
    };
    let mut certs = sd.certificates();
    certs.extend(dss_certs.iter().cloned());
    certs.extend(trust.extra.iter().cloned());
    let Some(cert) = certs.iter().find(|c| si.is_for(c)).cloned() else { return Status::Unknown(String::from("the signer's certificate is not in the signature")) };
    check.signer = Some(cert.clone());
    let digest = super::digest_ranges(hash, doc.data(), r);
    let data: Option<Vec<u8>> = si.signed_der.is_none().then(|| r.iter().flat_map(|&(s, l)| doc.data()[s..s + l].iter().copied()).collect());
    match si.verify(&cert, OID_DATA, &digest, data.as_deref()) {
        Ok(Ess::None) if sub_filter == "ETSI.CAdES.detached" => return Status::Invalid(String::from("a CAdES signature without an ESS signing certificate")),
        Ok(_) => {}
        Err(e) => return Status::Invalid(String::from(e)),
    }
    // the time stamp over the signature's value
    let mut at = now;
    if let Some(token) = si.timestamp_token() {
        let imprint_hash = SignedData::parse(token).and_then(|t| t.econtent).and_then(|e| cms::TstInfo::parse(&e)).map_or(HashAlg::Sha256, |i| i.hash);
        match cms::verify_timestamp(token, imprint_hash, &imprint_hash.digest(&si.signature), &certs, trust.anchors) {
            Ok(v) => {
                if v.trust.is_ok() {
                    at = v.info.gen_time;
                }
                check.timestamp = Some(Timestamp { time: v.info.gen_time, tsa: v.signer, trust: v.trust });
            }
            Err(e) => return Status::Invalid(format!("its time stamp: {e}")),
        }
    }
    // the chain at that time
    let mut chain = alloc::vec![cert.clone()];
    chain.extend(certs.iter().filter(|c| c.der != cert.der).cloned());
    check.chain = verify_chain(&chain, trust.anchors, at, None, Usage::Document);
    // revocation: OCSP responses about the signer
    let mut ocsps: Vec<Vec<u8>> = dss_ocsps.to_vec();
    let mut crls = dss_crls;
    if let Some(v) = si.attr(cms::OID_REVOCATION_INFO_ARCHIVAL) {
        let (c, o) = cms::revocation_info_archival(v);
        crls |= !c.is_empty();
        ocsps.extend(o);
    }
    ocsps.extend(trust.ocsp.iter().cloned());
    if let Some(issuer) = chain.iter().find(|i| i.subject == cert.issuer && cert.signed_by(i)) {
        for o in &ocsps {
            let resp = ocsp::check(o, &cert, issuer, now).or_else(|_| ocsp::check(o, &cert, issuer, at));
            match resp.map(|r| (r.status, r.this_update)) {
                Ok((ocsp::Status::Good, t)) => check.revocation = Revocation::Good(t),
                Ok((ocsp::Status::Revoked { time, .. }, _)) => {
                    check.revocation = Revocation::Revoked(time);
                    break;
                }
                _ => continue,
            }
        }
    }
    if check.revocation == Revocation::Unknown && crls {
        check.revocation = Revocation::CrlsOnly;
    }
    if let Revocation::Revoked(t) = check.revocation {
        if t <= at {
            return Status::Invalid(String::from("the signer's certificate was revoked when it signed"));
        }
    }
    if let Err(e) = &check.chain {
        return Status::Unknown(format!("its certificate: {e}"));
    }
    if trust.require_revocation && !matches!(check.revocation, Revocation::Good(_)) {
        return Status::Unknown(String::from("no revocation information about its certificate"));
    }
    Status::Valid
}

/// a document time stamp (ETSI.RFC3161): the token over the digest of the ranges
fn doc_timestamp(doc: &Document, contents: &[u8], r: &[(usize, usize); 2], trust: &Trust, dss_certs: &[Cert], check: &mut SignatureCheck) -> Status {
    let Some(sd) = SignedData::parse(contents) else { return Status::Invalid(String::from("/Contents is no time stamp token")) };
    let Some(info) = sd.econtent.as_deref().and_then(cms::TstInfo::parse) else { return Status::Invalid(String::from("/Contents is no time stamp token")) };
    let digest = super::digest_ranges(info.hash, doc.data(), r);
    let mut certs = dss_certs.to_vec();
    certs.extend(trust.extra.iter().cloned());
    match cms::verify_timestamp(contents, info.hash, &digest, &certs, trust.anchors) {
        Ok(v) => {
            check.signer = Some(v.signer.clone());
            check.chain = v.trust.clone();
            check.timestamp = Some(Timestamp { time: v.info.gen_time, tsa: v.signer, trust: v.trust.clone() });
            match v.trust {
                Ok(()) => Status::Valid,
                Err(e) => Status::Unknown(format!("its TSA: {e}")),
            }
        }
        Err(e) => Status::Invalid(e),
    }
}

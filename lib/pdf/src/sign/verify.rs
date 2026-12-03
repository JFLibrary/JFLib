// sign::verify -- the signatures of a document checked (ISO 32000-2, 12.8; PAdES)
//
//   let report = sign::verify(&doc, &Trust { anchors: &roots, ..Trust::default() });
//   for s in &report.signatures { s.field, s.kind, s.status, s.signer, s.timestamp, s.changes .. }
//
// The signature fields: /FT /Sig (inherited too) with a signature dictionary as /V.  Each
// signature, in this order (the first failure decides):
//
//   structure    /ByteRange four integers not below 0: two ranges from 0, in order, within the
//                file; the gap between them exactly the hex string token of /Contents of this
//                signature dictionary (found by lexing the dictionary's object where the
//                cross-reference puts it, a key once), the ranges ending where a revision ends
//                (against universal signature forgery and signature wrapping, Mladenov et al.
//                2019).  Failing: Invalid
//   format       adbe.pkcs7.detached, ETSI.CAdES.detached (a CMS SignedData of one signer),
//                ETSI.RFC3161 (a document time stamp); adbe.pkcs7.sha1, adbe.x509.rsa_sha1 and
//                SHA-1 digests: Unknown (not supported)
//   content      the digest of the ranges, the signer's certificate (in the CMS, the DSS or
//                Trust::extra), the signature over the signed attributes, the ESS attribute
//                naming that certificate (CAdES requires one): Invalid when wrong
//   time stamp   signatureTimeStampToken over the signature's value: its imprint, the TSA's
//                signature and ESS, its chain to the anchors (Usage::TimeStamp); a time after
//                the check's time (and CLOCK_SKEW) is not trusted, nor one of a TSA whose
//                certificate or a CA on its path was revoked by then (with
//                Trust::require_revocation: without an answer about each for that time).  One
//                not trusted (Timestamp::trust an Err) gives no time: the signature is checked
//                at Trust::now and may still be Valid; who needs the time proven checks
//                Timestamp::trust
//   chain        x509::verify_path(.., Usage::Document) at the time stamp's time when it holds,
//                else at Trust::now; no path to an anchor: Unknown
//   revocation   OCSP responses of the DSS (the DSS of a revision a document time stamp that
//                holds signs too: one taken out later still counts), of Adobe's
//                revocationInfoArchival attribute and of Trust::ocsp about the signer, its issuer that of the path, checked with
//                x509::ocsp::check: revoked (the earliest time any says) at or before that time:
//                Invalid; none: reported (Unknown with Trust::require_revocation, which
//                takes a Good answer or a revocation after that time as one); CRLs are
//                reported, not checked.  The CAs between it and the anchor alike (revoked:
//                Invalid, whatever the signer's answer; Trust::require_revocation wants an
//                answer for each).  A document time stamp's TSA and its CAs alike.  A response
//                is judged at Trust::now, else at that time, else at the time of a document time
//                stamp that holds whose revision's DSS has it (it existed then; one after that
//                time): the document time stamps are checked first, the latest first, so an
//                answer fetched after signing and expired since still counts (PAdES B-LTA)
//   changes      the revision it signs against the document now (diff.rs); a change above what
//                the document's certification allows (approval signatures without one: 3,
//                annotations) or touching a field its FieldMDP lock covers (the /Reference of
//                the signature, and the field's /Lock in the signed revision): Invalid; a
//                comparison too large to finish without such a change: Unknown
//
// Valid: all of that holds.  The claimed time (/M) is reported, not trusted.  What the DSS holds
// is read up to DSS_BUDGET bytes decoded, the DSS of the revisions document time stamps sign up
// to DSS_BUDGET more in all (a stream read before is not read again); past it a signature that
// would be Valid is Unknown.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crypto::HashAlg;
use x509::cms::{self, Ess, SignedData, OID_DATA};
use x509::{ocsp, verify_path, Cert, Usage};

use super::diff;
use crate::read::lex::{self, Lexer, Tok};
use crate::read::{Dict, Document, Object, Ref};
use crate::Date;

/// how far a time stamp may lie after the time of the check (clocks differ)
pub const CLOCK_SKEW: i64 = 300;
/// what the document security store may decode in all
const DSS_BUDGET: usize = 32 << 20;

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
    /// no revocation information makes a signature Unknown (a document time stamp's TSA too)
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
    /// whether the time is proven: the TSA's chain reaches an anchor, the time lies at most
    /// CLOCK_SKEW after the time of the check, and the TSA and the CAs on its path were not
    /// revoked by then.  A signature time stamp's: also an answer about each with
    /// Trust::require_revocation; an Err leaves the signature checked at Trust::now instead,
    /// which may still be Valid, so who needs a proven time checks this.  A document time
    /// stamp's: no fallback (an Err makes it Unknown, or Invalid when revoked), and its time is
    /// proven only when SignatureCheck::status is Valid (which also wants the answers
    /// Trust::require_revocation asks for)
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
    /// what changed after it.  When the comparison ran out, those found from then on may be
    /// ones it could not compare: the status is Invalid when a change it found before decides,
    /// else Unknown
    pub changes: Vec<Change>,
}

/// the signatures of a document checked, in the order of their revisions
#[derive(Clone, Debug)]
pub struct Report {
    pub signatures: Vec<SignatureCheck>,
    /// every signature field was found (false: a form deeper or larger than is walked)
    pub complete: bool,
}

/// a signature field: its full name, its dictionary, its signature dictionary and that one's
/// reference (None: direct), and the field object /V is written in (the field, or the parent
/// it inherits /V from; None: a direct one)
struct SigField {
    name: String,
    field: Dict,
    sig: Dict,
    sig_ref: Option<Ref>,
    holder: Option<Ref>,
}

/// what the full names of the fields walked may hold together
const NAME_BUDGET: usize = 16 << 20;

fn hex_value(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// /ByteRange as the signature dictionary has it: exactly four integers, none below 0
fn byte_range(doc: &Document, sig: &Dict) -> Result<[usize; 4], String> {
    let bad = || String::from("a /ByteRange that is not four integers from 0");
    let Object::Array(a) = doc.resolve(sig.get("ByteRange").ok_or_else(bad)?) else { return Err(bad()) };
    // integers: a real (0.0) is no offset, even when it has no fraction
    let v: Vec<usize> = a
        .iter()
        .map(|o| match doc.resolve(o) {
            Object::Int(n) => usize::try_from(n).ok(),
            _ => None,
        })
        .collect::<Option<_>>()
        .ok_or_else(bad)?;
    <[usize; 4]>::try_from(v).map_err(|_| bad())
}

/// where the value of /Contents of a signature dictionary stands in the file: the object at
/// `at` is the dictionary (`path` ["Contents"]) or its field (["V", "Contents"]); each key of
/// the path once in its dictionary, the value a hex string.  None when it is not that
fn contents_token(data: &[u8], at: usize, path: &[&[u8]]) -> Option<(usize, usize)> {
    let (_, pos) = lex::obj_header(data, at)?;
    let mut lx = Lexer::new(data, pos);
    if lx.next() != Tok::DictOpen {
        return None;
    }
    token_in(&mut lx, path)
}

/// contents_token in the dictionary whose << was read
fn token_in(lx: &mut Lexer, path: &[&[u8]]) -> Option<(usize, usize)> {
    let (key, rest) = path.split_first()?;
    let mut found = None;
    loop {
        match lx.next() {
            Tok::DictClose => return found,
            Tok::Name(k) if k.as_slice() == *key => {
                if found.is_some() {
                    return None;
                }
                found = if rest.is_empty() {
                    lx.skip_ws();
                    let start = lx.pos;
                    if lx.b.get(start) != Some(&b'<') || lx.b.get(start + 1) == Some(&b'<') {
                        return None;
                    }
                    let Tok::Str(_) = lx.next() else { return None };
                    Some((start, lx.pos))
                } else {
                    if lx.next() != Tok::DictOpen {
                        return None;
                    }
                    Some(token_in(lx, rest)?)
                };
            }
            Tok::Name(_) => {
                lx.object(true).ok()?;
            }
            _ => return None,
        }
    }
}

/// the structure of a signature's byte ranges: the ranges and the revision they end (from 0),
/// or why not.  `token`: where the /Contents of its dictionary stands; `ends`: the revisions'
/// ends (after %%EOF, after the end of line after it)
fn structure(data: &[u8], br: [usize; 4], contents: &[u8], token: Option<(usize, usize)>, ends: &[(usize, usize)]) -> Result<([(usize, usize); 2], usize), String> {
    let [s0, l0, s1, l1] = br;
    if s0 != 0 || l0 == 0 || s1 < l0 || s1.checked_add(l1).is_none_or(|e| e > data.len()) {
        return Err(String::from("a /ByteRange that does not lie in the file in order"));
    }
    // the gap: < hex > of exactly /Contents, the very token of this dictionary
    let gap = &data[l0..s1];
    if gap.len() < 2 || gap[0] != b'<' || gap[gap.len() - 1] != b'>' {
        return Err(String::from("the gap of /ByteRange is not the signature's hex string"));
    }
    // white space as PDF has it (NUL and form feed too); an odd last digit stands for x0
    // (ISO 32000-2, 7.3.4.3), as the lexer reads it; anything else is no hex string
    let digits: Vec<u8> = gap[1..gap.len() - 1].iter().copied().filter(|&c| !lex::is_ws(c)).collect();
    if digits.iter().any(|&c| hex_value(c).is_none()) {
        return Err(String::from("the gap of /ByteRange is not a hex string"));
    }
    let value: Vec<u8> = digits.chunks(2).map(|p| hex_value(p[0]).unwrap_or(0) << 4 | p.get(1).and_then(|&c| hex_value(c)).unwrap_or(0)).collect();
    if value != contents {
        return Err(String::from("the gap of /ByteRange is not this signature's /Contents"));
    }
    if token != Some((l0, s1)) {
        return Err(String::from("the gap of /ByteRange is not where this signature dictionary has its /Contents"));
    }
    let end = s1 + l1;
    let Some(rev) = ends.iter().position(|&(a, b)| a == end || b == end) else { return Err(String::from("the signed bytes do not end where a revision ends")) };
    Ok(([(0, l0), (s1, l1)], rev))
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

/// the TransformParams of a signature's /Reference of this method
fn transform(doc: &Document, sig: &Dict, method: &str) -> Option<Dict> {
    let Object::Array(refs) = doc.resolve(sig.get("Reference")?) else { return None };
    refs.iter().map(|r| doc.resolve(r)).filter_map(|r| r.as_dict().cloned()).find(|r| r.is("TransformMethod", method)).map(|r| r.get("TransformParams").map(|p| doc.resolve(p)).and_then(|p| p.as_dict().cloned()).unwrap_or_default())
}

/// the /P of a signature's DocMDP reference
fn mdp_of(doc: &Document, sig: &Dict) -> Option<u8> {
    transform(doc, sig, "DocMDP").map(|p| p.int("P").unwrap_or(2).clamp(1, 3) as u8)
}

/// a FieldMDP rule (a FieldMDP's TransformParams, a field's /Lock): its action and fields
#[derive(Clone, Debug)]
struct Lock {
    action: Vec<u8>,
    names: Vec<String>,
}

impl Lock {
    fn of(doc: &Document, d: &Dict) -> Lock {
        let names = match d.get("Fields").map(|f| doc.resolve(f)) {
            Some(Object::Array(a)) => a.iter().filter_map(|o| doc.resolve(o).as_bytes().map(crate::read::text_string)).collect(),
            _ => Vec::new(),
        };
        Lock { action: d.name("Action").map(<[u8]>::to_vec).unwrap_or_default(), names }
    }

    /// whether it covers a field (an action that is none of the three: all of them); a name
    /// in the list stands for that field and the fields below it ("grp" for "grp.kid")
    fn covers(&self, name: &str) -> bool {
        let named = || self.names.iter().any(|x| name.strip_prefix(x.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')));
        match self.action.as_slice() {
            b"Include" => named(),
            b"Exclude" => !named(),
            _ => true,
        }
    }
}

/// the terminal signature fields (/FT /Sig and a dictionary as /V, both inherited too: the
/// nearest /V counts), and whether all the form was walked (a branch deeper than 32 is left
/// out; at most 100 000 nodes, NAME_BUDGET bytes of full names).  A parent's name and what it
/// passes on are shared by its kids, as Document::fields does
fn sig_fields(doc: &Document) -> (Vec<SigField>, bool) {
    let mut out = Vec::new();
    let form = match doc.catalog().get("AcroForm").map(|f| doc.resolve(f)) {
        Some(Object::Dict(d)) => d,
        _ => return (out, true),
    };
    let Object::Array(roots) = doc.resolve(form.get("Fields").unwrap_or(&Object::Null)) else { return (out, true) };
    // (field, parent's full name, its /FT is /Sig, its /V as written and the object it is in)
    type Up = (Object, Rc<str>, bool, Option<(Rc<Object>, Option<Ref>)>, u32);
    let mut stack: Vec<Up> = roots.into_iter().rev().map(|o| (o, Rc::from(""), false, None, 0)).collect();
    let mut seen = BTreeSet::new();
    let mut work = 0;
    let mut names_left = NAME_BUDGET;
    let mut complete = true;
    while let Some((o, parent, parent_sig, inherited, depth)) = stack.pop() {
        work += 1;
        if work > 100_000 {
            return (out, false);
        }
        if depth > 32 {
            complete = false;
            continue;
        }
        let field_ref = o.as_ref();
        if let Some(r) = field_ref {
            if !seen.insert(r) {
                continue;
            }
        }
        let Object::Dict(d) = doc.resolve(&o) else { continue };
        let name: Rc<str> = match d.get("T").map(|t| doc.resolve(t)) {
            Some(Object::String(s)) => {
                let t = crate::read::text_string(&s);
                if parent.is_empty() { Rc::from(t) } else { Rc::from(format!("{parent}.{t}")) }
            }
            _ => parent.clone(),
        };
        if name.len() > names_left {
            return (out, false);
        }
        names_left -= name.len();
        let is_sig = match d.name("FT") {
            Some(ft) => ft == b"Sig",
            None => parent_sig,
        };
        let v = match d.get("V") {
            Some(x) => Some((Rc::new(x.clone()), field_ref)),
            None => inherited,
        };
        // kids that are fields (they have /T); kids without are this field's widgets
        let kids = match d.get("Kids").map(|k| doc.resolve(k)) {
            Some(Object::Array(a)) => a,
            _ => Vec::new(),
        };
        let field_kids: Vec<Object> = kids.into_iter().filter(|k| doc.resolve(k).as_dict().is_some_and(|kd| kd.contains("T"))).collect();
        if !field_kids.is_empty() {
            for k in field_kids.into_iter().rev() {
                stack.push((k, name.clone(), is_sig, v.clone(), depth + 1));
            }
            continue;
        }
        let (true, Some((raw, holder))) = (is_sig, v) else { continue };
        if let Object::Dict(sig) = doc.resolve(&raw) {
            out.push(SigField { name: String::from(&*name), field: d, sig, sig_ref: Object::as_ref(&raw), holder });
        }
    }
    (out, complete)
}

/// the DSS streams decoded, by where their bytes lie in the file (a revision is a prefix of it:
/// the same place, the same bytes; only for a file that is not encrypted, whose bytes need no
/// key of a revision's own)
type DssCache = BTreeMap<(usize, usize), Rc<Vec<u8>>>;

/// the streams of the DSS under a key, decoded, within `left` bytes in all; a stream once in a
/// list, and decoded once (`decoded`: what was decoded before, the lists before and in an
/// unencrypted file the DSS of other revisions; counted once); false when it did not all fit
fn dss_items(doc: &Document, dss: &Dict, key: &str, left: &mut usize, decoded: &mut DssCache) -> (Vec<Rc<Vec<u8>>>, bool) {
    let Some(Object::Array(a)) = dss.get(key).map(|k| doc.resolve(k)) else { return (Vec::new(), true) };
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for o in a.iter().take(10_000) {
        if let Some(r) = o.as_ref() {
            if !seen.insert(r) {
                continue;
            }
        }
        let Some(s) = doc.resolve(o).as_stream().cloned() else { continue };
        let at = (s.start, s.end);
        if let Some(d) = decoded.get(&at) {
            out.push(d.clone());
            continue;
        }
        match doc.decode_max(&s, *left) {
            Ok(d) => {
                *left -= d.len().min(*left);
                let d = Rc::new(d);
                decoded.insert(at, d.clone());
                out.push(d);
            }
            Err(crate::read::Error::Limit(_)) => return (out, false),
            Err(_) => {}
        }
    }
    (out, a.len() <= 10_000)
}

/// OCSP responses whose existence document time stamps prove: each with the times of the
/// document time stamps that hold whose revision's DSS has it
type Poe = BTreeMap<Vec<u8>, Vec<i64>>;

/// what the DSS holds: its certificates and OCSP responses, whether it has CRLs (not decoded:
/// they are not checked), whether it was read whole; and what document time stamps prove of
/// its responses (filled in by verify, the latest time stamp first), whether the DSS of the
/// revisions they sign were read whole (a response missing there may lack its proof)
struct DssEvidence {
    certs: Vec<Cert>,
    ocsps: Vec<Vec<u8>>,
    crls: bool,
    complete: bool,
    poe: Poe,
    poe_complete: bool,
}

/// the OCSP responses of a revision's DSS, within `left` bytes decoded, and whether they were
/// all read
fn dss_ocsps(doc: &Document, left: &mut usize, decoded: &mut DssCache) -> (Vec<Vec<u8>>, bool) {
    let Some(Object::Dict(d)) = doc.catalog().get("DSS").map(|d| doc.resolve(d)) else { return (Vec::new(), true) };
    let (list, whole) = if doc.is_encrypted() { dss_items(doc, &d, "OCSPs", left, &mut DssCache::new()) } else { dss_items(doc, &d, "OCSPs", left, decoded) };
    (list.iter().map(|o| o.to_vec()).collect(), whole)
}

fn dss(doc: &Document, cache: &mut DssCache) -> DssEvidence {
    let d = match doc.catalog().get("DSS").map(|d| doc.resolve(d)) {
        Some(Object::Dict(d)) => d,
        _ => return DssEvidence { certs: Vec::new(), ocsps: Vec::new(), crls: false, complete: true, poe: Poe::new(), poe_complete: true },
    };
    let mut left = DSS_BUDGET;
    let mut own = DssCache::new();
    let decoded = if doc.is_encrypted() { &mut own } else { cache };
    let (certs, c1) = dss_items(doc, &d, "Certs", &mut left, decoded);
    let (ocsps, c2) = dss_items(doc, &d, "OCSPs", &mut left, decoded);
    let ocsps: Vec<Vec<u8>> = ocsps.iter().map(|o| o.to_vec()).collect();
    let crls = matches!(d.get("CRLs").map(|c| doc.resolve(c)), Some(Object::Array(a)) if a.iter().any(|o| doc.resolve(o).as_stream().is_some()));
    DssEvidence { certs: certs.iter().filter_map(|c| Cert::parse(c)).collect(), ocsps, crls, complete: c1 && c2, poe: Poe::new(), poe_complete: true }
}

/// the OCSP responses a check has and when each may be judged: at the time of the check, at the
/// time in question, or at the time of a document time stamp that proves it existed then (not
/// before the time in question: an answer current then says nothing earlier)
struct Answers<'a> {
    ocsps: &'a [Vec<u8>],
    poe: &'a Poe,
    now: i64,
}

/// what OCSP responses say about a certificate whose issuer is `issuer`: Good with the latest
/// thisUpdate, or Revoked with the earliest time any says (the order they come in does not
/// matter); checked at the time of the check, else at `at`, else at the time of a document time
/// stamp after `at` that proves it existed (Answers)
fn revocation_of(cert: &Cert, issuer: &Cert, ans: &Answers, at: i64) -> Revocation {
    let mut revoked: Option<i64> = None;
    let mut good: Option<i64> = None;
    for o in ans.ocsps {
        let proven = ans.poe.get(o).map_or(&[][..], Vec::as_slice);
        let resp = ocsp::check(o, cert, issuer, ans.now).or_else(|_| ocsp::check(o, cert, issuer, at)).or_else(|e| proven.iter().filter(|&&t| t >= at).find_map(|&t| ocsp::check(o, cert, issuer, t).ok()).ok_or(e));
        match resp.map(|r| (r.status, r.this_update)) {
            Ok((ocsp::Status::Good, t)) => good = Some(good.map_or(t, |g| g.max(t))),
            Ok((ocsp::Status::Revoked { time, .. }, _)) => revoked = Some(revoked.map_or(time, |r| r.min(time))),
            _ => {}
        }
    }
    match (revoked, good) {
        (Some(t), _) => Revocation::Revoked(t),
        (None, Some(t)) => Revocation::Good(t),
        _ => Revocation::Unknown,
    }
}

/// whether what was learned says a certificate was not revoked at `at`: a Good answer, or a
/// revocation after `at` (an answer about that time too, whatever Good answers there are)
fn answered(r: Revocation, at: i64) -> bool {
    match r {
        Revocation::Good(_) => true,
        Revocation::Revoked(t) => t > at,
        _ => false,
    }
}

/// the CAs of a path below its anchor (path[1..], not the last), each against its issuer on
/// the path: why one was revoked at `at` or before (None: none was), and whether every one has
/// an answer about `at` (answered)
fn path_revocation(path: &[Cert], ans: &Answers, at: i64) -> (Option<String>, bool) {
    let mut all_good = true;
    for w in path.windows(2).skip(1) {
        match revocation_of(&w[0], &w[1], ans, at) {
            Revocation::Revoked(t) if t <= at => return (Some(format!("the certificate of the CA {} on its path was revoked by then", w[0].subject_cn)), false),
            r => all_good &= answered(r, at),
        }
    }
    (None, all_good)
}

/// whether a signature time stamp's TSA may give its time, as far as revocation goes: its
/// certificate and the CAs on its path not revoked by `at` (its time), and with
/// `require` (Trust::require_revocation) an answer about each of them for that time (answered)
fn tsa_revocation(path: &[Cert], tsa: &Cert, known: &[Cert], ans: &Answers, at: i64, require: bool) -> Result<(), String> {
    let r = issuer_of(path, tsa, known).map_or(Revocation::Unknown, |i| revocation_of(tsa, &i, ans, at));
    if matches!(r, Revocation::Revoked(t) if t <= at) {
        return Err(String::from("the TSA's certificate was revoked when it stamped"));
    }
    let (ca_revoked, cas_good) = path_revocation(path, ans, at);
    if let Some(why) = ca_revoked {
        return Err(why);
    }
    if require && !(answered(r, at) && cas_good) {
        return Err(String::from("no revocation information about its TSA's certificate or a CA on its path"));
    }
    Ok(())
}

/// the issuer of `cert` on its path (verify_path), else one among `certs` that signed it
fn issuer_of(path: &[Cert], cert: &Cert, certs: &[Cert]) -> Option<Cert> {
    match path.get(1) {
        Some(i) => Some(i.clone()),
        None => certs.iter().find(|i| i.subject == cert.issuer && cert.signed_by(i)).cloned(),
    }
}

pub fn verify(doc: &Document, trust: &Trust) -> Report {
    let now = trust.now.unwrap_or_else(super::now);
    let data = doc.data();
    let ends = doc.revision_spans();
    let mut cache = DssCache::new();
    let mut evidence = dss(doc, &mut cache);
    let cert_mdp = certification(doc);
    let mut out = Vec::new();
    let (fields, complete) = sig_fields(doc);
    // the structure of each first; then the document time stamps from the latest back (one that
    // holds proves that the DSS of the revision it signs existed at its time: an earlier one
    // and the signatures may judge what it holds then), then the signatures
    let mut todo = Vec::new();
    for f in fields {
        let info = doc.signature(&f.sig);
        let doc_ts = f.sig.is("Type", "DocTimeStamp") || info.sub_filter == "ETSI.RFC3161";
        let kind = if doc_ts {
            SigKind::DocTimeStamp
        } else if let (Some((cr, p)), Some(r)) = (cert_mdp, f.sig_ref) {
            if cr == r { SigKind::Certification(p) } else { SigKind::Approval }
        } else {
            SigKind::Approval
        };
        let mut check = SignatureCheck {
            field: f.name.clone(),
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
        // where its /Contents stands: in its own object, or in its field's
        let offset = |r: Ref| match doc.xref_entries().get(&r.num) {
            Some(&(crate::read::xref::Entry::At(o), g)) if g == r.generation => Some(o),
            _ => None,
        };
        let token = match (f.sig_ref, f.holder) {
            (Some(r), _) => offset(r).and_then(|o| contents_token(data, o, &[b"Contents"])),
            (None, Some(r)) => offset(r).and_then(|o| contents_token(data, o, &[b"V", b"Contents"])),
            (None, None) => None,
        };
        let (r, rev) = match byte_range(doc, &f.sig).and_then(|br| structure(data, br, &info.contents, token, &ends)) {
            Ok(r) => r,
            Err(e) => {
                check.status = Status::Invalid(e);
                out.push(check);
                continue;
            }
        };
        let end = r[1].0 + r[1].1;
        check.revision = rev + 1;
        check.covers_file = end >= data.len() || data[end..].iter().all(u8::is_ascii_whitespace);
        todo.push((f, info, doc_ts, check, r));
    }
    todo.sort_by_key(|(_, _, doc_ts, check, _)| (!doc_ts, core::cmp::Reverse(check.revision)));
    let mut poe_left = DSS_BUDGET;
    // the OCSP responses checked (their SHA-256): those of the DSS, then those of the DSS of
    // the revisions document time stamps sign
    let mut known: BTreeSet<[u8; 32]> = evidence.ocsps.iter().map(|o| crypto::sha256(o)).collect();
    for (f, info, doc_ts, mut check, r) in todo {
        let kind = check.kind;
        // what proofs of existence the ones before gave (not the one this one gives below)
        let poe_whole = evidence.poe_complete;
        let end = r[1].0 + r[1].1;
        let status = if doc_ts { doc_timestamp(doc, &info.contents, &r, trust, now, &evidence, &mut check) } else { signature(doc, &info.contents, &info.sub_filter, &r, trust, now, &evidence, &mut check) };
        check.status = status;
        let signed = (!check.covers_file && !matches!(check.status, Status::Invalid(_))).then(|| doc.revision(end));
        // a document time stamp that holds: the OCSP responses of the DSS it signs existed then
        if let (true, Status::Valid, Some(ts)) = (doc_ts, &check.status, &check.timestamp) {
            let held = match &signed {
                None => evidence.ocsps.clone(),
                Some(Ok(old)) => {
                    let (list, whole) = dss_ocsps(old, &mut poe_left, &mut cache);
                    evidence.poe_complete &= whole;
                    list
                }
                Some(Err(_)) => Vec::new(),
            };
            for o in held {
                // one the DSS no longer has (taken out later) is checked too: what it says
                // about revocation counts (a response proves itself, signed by its responder)
                if known.insert(crypto::sha256(&o)) {
                    evidence.ocsps.push(o.clone());
                }
                evidence.poe.entry(o).or_default().push(ts.time);
            }
        }
        // the changes after it
        if let Some(signed) = signed {
            match signed {
                Ok(old) => {
                    // FieldMDP: the signature's /Reference, and the field's /Lock as it was signed
                    // FieldMDP's parameters as the signed revision has them (an indirect one
                    // changed later does not count)
                    let mut locks: Vec<Lock> = transform(&old, &f.sig, "FieldMDP").map(|p| Lock::of(&old, &p)).into_iter().collect();
                    let (old_fields, old_whole) = sig_fields(&old);
                    // the field not found in a form walked only in part: its /Lock is not known
                    let mut lock_known = true;
                    match old_fields.iter().find(|o| o.name == f.name) {
                        Some(of) => {
                            if let Some(Object::Dict(l)) = of.field.get("Lock").map(|l| old.resolve(l)) {
                                locks.push(Lock::of(&old, &l));
                            }
                        }
                        None => lock_known = old_whole,
                    }
                    let is_locked = |n: &str| locks.iter().any(|l| l.covers(n));
                    let d = diff::changes(&old, doc, &is_locked);
                    // the permission as the signed revision states it (the certification is in it)
                    let allowed = match kind {
                        SigKind::Certification(_) => mdp_of(&old, &f.sig).unwrap_or(2),
                        _ => certification(&old).map_or(3, |(_, p)| p),
                    };
                    let bad = |c: &Change| c.level() > allowed && !(kind == SigKind::DocTimeStamp && c.level() <= 3);
                    let why = |list: &[Change]| -> Vec<String> {
                        list.iter()
                            .filter(|c| bad(c))
                            .map(|c| match c {
                                Change::Other(s) | Change::FormFill(s) | Change::Signature(s) | Change::Annotation(s) => s.clone(),
                                Change::Dss => String::from("the DSS"),
                            })
                            .collect()
                    };
                    let (sure, unsure): (Vec<(Change, bool)>, Vec<(Change, bool)>) = d.changes.iter().cloned().partition(|(_, p)| *p);
                    let proven = why(&sure.into_iter().map(|(c, _)| c).collect::<Vec<_>>());
                    let unproven = why(&unsure.into_iter().map(|(c, _)| c).collect::<Vec<_>>());
                    if matches!(check.status, Status::Valid | Status::Unknown(_)) {
                        if !proven.is_empty() {
                            check.status = Status::Invalid(format!("changed after signing: {}", proven.join("; ")));
                        } else if !d.complete && check.status == Status::Valid {
                            check.status = Status::Unknown(if unproven.is_empty() { String::from("the changes after it are more than can be compared") } else { format!("the changes after it are more than can be compared (perhaps: {})", unproven.join("; ")) });
                        } else if !lock_known && check.status == Status::Valid {
                            check.status = Status::Unknown(String::from("its field is not found in the signed revision's form (larger than is walked): its /Lock is not known"));
                        }
                    }
                    check.changes = d.changes.into_iter().map(|(c, _)| c).collect();
                }
                Err(_) => {
                    if check.status == Status::Valid {
                        check.status = Status::Unknown(String::from("the signed revision does not open"));
                    }
                }
            }
        }
        if !evidence.complete && check.status == Status::Valid {
            check.status = Status::Unknown(String::from("the DSS holds more than is read"));
        } else if !poe_whole && check.status == Status::Valid {
            // a response the DSS of an earlier revision held may lack its proof of existence
            check.status = Status::Unknown(String::from("the DSS of a revision a document time stamp signs holds more than is read"));
        }
        out.push(check);
    }
    out.sort_by_key(|c| c.revision);
    Report { signatures: out, complete }
}

/// a CMS signature (adbe.pkcs7.detached, ETSI.CAdES.detached)
#[allow(clippy::too_many_arguments)]
fn signature(doc: &Document, contents: &[u8], sub_filter: &str, r: &[(usize, usize); 2], trust: &Trust, now: i64, evidence: &DssEvidence, check: &mut SignatureCheck) -> Status {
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
    certs.extend(evidence.certs.iter().cloned());
    certs.extend(trust.extra.iter().cloned());
    let Some(cert) = certs.iter().find(|c| si.is_for(c)).cloned() else { return Status::Unknown(String::from("the signer's certificate is not in the signature")) };
    check.signer = Some(cert.clone());
    let Some(digest) = super::digest_ranges(hash, doc.data(), r) else { return Status::Unknown(String::from("a digest algorithm not supported")) };
    let data: Option<Vec<u8>> = si.signed_der.is_none().then(|| r.iter().flat_map(|&(s, l)| doc.data()[s..s + l].iter().copied()).collect());
    match si.verify(&cert, OID_DATA, &digest, data.as_deref()) {
        Ok(Ess::None) if sub_filter == "ETSI.CAdES.detached" => return Status::Invalid(String::from("a CAdES signature without an ESS signing certificate")),
        Ok(_) => {}
        Err(e) => return Status::Invalid(String::from(e)),
    }
    // the OCSP responses: of the DSS, of the signature (adbe-revocationInfoArchival), the caller's
    let mut ocsps: Vec<Vec<u8>> = evidence.ocsps.clone();
    let mut crls = evidence.crls;
    if let Some(v) = si.attr(cms::OID_REVOCATION_INFO_ARCHIVAL) {
        let (c, o) = cms::revocation_info_archival(v);
        crls |= !c.is_empty();
        ocsps.extend(o);
    }
    ocsps.extend(trust.ocsp.iter().cloned());
    let ans = Answers { ocsps: &ocsps, poe: &evidence.poe, now };
    // the time stamp over the signature's value: a time after the check's is not trusted, nor
    // one of a TSA revoked by then (its certificate or a CA on its path)
    let mut at = now;
    if let Some(token) = si.timestamp_token() {
        let tsd = SignedData::parse(token);
        let imprint_hash = tsd.as_ref().and_then(|t| t.econtent.as_deref()).and_then(cms::TstInfo::parse).map_or(HashAlg::Sha256, |i| i.hash);
        match cms::verify_timestamp(token, imprint_hash, &imprint_hash.digest(&si.signature), &certs, trust.anchors) {
            Ok(v) => {
                let mut trusted = if v.info.gen_time > now.saturating_add(CLOCK_SKEW) { Err(String::from("its time lies after the time of the check")) } else { v.trust };
                if trusted.is_ok() {
                    let mut known = tsd.map(|t| t.certificates()).unwrap_or_default();
                    known.extend(certs.iter().cloned());
                    known.extend(trust.anchors.iter().cloned());
                    trusted = tsa_revocation(&v.path, &v.signer, &known, &ans, v.info.gen_time, trust.require_revocation);
                }
                if trusted.is_ok() {
                    at = v.info.gen_time;
                }
                check.timestamp = Some(Timestamp { time: v.info.gen_time, tsa: v.signer, trust: trusted });
            }
            Err(e) => return Status::Invalid(format!("its time stamp: {e}")),
        }
    }
    // the chain at that time
    let mut chain = alloc::vec![cert.clone()];
    chain.extend(certs.iter().filter(|c| c.der != cert.der).cloned());
    let path = verify_path(&chain, trust.anchors, at, None, Usage::Document);
    check.chain = path.as_ref().map(|_| ()).map_err(String::clone);
    // revocation: OCSP responses about the signer, from its issuer on the path
    let mut known = chain.clone();
    known.extend(trust.anchors.iter().cloned());
    if let Some(issuer) = issuer_of(path.as_deref().unwrap_or(&[]), &cert, &known) {
        check.revocation = revocation_of(&cert, &issuer, &ans, at);
    }
    if check.revocation == Revocation::Unknown && crls {
        check.revocation = Revocation::CrlsOnly;
    }
    if let Revocation::Revoked(t) = check.revocation {
        if t <= at {
            return Status::Invalid(String::from("the signer's certificate was revoked when it signed"));
        }
    }
    // the CAs between it and the anchor, whatever the signer's answer says
    let (ca_revoked, cas_good) = path_revocation(path.as_deref().unwrap_or(&[]), &ans, at);
    if let Some(why) = ca_revoked {
        return Status::Invalid(why);
    }
    if let Err(e) = &check.chain {
        return Status::Unknown(format!("its certificate: {e}"));
    }
    if trust.require_revocation && !(answered(check.revocation, at) && cas_good) {
        return Status::Unknown(String::from("no revocation information about its certificate or a CA on its path"));
    }
    Status::Valid
}

/// a document time stamp (ETSI.RFC3161): the token over the digest of the ranges
fn doc_timestamp(doc: &Document, contents: &[u8], r: &[(usize, usize); 2], trust: &Trust, now: i64, evidence: &DssEvidence, check: &mut SignatureCheck) -> Status {
    let Some(sd) = SignedData::parse(contents) else { return Status::Invalid(String::from("/Contents is no time stamp token")) };
    let Some(info) = sd.econtent.as_deref().and_then(cms::TstInfo::parse) else { return Status::Invalid(String::from("/Contents is no time stamp token")) };
    let Some(digest) = super::digest_ranges(info.hash, doc.data(), r) else { return Status::Unknown(String::from("a digest algorithm not supported")) };
    let mut certs = evidence.certs.clone();
    certs.extend(trust.extra.iter().cloned());
    let v = match cms::verify_timestamp(contents, info.hash, &digest, &certs, trust.anchors) {
        Ok(v) => v,
        Err(e) => return Status::Invalid(e),
    };
    let at = v.info.gen_time;
    let trusted = if at > now.saturating_add(CLOCK_SKEW) { Err(String::from("its time lies after the time of the check")) } else { v.trust.clone() };
    check.signer = Some(v.signer.clone());
    check.chain = trusted.clone();
    check.timestamp = Some(Timestamp { time: at, tsa: v.signer.clone(), trust: trusted.clone() });
    // the TSA's certificate: OCSP responses of the DSS and of the caller
    let mut ocsps = evidence.ocsps.clone();
    ocsps.extend(trust.ocsp.iter().cloned());
    let ans = Answers { ocsps: &ocsps, poe: &evidence.poe, now };
    let mut known = sd.certificates();
    known.extend(certs);
    known.extend(trust.anchors.iter().cloned());
    if let Some(issuer) = issuer_of(&v.path, &v.signer, &known) {
        check.revocation = revocation_of(&v.signer, &issuer, &ans, at);
    }
    if check.revocation == Revocation::Unknown && evidence.crls {
        check.revocation = Revocation::CrlsOnly;
    }
    // revoked when it stamped: its time is not proven either (Timestamp::trust says why)
    let (ca_revoked, cas_good) = path_revocation(&v.path, &ans, at);
    let revoked = match check.revocation {
        Revocation::Revoked(t) if t <= at => Some(String::from("the TSA's certificate was revoked when it stamped")),
        _ => ca_revoked,
    };
    if let Some(why) = revoked {
        if let Some(ts) = &mut check.timestamp {
            ts.trust = Err(why.clone());
        }
        return Status::Invalid(why);
    }
    if let Err(e) = trusted {
        return Status::Unknown(format!("its TSA: {e}"));
    }
    if trust.require_revocation && !(answered(check.revocation, at) && cas_good) {
        return Status::Unknown(String::from("no revocation information about its TSA's certificate or a CA on its path"));
    }
    Status::Valid
}

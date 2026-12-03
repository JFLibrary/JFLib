// sign::diff -- what changed after a signature: the revision it signs against the document as it
// is now (ISO 32000-2, 12.8.2.2 DocMDP and 12.8.2.4 FieldMDP; judged as Acrobat and pyHanko do)
//
// Compared, references followed and streams by their decoded data: the catalog key by key, the
// pages (count, dictionaries without /Annots and /Parent, inherited resources, contents), each
// page's annotations, the AcroForm and every field of it.  Each difference is a Change:
//
//   Dss         the document security store, the catalog's /Extensions, a document time stamp
//               (its field and widget): always allowed (PAdES's long-term updates)
//   FormFill    a field's value (a list box's /I with it), its widgets' /AS and /AP,
//               /NeedAppearances, /DR, /XFA dropped, the document information and XMP metadata
//               (allowed from DocMDP 2)
//   Signature   a signature field signed or added, /SigFlags (from 2)
//   Annotation  annotations other than widgets added, changed, taken out (3)
//   Other       anything else: page content, resources, the page tree, other catalog keys, a
//               field's definition, widgets added or taken out, new fields that are no signature
//               fields, a locked field's value or signature (never allowed)
//
// What is compared is bounded (a work budget, nesting 40 deep, a form 32 deep and its names in
// 16 MiB; two fields of one full name are a form it cannot compare either): past it the
// comparison is incomplete, and what it found from there on is not proven (a difference may be
// one it could not compare; verify says Unknown then, unless a change before it decides).
// Objects nothing reaches do not count.  A page that something refers to (a widget's /P, a
// destination) is compared as the same page, not by its contents (those are the pages' own
// comparison); /P and /Parent of fields and widgets are left out for the same reason.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::Change;
use crate::read::{text_string, Dict, Document, Object, Ref};

const BUDGET: u32 = 400_000;
const MAX_DEPTH: u32 = 40;

struct Cmp<'a> {
    old: &'a Document,
    new: &'a Document,
    budget: u32,
    /// the budget ran out or the nesting was too deep: a difference from then on may be one
    /// that was not compared
    exhausted: bool,
    /// pairs of references being compared (above on the stack): met again, a cycle, they count
    /// as the same for now
    active: BTreeSet<(Ref, Ref)>,
    /// how often such an assumption was made: a pair found the same without one is the same
    assumed: u64,
    /// pairs settled: the same (no assumption in it), different
    equal: BTreeSet<(Ref, Ref)>,
    unequal: BTreeSet<(Ref, Ref)>,
}

impl Cmp<'_> {
    fn same(&mut self, a: &Object, b: &Object, depth: u32) -> bool {
        if self.budget == 0 || depth > MAX_DEPTH {
            self.exhausted = true;
            return false;
        }
        self.budget -= 1;
        if let (Object::Ref(ra), Object::Ref(rb)) = (a, b) {
            let key = (*ra, *rb);
            if self.equal.contains(&key) {
                return true;
            }
            if self.unequal.contains(&key) {
                return false;
            }
            if self.active.contains(&key) {
                self.assumed += 1;
                return true;
            }
            // a page referred to: the same page
            if let (Some(i), Some(j)) = (self.old.page_of(*ra), self.new.page_of(*rb)) {
                return i == j;
            }
            self.active.insert(key);
            let assumed = self.assumed;
            let r = self.same_values(a, b, depth);
            self.active.remove(&key);
            // a result that rests on a pair still being compared, or that ran out, is not kept
            if !self.exhausted {
                if !r {
                    self.unequal.insert(key);
                } else if assumed == self.assumed {
                    self.equal.insert(key);
                }
            }
            return r;
        }
        self.same_values(a, b, depth)
    }

    fn same_values(&mut self, a: &Object, b: &Object, depth: u32) -> bool {
        let a = self.old.resolve(a);
        let b = self.new.resolve(b);
        match (&a, &b) {
            (Object::Dict(x), Object::Dict(y)) => self.dicts(x, y, &[], depth),
            (Object::Array(x), Object::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| self.same(p, q, depth + 1)),
            (Object::Stream(x), Object::Stream(y)) => {
                if !self.dicts(&x.dict, &y.dict, &["Length"], depth) {
                    return false;
                }
                let n = (x.raw_len() + y.raw_len()) as u32 / 64;
                if n >= self.budget {
                    self.budget = 0;
                    self.exhausted = true;
                    return false;
                }
                self.budget -= n;
                match (self.old.decode_until_image(x), self.new.decode_until_image(y)) {
                    (Ok(p), Ok(q)) => p.0 == q.0,
                    _ => false,
                }
            }
            _ => a == b,
        }
    }

    /// two dictionaries alike but for the keys of `skip`
    fn dicts(&mut self, x: &Dict, y: &Dict, skip: &[&str], depth: u32) -> bool {
        let keys: BTreeSet<Vec<u8>> = x.iter().chain(y.iter()).map(|(k, _)| k.0.clone()).filter(|k| !skip.iter().any(|s| s.as_bytes() == k.as_slice())).collect();
        keys.into_iter().all(|k| match (x.get_bytes(&k), y.get_bytes(&k)) {
            (Some(p), Some(q)) => self.same(p, q, depth + 1),
            (None, None) => true,
            _ => false,
        })
    }

    /// the keys of two dictionaries that differ (but for `skip`)
    /// (each with whether that difference is proven: found before the comparison ran out)
    fn differing(&mut self, x: &Dict, y: &Dict, skip: &[&str]) -> Vec<(String, bool)> {
        let keys: BTreeSet<Vec<u8>> = x.iter().chain(y.iter()).map(|(k, _)| k.0.clone()).filter(|k| !skip.iter().any(|s| s.as_bytes() == k.as_slice())).collect();
        let mut out = Vec::new();
        for k in keys {
            let differs = match (x.get_bytes(&k), y.get_bytes(&k)) {
                (Some(p), Some(q)) => !self.same(p, q, 1),
                (None, None) => false,
                _ => true,
            };
            if differs {
                out.push((String::from_utf8_lossy(&k).into_owned(), !self.exhausted));
            }
        }
        out
    }

    /// a key of two dictionaries differs, and whether that is proven
    fn key_differs(&mut self, x: &Dict, y: &Dict, k: &str) -> (bool, bool) {
        self.value_differs(x.get(k), y.get(k))
    }

    /// two values differ (none: null), and whether that is proven
    fn value_differs(&mut self, x: Option<&Object>, y: Option<&Object>) -> (bool, bool) {
        let d = !self.same(x.unwrap_or(&Object::Null), y.unwrap_or(&Object::Null), 0);
        (d, d && !self.exhausted)
    }
}

fn dict_of(doc: &Document, o: Option<&Object>) -> Dict {
    match o.map(|o| doc.resolve(o)) {
        Some(Object::Dict(d)) => d,
        Some(Object::Stream(s)) => s.dict,
        _ => Dict::new(),
    }
}

/// a terminal field or a field node by full name: its reference (None: a direct one), its
/// dictionary, its inherited /FT, its value (its own /V, else the nearest parent's: what a
/// terminal field holds), its widgets that are no fields (direct or by reference)
struct FieldNode {
    r: Option<Ref>,
    dict: Dict,
    ft: Option<Rc<[u8]>>,
    v: Option<Rc<Object>>,
    widgets: Vec<Dict>,
}

/// what the full names of the fields walked may hold together
const NAME_BUDGET: usize = 16 << 20;

/// the fields by full name, and whether all were walked (false: a branch deeper than 32, more
/// than 200 000 nodes or NAME_BUDGET bytes of names, two fields of one full name: which of
/// them is the field is not known).  A parent's name, /FT and /V are shared by its kids
fn fields(doc: &Document) -> (BTreeMap<String, FieldNode>, bool) {
    let mut out = BTreeMap::new();
    let form = dict_of(doc, doc.catalog().get("AcroForm"));
    let Object::Array(roots) = doc.resolve(form.get("Fields").unwrap_or(&Object::Null)) else { return (out, true) };
    type Node = (Object, Rc<str>, Option<Rc<[u8]>>, Option<Rc<Object>>, u32);
    let mut stack: Vec<Node> = roots.into_iter().rev().map(|o| (o, Rc::from(""), None, None, 0)).collect();
    let mut seen: BTreeSet<Ref> = BTreeSet::new();
    let mut work = 0u32;
    let mut names_left = NAME_BUDGET;
    let mut complete = true;
    while let Some((o, parent, ft, v, depth)) = stack.pop() {
        work += 1;
        if work > 200_000 {
            return (out, false);
        }
        if depth > 32 {
            complete = false;
            continue;
        }
        let r = Object::as_ref(&o);
        if let Some(r) = r {
            if !seen.insert(r) {
                continue;
            }
        }
        // what is no dictionary is no field (a number in /Fields)
        let d = match doc.resolve(&o) {
            Object::Dict(d) => d,
            Object::Stream(s) => s.dict,
            _ => continue,
        };
        let name: Rc<str> = match d.get("T").map(|t| doc.resolve(t)) {
            Some(Object::String(s)) => {
                let t = text_string(&s);
                if parent.is_empty() { Rc::from(t) } else { Rc::from(format!("{parent}.{t}")) }
            }
            _ => parent.clone(),
        };
        if name.len() > names_left {
            return (out, false);
        }
        names_left -= name.len();
        let ft: Option<Rc<[u8]>> = d.name("FT").map(Rc::from).or(ft);
        let v: Option<Rc<Object>> = d.get("V").map(|x| Rc::new(x.clone())).or(v);
        let kids = match doc.resolve(d.get("Kids").unwrap_or(&Object::Null)) {
            Object::Array(a) => a,
            _ => Vec::new(),
        };
        let (field_kids, widget_kids): (Vec<Object>, Vec<Object>) = kids.into_iter().partition(|k| dict_of(doc, Some(k)).contains("T"));
        let widgets: Vec<Dict> = widget_kids.iter().map(|k| dict_of(doc, Some(k))).collect();
        for k in field_kids.into_iter().rev() {
            stack.push((k, name.clone(), ft.clone(), v.clone(), depth + 1));
        }
        // a second field of a name already taken (a clone appended after the signature): the
        // comparison cannot tell which one is the field
        if out.insert(String::from(&*name), FieldNode { r, dict: d, ft, v, widgets }).is_some() {
            complete = false;
        }
    }
    (out, complete)
}

/// whether a field's value is a document time stamp
fn is_doc_timestamp(doc: &Document, d: &Dict) -> bool {
    is_doc_timestamp_value(doc, d.get("V"))
}

/// whether a value is a document time stamp
fn is_doc_timestamp_value(doc: &Document, v: Option<&Object>) -> bool {
    dict_of(doc, v).is("Type", "DocTimeStamp")
}

/// what changed after a signature
pub(crate) struct Diff {
    /// each change with whether it is proven: found before the comparison ran out (the others
    /// may be ones it could not compare; all are proven when it is complete)
    pub changes: Vec<(Change, bool)>,
    pub complete: bool,
}

/// the changes found so far, each with whether it is proven
struct Found(Vec<(Change, bool)>);

impl Found {
    /// a change the comparison just found (proven unless it has run out)
    fn push(&mut self, c: &Cmp, change: Change) {
        self.0.push((change, !c.exhausted));
    }

    /// a change whose proof was taken when it was found
    fn add(&mut self, change: Change, proven: bool) {
        self.0.push((change, proven));
    }

    /// the keys of a differing list (joined) as changes: the proven ones in one, the others in
    /// another (what a proven change names is proven, every key of it)
    fn keys(&mut self, keys: &[(String, bool)], change: impl Fn(&str) -> Change) {
        for proven in [true, false] {
            let names: Vec<&str> = keys.iter().filter(|(_, p)| *p == proven).map(|(k, _)| k.as_str()).collect();
            if !names.is_empty() {
                self.add(change(&names.join(" /")), proven);
            }
        }
    }
}

/// the changes after `old` in `new`; `locked` says which fields a FieldMDP lock covers
pub(crate) fn changes(old: &Document, new: &Document, locked: &dyn Fn(&str) -> bool) -> Diff {
    let mut c = Cmp { old, new, budget: BUDGET, exhausted: false, active: BTreeSet::new(), assumed: 0, equal: BTreeSet::new(), unequal: BTreeSet::new() };
    let mut out = Found(Vec::new());
    // the fields first: a form too deep or too large to walk proves nothing
    let (new_fields, new_whole) = fields(new);
    let (old_fields, old_whole) = fields(old);
    if !(new_whole && old_whole) {
        c.exhausted = true;
    }
    // the catalog
    let (oc, nc) = (old.catalog(), new.catalog());
    // the page tree too (its pages by their numbers): a new tree is a change even where a reader
    // finds the old pages again
    for (k, proven) in c.differing(&oc, &nc, &["AcroForm"]) {
        let change = match k.as_str() {
            "DSS" | "Extensions" => Change::Dss,
            "Metadata" => Change::FormFill(String::from("the XMP metadata")),
            _ => Change::Other(format!("the catalog's /{k}")),
        };
        out.add(change, proven);
    }
    let info = |d: &Document| Object::Dict(d.trailer().get("Info").map(|o| d.resolve(o)).and_then(|o| o.as_dict().cloned()).unwrap_or_default());
    if !c.same(&info(old), &info(new), 0) {
        out.push(&c, Change::FormFill(String::from("the document information")));
    }
    // the pages
    if old.page_count() != new.page_count() {
        out.push(&c, Change::Other(String::from("the pages (their number)")));
    }
    // the fields by reference: a new widget's field as the form has it
    let by_ref: BTreeMap<Ref, &FieldNode> = new_fields.values().filter_map(|f| f.r.map(|r| (r, f))).collect();
    for i in 0..old.page_count().min(new.page_count()) {
        let (op, np) = (&old.pages()[i], &new.pages()[i]);
        for (k, proven) in c.differing(&op.dict, &np.dict, &["Annots", "Parent"]) {
            out.add(Change::Other(format!("page {}: /{k}", i + 1)), proven);
        }
        if !c.dicts(&op.resources, &np.resources, &[], 0) {
            out.push(&c, Change::Other(format!("page {}: its resources", i + 1)));
        }
        let list = |doc: &Document, d: &Dict| -> Vec<Object> {
            match doc.resolve(d.get("Annots").unwrap_or(&Object::Null)) {
                Object::Array(a) => a,
                _ => Vec::new(),
            }
        };
        let (oa, na) = (list(old, &op.dict), list(new, &np.dict));
        let old_refs: BTreeMap<Ref, Object> = oa.iter().filter_map(|o| o.as_ref().map(|r| (r, o.clone()))).collect();
        let new_refs: BTreeMap<Ref, Object> = na.iter().filter_map(|o| o.as_ref().map(|r| (r, o.clone()))).collect();
        for (r, o) in &new_refs {
            let d = dict_of(new, Some(o));
            let widget = d.is("Subtype", "Widget");
            match old_refs.get(r) {
                None if widget => {
                    // a signature field's widget, or a document time stamp's: its field (the
                    // widget when it has /T or /FT, else its /Parent) with the /FT and /V it
                    // holds, inherited too; one the form does not have by its own dictionary
                    let merged = d.contains("FT") || d.contains("T");
                    let field_ref = if merged { Some(*r) } else { d.get("Parent").and_then(Object::as_ref) };
                    let (sig, stamp) = match field_ref.and_then(|f| by_ref.get(&f)) {
                        Some(f) => (f.ft.as_deref() == Some(b"Sig"), is_doc_timestamp_value(new, f.v.as_deref())),
                        None => {
                            let field = if merged { d.clone() } else { dict_of(new, d.get("Parent")) };
                            (field.is("FT", "Sig"), is_doc_timestamp(new, &field))
                        }
                    };
                    let change = match (sig, stamp) {
                        (true, true) => Change::Dss,
                        (true, false) => Change::Signature(format!("a signature widget on page {}", i + 1)),
                        _ => Change::Other(format!("a new widget on page {}", i + 1)),
                    };
                    out.push(&c, change);
                }
                None => out.push(&c, Change::Annotation(format!("an annotation added on page {}", i + 1))),
                Some(oo) => {
                    let od = dict_of(old, Some(oo));
                    if widget {
                        let other = c.differing(&od, &d, &["AS", "AP", "V", "I", "Lock", "P", "Parent"]);
                        out.keys(&other, |keys| Change::Other(format!("a widget on page {}: /{keys}", i + 1)));
                    } else if !c.same(oo, o, 0) {
                        out.push(&c, Change::Annotation(format!("an annotation changed on page {}", i + 1)));
                    }
                }
            }
        }
        for (r, o) in &old_refs {
            if !new_refs.contains_key(r) {
                let widget = dict_of(old, Some(o)).is("Subtype", "Widget");
                out.push(&c, if widget { Change::Other(format!("a widget taken off page {}", i + 1)) } else { Change::Annotation(format!("an annotation taken off page {}", i + 1)) });
            }
        }
        // direct annotations: in their places
        let od: Vec<&Object> = oa.iter().filter(|o| o.as_ref().is_none()).collect();
        let nd: Vec<&Object> = na.iter().filter(|o| o.as_ref().is_none()).collect();
        if od.len() != nd.len() || !od.iter().zip(&nd).all(|(p, q)| c.same(p, q, 0)) {
            out.push(&c, Change::Annotation(format!("a direct annotation of page {}", i + 1)));
        }
    }
    // the AcroForm
    let (of, nf) = (dict_of(old, oc.get("AcroForm")), dict_of(new, nc.get("AcroForm")));
    for (k, proven) in c.differing(&of, &nf, &["Fields"]) {
        let change = match k.as_str() {
            "SigFlags" => Change::Signature(String::from("/SigFlags")),
            "NeedAppearances" | "DR" | "DA" | "XFA" => Change::FormFill(format!("the AcroForm's /{k}")),
            _ => Change::Other(format!("the AcroForm's /{k}")),
        };
        out.add(change, proven);
    }
    // the fields
    for (name, nf) in &new_fields {
        let sig = nf.ft.as_deref() == Some(b"Sig");
        let Some(of) = old_fields.get(name) else {
            // a document time stamp: a signature field (a /DocTimeStamp value in another is no
            // time stamp verify would check)
            if sig && is_doc_timestamp_value(new, nf.v.as_deref()) {
                out.push(&c, Change::Dss);
            } else if sig {
                out.push(&c, Change::Signature(format!("the signature field {name} added")));
            } else if nf.dict.contains("Kids") && !nf.dict.contains("FT") {
                // a parent of new fields: its terminal fields count
            } else {
                out.push(&c, Change::Other(format!("a new field {name}")));
            }
            continue;
        };
        // a list box's /I (the indices selected) goes with its /V: set_field writes both
        let other = c.differing(&of.dict, &nf.dict, &["V", "I", "AS", "AP", "Kids", "Lock", "P", "Parent"]);
        out.keys(&other, |keys| Change::Other(format!("the field {name}: /{keys}")));
        // each comparison with its own proof: a later one that runs out does not undo it.  The
        // value as the field holds it: a parent's /V set later changes its kids' (a lock on a kid
        // covers that)
        let mut value = c.value_differs(of.v.as_deref(), nf.v.as_deref());
        for k in ["I", "AS"] {
            let (d, p) = c.key_differs(&of.dict, &nf.dict, k);
            value = (value.0 || d, value.1 || p);
        }
        let lock = c.key_differs(&of.dict, &nf.dict, "Lock");
        let ap = c.key_differs(&of.dict, &nf.dict, "AP");
        let (filled, filled_proven) = (value.0 || lock.0, value.1 || lock.1);
        if sig {
            // a FieldMDP lock covers signature fields too, a document time stamp's as well: one
            // it names stays as it was
            let was = old.resolve(of.v.as_deref().unwrap_or(&Object::Null));
            let change = match (was.is_null(), filled) {
                (true, true) if locked(name) => Some((Change::Other(format!("the locked signature field {name} signed")), filled_proven)),
                (true, true) if is_doc_timestamp_value(new, nf.v.as_deref()) => Some((Change::Dss, filled_proven)),
                (true, true) => Some((Change::Signature(format!("the signature field {name} signed")), filled_proven)),
                (false, true) => Some((Change::Other(format!("the signature of {name} replaced")), filled_proven)),
                _ if ap.0 && locked(name) => Some((Change::Other(format!("the appearance of the locked signature field {name}")), ap.1)),
                _ if ap.0 => Some((Change::Signature(format!("the appearance of {name}")), ap.1)),
                _ => None,
            };
            if let Some((change, proven)) = change {
                out.add(change, proven);
            }
        } else if filled {
            out.add(if locked(name) { Change::Other(format!("the locked field {name}")) } else { Change::FormFill(name.clone()) }, filled_proven);
        } else if ap.0 {
            out.add(if locked(name) { Change::Other(format!("the appearance of the locked field {name}")) } else { Change::FormFill(name.clone()) }, ap.1);
        }
        // widgets that are no fields: in their places, /AS and /AP may change
        if of.widgets.len() != nf.widgets.len() {
            out.push(&c, Change::Other(format!("the widgets of {name}")));
        } else {
            for (ow, nw) in of.widgets.iter().zip(&nf.widgets) {
                let other = c.differing(ow, nw, &["AS", "AP", "P", "Parent"]);
                if !other.is_empty() {
                    out.keys(&other, |keys| Change::Other(format!("a widget of {name}: /{keys}")));
                } else if !c.dicts(ow, nw, &["P", "Parent"], 0) {
                    out.push(&c, if locked(name) { Change::Other(format!("the locked field {name}")) } else { Change::FormFill(name.clone()) });
                }
            }
        }
    }
    for name in old_fields.keys() {
        if !new_fields.contains_key(name) {
            out.push(&c, Change::Other(format!("the field {name} taken out")));
        }
    }
    Diff { changes: out.0, complete: !c.exhausted }
}

// sign::diff -- what changed after a signature: the revision it signs against the document as it
// is now (ISO 32000-2, 12.8.2.2 DocMDP and 12.8.2.4 FieldMDP; judged as Acrobat and pyHanko do)
//
// Compared, references followed and streams by their decoded data: the catalog key by key, the
// pages (count, dictionaries without /Annots and /Parent, inherited resources, contents), each
// page's annotations, the AcroForm and every field of it.  Each difference is a Change:
//
//   Dss         the document security store, the catalog's /Extensions, a document time stamp
//               (its field and widget): always allowed (PAdES's long-term updates)
//   FormFill    a field's value, its widgets' /AS and /AP, /NeedAppearances, /DR, /XFA dropped,
//               the document information and XMP metadata (allowed from DocMDP 2)
//   Signature   a signature field signed or added, /SigFlags (from 2)
//   Annotation  annotations other than widgets added, changed, taken out (3)
//   Other       anything else: page content, resources, the page tree, other catalog keys, a
//               field's definition, widgets added or taken out, new fields that are no signature
//               fields, a locked field's value (never allowed)
//
// What is compared is bounded (a work budget, nesting 40 deep): past it, the rest is an Other.
// Objects nothing reaches do not count.  A page that something refers to (a widget's /P, a
// destination) is compared as the same page, not by its contents (those are the pages' own
// comparison); /P and /Parent of fields and widgets are left out for the same reason.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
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
    /// pairs of references under comparison (a cycle compares as the same)
    seen: BTreeSet<(Ref, Ref)>,
}

impl Cmp<'_> {
    fn same(&mut self, a: &Object, b: &Object, depth: u32) -> bool {
        if self.budget == 0 || depth > MAX_DEPTH {
            return false;
        }
        self.budget -= 1;
        if let (Object::Ref(ra), Object::Ref(rb)) = (a, b) {
            if !self.seen.insert((*ra, *rb)) {
                return true;
            }
            // a page referred to: the same page
            if let (Some(i), Some(j)) = (self.old.page_of(*ra), self.new.page_of(*rb)) {
                return i == j;
            }
        }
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
                self.budget = self.budget.saturating_sub(n);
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
    fn differing(&mut self, x: &Dict, y: &Dict, skip: &[&str]) -> Vec<String> {
        let keys: BTreeSet<Vec<u8>> = x.iter().chain(y.iter()).map(|(k, _)| k.0.clone()).filter(|k| !skip.iter().any(|s| s.as_bytes() == k.as_slice())).collect();
        let mut out = Vec::new();
        for k in keys {
            let differs = match (x.get_bytes(&k), y.get_bytes(&k)) {
                (Some(p), Some(q)) => !self.same(p, q, 1),
                (None, None) => false,
                _ => true,
            };
            if differs {
                out.push(String::from_utf8_lossy(&k).into_owned());
            }
        }
        out
    }
}

fn dict_of(doc: &Document, o: Option<&Object>) -> Dict {
    match o.map(|o| doc.resolve(o)) {
        Some(Object::Dict(d)) => d,
        Some(Object::Stream(s)) => s.dict,
        _ => Dict::new(),
    }
}

/// a terminal field or a field node by full name: its dictionary, its inherited /FT, whether it
/// is a terminal one, its widgets that are no fields (direct or by reference)
struct FieldNode {
    dict: Dict,
    ft: Option<Vec<u8>>,
    widgets: Vec<Dict>,
}

fn fields(doc: &Document) -> BTreeMap<String, FieldNode> {
    let mut out = BTreeMap::new();
    let form = dict_of(doc, doc.catalog().get("AcroForm"));
    let Object::Array(roots) = doc.resolve(form.get("Fields").unwrap_or(&Object::Null)) else { return out };
    let mut stack: Vec<(Object, String, Option<Vec<u8>>, u32)> = roots.into_iter().rev().map(|o| (o, String::new(), None, 0)).collect();
    let mut seen: BTreeSet<Ref> = BTreeSet::new();
    let mut work = 0u32;
    while let Some((o, parent, ft, depth)) = stack.pop() {
        work += 1;
        if depth > 32 || work > 200_000 {
            break;
        }
        if let Object::Ref(r) = o {
            if !seen.insert(r) {
                continue;
            }
        }
        let d = dict_of(doc, Some(&o));
        let name = match d.get("T").map(|t| doc.resolve(t)) {
            Some(Object::String(s)) => {
                let t = text_string(&s);
                if parent.is_empty() { t } else { format!("{parent}.{t}") }
            }
            _ => parent.clone(),
        };
        let ft = d.name("FT").map(<[u8]>::to_vec).or(ft);
        let kids = match doc.resolve(d.get("Kids").unwrap_or(&Object::Null)) {
            Object::Array(a) => a,
            _ => Vec::new(),
        };
        let (field_kids, widget_kids): (Vec<Object>, Vec<Object>) = kids.into_iter().partition(|k| dict_of(doc, Some(k)).contains("T"));
        let widgets: Vec<Dict> = widget_kids.iter().map(|k| dict_of(doc, Some(k))).collect();
        for k in field_kids.into_iter().rev() {
            stack.push((k, name.clone(), ft.clone(), depth + 1));
        }
        out.insert(name, FieldNode { dict: d, ft, widgets });
    }
    out
}

/// whether a field's value is a document time stamp
fn is_doc_timestamp(doc: &Document, d: &Dict) -> bool {
    dict_of(doc, d.get("V")).is("Type", "DocTimeStamp")
}

/// the changes after `old` in `new`; `locked` says which fields a FieldMDP lock covers
pub(crate) fn changes(old: &Document, new: &Document, locked: &dyn Fn(&str) -> bool) -> Vec<Change> {
    let mut c = Cmp { old, new, budget: BUDGET, seen: BTreeSet::new() };
    let mut out: Vec<Change> = Vec::new();
    // the catalog
    let (oc, nc) = (old.catalog(), new.catalog());
    // the page tree too (its pages by their numbers): a new tree is a change even where a reader
    // finds the old pages again
    for k in c.differing(&oc, &nc, &["AcroForm"]) {
        out.push(match k.as_str() {
            "DSS" | "Extensions" => Change::Dss,
            "Metadata" => Change::FormFill(String::from("the XMP metadata")),
            _ => Change::Other(format!("the catalog's /{k}")),
        });
    }
    if !c.same(&Object::Dict(old.trailer().get("Info").map(|o| old.resolve(o)).and_then(|o| o.as_dict().cloned()).unwrap_or_default()), &Object::Dict(new.trailer().get("Info").map(|o| new.resolve(o)).and_then(|o| o.as_dict().cloned()).unwrap_or_default()), 0) {
        out.push(Change::FormFill(String::from("the document information")));
    }
    // the pages
    if old.page_count() != new.page_count() {
        out.push(Change::Other(String::from("the pages (their number)")));
    }
    let new_fields = fields(new);
    let sig_names: BTreeSet<String> = new_fields.iter().filter(|(_, f)| f.ft.as_deref() == Some(b"Sig")).map(|(n, _)| n.clone()).collect();
    for i in 0..old.page_count().min(new.page_count()) {
        let (op, np) = (&old.pages()[i], &new.pages()[i]);
        for k in c.differing(&op.dict, &np.dict, &["Annots", "Parent"]) {
            out.push(Change::Other(format!("page {}: /{k}", i + 1)));
        }
        if !c.dicts(&op.resources, &np.resources, &[], 0) {
            out.push(Change::Other(format!("page {}: its resources", i + 1)));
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
                    // a signature field's widget, or a document time stamp's
                    let field = if d.contains("FT") || d.contains("T") { d.clone() } else { dict_of(new, d.get("Parent")) };
                    let sig = field.is("FT", "Sig") || sig_names.iter().any(|n| new_fields.get(n).is_some_and(|f| f.dict == field));
                    out.push(match (sig, is_doc_timestamp(new, &field)) {
                        (_, true) => Change::Dss,
                        (true, _) => Change::Signature(format!("a signature widget on page {}", i + 1)),
                        _ => Change::Other(format!("a new widget on page {}", i + 1)),
                    });
                }
                None => out.push(Change::Annotation(format!("an annotation added on page {}", i + 1))),
                Some(oo) => {
                    let od = dict_of(old, Some(oo));
                    if widget {
                        let other = c.differing(&od, &d, &["AS", "AP", "V", "Lock", "P", "Parent"]);
                        if !other.is_empty() {
                            out.push(Change::Other(format!("a widget on page {}: /{}", i + 1, other.join(" /"))));
                        }
                    } else if !c.same(oo, o, 0) {
                        out.push(Change::Annotation(format!("an annotation changed on page {}", i + 1)));
                    }
                }
            }
        }
        for (r, o) in &old_refs {
            if !new_refs.contains_key(r) {
                let widget = dict_of(old, Some(o)).is("Subtype", "Widget");
                out.push(if widget { Change::Other(format!("a widget taken off page {}", i + 1)) } else { Change::Annotation(format!("an annotation taken off page {}", i + 1)) });
            }
        }
        // direct annotations: in their places
        let od: Vec<&Object> = oa.iter().filter(|o| o.as_ref().is_none()).collect();
        let nd: Vec<&Object> = na.iter().filter(|o| o.as_ref().is_none()).collect();
        if od.len() != nd.len() || !od.iter().zip(&nd).all(|(p, q)| c.same(p, q, 0)) {
            out.push(Change::Annotation(format!("a direct annotation of page {}", i + 1)));
        }
    }
    // the AcroForm
    let (of, nf) = (dict_of(old, oc.get("AcroForm")), dict_of(new, nc.get("AcroForm")));
    for k in c.differing(&of, &nf, &["Fields"]) {
        out.push(match k.as_str() {
            "SigFlags" => Change::Signature(String::from("/SigFlags")),
            "NeedAppearances" | "DR" | "DA" | "XFA" => Change::FormFill(format!("the AcroForm's /{k}")),
            _ => Change::Other(format!("the AcroForm's /{k}")),
        });
    }
    // the fields
    let old_fields = fields(old);
    for (name, nf) in &new_fields {
        let sig = nf.ft.as_deref() == Some(b"Sig");
        let Some(of) = old_fields.get(name) else {
            if is_doc_timestamp(new, &nf.dict) {
                out.push(Change::Dss);
            } else if sig {
                out.push(Change::Signature(format!("the signature field {name} added")));
            } else if nf.dict.contains("Kids") && !nf.dict.contains("FT") {
                // a parent of new fields: its terminal fields count
            } else {
                out.push(Change::Other(format!("a new field {name}")));
            }
            continue;
        };
        let other = c.differing(&of.dict, &nf.dict, &["V", "AS", "AP", "Kids", "Lock", "P", "Parent"]);
        if !other.is_empty() {
            out.push(Change::Other(format!("the field {name}: /{}", other.join(" /"))));
        }
        let value_changed = !c.same(of.dict.get("V").unwrap_or(&Object::Null), nf.dict.get("V").unwrap_or(&Object::Null), 0) || !c.same(of.dict.get("AS").unwrap_or(&Object::Null), nf.dict.get("AS").unwrap_or(&Object::Null), 0);
        let lock_changed = !c.same(of.dict.get("Lock").unwrap_or(&Object::Null), nf.dict.get("Lock").unwrap_or(&Object::Null), 0);
        let ap_changed = !c.same(of.dict.get("AP").unwrap_or(&Object::Null), nf.dict.get("AP").unwrap_or(&Object::Null), 0);
        if sig {
            let was = old.resolve(of.dict.get("V").unwrap_or(&Object::Null));
            match (was.is_null(), value_changed || lock_changed) {
                (true, true) => out.push(if is_doc_timestamp(new, &nf.dict) { Change::Dss } else { Change::Signature(format!("the signature field {name} signed")) }),
                (false, true) => out.push(Change::Other(format!("the signature of {name} replaced"))),
                _ if ap_changed => out.push(Change::Signature(format!("the appearance of {name}"))),
                _ => {}
            }
        } else if value_changed || lock_changed {
            out.push(if locked(name) { Change::Other(format!("the locked field {name}")) } else { Change::FormFill(name.clone()) });
        } else if ap_changed {
            out.push(if locked(name) { Change::Other(format!("the appearance of the locked field {name}")) } else { Change::FormFill(name.clone()) });
        }
        // widgets that are no fields: in their places, /AS and /AP may change
        if of.widgets.len() != nf.widgets.len() {
            out.push(Change::Other(format!("the widgets of {name}")));
        } else {
            for (ow, nw) in of.widgets.iter().zip(&nf.widgets) {
                let other = c.differing(ow, nw, &["AS", "AP", "P", "Parent"]);
                if !other.is_empty() {
                    out.push(Change::Other(format!("a widget of {name}: /{}", other.join(" /"))));
                } else if !c.dicts(ow, nw, &["P", "Parent"], 0) {
                    out.push(if locked(name) { Change::Other(format!("the locked field {name}")) } else { Change::FormFill(name.clone()) });
                }
            }
        }
    }
    for name in old_fields.keys() {
        if !new_fields.contains_key(name) {
            out.push(Change::Other(format!("the field {name} taken out")));
        }
    }
    if c.budget == 0 {
        out.push(Change::Other(String::from("more than can be compared")));
    }
    out
}

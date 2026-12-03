// sign::diff -- what changed after a signature: the revision it signs against the document as it
// is now (ISO 32000-2, 12.8.2.2 DocMDP and 12.8.2.4 FieldMDP; judged as Acrobat and pyHanko do)
//
// Compared, references followed and streams by their decoded data: the catalog key by key, the
// pages (count, dictionaries without /Annots and /Parent, inherited resources, contents, and
// what a page inherits going up its /Parent as readers do), each page's annotations, the
// AcroForm and every field of it.  Each difference is a Change:
//
//   Dss         the document security store, the catalog's /Extensions, a document time stamp
//               (its field, and its widget when that shows neither on the screen nor on paper):
//               always allowed (PAdES's long-term updates)
//   FormFill    a field's value (a list box's /I with it), its widgets' /AS and /AP,
//               /NeedAppearances, /DA, /DR (none while a field other than a signature field is
//               locked), /XFA dropped (not added or replaced), the document information and
//               XMP metadata (allowed from DocMDP 2)
//   Signature   a signature field signed or added (a document time stamp's widget that shows
//               too), /SigFlags (from 2)
//   Annotation  annotations other than widgets added, changed, taken out, put in another
//               order (3)
//   Other       anything else: page content, resources, the page tree, other catalog keys, a
//               field's definition, widgets added, taken out or put in another order, a widget
//               of no field of the form (added, or changed in anything; a direct one in /Annots
//               too), new fields that are no signature fields, a field added below a locked
//               one, a locked field's value or signature, the appearance of a signature field
//               signed before, a /Parent that is not the field whose /Kids hold it, a field
//               put below another one (never allowed)
//
// What is compared is bounded (a work budget, each kid of the form and each attempt to match
// direct annotations counted too, streams decoding to 256 MiB together, nesting 40 deep, a form
// 32 deep and its names in 16 MiB; two fields of one full name are a form it cannot compare
// either): past it the comparison is incomplete, and what it found from there on is not proven
// (a difference may be one it could not compare; verify says Unknown then, unless a change
// before it decides).  Objects nothing reaches do not count.  A page that something refers to
// (a widget's /P, a destination) is compared as the same page, not by its contents (those are
// the pages' own comparison); /P of fields and widgets is left out for the same reason.
// /Parent is not compared as the field it leads to (its other kids' values would count): it
// must be the field whose /Kids hold the field or widget, the one this comparison takes its
// value from, and of a field the same object as before.  Where it is not (a widget of no field,
// a field or widget whose /Parent was another one already), the fields above it by /Parent are
// compared, but for their /Kids: what a viewer takes from them stays as it was.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::Change;
use crate::read::{text_string, Dict, Document, Error, Object, Ref, Stream};

const BUDGET: u32 = 400_000;
const MAX_DEPTH: u32 = 40;
/// what the streams compared may decode to together (the work budget charges what they hold)
const DECODED: usize = 256 << 20;

struct Cmp<'a> {
    old: &'a Document,
    new: &'a Document,
    budget: u32,
    /// bytes the streams compared may still decode to
    decoded_left: usize,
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
            // the catalog referred to (a FieldMDP reference's /Data): the same catalog, compared
            // on its own
            let root = |d: &Document| d.trailer().get("Root").and_then(Object::as_ref);
            let (or, nr) = (root(self.old), root(self.new));
            if Some(*ra) == or || Some(*rb) == nr {
                return Some(*ra) == or && Some(*rb) == nr;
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
                let (old, new) = (self.old, self.new);
                let (p, q) = (self.decoded(old, x), self.decoded(new, y));
                match (p, q) {
                    (Some(Ok(p)), Some(Ok(q))) => p == q,
                    // neither decodes (a filter not supported, damage): the same encoded bytes
                    // under the same dictionary are the same stream; other bytes may still
                    // decode alike (not proven)
                    (Some(Err(p)), Some(Err(q))) => {
                        if p != q {
                            self.exhausted = true;
                        }
                        p == q
                    }
                    // one decodes, the other does not: they differ
                    (Some(_), Some(_)) => false,
                    // past what may be decoded: the comparison has run out
                    _ => false,
                }
            }
            _ => a == b,
        }
    }

    /// a stream's data (up to an image filter) within what is left to decode: Err with its
    /// encoded bytes (decrypted) when it cannot be decoded (none when not even those can be
    /// read), None when it goes past what is left (the comparison has run out)
    fn decoded(&mut self, doc: &Document, s: &Stream) -> Option<Result<Vec<u8>, Vec<u8>>> {
        match doc.decode_until_image_max(s, self.decoded_left) {
            Ok((d, _)) => {
                self.decoded_left -= d.len();
                Some(Ok(d))
            }
            Err(Error::Limit(_)) => {
                self.budget = 0;
                self.exhausted = true;
                None
            }
            Err(_) => Some(Err(doc.encoded(s).unwrap_or_default())),
        }
    }

    /// one more piece of work: false (and the comparison run out) when there is none left
    fn charge(&mut self) -> bool {
        if self.budget == 0 {
            self.exhausted = true;
            return false;
        }
        self.budget -= 1;
        true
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

/// the fields of a form: by full name, the widgets that belong to them (by reference: a field
/// that is its own widget, the widgets among its /Kids), whether all were walked
struct Form {
    fields: BTreeMap<String, FieldNode>,
    widgets: BTreeSet<Ref>,
    /// the fields and widgets whose /Parent is not the field whose /Kids hold them (none at the
    /// top), with that /Parent and their dictionary: a viewer takes their value from it, this
    /// walk from the field above
    misparented: BTreeMap<String, (Option<Object>, Dict)>,
    whole: bool,
}

/// whether a field's or widget's /Parent is the field that holds it (`above`, None: at the top
/// of the form or below a direct field, no /Parent can name either)
fn parent_is(d: &Dict, above: Option<Ref>) -> bool {
    match (d.get("Parent"), above) {
        (None | Some(Object::Null), None) => true,
        (Some(Object::Ref(p)), Some(a)) => *p == a,
        _ => false,
    }
}

/// the fields by full name, and whether all were walked (false: a branch deeper than 32, more
/// than 200 000 nodes or NAME_BUDGET bytes of names, two fields of one full name: which of
/// them is the field is not known).  A parent's name, /FT and /V are shared by its kids
fn fields(doc: &Document) -> Form {
    let mut form = Form { fields: BTreeMap::new(), widgets: BTreeSet::new(), misparented: BTreeMap::new(), whole: true };
    let acro = dict_of(doc, doc.catalog().get("AcroForm"));
    let Object::Array(roots) = doc.resolve(acro.get("Fields").unwrap_or(&Object::Null)) else { return form };
    // the node, its parent's full name, the /FT and /V it inherits, its depth, the field whose
    // /Kids hold it (by reference)
    type Node = (Object, Rc<str>, Option<Rc<[u8]>>, Option<Rc<Object>>, u32, Option<Ref>);
    let mut stack: Vec<Node> = roots.into_iter().rev().map(|o| (o, Rc::from(""), None, None, 0, None)).collect();
    let mut seen: BTreeSet<Ref> = BTreeSet::new();
    let mut work = 0u32;
    let mut names_left = NAME_BUDGET;
    while let Some((o, parent, ft, v, depth, above)) = stack.pop() {
        work += 1;
        if work > 200_000 {
            form.whole = false;
            return form;
        }
        if depth > 32 {
            form.whole = false;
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
            form.whole = false;
            return form;
        }
        names_left -= name.len();
        if !parent_is(&d, above) {
            form.misparented.insert(format!("the field {name}"), (d.get("Parent").cloned(), d.clone()));
        }
        let ft: Option<Rc<[u8]>> = d.name("FT").map(Rc::from).or(ft);
        let v: Option<Rc<Object>> = d.get("V").map(|x| Rc::new(x.clone())).or(v);
        let kids = match doc.resolve(d.get("Kids").unwrap_or(&Object::Null)) {
            Object::Array(a) => a,
            _ => Vec::new(),
        };
        // each kid is work, the widgets kept too (many fields sharing one large /Kids)
        work = work.saturating_add(u32::try_from(kids.len()).unwrap_or(u32::MAX));
        if work > 200_000 {
            form.whole = false;
            return form;
        }
        let (field_kids, widget_kids): (Vec<Object>, Vec<Object>) = kids.into_iter().partition(|k| dict_of(doc, Some(k)).contains("T"));
        let kid_widgets: Vec<Dict> = widget_kids.iter().map(|k| dict_of(doc, Some(k))).collect();
        for (i, w) in kid_widgets.iter().enumerate() {
            if !parent_is(w, r) {
                form.misparented.insert(format!("a widget of {name} ({})", i + 1), (w.get("Parent").cloned(), w.clone()));
            }
        }
        form.widgets.extend(widget_kids.iter().filter_map(Object::as_ref));
        if let Some(r) = r.filter(|_| d.is("Subtype", "Widget")) {
            form.widgets.insert(r);
        }
        for k in field_kids.into_iter().rev() {
            stack.push((k, name.clone(), ft.clone(), v.clone(), depth + 1, r));
        }
        // a second field of a name already taken (a clone appended after the signature): the
        // comparison cannot tell which one is the field
        if form.fields.insert(String::from(&*name), FieldNode { r, dict: d, ft, v, widgets: kid_widgets }).is_some() {
            form.whole = false;
        }
    }
    form
}

/// whether a widget shows on the screen or on paper: a /Rect of some width and height, not
/// /Hidden in /F, not /NoView unless it prints (/Print) or /ToggleNoView may show it
fn renders(doc: &Document, d: &Dict) -> bool {
    let flags = match d.get("F").map(|f| doc.resolve(f)) {
        Some(Object::Int(f)) => f,
        _ => 0,
    };
    let (hidden, no_view, print, toggle) = (2, 32, 4, 256);
    if flags & hidden != 0 || (flags & no_view != 0 && flags & (print | toggle) == 0) {
        return false;
    }
    let n: Vec<f64> = match d.get("Rect").map(|r| doc.resolve(r)) {
        Some(Object::Array(a)) => a.iter().filter_map(|o| doc.resolve(o).as_f64()).collect(),
        _ => Vec::new(),
    };
    // a rectangle that is not four numbers: as one that shows
    let [x0, y0, x1, y1] = n[..] else { return true };
    (x1 - x0).abs() > 0.0 && (y1 - y0).abs() > 0.0
}

/// the keys of a widget of no field that differ: all but /P (its page, the pages' comparison),
/// and the fields above it by /Parent (parents_differ)
fn widget_differs(c: &mut Cmp, od: &Dict, nd: &Dict) -> Vec<(String, bool)> {
    let mut keys = c.differing(od, nd, &["P", "Parent"]);
    keys.extend(parents_differ(c, od, nd));
    keys
}

/// the fields above a node by /Parent, as a viewer goes up for /V, /FT, /DA and the rest (for a
/// node the walk of the form does not reach that way): the same objects in both revisions (a
/// reference: the same object) and alike in all but /Kids (their other kids) and /Parent (the
/// next one up, compared so), 32 up at most -> the keys that differ ("Parent /V"), each with
/// whether that is proven
fn parents_differ(c: &mut Cmp, od: &Dict, nd: &Dict) -> Vec<(String, bool)> {
    let up = |d: &Dict| d.get("Parent").filter(|p| !p.is_null()).cloned();
    let (mut o, mut n) = (up(od), up(nd));
    let mut out = Vec::new();
    for level in 1..=32 {
        let path = "Parent /".repeat(level);
        let (p, q) = match (&o, &n) {
            (None, None) => break,
            (Some(p), Some(q)) if p == q => (p.clone(), q.clone()),
            _ => {
                out.push((String::from(path.trim_end_matches(" /")), !c.exhausted));
                break;
            }
        };
        let (pd, qd) = (dict_of(c.old, Some(&p)), dict_of(c.new, Some(&q)));
        for (k, proven) in c.differing(&pd, &qd, &["Kids", "Parent", "P"]) {
            out.push((format!("{path}{k}"), proven));
        }
        o = up(&pd);
        n = up(&qd);
    }
    out
}

/// a page attribute as a reader that goes up /Parent finds it (not down /Kids as this reader
/// does): from the nearest node above that has it, 32 up at most
fn inherited_up(doc: &Document, page: &Dict, key: &str) -> Option<Object> {
    let mut at = page.get("Parent").cloned();
    for _ in 0..32 {
        let d = dict_of(doc, at.as_ref());
        if let Some(v) = d.get(key) {
            return Some(v.clone());
        }
        at = d.get("Parent").cloned();
        at.as_ref()?;
    }
    None
}

/// an entry of a page's /Annots in both revisions: by reference, a direct widget by its place
/// among those, another direct annotation by its place among those before (matched by what it
/// holds, or as one changed)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Entry {
    At(Ref),
    Widget(usize),
    Annot(usize),
}

/// whether a widget's place among the entries changed from `was` to `now` (each entry with
/// whether it is a widget there): an entry drawn below it before is above it now, or the other
/// way.  Entries not in both, or twice: as moved
fn moved_widget(was: &[(Entry, bool)], now: &[(Entry, bool)]) -> bool {
    let pos: BTreeMap<Entry, usize> = now.iter().enumerate().map(|(i, e)| (e.0, i)).collect();
    let unique: BTreeSet<Entry> = was.iter().map(|e| e.0).collect();
    if pos.len() != now.len() || unique.len() != was.len() || was.len() != now.len() || !was.iter().all(|e| pos.contains_key(&e.0)) {
        return true;
    }
    let widget: BTreeSet<Entry> = was.iter().chain(now).filter(|e| e.1).map(|e| e.0).collect();
    // each entry's place now, in the order before: a widget with a later place before it, or an
    // earlier one after it, changed places with that one
    let seq: Vec<usize> = was.iter().map(|e| pos[&e.0]).collect();
    let mut before = Vec::with_capacity(seq.len());
    let mut most: Option<usize> = None;
    for &s in &seq {
        before.push(most);
        most = Some(most.map_or(s, |m| m.max(s)));
    }
    let mut after = alloc::vec![None; seq.len()];
    let mut least: Option<usize> = None;
    for i in (0..seq.len()).rev() {
        after[i] = least;
        least = Some(least.map_or(seq[i], |m| m.min(seq[i])));
    }
    (0..seq.len()).any(|i| widget.contains(&was[i].0) && (before[i].is_some_and(|m| m > seq[i]) || after[i].is_some_and(|m| m < seq[i])))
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
    let mut c = Cmp { old, new, budget: BUDGET, decoded_left: DECODED, exhausted: false, active: BTreeSet::new(), assumed: 0, equal: BTreeSet::new(), unequal: BTreeSet::new() };
    let mut out = Found(Vec::new());
    // the fields first: a form too deep or too large to walk proves nothing
    let new_form = fields(new);
    let old_form = fields(old);
    if !(new_form.whole && old_form.whole) {
        c.exhausted = true;
    }
    let (new_fields, old_fields) = (&new_form.fields, &old_form.fields);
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
        // what it inherits by going up /Parent, as readers do (this one goes down /Kids): a
        // /Parent turned to another node may give other resources, boxes or rotation
        for k in ["Resources", "MediaBox", "CropBox", "Rotate"] {
            if op.dict.contains(k) || np.dict.contains(k) {
                continue;
            }
            let (a, b) = (inherited_up(old, &op.dict, k), inherited_up(new, &np.dict, k));
            let (differs, proven) = c.value_differs(a.as_ref(), b.as_ref());
            if differs {
                out.add(Change::Other(format!("page {}: /{k} through /Parent", i + 1)), proven);
            }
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
                    // holds, inherited too.  A widget of no field the form has is no signature
                    // widget (nothing checks what it shows); a document time stamp's that shows
                    // is a signature widget (it may cover what was signed)
                    let merged = d.contains("FT") || d.contains("T");
                    let field_ref = if merged { Some(*r) } else { d.get("Parent").and_then(Object::as_ref) };
                    let field = field_ref.and_then(|f| by_ref.get(&f)).filter(|_| new_form.widgets.contains(r));
                    let change = match field.map(|f| (f.ft.as_deref() == Some(b"Sig"), is_doc_timestamp_value(new, f.v.as_deref()))) {
                        Some((true, true)) if !renders(new, &d) => Change::Dss,
                        Some((true, true)) => Change::Signature(format!("a document time stamp's widget that shows on page {}", i + 1)),
                        Some((true, false)) => Change::Signature(format!("a signature widget on page {}", i + 1)),
                        Some(_) => Change::Other(format!("a new widget on page {}", i + 1)),
                        None => Change::Other(format!("a new widget of no field of the form on page {}", i + 1)),
                    };
                    out.push(&c, change);
                }
                None => out.push(&c, Change::Annotation(format!("an annotation added on page {}", i + 1))),
                Some(oo) => {
                    let od = dict_of(old, Some(oo));
                    // a widget in either revision (one made a /Stamp is still compared as one)
                    let widget = widget || od.is("Subtype", "Widget");
                    if widget && old_form.widgets.contains(r) && new_form.widgets.contains(r) {
                        // the fields compare its value and appearance
                        let other = c.differing(&od, &d, &["AS", "AP", "V", "I", "Lock", "P", "Parent"]);
                        out.keys(&other, |keys| Change::Other(format!("a widget on page {}: /{keys}", i + 1)));
                    } else if widget {
                        // a widget of no field (in one of the two forms): nothing else compares it
                        let other = widget_differs(&mut c, &od, &d);
                        out.keys(&other, |keys| Change::Other(format!("a widget of no field of the form on page {}: /{keys}", i + 1)));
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
        // direct annotations, in their places: the widgets among them are of no field (no /Kids
        // can name them), compared as such; the others as annotations
        let direct = |doc: &Document, list: &[Object], widgets: bool| -> Vec<Dict> { list.iter().filter(|o| o.as_ref().is_none()).map(|o| dict_of(doc, Some(o))).filter(|d| d.is("Subtype", "Widget") == widgets).collect() };
        let (ow, nw) = (direct(old, &oa, true), direct(new, &na, true));
        if ow.len() != nw.len() {
            out.push(&c, Change::Other(format!("the direct widgets of page {}", i + 1)));
        } else {
            for (p, q) in ow.iter().zip(&nw) {
                let other = widget_differs(&mut c, p, q);
                out.keys(&other, |keys| Change::Other(format!("a direct widget of page {}: /{keys}", i + 1)));
            }
        }
        // the other direct annotations, matched by what they hold (no reference names them),
        // wherever they stand now: each old one to a new one alike not matched yet (the one in
        // its own place first).  Those left over were taken out, changed or added (an
        // annotation's change); one left over of each, in order, count as one changed, so that
        // one changed and moved past a widget is not missed (one taken out below the widgets and
        // another added above them in the same update count so too)
        let (od, nd) = (direct(old, &oa, false), direct(new, &na, false));
        let mut old_to_new: Vec<Option<usize>> = alloc::vec![None; od.len()];
        let mut used = alloc::vec![false; nd.len()];
        // each attempt costs (one a key missing on one side decides too): past the budget the
        // matching stops, the comparison incomplete
        for (k, p) in od.iter().enumerate() {
            let mut found = None;
            for j in core::iter::once(k).chain(0..nd.len()) {
                if j >= nd.len() || used[j] {
                    continue;
                }
                if !c.charge() {
                    break;
                }
                if c.dicts(p, &nd[j], &[], 0) {
                    found = Some(j);
                    break;
                }
            }
            if let Some(j) = found {
                used[j] = true;
                old_to_new[k] = Some(j);
            }
            if c.exhausted {
                break;
            }
        }
        let lost: Vec<usize> = (0..od.len()).filter(|&k| old_to_new[k].is_none()).collect();
        let gained: Vec<usize> = (0..nd.len()).filter(|&j| !used[j]).collect();
        if !lost.is_empty() || !gained.is_empty() {
            out.push(&c, Change::Annotation(format!("a direct annotation of page {}", i + 1)));
        }
        for (&k, &j) in lost.iter().zip(&gained) {
            old_to_new[k] = Some(j);
        }
        let new_to_old: BTreeMap<usize, usize> = old_to_new.iter().enumerate().filter_map(|(k, j)| j.map(|j| (j, k))).collect();
        // the order they are drawn in (a later one on top), of the entries in both lists: by
        // reference those in both, the direct widgets by their place among them when there are
        // as many as before (else a change above), the other direct annotations as matched.  A
        // widget whose place among them changed (one drawn below it before is above it now, or
        // the other way): Other; annotations alone: Annotation
        let same_w = ow.len() == nw.len();
        let entries = |doc: &Document, list: &[Object], other: &BTreeMap<Ref, Object>, before: bool| -> Vec<(Entry, bool)> {
            let (mut w, mut a) = (0, 0);
            list.iter()
                .filter_map(|o| {
                    let widget = dict_of(doc, Some(o)).is("Subtype", "Widget");
                    match o.as_ref() {
                        Some(r) => other.contains_key(&r).then_some((Entry::At(r), widget)),
                        None if widget => {
                            w += 1;
                            same_w.then_some((Entry::Widget(w - 1), true))
                        }
                        None => {
                            a += 1;
                            let k = if before { old_to_new[a - 1].map(|_| a - 1) } else { new_to_old.get(&(a - 1)).copied() };
                            k.map(|k| (Entry::Annot(k), false))
                        }
                    }
                })
                .collect()
        };
        let (was, now) = (entries(old, &oa, &new_refs, true), entries(new, &na, &old_refs, false));
        if was.iter().map(|e| e.0).ne(now.iter().map(|e| e.0)) {
            let change = if moved_widget(&was, &now) { Change::Other(format!("the order of the widgets of page {}", i + 1)) } else { Change::Annotation(format!("the order of the annotations of page {}", i + 1)) };
            out.push(&c, change);
        }
    }
    // the AcroForm
    let (of, nf) = (dict_of(old, oc.get("AcroForm")), dict_of(new, nc.get("AcroForm")));
    // what makes the appearances of fields (/NeedAppearances, /DA, /DR) may change how a locked
    // one looks without its /V or /AP; XFA only dropped (viewers show an XFA form instead)
    let any_locked = new_fields.iter().any(|(n, f)| f.ft.as_deref() != Some(b"Sig") && locked(n));
    let xfa_dropped = new.resolve(nf.get("XFA").unwrap_or(&Object::Null)).is_null();
    for (k, proven) in c.differing(&of, &nf, &["Fields"]) {
        let change = match k.as_str() {
            "SigFlags" => Change::Signature(String::from("/SigFlags")),
            "NeedAppearances" | "DR" | "DA" if any_locked => Change::Other(format!("the AcroForm's /{k} (with a locked field)")),
            "NeedAppearances" | "DR" | "DA" => Change::FormFill(format!("the AcroForm's /{k}")),
            "XFA" if xfa_dropped => Change::FormFill(String::from("the AcroForm's /XFA dropped")),
            _ => Change::Other(format!("the AcroForm's /{k}")),
        };
        out.add(change, proven);
    }
    // the fields: their /Parent the field whose /Kids hold them.  One that was not so before
    // either: what it inherits from that /Parent (and above) as it was too
    for (what, (p, nd)) in &new_form.misparented {
        match old_form.misparented.get(what) {
            Some((q, od)) if q == p => {
                let other = parents_differ(&mut c, od, nd);
                out.keys(&other, |keys| Change::Other(format!("{what}, whose /Parent is not the field whose /Kids hold it: /{keys}")));
            }
            _ => out.push(&c, Change::Other(format!("{what}: its /Parent is not the field whose /Kids hold it"))),
        }
    }
    for (name, nf) in new_fields {
        let sig = nf.ft.as_deref() == Some(b"Sig");
        let Some(of) = old_fields.get(name) else {
            // added below a field of the signed revision: that field's /Kids changed (a lock on
            // it or on the new one covers that)
            let below = name.rmatch_indices('.').map(|(i, _)| &name[..i]).find(|a| old_fields.contains_key(*a));
            if let Some(a) = below.filter(|a| locked(a) || locked(name)) {
                out.push(&c, Change::Other(format!("the field {name} added below the locked field {a}")));
                continue;
            }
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
        let mut other = c.differing(&of.dict, &nf.dict, &["V", "I", "AS", "AP", "Kids", "Lock", "P", "Parent"]);
        // put below another field (a new one without a name keeps its full name, and gives it
        // its /DA, /Ff ...): /Parent by what it is (its contents are that field's comparison)
        let up = |d: &Dict| d.get("Parent").filter(|p| !p.is_null()).cloned();
        if up(&of.dict) != up(&nf.dict) {
            other.push((String::from("Parent"), !c.exhausted));
        }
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
        // a signature field signed before: how it looks stays as it was too
        let signed = sig && !old.resolve(of.v.as_deref().unwrap_or(&Object::Null)).is_null();
        if sig {
            // a FieldMDP lock covers signature fields too, a document time stamp's as well: one
            // it names stays as it was
            let change = match (!signed, filled) {
                (true, true) if locked(name) => Some((Change::Other(format!("the locked signature field {name} signed")), filled_proven)),
                (true, true) if is_doc_timestamp_value(new, nf.v.as_deref()) && !(ap.0 && renders(new, &nf.dict)) => Some((Change::Dss, filled_proven)),
                (true, true) if is_doc_timestamp_value(new, nf.v.as_deref()) => Some((Change::Signature(format!("the appearance of the document time stamp {name}")), filled_proven || ap.1)),
                (true, true) => Some((Change::Signature(format!("the signature field {name} signed")), filled_proven)),
                (false, true) => Some((Change::Other(format!("the signature of {name} replaced")), filled_proven)),
                _ if ap.0 && locked(name) => Some((Change::Other(format!("the appearance of the locked signature field {name}")), ap.1)),
                _ if ap.0 && signed => Some((Change::Other(format!("the appearance of the signed field {name}")), ap.1)),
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
        // widgets that are no fields: in their places, /AS and /AP may change (not of a locked
        // field, nor of a signature field signed before)
        if of.widgets.len() != nf.widgets.len() {
            out.push(&c, Change::Other(format!("the widgets of {name}")));
        } else {
            for (ow, nw) in of.widgets.iter().zip(&nf.widgets) {
                let other = c.differing(ow, nw, &["AS", "AP", "P", "Parent"]);
                if !other.is_empty() {
                    out.keys(&other, |keys| Change::Other(format!("a widget of {name}: /{keys}")));
                } else if !c.dicts(ow, nw, &["P", "Parent"], 0) {
                    out.push(
                        &c,
                        if locked(name) {
                            Change::Other(format!("the locked field {name}"))
                        } else if signed {
                            Change::Other(format!("the appearance of the signed field {name}"))
                        } else {
                            Change::FormFill(name.clone())
                        },
                    );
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

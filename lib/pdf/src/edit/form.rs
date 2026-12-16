// edit::form -- filling in the fields of an interactive form (ISO 32000-1, 12.7) and flattening
// them into their pages.
//
// set_field finds a terminal field by its full name (the partial names of the parents joined by
// dots), checks the value against the field's kind and gives the field its /V and each widget
// a new normal appearance (appear.rs) or, for buttons, its /AS:
//
//   Text(s)          a text field (MaxLen counts characters), an editable combo box
//   Choice(values)   a list box or combo box: export values or the texts shown (/Opt), several
//                    only with MultiSelect; a radio button group or check box: the export
//                    value or state name of the button to turn on (none: all off)
//   Check(on)        a check box
//
// A text field's /RV is dropped (it would show the old value), the AcroForm's /XFA too (Acrobat
// would show the XFA data instead).  A form with NeedAppearances gets the appearances of all its
// fields with the first value set, and the flag goes (as Acrobat saves): a viewer would else
// make them again in the /DA font and lose what a fallback font shows.  Read-only fields are filled as any other (Field::read_only
// says which they are); signature fields and push buttons take no value.  JavaScript (format,
// calculate, /AA) is not run.
//
// The text is set in the font of /DA from the form's /DR when it has every character (a simple
// font: its encoding; an embedded subset only for the codes it has widths for).  Otherwise the
// whole text takes fonts of the FontSource (set_fonts; SystemFonts by default): a sans-serif
// substitute of the /DA font for Latin, Greek and Cyrillic, and one of the language for other
// scripts (kana ja, hangul ko, Han after set_lang or the document's /Lang, else zh-Hans; Arabic,
// Hebrew, Thai, Indic and others by their language, then the usual families of Windows, macOS
// and Linux for the script), each the first that has the characters it is for; embedded as
// subsets in the update, once for all its appearances.  /DA itself stays as it is.  Drawing
// (widget_ap) makes appearances from the same parts, in the /DA font alone.
//
// flatten draws each visible widget's appearance into its page (a form XObject after the page's
// content, which is wrapped in q .. Q; under the widget's /OC as marked content) and takes the
// widget off the page and the field out of the form, parents left without kids too; flattening
// every field removes the AcroForm.  Signature fields stay.  Fields whose appearance is missing
// or that NeedAppearances asks for get one first, from the value they have (/V inherited too,
// /I choosing among options of one export value); their values do not change, and an
// appearance that cannot be made again stays as it is.  A form with NeedAppearances keeps the
// flag when one of its fields' appearances cannot be made.
//
// set_field and flatten are transactions: when they fail, the update is as it was (the objects
// they added gone, those they changed as before).
//
// Fields are indirect objects (12.7.3.1); one that is not is changed inside the object that
// holds it.

use super::Update;
use crate::appear::{self, Color, Da, Face, Frame, Text};
use crate::font::FontData;
use crate::read::font::Font;
use crate::read::{Dict, Error, FontQuery, Name, Object, Ref, SystemFonts};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// a value for Update::set_field
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldValue<'a> {
    Text(&'a str),
    Check(bool),
    Choice(&'a [&'a str]),
}

const FF_MULTILINE: u32 = 1 << 12;
const FF_PASSWORD: u32 = 1 << 13;
const FF_NO_TOGGLE_OFF: u32 = 1 << 14;
const FF_RADIO: u32 = 1 << 15;
const FF_PUSH: u32 = 1 << 16;
const FF_COMBO: u32 = 1 << 17;
const FF_EDIT: u32 = 1 << 18;
const FF_MULTISELECT: u32 = 1 << 21;
const FF_COMB: u32 = 1 << 24;
const FF_UNISON: u32 = 1 << 25;

/// the nodes of the field tree one walk visits, and how deep it goes
const MAX_NODES: usize = 1 << 20;
const MAX_DEPTH: u32 = 64;
/// the most fallback fonts one update embeds
const MAX_FALLBACKS: usize = 8;
/// the characters of a value whose fonts are looked for (what appear.rs shows at most)
const MAX_SHOWN: usize = 32 * 1024;

/// one step from an indirect object to a direct one inside it
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Key(Name),
    Index(usize),
}

/// where a dictionary is: an indirect object, or a path inside one
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Loc {
    holder: Ref,
    path: Vec<Step>,
}

impl Loc {
    fn of(r: Ref) -> Loc {
        Loc { holder: r, path: Vec::new() }
    }

    fn child(&self, key: &str, i: usize) -> Loc {
        let mut path = self.path.clone();
        path.push(Step::Key(Name(key.as_bytes().to_vec())));
        path.push(Step::Index(i));
        Loc { holder: self.holder, path }
    }

    fn key(&self, key: &str) -> Loc {
        let mut path = self.path.clone();
        path.push(Step::Key(Name(key.as_bytes().to_vec())));
        Loc { holder: self.holder, path }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Check,
    Radio,
    Push,
    Combo,
    List,
    Sig,
    Unknown,
}

/// a terminal field as a walk finds it
#[derive(Clone)]
struct Found {
    name: String,
    loc: Loc,
    dict: Dict,
    kind: Kind,
    ff: u32,
    /// inherited /DA, /Q, /V and /MaxLen
    da: Option<Vec<u8>>,
    q: Option<i64>,
    v: Object,
    max_len: Option<i64>,
    /// the widgets: the field itself when it is its only one
    widgets: Vec<(Loc, Dict)>,
    /// the array that holds the field and its place there
    slot: (Loc, usize),
}

impl Update<'_> {
    /// where fallback fonts come from (SystemFonts by default)
    pub fn set_fonts(&mut self, fonts: Rc<dyn crate::read::FontSource>) {
        self.fonts = Some(fonts);
    }

    /// the language of Han characters in values (zh-Hans, zh-Hant, ja, ko; else the
    /// document's /Lang)
    pub fn set_lang(&mut self, lang: &str) {
        self.lang = Some(String::from(lang));
    }

    // ------------------------------------------------------------------ locations

    fn root(&self) -> Result<Ref, Error> {
        self.doc.trailer().get("Root").and_then(Object::as_ref).ok_or(Error::Damaged("no catalog to change"))
    }

    /// the object at a location (resolved)
    fn load(&self, loc: &Loc) -> Object {
        let mut cur = self.get(loc.holder);
        for s in &loc.path {
            cur = match (s, &cur) {
                (Step::Key(k), Object::Dict(d)) => d.get_bytes(&k.0).cloned().unwrap_or_default(),
                (Step::Key(k), Object::Stream(st)) => st.dict.get_bytes(&k.0).cloned().unwrap_or_default(),
                (Step::Index(i), Object::Array(a)) => a.get(*i).cloned().unwrap_or_default(),
                _ => Object::Null,
            };
            cur = match cur {
                Object::Ref(r) => self.resolve(&Object::Ref(r)),
                o => o,
            };
        }
        cur
    }

    /// the object at a location becomes `v` (the indirect object holding it is written again)
    fn store(&mut self, loc: &Loc, v: Object) -> Result<(), Error> {
        if loc.path.is_empty() {
            return match self.get(loc.holder) {
                Object::Stream(s) => {
                    let Object::Dict(d) = v else { return Err(Error::Invalid("a stream replaced by another object")) };
                    let mut s = *s;
                    s.dict = d;
                    self.set(loc.holder, Object::Stream(alloc::boxed::Box::new(s)))
                }
                _ => self.set(loc.holder, v),
            };
        }
        let mut top = self.get(loc.holder);
        put(&mut top, &loc.path, v, 0)?;
        self.set(loc.holder, top)
    }

    /// several stores, each object that holds some of them loaded and written once (a field
    /// of many direct widgets)
    fn store_all(&mut self, list: Vec<(Loc, Object)>) -> Result<(), Error> {
        let mut groups: BTreeMap<Ref, Vec<(Vec<Step>, Object)>> = BTreeMap::new();
        for (loc, v) in list {
            groups.entry(loc.holder).or_default().push((loc.path, v));
        }
        for (holder, items) in groups {
            let mut top = self.get(holder);
            for (path, v) in items {
                if !path.is_empty() {
                    put(&mut top, &path, v, 0)?;
                    continue;
                }
                top = match (top, v) {
                    (Object::Stream(mut s), Object::Dict(d)) => {
                        s.dict = d;
                        Object::Stream(s)
                    }
                    (_, v) => v,
                };
            }
            self.set(holder, top)?;
        }
        Ok(())
    }

    /// widget i of a field as it is now: the field's new dictionary when the field is its
    /// widget, else the dictionary the walk found
    fn widget_now(f: &Found, i: usize, field_now: &Dict) -> Dict {
        if f.widgets[i].0 == f.loc { field_now.clone() } else { f.widgets[i].1.clone() }
    }

    // ------------------------------------------------------------------ the field tree

    /// the AcroForm and where it is
    fn acroform(&self) -> Option<(Loc, Dict)> {
        let root = self.root().ok()?;
        let cat = self.dict(&Object::Ref(root));
        match cat.get("AcroForm")? {
            Object::Ref(r) => Some((Loc::of(*r), self.dict(&Object::Ref(*r)))),
            Object::Dict(d) => Some((Loc::of(root).key("AcroForm"), d.clone())),
            _ => None,
        }
    }

    /// every terminal field
    fn walk(&self) -> Vec<Found> {
        let Some((aloc, form)) = self.acroform() else { return Vec::new() };
        let roots = match self.resolve(form.get("Fields").unwrap_or(&Object::Null)) {
            Object::Array(a) => a,
            _ => return Vec::new(),
        };
        let fields_loc = aloc.key("Fields");
        // (object, location, slot, parent's name, FT, Ff, DA, Q, V, MaxLen, depth)
        type Node = (Object, Loc, (Loc, usize), String, Option<Vec<u8>>, Option<u32>, Option<Vec<u8>>, Option<i64>, Object, Option<i64>, u32);
        let fields_ref = form.get("Fields").and_then(Object::as_ref);
        let array_loc = |l: &Loc, key: &str, r: Option<Ref>| match r {
            Some(r) => Loc::of(r),
            None => l.key(key),
        };
        let froot = array_loc(&aloc, "Fields", fields_ref);
        let mut stack: Vec<Node> = roots
            .iter()
            .enumerate()
            .rev()
            .map(|(i, o)| {
                let loc = match o.as_ref() {
                    Some(r) => Loc::of(r),
                    None => match fields_ref {
                        Some(fr) => Loc { holder: fr, path: vec![Step::Index(i)] },
                        None => fields_loc.child_index(i),
                    },
                };
                (o.clone(), loc, (froot.clone(), i), String::new(), None, None, None, None, Object::Null, None, 0)
            })
            .collect();
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        let mut n = 0;
        while let Some((o, loc, slot, parent, ft, ff, da, q, v, max_len, depth)) = stack.pop() {
            n += 1;
            if n > MAX_NODES || depth > MAX_DEPTH {
                break;
            }
            if let Some(r) = o.as_ref() {
                if !seen.insert(r) {
                    continue;
                }
            }
            let d = self.dict(&o);
            if d.is_empty() {
                continue;
            }
            let name = match self.resolve(d.get("T").unwrap_or(&Object::Null)) {
                Object::String(t) if parent.is_empty() => crate::read::text_string(&t),
                Object::String(t) => format!("{parent}.{}", crate::read::text_string(&t)),
                _ => parent.clone(),
            };
            let ft = d.name("FT").map(<[u8]>::to_vec).or(ft);
            let ff = self.resolve(d.get("Ff").unwrap_or(&Object::Null)).as_int().map(|f| f as u32).or(ff);
            let da = self.resolve(d.get("DA").unwrap_or(&Object::Null)).as_bytes().map(<[u8]>::to_vec).or(da);
            let q = self.resolve(d.get("Q").unwrap_or(&Object::Null)).as_int().or(q);
            let v = match d.get("V") {
                Some(x) => self.resolve(x),
                None => v,
            };
            let max_len = self.resolve(d.get("MaxLen").unwrap_or(&Object::Null)).as_int().or(max_len);
            let kids_ref = d.get("Kids").and_then(Object::as_ref);
            let kids = match self.resolve(d.get("Kids").unwrap_or(&Object::Null)) {
                Object::Array(a) => a,
                _ => Vec::new(),
            };
            let kid_loc = |i: usize, k: &Object| match k.as_ref() {
                Some(r) => Loc::of(r),
                None => match kids_ref {
                    Some(kr) => Loc { holder: kr, path: vec![Step::Index(i)] },
                    None => loc.child("Kids", i),
                },
            };
            let kids_array = array_loc(&loc, "Kids", kids_ref);
            let field_kids: Vec<usize> = (0..kids.len()).filter(|&i| self.dict(&kids[i]).contains("T")).collect();
            if !field_kids.is_empty() {
                for &i in field_kids.iter().rev() {
                    if kids[i].as_ref().is_some_and(|r| seen.contains(&r)) {
                        continue;
                    }
                    stack.push((kids[i].clone(), kid_loc(i, &kids[i]), (kids_array.clone(), i), name.clone(), ft.clone(), ff, da.clone(), q, v.clone(), max_len, depth + 1));
                }
                continue;
            }
            let flags = ff.unwrap_or(0);
            let kind = match ft.as_deref() {
                Some(b"Tx") => Kind::Text,
                Some(b"Btn") if flags & FF_PUSH != 0 => Kind::Push,
                Some(b"Btn") if flags & FF_RADIO != 0 => Kind::Radio,
                Some(b"Btn") => Kind::Check,
                Some(b"Ch") if flags & FF_COMBO != 0 => Kind::Combo,
                Some(b"Ch") => Kind::List,
                Some(b"Sig") => Kind::Sig,
                _ => Kind::Unknown,
            };
            let widgets = if kids.is_empty() {
                vec![(loc.clone(), d.clone())]
            } else {
                kids.iter().enumerate().take(1 << 16).map(|(i, k)| (kid_loc(i, k), self.dict(k))).filter(|(_, wd)| !wd.is_empty()).collect()
            };
            out.push(Found { name, loc, dict: d, kind, ff: flags, da, q, v, max_len, widgets, slot });
        }
        out
    }

    fn find(&self, name: &str) -> Result<Found, Error> {
        self.walk().into_iter().find(|f| f.name == name).ok_or(Error::Invalid("no field of that name"))
    }

    // ------------------------------------------------------------------ filling in

    /// fill in a field (see the head of edit/form.rs); when it fails, the update is as it was
    pub fn set_field(&mut self, name: &str, value: FieldValue) -> Result<(), Error> {
        self.transaction(|u| u.set_field_now(name, value))
    }

    fn set_field_now(&mut self, name: &str, value: FieldValue) -> Result<(), Error> {
        let f = self.find(name)?;
        match f.kind {
            Kind::Text => {
                let FieldValue::Text(s) = value else { return Err(Error::Invalid("a text field takes text")) };
                self.fill_text(&f, s, false)?;
            }
            Kind::Combo | Kind::List => {
                let one;
                let values: &[&str] = match value {
                    FieldValue::Choice(v) => v,
                    FieldValue::Text(s) => {
                        one = [s];
                        &one
                    }
                    FieldValue::Check(_) => return Err(Error::Invalid("a choice field takes a choice")),
                };
                let (chosen, custom) = self.choose(&f, values)?;
                self.apply_choice(&f, &chosen, custom, false)?;
            }
            Kind::Check | Kind::Radio => self.fill_button(&f, value)?,
            Kind::Push => return Err(Error::Invalid("a push button takes no value")),
            Kind::Sig => return Err(Error::Invalid("a signature field is signed, not filled in")),
            Kind::Unknown => return Err(Error::Invalid("a field of no known kind")),
        }
        if !self.filled {
            self.filled = true;
            if let Some((_, form)) = self.acroform() {
                // NeedAppearances: every other field gets its appearance now and the flag goes
                // (as Acrobat saves), or a viewer would make them again in the /DA font and lose
                // what a fallback font shows
                let need = self.resolve(form.get("NeedAppearances").unwrap_or(&Object::Null)).as_bool() == Some(true);
                // the flag stays when a field's appearance cannot be made
                let mut all_made = true;
                if need {
                    for f in self.walk() {
                        if f.name != name && self.refresh(&f, true).is_err() {
                            all_made = false;
                        }
                    }
                }
                if let Some((aloc, mut form)) = self.acroform() {
                    let xfa = form.remove("XFA").is_some();
                    let na = all_made && form.remove("NeedAppearances").is_some();
                    if xfa || na {
                        self.store(&aloc, Object::Dict(form))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// a text field's value `s` (with `keep`: the appearances alone, of the value it has)
    fn fill_text(&mut self, f: &Found, s: &str, keep: bool) -> Result<(), Error> {
        let mut d = self.dict_at(&f.loc);
        if !keep {
            if let Some(max) = f.max_len {
                if max >= 0 && s.chars().count() as i64 > max {
                    return Err(Error::Invalid("longer than the field's MaxLen"));
                }
            }
            d.insert("V", text_obj(s));
            d.remove("RV");
            self.store(&f.loc, Object::Dict(d.clone()))?;
        }
        let max_len = f.max_len.and_then(|m| u32::try_from(m).ok());
        let mut batch = Vec::new();
        for i in 0..f.widgets.len() {
            let wd = Self::widget_now(f, i, &d);
            let t = Text {
                value: s,
                q: 0,
                multiline: f.ff & FF_MULTILINE != 0,
                password: f.ff & FF_PASSWORD != 0,
                comb: (f.ff & FF_COMB != 0 && f.ff & (FF_MULTILINE | FF_PASSWORD) == 0).then_some(max_len).flatten(),
            };
            let ap = self.text_ap(f, &wd, &t, None)?;
            batch.push((f.widgets[i].0.clone(), Object::Dict(with_ap(wd, ap))));
        }
        self.store_all(batch)
    }

    /// the dictionary at a location as the update has it now
    fn dict_at(&self, loc: &Loc) -> Dict {
        match self.load(loc) {
            Object::Dict(d) => d,
            Object::Stream(s) => s.dict,
            _ => Dict::new(),
        }
    }

    /// the options of a choice field: (export value, text shown)
    fn options(&self, d: &Dict) -> Vec<(String, String)> {
        options_of(self, d)
    }

    /// the options `values` name: their places in /Opt, or a combo box's own text
    fn choose(&self, f: &Found, values: &[&str]) -> Result<(Vec<usize>, Option<String>), Error> {
        let opts = self.options(&f.dict);
        if values.len() > 1 && f.ff & FF_MULTISELECT == 0 {
            return Err(Error::Invalid("several values for a field without MultiSelect"));
        }
        let mut chosen: Vec<usize> = Vec::new();
        let mut custom = None;
        for v in values {
            match opts.iter().position(|o| o.0 == *v).or_else(|| opts.iter().position(|o| o.1 == *v)) {
                Some(i) => chosen.push(i),
                None if f.kind == Kind::Combo && f.ff & FF_EDIT != 0 && values.len() == 1 => custom = Some(String::from(*v)),
                None => return Err(Error::Invalid("a value the field does not offer")),
            }
        }
        chosen.sort_unstable();
        chosen.dedup();
        Ok((chosen, custom))
    }

    /// a choice field's options at `chosen` (or a combo box's own text) as its value and
    /// appearances (with `keep`: the appearances alone)
    fn apply_choice(&mut self, f: &Found, chosen: &[usize], custom: Option<String>, keep: bool) -> Result<(), Error> {
        let opts = self.options(&f.dict);
        let chosen: Vec<usize> = chosen.iter().copied().filter(|&i| i < opts.len()).collect();
        let mut d = self.dict_at(&f.loc);
        if !keep {
            let exports: Vec<Object> = chosen.iter().map(|&i| text_obj(&opts[i].0)).collect();
            match (&custom, exports.len()) {
                (Some(c), _) => {
                    d.insert("V", text_obj(c));
                }
                (None, 0) => {
                    d.remove("V");
                }
                (None, 1) => {
                    d.insert("V", exports[0].clone());
                }
                _ => {
                    d.insert("V", Object::Array(exports));
                }
            }
            if f.kind == Kind::List && custom.is_none() && !chosen.is_empty() {
                d.insert("I", Object::Array(chosen.iter().map(|&i| Object::Int(i as i64)).collect()));
            } else {
                d.remove("I");
            }
            self.store(&f.loc, Object::Dict(d.clone()))?;
        }
        let shown: String = match &custom {
            Some(c) => c.clone(),
            None => chosen.first().map(|&i| opts[i].1.clone()).unwrap_or_default(),
        };
        let texts: Vec<String> = opts.iter().map(|o| o.1.clone()).collect();
        let top = self.resolve(f.dict.get("TI").unwrap_or(&Object::Null)).as_int().and_then(|t| usize::try_from(t).ok()).unwrap_or(0).min(texts.len());
        let mut batch = Vec::new();
        for i in 0..f.widgets.len() {
            let wd = Self::widget_now(f, i, &d);
            let ap = if f.kind == Kind::List {
                self.text_ap(f, &wd, &Text { value: "", q: 0, multiline: false, password: false, comb: None }, Some((&texts, &chosen, top)))?
            } else {
                self.text_ap(f, &wd, &Text { value: &shown, q: 0, multiline: false, password: false, comb: None }, None)?
            };
            batch.push((f.widgets[i].0.clone(), Object::Dict(with_ap(wd, ap))));
        }
        self.store_all(batch)
    }

    /// the on state of a button widget: its /AP /N state other than Off, else the export value
    /// of /Opt for the widget's place
    fn on_state(&self, wd: &Dict, i: usize, opts: &[(String, String)]) -> Option<Vec<u8>> {
        let ap = self.dict(wd.get("AP").unwrap_or(&Object::Null));
        if let Object::Dict(n) = self.resolve(ap.get("N").unwrap_or(&Object::Null)) {
            if let Some((k, _)) = n.iter().find(|(k, _)| k.0 != b"Off") {
                return Some(k.0.clone());
            }
        }
        opts.get(i).map(|o| o.0.as_bytes().to_vec())
    }

    fn fill_button(&mut self, f: &Found, value: FieldValue) -> Result<(), Error> {
        let opts = self.options(&f.dict);
        // a check box widget without a state of its own is on as /Yes
        let states: Vec<Option<Vec<u8>>> = f.widgets.iter().enumerate().map(|(i, (_, wd))| self.on_state(wd, i, &opts).or_else(|| (f.kind == Kind::Check).then(|| b"Yes".to_vec()))).collect();
        // the state to turn on (None: all off)
        let want: Option<Vec<u8>> = match value {
            FieldValue::Check(true) if f.kind == Kind::Check => Some(states.iter().flatten().next().cloned().unwrap_or_else(|| b"Yes".to_vec())),
            FieldValue::Check(true) => return Err(Error::Invalid("a radio button group takes the value of the button to turn on")),
            FieldValue::Check(false) => None,
            FieldValue::Choice([]) => None,
            FieldValue::Choice([v]) => {
                let by_opt = opts.iter().position(|o| o.0 == *v).and_then(|i| states.get(i).cloned().flatten());
                let by_name = states.iter().flatten().find(|s| s.as_slice() == v.as_bytes()).cloned();
                Some(by_opt.or(by_name).ok_or(Error::Invalid("a value none of the buttons has"))?)
            }
            FieldValue::Choice(_) => return Err(Error::Invalid("one value for a button field")),
            FieldValue::Text(_) => return Err(Error::Invalid("a button takes Check or Choice")),
        };
        if want.is_none() && f.kind == Kind::Radio && f.ff & FF_NO_TOGGLE_OFF != 0 {
            return Err(Error::Invalid("a radio button group with NoToggleToOff"));
        }
        let mut d = self.dict_at(&f.loc);
        d.insert("V", Object::Name(Name(want.clone().unwrap_or_else(|| b"Off".to_vec()))));
        self.store(&f.loc, Object::Dict(d.clone()))?;
        let mut turned = false;
        let mut batch = Vec::new();
        for i in 0..f.widgets.len() {
            let mut wd = Self::widget_now(f, i, &d);
            let on = match (&want, &states[i]) {
                (Some(w), Some(s)) if w == s => !(turned && f.kind == Kind::Radio && f.ff & FF_UNISON == 0),
                _ => false,
            };
            turned |= on;
            let state = if on { want.clone().unwrap_or_default() } else { b"Off".to_vec() };
            wd.insert("AS", Object::Name(Name(state.clone())));
            // a widget without the appearance of its state gets both
            let ap = self.dict(wd.get("AP").unwrap_or(&Object::Null));
            let has = match self.resolve(ap.get("N").unwrap_or(&Object::Null)) {
                Object::Dict(n) => n.contains(core::str::from_utf8(&state).unwrap_or("Off")),
                _ => false,
            };
            if !has {
                if let Some(on_name) = states[i].clone() {
                    let n = self.button_aps(f, &wd, &on_name)?;
                    let mut apd = Dict::new();
                    apd.insert("N", Object::Dict(n));
                    wd.insert("AP", Object::Dict(apd));
                }
            }
            batch.push((f.widgets[i].0.clone(), Object::Dict(wd)));
        }
        self.store_all(batch)
    }

    /// the appearances a check box's or radio button's widgets lack, their /AS from the value
    /// where they have none; the value stays
    fn button_refresh(&mut self, f: &Found) -> Result<(), Error> {
        let opts = self.options(&f.dict);
        let v = f.v.as_name().map(<[u8]>::to_vec);
        let mut batch = Vec::new();
        for (i, (wloc, wd)) in f.widgets.iter().enumerate() {
            if self.dict(wd.get("AP").unwrap_or(&Object::Null)).contains("N") {
                continue;
            }
            let Some(on) = self.on_state(wd, i, &opts).or_else(|| (f.kind == Kind::Check).then(|| b"Yes".to_vec())) else { continue };
            let mut wd = wd.clone();
            let n = self.button_aps(f, &wd, &on)?;
            let mut apd = Dict::new();
            apd.insert("N", Object::Dict(n));
            wd.insert("AP", Object::Dict(apd));
            if !wd.contains("AS") {
                let state = if v.as_deref() == Some(on.as_slice()) { on } else { b"Off".to_vec() };
                wd.insert("AS", Object::Name(Name(state)));
            }
            batch.push((wloc.clone(), Object::Dict(wd)));
        }
        self.store_all(batch)
    }

    // ------------------------------------------------------------------ appearances

    fn frame(&self, wd: &Dict) -> Frame {
        frame_of(self, wd)
    }

    fn da(&self, f: &Found, wd: &Dict, form: &Dict) -> Da {
        da_of(self, wd, f.da.clone(), form)
    }

    /// a text field's, combo box's or list box's normal appearance, as a new stream
    fn text_ap(&mut self, f: &Found, wd: &Dict, t: &Text, list: Option<(&[String], &[usize], usize)>) -> Result<Ref, Error> {
        let form = self.acroform().map(|a| a.1).unwrap_or_default();
        let frame = self.frame(wd);
        let da = self.da(f, wd, &form);
        let q = self.resolve(wd.get("Q").unwrap_or(&Object::Null)).as_int().or(f.q).or_else(|| self.resolve(form.get("Q").unwrap_or(&Object::Null)).as_int()).unwrap_or(0).clamp(0, 2) as u8;
        let t = Text { q, ..*t };
        let all: String = match list {
            Some((opts, _, top)) => opts.iter().skip(top).take(appear::MAX_LIST_ROWS).map(String::as_str).collect::<Vec<_>>().join(" "),
            None if t.password => "*".into(),
            None => String::from(t.value),
        };
        // the /DA font, when it has every character
        let (da_font, codes, _) = da_codes(self, &form, &da, None);
        let mut resources = Dict::new();
        let mut fonts_res = Dict::new();
        let covers = all.chars().filter(|c| !matches!(c, '\n' | '\r')).all(|c| codes.contains_key(&c));
        let ap = match covers {
            true => {
                fonts_res.insert_bytes(&da.font, da_font.clone().unwrap_or_else(|| Object::Dict(standard_font(b"Helvetica"))));
                let map = |c: char| codes.get(&c).copied();
                let mut face = Face::Simple { name: &da.font, map: &map };
                build(&frame, &da, &mut face, &t, list)
            }
            false => {
                let base = da_font.as_ref().map(|o| self.dict(o)).and_then(|d| d.name("BaseFont").map(|b| String::from_utf8_lossy(b).into_owned())).unwrap_or_else(|| "Helvetica".into());
                let pick = self.fallbacks(&all, &base)?;
                let names: Vec<Vec<u8>> = (0..self.fallback_fonts.len()).map(|i| format!("JF{i}").into_bytes()).collect();
                for &i in &pick {
                    fonts_res.insert_bytes(&names[i], Object::Ref(self.fallback_meta[i].1[0]));
                }
                let mut face = Face::Shaped { names: &names, fonts: &mut self.fallback_fonts, pick: &pick };
                build(&frame, &da, &mut face, &t, list)
            }
        };
        resources.insert("Font", Object::Dict(fonts_res));
        self.add_form(&ap, resources)
    }

    /// the appearances of a check box or radio button that lacks them: << /on .. /Off .. >>
    fn button_aps(&mut self, f: &Found, wd: &Dict, on: &[u8]) -> Result<Dict, Error> {
        let form = self.acroform().map(|a| a.1).unwrap_or_default();
        let frame = self.frame(wd);
        let da = self.da(f, wd, &form);
        let mk = self.dict(wd.get("MK").unwrap_or(&Object::Null));
        let ca = self.resolve(mk.get("CA").unwrap_or(&Object::Null)).as_bytes().and_then(|b| b.first().copied()).unwrap_or(if f.kind == Kind::Radio { b'l' } else { b'4' });
        let round = f.kind == Kind::Radio;
        let res = Dict::new();
        let on_ap = appear::check(&frame, &da, ca, true, round);
        let off_ap = appear::check(&frame, &da, ca, false, round);
        let on_ref = self.add_form(&on_ap, res.clone())?;
        let off_ref = self.add_form(&off_ap, res)?;
        let mut n = Dict::new();
        n.insert_bytes(on, Object::Ref(on_ref));
        n.insert("Off", Object::Ref(off_ref));
        Ok(n)
    }

    /// an appearance as a form XObject of the update
    fn add_form(&mut self, ap: &appear::Ap, resources: Dict) -> Result<Ref, Error> {
        let mut d = Dict::new();
        d.insert("Type", Object::name("XObject"));
        d.insert("Subtype", Object::name("Form"));
        d.insert("BBox", nums(&ap.bbox));
        if let Some(m) = &ap.matrix {
            d.insert("Matrix", nums(m));
        }
        d.insert("Resources", Object::Dict(resources));
        self.add_stream(d, &ap.content)
    }

    /// fonts of the FontSource for `text` (the update's fallbacks, loaded once): their places
    /// in self.fallback, the Latin one first
    fn fallbacks(&mut self, text: &str, base: &str) -> Result<Vec<usize>, Error> {
        let lower = base.to_ascii_lowercase();
        let bold = lower.contains("bold");
        let italic = lower.contains("italic") || lower.contains("oblique");
        let serif = lower.contains("times") || lower.contains("serif") && !lower.contains("sans") || lower.contains("roman");
        let han = self.han_lang(text);
        let mut langs: Vec<Option<String>> = vec![None];
        for c in text.chars().take(MAX_SHOWN) {
            let l = script_lang(c, &han);
            if !langs.contains(&l) {
                langs.push(l);
            }
        }
        let source: Rc<dyn crate::read::FontSource> = match &self.fonts {
            Some(s) => s.clone(),
            None => {
                let s: Rc<dyn crate::read::FontSource> = Rc::new(SystemFonts::new());
                self.fonts = Some(s.clone());
                s
            }
        };
        let mut pick = Vec::new();
        for l in &langs {
            // the characters this font is for
            let chars: String = text.chars().take(MAX_SHOWN).filter(|&c| script_lang(c, &han) == *l && !c.is_whitespace()).collect();
            // the font's own name (and its language), then families of every system; a font the
            // update has already serves when it has these characters
            let mut tries: Vec<(&str, Option<&str>)> = vec![(base, l.as_deref())];
            for f in script_families(l.as_deref()) {
                tries.push((f, None));
            }
            for (n, lang) in tries {
                let key = format!("{n}|{bold}|{italic}|{serif}|{}", lang.unwrap_or(""));
                if let Some(i) = self.fallback_meta.iter().position(|k| k.0 == key) {
                    if !appear::missing(&self.fallback_fonts, &[i], &chars) {
                        pick.push(i);
                        break;
                    }
                    continue;
                }
                if self.fallback_fonts.len() >= MAX_FALLBACKS {
                    break;
                }
                let q = FontQuery { name: n, family: None, bold, italic, serif, fixed: false, symbolic: false, text: lang.is_none(), lang };
                let Some((data, face)) = source.find(&q) else { continue };
                let Ok(fd) = FontData::parse(data, face) else { continue };
                if appear::missing(core::slice::from_ref(&fd), &[0], &chars) {
                    continue;
                }
                let refs = [self.take()?, self.take()?, self.take()?, self.take()?, self.take()?];
                self.fallback_meta.push((key, refs));
                self.fallback_fonts.push(fd);
                pick.push(self.fallback_fonts.len() - 1);
                break;
            }
        }
        if pick.is_empty() || appear::missing(&self.fallback_fonts, &pick, text) {
            return Err(Error::Invalid("no font for the characters of the value"));
        }
        Ok(pick)
    }

    /// the language of Han characters: kana make them Japanese, hangul Korean, else set_lang,
    /// the document's /Lang, zh-Hans
    fn han_lang(&self, text: &str) -> String {
        if text.chars().any(|c| matches!(c as u32, 0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F)) {
            return "ja".into();
        }
        if text.chars().any(|c| matches!(c as u32, 0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F)) {
            return "ko".into();
        }
        let l = self.lang.clone().or_else(|| self.doc.language()).unwrap_or_default().to_ascii_lowercase();
        if l.starts_with("ja") {
            "ja".into()
        } else if l.starts_with("ko") {
            "ko".into()
        } else if l.starts_with("zh-hant") || l.starts_with("zh-tw") || l.starts_with("zh-hk") || l.starts_with("zh-mo") {
            "zh-Hant".into()
        } else {
            "zh-Hans".into()
        }
    }

    // ------------------------------------------------------------------ flattening

    /// draw the fields (all, or those named and their kids) into their pages and take them out
    /// of the form; when it fails, the update is as it was
    pub fn flatten(&mut self, names: Option<&[&str]>) -> Result<(), Error> {
        self.transaction(|u| u.flatten_now(names))
    }

    fn flatten_now(&mut self, names: Option<&[&str]>) -> Result<(), Error> {
        let Some((_, form)) = self.acroform() else { return Ok(()) };
        let need = self.resolve(form.get("NeedAppearances").unwrap_or(&Object::Null)).as_bool() == Some(true);
        let all = self.walk();
        let chosen: Vec<&Found> = all
            .iter()
            .filter(|f| f.kind != Kind::Sig)
            .filter(|f| names.is_none_or(|ns| ns.iter().any(|n| f.name == *n || f.name.starts_with(&format!("{n}.")))))
            .collect();
        if chosen.is_empty() {
            return Ok(());
        }
        // appearances first where they are missing or NeedAppearances asks for them
        for f in &chosen {
            self.refresh(f, need)?;
        }
        let pages: Vec<(usize, Ref)> = self.doc.pages().iter().enumerate().filter_map(|(i, p)| p.obj.map(|r| (i, r))).collect();
        let mut on_page: BTreeMap<Ref, usize> = BTreeMap::new();
        for &(i, pr) in &pages {
            let pd = self.dict(&Object::Ref(pr));
            if let Object::Array(a) = self.resolve(pd.get("Annots").unwrap_or(&Object::Null)) {
                for r in a.iter().take(1 << 16).filter_map(Object::as_ref) {
                    on_page.entry(r).or_insert(i);
                }
            }
        }
        // per page: the widgets taken off it and the appearances drawn
        let mut drop: BTreeMap<usize, BTreeSet<Ref>> = BTreeMap::new();
        let mut draw: BTreeMap<usize, Vec<(Ref, [f64; 6], Option<Object>)>> = BTreeMap::new();
        for f in &chosen {
            for (wloc, _) in &f.widgets {
                let wd = self.dict_at(wloc);
                let wref = if wloc.path.is_empty() { Some(wloc.holder) } else { None };
                let page = wd.get("P").and_then(Object::as_ref).and_then(|r| self.doc.page_of(r)).or_else(|| wref.and_then(|r| on_page.get(&r).copied()));
                let Some(page) = page else { continue };
                if let Some(r) = wref {
                    drop.entry(page).or_default().insert(r);
                }
                let flags = self.resolve(wd.get("F").unwrap_or(&Object::Null)).as_int().unwrap_or(0);
                if flags & (2 | 32) != 0 {
                    continue;
                }
                let Some((ap, m)) = self.placed(&wd)? else { continue };
                // drawn under the widget's optional content, as it was shown
                draw.entry(page).or_default().push((ap, m, wd.get("OC").cloned()));
            }
        }
        for &(i, pr) in &pages {
            let gone = drop.remove(&i).unwrap_or_default();
            let list = draw.remove(&i).unwrap_or_default();
            if !gone.is_empty() || !list.is_empty() {
                self.draw_into(i, pr, &list, &gone)?;
            }
        }
        // the fields out of the form
        if names.is_none() && all.iter().all(|f| f.kind != Kind::Sig) {
            let root = self.root()?;
            let mut cat = self.dict(&Object::Ref(root));
            cat.remove("AcroForm");
            self.set(root, Object::Dict(cat))?;
            return Ok(());
        }
        let slots: Vec<(Loc, usize)> = chosen.iter().map(|f| f.slot.clone()).collect();
        self.unlink(slots)?;
        // parents left without kids go too (a walk sees one as a field of its own)
        for _ in 0..MAX_DEPTH {
            let empty: Vec<(Loc, usize)> = self
                .walk()
                .into_iter()
                .filter(|f| matches!(self.resolve(f.dict.get("Kids").unwrap_or(&Object::Null)), Object::Array(a) if a.is_empty()))
                .map(|f| f.slot)
                .collect();
            if empty.is_empty() {
                break;
            }
            self.unlink(empty)?;
        }
        Ok(())
    }

    /// fields out of the arrays that hold them (Fields, Kids); arrays inside others first, so
    /// the places of their paths still hold
    fn unlink(&mut self, slots: Vec<(Loc, usize)>) -> Result<(), Error> {
        let mut by_array: BTreeMap<Loc, Vec<usize>> = BTreeMap::new();
        for (loc, i) in slots {
            by_array.entry(loc).or_default().push(i);
        }
        let mut arrays: Vec<(Loc, Vec<usize>)> = by_array.into_iter().collect();
        arrays.sort_by_key(|(l, _)| core::cmp::Reverse(l.path.len()));
        for (loc, mut idx) in arrays {
            idx.sort_unstable();
            idx.dedup();
            if let Object::Array(mut a) = self.load(&loc) {
                for &i in idx.iter().rev() {
                    if i < a.len() {
                        a.remove(i);
                    }
                }
                self.store(&loc, Object::Array(a))?;
            }
        }
        Ok(())
    }

    /// a field's appearances made again where they are missing (or all of them with
    /// NeedAppearances), from its value
    fn refresh(&mut self, f: &Found, need: bool) -> Result<(), Error> {
        let missing = f.widgets.iter().any(|(_, wd)| !self.dict(wd.get("AP").unwrap_or(&Object::Null)).contains("N"));
        if !missing && !need {
            return Ok(());
        }
        let r = self.transaction(|u| match f.kind {
            Kind::Text => {
                let s = f.v.as_bytes().map(crate::read::text_string).unwrap_or_default();
                u.fill_text(f, &s, true)
            }
            Kind::Combo | Kind::List => {
                let (chosen, custom) = current_choice(u, &f.dict, &f.v, f.kind == Kind::Combo);
                u.apply_choice(f, &chosen, custom, true)
            }
            Kind::Check | Kind::Radio if missing => u.button_refresh(f),
            _ => Ok(()),
        });
        // an appearance that is there stays when a new one cannot be made
        if r.is_err() && !missing {
            return Ok(());
        }
        r
    }

    /// a widget's normal appearance (its /AS state's) and the matrix that puts it on /Rect
    /// (Algorithm 8.1)
    fn placed(&mut self, wd: &Dict) -> Result<Option<(Ref, [f64; 6])>, Error> {
        let Some(rect) = self.resolve(wd.get("Rect").unwrap_or(&Object::Null)).as_rect() else { return Ok(None) };
        let ap = self.dict(wd.get("AP").unwrap_or(&Object::Null));
        let Some(n) = ap.get("N").cloned() else { return Ok(None) };
        let stream = n.as_ref().is_some_and(|r| self.is_stream(r));
        let sref = match self.resolve(&n) {
            Object::Dict(states) if !stream => {
                let Some(st) = wd.name("AS") else { return Ok(None) };
                match states.get_bytes(st).and_then(Object::as_ref) {
                    Some(r) => r,
                    None => return Ok(None),
                }
            }
            _ => match n.as_ref() {
                Some(r) => r,
                None => return Ok(None),
            },
        };
        let sd = self.dict(&Object::Ref(sref));
        let num4 = |o: &Object| self.resolve(o).as_rect();
        let Some(bbox) = sd.get("BBox").and_then(num4) else { return Ok(None) };
        let m: [f64; 6] = match self.resolve(sd.get("Matrix").unwrap_or(&Object::Null)) {
            Object::Array(a) if a.len() >= 6 => {
                let v: Vec<f64> = a.iter().take(6).map(|x| self.resolve(x).as_f64().unwrap_or(0.0)).collect();
                [v[0], v[1], v[2], v[3], v[4], v[5]]
            }
            _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        };
        // a stream without /Subtype /Form cannot be drawn with Do: it gets one
        if !sd.is("Subtype", "Form") {
            if let Object::Stream(mut s) = self.get(sref) {
                s.dict.insert("Type", Object::name("XObject"));
                s.dict.insert("Subtype", Object::name("Form"));
                self.set(sref, Object::Stream(s))?;
            }
        }
        let pts = [(bbox[0], bbox[1]), (bbox[2], bbox[1]), (bbox[2], bbox[3]), (bbox[0], bbox[3])];
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (x, y) in pts {
            let (tx, ty) = (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
            x0 = x0.min(tx);
            y0 = y0.min(ty);
            x1 = x1.max(tx);
            y1 = y1.max(ty);
        }
        let (bw, bh) = (x1 - x0, y1 - y0);
        let sx = if bw.abs() > 1e-9 { (rect[2] - rect[0]) / bw } else { 1.0 };
        let sy = if bh.abs() > 1e-9 { (rect[3] - rect[1]) / bh } else { 1.0 };
        let fit = [sx, 0.0, 0.0, sy, rect[0] - x0 * sx, rect[1] - y0 * sy];
        Ok(fit.iter().all(|v| v.is_finite()).then_some((sref, fit)))
    }

    /// page i: its content wrapped in q .. Q with the appearances drawn after it, the widgets
    /// `gone` off its /Annots
    fn draw_into(&mut self, i: usize, pr: Ref, list: &[(Ref, [f64; 6], Option<Object>)], gone: &BTreeSet<Ref>) -> Result<(), Error> {
        let mut pd = self.dict(&Object::Ref(pr));
        if !gone.is_empty() {
            if let Object::Array(a) = self.resolve(pd.get("Annots").unwrap_or(&Object::Null)) {
                let keep: Vec<Object> = a.into_iter().filter(|o| o.as_ref().is_none_or(|r| !gone.contains(&r))).collect();
                if keep.is_empty() {
                    pd.remove("Annots");
                } else {
                    pd.insert("Annots", Object::Array(keep));
                }
            }
        }
        if !list.is_empty() {
            // the resources the page has (inherited ones too) and the appearances
            let mut res = match pd.get("Resources") {
                Some(o) => self.dict(o),
                None => self.doc.pages().get(i).map(|p| p.resources.clone()).unwrap_or_default(),
            };
            let mut xo = self.dict(res.get("XObject").unwrap_or(&Object::Null));
            let mut props = self.dict(res.get("Properties").unwrap_or(&Object::Null));
            let props_had = props.len();
            let mut body = Vec::new();
            let (mut k, mut p) = (0usize, 0usize);
            for (r, m, oc) in list {
                let mut name = format!("JFx{k}");
                while xo.contains(&name) {
                    k += 1;
                    name = format!("JFx{k}");
                }
                k += 1;
                xo.insert(&name, Object::Ref(*r));
                if let Some(oc) = oc {
                    let mut pn = format!("JFoc{p}");
                    while props.contains(&pn) {
                        p += 1;
                        pn = format!("JFoc{p}");
                    }
                    p += 1;
                    props.insert(&pn, oc.clone());
                    body.extend_from_slice(b"/OC ");
                    crate::obj::name(&mut body, pn.as_bytes());
                    body.extend_from_slice(b" BDC\n");
                }
                body.extend_from_slice(b"q\n");
                crate::obj::operands(&mut body, m);
                body.extend_from_slice(b" cm\n");
                crate::obj::name(&mut body, name.as_bytes());
                body.extend_from_slice(b" Do\nQ\n");
                if oc.is_some() {
                    body.extend_from_slice(b"EMC\n");
                }
            }
            res.insert("XObject", Object::Dict(xo));
            if props.len() > props_had {
                res.insert("Properties", Object::Dict(props));
            }
            pd.insert("Resources", Object::Dict(res));
            let open = self.add_stream(Dict::new(), b"q\n")?;
            let mut close = b"Q\n".to_vec();
            close.extend_from_slice(&body);
            let close = self.add_stream(Dict::new(), &close)?;
            let mut contents = vec![Object::Ref(open)];
            match pd.get("Contents").cloned() {
                Some(Object::Ref(r)) => match self.get(r) {
                    Object::Array(a) => contents.extend(a),
                    _ => contents.push(Object::Ref(r)),
                },
                Some(Object::Array(a)) => contents.extend(a),
                _ => {}
            }
            contents.push(Object::Ref(close));
            pd.insert("Contents", Object::Array(contents));
        }
        self.set(pr, Object::Dict(pd))
    }
}

// ---------------------------------------------------------------------- shared with drawing

/// where appearances read objects from: the document, or an update of it
pub(crate) trait Src {
    fn res(&self, o: &Object) -> Object;
    fn document(&self) -> &crate::read::Document;
}

impl Src for Update<'_> {
    fn res(&self, o: &Object) -> Object {
        self.resolve(o)
    }
    fn document(&self) -> &crate::read::Document {
        self.doc
    }
}

impl Src for crate::read::Document {
    fn res(&self, o: &Object) -> Object {
        self.resolve(o)
    }
    fn document(&self) -> &crate::read::Document {
        self
    }
}

/// the value under a key, resolved
fn val(s: &dyn Src, d: &Dict, k: &str) -> Object {
    s.res(d.get(k).unwrap_or(&Object::Null))
}

/// the dictionary under a key (a stream's), resolved; empty when it is none
fn sub(s: &dyn Src, d: &Dict, k: &str) -> Dict {
    match val(s, d, k) {
        Object::Dict(d) => d,
        Object::Stream(st) => st.dict,
        _ => Dict::new(),
    }
}

/// the widget's frame: /Rect, /MK, /BS or /Border
fn frame_of(s: &dyn Src, wd: &Dict) -> Frame {
    let r = val(s, wd, "Rect").as_rect().unwrap_or([0.0; 4]);
    let mut fr = Frame::new(r[2] - r[0], r[3] - r[1]);
    let mk = sub(s, wd, "MK");
    fr.rotate = val(s, &mk, "R").as_int().map_or(0, |v| v.rem_euclid(360) as u16);
    let color = |k: &str| match val(s, &mk, k) {
        Object::Array(a) => Color(a.iter().take(4).filter_map(|x| s.res(x).as_f64()).collect()),
        _ => Color::default(),
    };
    fr.bg = color("BG");
    fr.bc = color("BC");
    let bs = sub(s, wd, "BS");
    if !bs.is_empty() {
        fr.width = val(s, &bs, "W").as_f64().unwrap_or(1.0);
        fr.style = bs.name("S").and_then(|n| n.first().copied()).unwrap_or(b'S');
        if let Object::Array(a) = val(s, &bs, "D") {
            fr.dash = a.iter().take(16).filter_map(|x| s.res(x).as_f64()).collect();
        }
    } else if let Object::Array(a) = val(s, wd, "Border") {
        fr.width = a.get(2).map(|x| s.res(x)).and_then(|x| x.as_f64()).unwrap_or(1.0);
        if let Some(Object::Array(dash)) = a.get(3).map(|x| s.res(x)) {
            fr.style = b'D';
            fr.dash = dash.iter().take(16).filter_map(|x| s.res(x).as_f64()).collect();
        }
    }
    fr
}

/// /DA of the widget, else the field's (inherited), else the form's
fn da_of(s: &dyn Src, wd: &Dict, field: Option<Vec<u8>>, form: &Dict) -> Da {
    let own = val(s, wd, "DA").as_bytes().map(<[u8]>::to_vec);
    let da = own.or(field).or_else(|| val(s, form, "DA").as_bytes().map(<[u8]>::to_vec));
    let mut d = da.map(|b| appear::parse_da(&b)).unwrap_or_default();
    if d.font.is_empty() {
        d.font = b"Helv".to_vec();
    }
    d
}

/// what a font has codes for: each character's code, the code's length and its width
pub(crate) type Codes = BTreeMap<char, (u32, u8, f64)>;

/// the codes of the fonts drawing has made appearances with, by their object (made once each)
#[derive(Default)]
pub(crate) struct CodeCache(core::cell::RefCell<BTreeMap<Ref, Rc<Codes>>>);

/// the /DA font of the form's /DR and the characters it has codes for; without the font in
/// /DR, Helvetica in WinAnsiEncoding.  Also the work it took (the codes looked at), none when
/// `cache` had them
fn da_codes(s: &dyn Src, form: &Dict, da: &Da, cache: Option<&CodeCache>) -> (Option<Object>, Rc<Codes>, u64) {
    let dr = sub(s, form, "DR");
    let fonts = sub(s, &dr, "Font");
    let Some(o) = fonts.get_bytes(&da.font).cloned() else {
        let m = (32u8..=255).filter_map(|c| char::from_u32(crate::read::tables::WINANSI[c as usize] as u32).and_then(|ch| appear::helvetica(ch).map(|v| (ch, v)))).collect();
        return (None, Rc::new(m), 256);
    };
    if let (Some(c), Some(r)) = (cache, o.as_ref()) {
        if let Some(m) = c.0.borrow().get(&r) {
            return (Some(o), m.clone(), 0);
        }
    }
    let fd = match s.res(&o) {
        Object::Dict(d) => d,
        _ => return (Some(o), Rc::new(BTreeMap::new()), 0),
    };
    let font = Font::load(s.document(), &fd);
    // an embedded subset has the glyphs it has widths for
    let subset = fd.name("BaseFont").is_some_and(|b| b.len() > 7 && b[6] == b'+' && b[..6].iter().all(u8::is_ascii_uppercase));
    let (m, work): (Codes, u64) = match font.simple_codes() {
        Some(m) => (m.into_iter().map(|(c, (k, w))| (c, (k as u32, 1, w))).filter(|(_, (_, _, w))| !subset || *w > 0.0).collect(), 256),
        None => (font.composite_codes().unwrap_or_default(), 65_536 + 256),
    };
    let m = Rc::new(m);
    if let (Some(c), Some(r)) = (cache, o.as_ref()) {
        let mut c = c.0.borrow_mut();
        if c.len() < 256 {
            c.insert(r, m.clone());
        }
    }
    (Some(o), m, work)
}

/// a choice field's chosen options: /I when its places are options that /V names (two options
/// may share an export value), else those /V names, and a combo box's own text
fn current_choice(s: &dyn Src, field: &Dict, v: &Object, combo: bool) -> (Vec<usize>, Option<String>) {
    let opts = options_of(s, field);
    let text_of = |o: &Object| o.as_bytes().map(crate::read::text_string);
    let values: Vec<String> = match v {
        Object::Array(a) => a.iter().filter_map(|x| text_of(&s.res(x))).collect(),
        o => text_of(o).into_iter().collect(),
    };
    let mut idx: Vec<usize> = match val(s, field, "I") {
        Object::Array(a) => a.iter().take(1 << 16).filter_map(|x| s.res(x).as_int()).filter_map(|i| usize::try_from(i).ok()).collect(),
        _ => Vec::new(),
    };
    idx.sort_unstable();
    idx.dedup();
    let named = |i: usize| opts.get(i).is_some_and(|o| values.iter().any(|v| *v == o.0 || *v == o.1));
    if !idx.is_empty() && idx.len() == values.len() && idx.iter().all(|&i| named(i)) {
        return (idx, None);
    }
    let mut chosen: Vec<usize> = values.iter().filter_map(|v| opts.iter().position(|o| &o.0 == v).or_else(|| opts.iter().position(|o| &o.1 == v))).collect();
    chosen.sort_unstable();
    chosen.dedup();
    let custom = (combo && chosen.is_empty()).then(|| values.first().cloned()).flatten();
    (chosen, custom)
}

/// a field as its widget leads to it: the terminal field's dictionary and what it and its
/// parents give (FT, Ff, V, DA, Q)
struct Up {
    field: Dict,
    ft: Option<Vec<u8>>,
    ff: u32,
    v: Object,
    da: Option<Vec<u8>>,
    q: Option<i64>,
    max_len: Option<i64>,
}

fn field_of(s: &dyn Src, wd: &Dict) -> Up {
    let mut up = Up { field: Dict::new(), ft: None, ff: 0, v: Object::Null, da: None, q: None, max_len: None };
    let (mut ff, mut v) = (None, None);
    let mut cur = wd.clone();
    let mut found = false;
    for _ in 0..MAX_DEPTH {
        if !found && (cur.contains("T") || cur.contains("FT")) {
            up.field = cur.clone();
            found = true;
        }
        if up.ft.is_none() {
            up.ft = cur.name("FT").map(<[u8]>::to_vec);
        }
        if ff.is_none() {
            ff = val(s, &cur, "Ff").as_int();
        }
        if v.is_none() {
            v = cur.get("V").map(|o| s.res(o));
        }
        if up.da.is_none() {
            up.da = val(s, &cur, "DA").as_bytes().map(<[u8]>::to_vec);
        }
        if up.q.is_none() {
            up.q = val(s, &cur, "Q").as_int();
        }
        if up.max_len.is_none() {
            up.max_len = val(s, &cur, "MaxLen").as_int();
        }
        let p = sub(s, &cur, "Parent");
        if p.is_empty() {
            break;
        }
        cur = p;
    }
    if !found {
        up.field = wd.clone();
    }
    up.ff = ff.unwrap_or(0) as u32;
    up.v = v.unwrap_or_default();
    up
}

/// the options of a choice field: (export value, text shown)
fn options_of(s: &dyn Src, d: &Dict) -> Vec<(String, String)> {
    match val(s, d, "Opt") {
        Object::Array(a) => a
            .iter()
            .take(1 << 16)
            .filter_map(|x| match s.res(x) {
                Object::String(b) => {
                    let t = crate::read::text_string(&b);
                    Some((t.clone(), t))
                }
                Object::Array(p) => {
                    let e = p.first().map(|o| s.res(o)).and_then(|o| o.as_bytes().map(crate::read::text_string))?;
                    let shown = p.get(1).map(|o| s.res(o)).and_then(|o| o.as_bytes().map(crate::read::text_string)).unwrap_or_else(|| e.clone());
                    Some((e, shown))
                }
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// what drawing shows for a widget (`wref` its object) of a field without a normal appearance,
/// or with NeedAppearances (`need`): the appearance made from the field's value in the /DA font
/// (the characters it lacks left out), its resources and the work its font's codes took.  Check
/// boxes and radio buttons only when they have no appearance at all.
pub(crate) fn widget_ap(doc: &crate::read::Document, wd: &Dict, wref: Option<Ref>, need: bool, cache: &CodeCache) -> Option<(appear::Ap, Dict, u64)> {
    let s: &dyn Src = doc;
    let has = sub(s, wd, "AP").contains("N");
    if has && !need {
        return None;
    }
    let up = field_of(s, wd);
    let form = {
        let cat = doc.catalog();
        sub(s, &cat, "AcroForm")
    };
    let frame = frame_of(s, wd);
    let da = da_of(s, wd, up.da.clone(), &form);
    let q = up.q.or_else(|| val(s, &form, "Q").as_int()).unwrap_or(0).clamp(0, 2) as u8;
    let mut fonts_res = Dict::new();
    let mut work = 0;
    let ap = match up.ft.as_deref() {
        Some(b"Btn") if has || up.ff & FF_PUSH != 0 => return None,
        Some(b"Btn") => {
            let radio = up.ff & FF_RADIO != 0;
            let mk = sub(s, wd, "MK");
            let ca = val(s, &mk, "CA").as_bytes().and_then(|b| b.first().copied()).unwrap_or(if radio { b'l' } else { b'4' });
            let v = up.v.as_name().filter(|n| *n != b"Off");
            let on = match wd.name("AS") {
                Some(a) => a != b"Off",
                // the widget is the field: on with its value
                None if wd.contains("T") || wd.contains("FT") => v.is_some(),
                // a kid: on when the value is its state (its place in /Opt, or that place's export
                // value); a radio button that says neither is off
                None => {
                    let kids = match val(s, &up.field, "Kids") {
                        Object::Array(a) => a,
                        _ => Vec::new(),
                    };
                    let at = wref.and_then(|r| kids.iter().take(1 << 16).position(|k| k.as_ref() == Some(r)));
                    let opts = options_of(s, &up.field);
                    match (v, at) {
                        (Some(v), Some(i)) if !opts.is_empty() => v == format!("{i}").as_bytes() || opts.get(i).is_some_and(|o| o.0.as_bytes() == v),
                        (Some(_), _) => !radio,
                        (None, _) => false,
                    }
                }
            };
            appear::check(&frame, &da, ca, on, radio)
        }
        Some(b"Tx") | Some(b"Ch") => {
            let (da_font, codes, w) = da_codes(s, &form, &da, Some(cache));
            work = w;
            fonts_res.insert_bytes(&da.font, da_font.unwrap_or_else(|| Object::Dict(standard_font(b"Helvetica"))));
            let map = |c: char| codes.get(&c).copied();
            let mut face = Face::Simple { name: &da.font, map: &map };
            let text_of = |o: &Object| o.as_bytes().map(crate::read::text_string);
            if up.ft.as_deref() == Some(b"Tx") {
                let value = text_of(&up.v).unwrap_or_default();
                let max_len = up.max_len.and_then(|m| u32::try_from(m).ok());
                let t = Text {
                    value: &value,
                    q,
                    multiline: up.ff & FF_MULTILINE != 0,
                    password: up.ff & FF_PASSWORD != 0,
                    comb: (up.ff & FF_COMB != 0 && up.ff & (FF_MULTILINE | FF_PASSWORD) == 0).then_some(max_len).flatten(),
                };
                appear::text_field(&frame, &da, &mut face, &t)
            } else {
                let opts = options_of(s, &up.field);
                let (chosen, custom) = current_choice(s, &up.field, &up.v, up.ff & FF_COMBO != 0);
                if up.ff & FF_COMBO != 0 {
                    let shown = chosen.first().map(|&i| opts[i].1.clone()).or(custom).unwrap_or_default();
                    appear::text_field(&frame, &da, &mut face, &Text { value: &shown, q, multiline: false, password: false, comb: None })
                } else {
                    let texts: Vec<String> = opts.iter().map(|o| o.1.clone()).collect();
                    let top = val(s, &up.field, "TI").as_int().and_then(|t| usize::try_from(t).ok()).unwrap_or(0).min(texts.len());
                    appear::list_box(&frame, &da, &mut face, &texts, &chosen, top)
                }
            }
        }
        _ => return None,
    };
    let mut res = Dict::new();
    res.insert("Font", Object::Dict(fonts_res));
    Some((ap, res, work))
}

/// `v` into `top` along `path`
fn put(top: &mut Object, path: &[Step], v: Object, depth: usize) -> Result<(), Error> {
    let Some((first, rest)) = path.split_first() else {
        *top = v;
        return Ok(());
    };
    let slot = match (first, top) {
        (Step::Key(k), Object::Dict(d)) => d.map_mut().entry(k.clone()).or_insert(Object::Null),
        (Step::Key(k), Object::Stream(s)) => s.dict.map_mut().entry(k.clone()).or_insert(Object::Null),
        (Step::Index(i), Object::Array(a)) if *i < a.len() => &mut a[*i],
        _ => return Err(Error::Invalid("a field's place changed")),
    };
    if !rest.is_empty() && matches!(slot, Object::Ref(_)) {
        return Err(Error::Invalid("a field's place changed"));
    }
    put(slot, rest, v, depth + 1)
}

impl Loc {
    fn child_index(&self, i: usize) -> Loc {
        let mut path = self.path.clone();
        path.push(Step::Index(i));
        Loc { holder: self.holder, path }
    }
}

impl Dict {
    pub(crate) fn insert_bytes(&mut self, key: &[u8], v: Object) {
        self.map_mut().insert(Name(key.to_vec()), v);
    }
}

/// a widget's /AP becomes << /N ap >>
fn with_ap(mut wd: Dict, ap: Ref) -> Dict {
    let mut apd = Dict::new();
    apd.insert("N", Object::Ref(ap));
    wd.insert("AP", Object::Dict(apd));
    wd
}

/// the appearance of a field: a list box, else a text field (combo boxes too)
fn build(frame: &Frame, da: &Da, face: &mut Face, t: &Text, list: Option<(&[String], &[usize], usize)>) -> appear::Ap {
    match list {
        Some((opts, chosen, top)) => appear::list_box(frame, da, face, opts, chosen, top),
        None => appear::text_field(frame, da, face, t),
    }
}

/// one of the 14 standard fonts in WinAnsiEncoding (ZapfDingbats in its own)
fn standard_font(name: &[u8]) -> Dict {
    let mut d = Dict::new();
    d.insert("Type", Object::name("Font"));
    d.insert("Subtype", Object::name("Type1"));
    d.insert("BaseFont", Object::Name(Name(name.to_vec())));
    if name != b"ZapfDingbats" && name != b"Symbol" {
        d.insert("Encoding", Object::name("WinAnsiEncoding"));
    }
    d
}

fn nums(v: &[f64]) -> Object {
    Object::Array(v.iter().map(|&x| if x.abs() < 1e15 && x == (x as i64) as f64 { Object::Int(x as i64) } else { Object::Real(x) }).collect())
}

/// a text string: PDFDocEncoding when it has every character, else UTF-16BE
pub(crate) fn text_obj(s: &str) -> Object {
    let table = &crate::read::tables::PDFDOC;
    let mut b = Vec::with_capacity(s.len());
    for ch in s.chars() {
        let u = ch as u32;
        match (0..256usize).find(|&i| table[i] as u32 == u && (u != 0 || i == 0)) {
            Some(i) if u != 0xFEFF => b.push(i as u8),
            _ => {
                let mut out = vec![0xFE, 0xFF];
                for unit in s.encode_utf16() {
                    out.extend_from_slice(&unit.to_be_bytes());
                }
                return Object::String(out);
            }
        }
    }
    if b.len() >= 2 && (b[0] == 0xFE && b[1] == 0xFF || b[0] == 0xFF && b[1] == 0xFE) {
        let mut out = vec![0xFE, 0xFF];
        for unit in s.encode_utf16() {
            out.extend_from_slice(&unit.to_be_bytes());
        }
        return Object::String(out);
    }
    Object::String(b)
}

/// the language whose fonts have a character (None: Latin, Greek, Cyrillic and the common
/// characters)
fn script_lang(c: char, han: &str) -> Option<String> {
    let u = c as u32;
    let l = match u {
        0x0590..=0x05FF | 0xFB1D..=0xFB4F => "he",
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => "ar",
        0x0700..=0x074F => "syr",
        0x0780..=0x07BF => "dv",
        0x0900..=0x097F => "hi",
        0x0980..=0x09FF => "bn",
        0x0A00..=0x0A7F => "pa",
        0x0A80..=0x0AFF => "gu",
        0x0B00..=0x0B7F => "or",
        0x0B80..=0x0BFF => "ta",
        0x0C00..=0x0C7F => "te",
        0x0C80..=0x0CFF => "kn",
        0x0D00..=0x0D7F => "ml",
        0x0D80..=0x0DFF => "si",
        0x0E00..=0x0E7F => "th",
        0x0E80..=0x0EFF => "lo",
        0x0F00..=0x0FFF => "bo",
        0x1000..=0x109F => "my",
        0x10A0..=0x10FF => "ka",
        0x0530..=0x058F => "hy",
        0x1200..=0x139F => "am",
        0x1780..=0x17FF => "km",
        0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => "ja",
        0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => "ko",
        0x2E80..=0x2FDF | 0x3000..=0x303F | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFF65 | 0x20000..=0x3FFFF => return Some(String::from(han)),
        _ => return None,
    };
    Some(String::from(l))
}

/// families of Windows, macOS and Linux to try for a script's language (None: Latin, Greek,
/// Cyrillic), after the font's own name
fn script_families(lang: Option<&str>) -> Vec<&'static str> {
    let own: &[&str] = match lang {
        None => &["Liberation Sans", "Arial", "Helvetica", "DejaVu Sans", "Noto Sans"],
        Some("ar") => &["Noto Sans Arabic", "Noto Sans Arabic UI", "Noto Naskh Arabic", "Segoe UI", "Arial", "Tahoma", "Geeza Pro", "DejaVu Sans"],
        Some("he") => &["Noto Sans Hebrew", "Arial", "Segoe UI", "Arial Hebrew", "DejaVu Sans"],
        Some("th") => &["Noto Sans Thai", "Noto Sans Thai UI", "Leelawadee UI", "Tahoma", "Thonburi"],
        Some("lo") => &["Noto Sans Lao", "Leelawadee UI", "Lao Sangam MN"],
        Some("km") => &["Noto Sans Khmer", "Leelawadee UI", "Khmer Sangam MN"],
        Some("my") => &["Noto Sans Myanmar", "Myanmar Text", "Myanmar Sangam MN"],
        Some("hi") => &["Noto Sans Devanagari", "Nirmala UI", "Mangal", "Kohinoor Devanagari"],
        Some("bn") => &["Noto Sans Bengali", "Nirmala UI", "Vrinda", "Kohinoor Bangla"],
        Some("pa") => &["Noto Sans Gurmukhi", "Nirmala UI", "Raavi"],
        Some("gu") => &["Noto Sans Gujarati", "Nirmala UI", "Shruti"],
        Some("or") => &["Noto Sans Oriya", "Nirmala UI", "Kalinga"],
        Some("ta") => &["Noto Sans Tamil", "Nirmala UI", "Latha", "Tamil Sangam MN"],
        Some("te") => &["Noto Sans Telugu", "Nirmala UI", "Gautami"],
        Some("kn") => &["Noto Sans Kannada", "Nirmala UI", "Tunga"],
        Some("ml") => &["Noto Sans Malayalam", "Nirmala UI", "Kartika"],
        Some("si") => &["Noto Sans Sinhala", "Nirmala UI", "Iskoola Pota"],
        Some("bo") => &["Noto Serif Tibetan", "Microsoft Himalaya", "Kailasa"],
        Some("ka") => &["Noto Sans Georgian", "Sylfaen", "DejaVu Sans"],
        Some("hy") => &["Noto Sans Armenian", "Sylfaen", "DejaVu Sans"],
        Some("am") => &["Noto Sans Ethiopic", "Nyala", "Kefa"],
        Some("syr") => &["Noto Sans Syriac", "Estrangelo Edessa"],
        Some("dv") => &["Noto Sans Thaana", "MV Boli"],
        Some(_) => &[],
    };
    let mut v = own.to_vec();
    v.extend_from_slice(&["Noto Sans", "DejaVu Sans", "Arial Unicode MS", "Segoe UI"]);
    v
}

// ---------------------------------------------------------------------- signature fields (sign/)

/// the widget of a signature field that shows: the page (from 0), the rectangle in its space,
/// the text drawn in it
pub(crate) struct SigLook {
    pub page: usize,
    pub rect: [f64; 4],
    pub text: String,
}

impl Update<'_> {
    /// field `name` gets the signature dictionary `sig`: the empty signature field of that name,
    /// or a new one (a widget of no size on the first page, or `look`'s); `lock` becomes its
    /// /Lock (FieldMDP); the AcroForm (made when there is none) gets /SigFlags 3
    pub(crate) fn sig_field(&mut self, name: &str, sig: Ref, look: Option<&SigLook>, lock: Option<Dict>) -> Result<(), Error> {
        let found = self.walk().into_iter().find(|f| f.name == name);
        let form_loc = match self.acroform() {
            Some((l, _)) => l,
            None => {
                let mut d = Dict::new();
                d.insert("Fields", Object::Array(Vec::new()));
                let r = self.add(Object::Dict(d))?;
                let root = self.root()?;
                let mut cat = self.dict(&Object::Ref(root));
                cat.insert("AcroForm", Object::Ref(r));
                self.set(root, Object::Dict(cat))?;
                Loc::of(r)
            }
        };
        match found {
            Some(f) => {
                if f.kind != Kind::Sig {
                    return Err(Error::Invalid("a field of that name that is no signature field"));
                }
                if !self.resolve(&f.v).is_null() {
                    return Err(Error::Invalid("a signature field that is signed already"));
                }
                let mut d = self.dict_at(&f.loc);
                d.insert("V", Object::Ref(sig));
                // a lock is an indirect object (ISO 32000-1, Table 232)
                if let Some(l) = lock {
                    d.insert("Lock", Object::Ref(self.add(Object::Dict(l))?));
                }
                // an appearance for each widget with a size
                let mut widgets = Vec::new();
                if let Some(look) = look {
                    for (loc, wd) in &f.widgets {
                        let r = self.rect_of(wd);
                        let (w, h) = ((r[2] - r[0]).abs(), (r[3] - r[1]).abs());
                        if w < 1.0 || h < 1.0 {
                            continue;
                        }
                        let ap = self.sig_ap(w, h, &look.text)?;
                        let mut aps = Dict::new();
                        aps.insert("N", Object::Ref(ap));
                        widgets.push((loc.clone(), aps));
                    }
                }
                // the field first: a widget directly in its /Kids is stored into it after
                let mut stores = Vec::new();
                for (loc, aps) in widgets {
                    if loc == f.loc {
                        d.insert("AP", Object::Dict(aps));
                    } else {
                        let mut wd = self.dict_at(&loc);
                        wd.insert("AP", Object::Dict(aps));
                        stores.push((loc, Object::Dict(wd)));
                    }
                }
                stores.insert(0, (f.loc.clone(), Object::Dict(d)));
                self.store_all(stores)?;
            }
            None => {
                // a new field at the top of the form: its name is its partial name, which has no
                // period (a field below others is made by the writer, or exists already)
                if name.is_empty() || name.contains('.') {
                    return Err(Error::Invalid("a new signature field's name empty or with a period (only an existing field may sit below others)"));
                }
                let page_no = look.map_or(0, |l| l.page);
                let page = self.doc.pages().get(page_no).and_then(|p| p.obj).ok_or(Error::Invalid("a page the document does not have"))?;
                let rect = look.map_or([0.0; 4], |l| l.rect);
                let mut w = Dict::new();
                w.insert("FT", Object::name("Sig"));
                w.insert("T", text_obj(name));
                w.insert("Type", Object::name("Annot"));
                w.insert("Subtype", Object::name("Widget"));
                w.insert("Rect", nums(&rect));
                // printed; one that does not show is locked too, as Acrobat makes them
                w.insert("F", Object::Int(if look.is_some() { 4 } else { 132 }));
                w.insert("P", Object::Ref(page));
                w.insert("V", Object::Ref(sig));
                if let Some(look) = look {
                    let ap = self.sig_ap((rect[2] - rect[0]).abs().max(1.0), (rect[3] - rect[1]).abs().max(1.0), &look.text)?;
                    let mut aps = Dict::new();
                    aps.insert("N", Object::Ref(ap));
                    w.insert("AP", Object::Dict(aps));
                }
                if let Some(l) = lock {
                    w.insert("Lock", Object::Ref(self.add(Object::Dict(l))?));
                }
                let wr = self.add(Object::Dict(w))?;
                self.push_to(&form_loc, "Fields", Object::Ref(wr))?;
                self.push_to(&Loc::of(page), "Annots", Object::Ref(wr))?;
            }
        }
        let mut form = self.dict_at(&form_loc);
        form.insert("SigFlags", Object::Int(3));
        self.store(&form_loc, Object::Dict(form))
    }

    /// a widget's /Rect (zeros when it has none)
    fn rect_of(&self, wd: &Dict) -> [f64; 4] {
        match self.resolve(wd.get("Rect").unwrap_or(&Object::Null)) {
            Object::Array(a) if a.len() == 4 => {
                let v: Vec<f64> = a.iter().map(|o| self.resolve(o).as_f64().unwrap_or(0.0)).collect();
                [v[0], v[1], v[2], v[3]]
            }
            _ => [0.0; 4],
        }
    }

    /// `v` added to the array under `key` of the dictionary at `loc` (none: a new one).  An
    /// indirect array may be another dictionary's too (two pages' /Annots): this one gets a new
    /// indirect array, the old stays as it is.  Error::Invalid when the key holds no array
    fn push_to(&mut self, loc: &Loc, key: &str, v: Object) -> Result<(), Error> {
        let mut d = self.dict_at(loc);
        let entry = d.get(key).cloned();
        let mut a = match entry.as_ref().map(|o| self.resolve(o)) {
            None | Some(Object::Null) => Vec::new(),
            Some(Object::Array(a)) => a,
            Some(_) => return Err(Error::Invalid("an /Annots or /Fields that is no array")),
        };
        a.push(v);
        let value = match entry {
            Some(Object::Ref(_)) => Object::Ref(self.add(Object::Array(a))?),
            _ => Object::Array(a),
        };
        d.insert(key, value);
        self.store(loc, Object::Dict(d))
    }

    /// the appearance of a signature's widget: its text, several lines, in Helvetica or (for
    /// what Helvetica lacks) the fallback fonts
    fn sig_ap(&mut self, w: f64, h: f64, text: &str) -> Result<Ref, Error> {
        let frame = Frame::new(w, h);
        let da = appear::parse_da(b"/Helv 0 Tf 0 g");
        let t = Text { value: text, q: 0, multiline: true, password: false, comb: None };
        let mut fonts_res = Dict::new();
        let ap = if text.chars().filter(|c| !matches!(c, '\n' | '\r')).all(|c| appear::helvetica(c).is_some()) {
            fonts_res.insert("Helv", Object::Dict(standard_font(b"Helvetica")));
            let map = appear::helvetica;
            let mut face = Face::Simple { name: b"Helv", map: &map };
            appear::text_field(&frame, &da, &mut face, &t)
        } else {
            let pick = self.fallbacks(text, "Helvetica")?;
            let names: Vec<Vec<u8>> = (0..self.fallback_fonts.len()).map(|i| format!("JF{i}").into_bytes()).collect();
            for &i in &pick {
                fonts_res.insert_bytes(&names[i], Object::Ref(self.fallback_meta[i].1[0]));
            }
            let mut face = Face::Shaped { names: &names, fonts: &mut self.fallback_fonts, pick: &pick };
            appear::text_field(&frame, &da, &mut face, &t)
        };
        let mut resources = Dict::new();
        resources.insert("Font", Object::Dict(fonts_res));
        self.add_form(&ap, resources)
    }
}

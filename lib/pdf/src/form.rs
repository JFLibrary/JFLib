// form -- the fields of an interactive form the writer makes (ISO 32000-1, 12.7): text fields,
// check boxes, radio buttons, combo and list boxes, push buttons and empty signature fields,
// each a widget on its page with its appearance streams (appear.rs), in the document's
// AcroForm.
//
//   c.text_field(x, y, w, h, "person.name", &TextField { value: "Jakob", ..TextField::default() });
//   c.check_box(x, y, w, h, "agree", true, &FieldStyle::default());
//   c.radio(x, y, w, h, "size", "M", true, &style);      // one name: one group of buttons
//   c.combo_box(x, y, w, h, "land", &["DE", "AT"], "DE", false, &style);
//   c.list_box(x, y, w, h, "colours", &["red", "blue"], &["blue"], false, &style);
//   c.push_button(x, y, w, h, "ok", "OK", Some("https://example.org/"), &style);
//   c.signature_field(x, y, w, h, "signature");
//
// Names with dots make parent fields ("person.name" is the field "name" under "person").  A
// name given to fields of two kinds, or both to a field and as a parent, a font that is not the
// document's, a combo box's value that is none of its options (unless it is editable) make
// write() fail (Error::Invalid).  A radio button's on state is its place in its group ("0",
// "1", ...) and its export value that place of the group's /Opt, so any text is an export
// value; a check box's on state is /Yes.  A widget keeps its border's width in /BS, so an
// appearance made again has it; a comb is one line (with multiline or password, no comb).
//
// Fonts: FieldStyle::font is Helvetica (one of the 14 standard fonts, WinAnsiEncoding, not
// embedded; a character outside WinAnsi makes write() fail) or a font of the document, which is
// then embedded in full (no subset tag, every glyph, the widths of every glyph) so a viewer can
// set any text the font has.  Size 0 is automatic.  Check boxes and radio buttons draw
// ZapfDingbats' check mark and dot.  The form's /DA is "/Helv 0 Tf 0 g"; NeedAppearances is not
// set, every widget has its appearance.

use crate::appear::{self, Color, Da, Face, Frame, Text};
use crate::obj::{self, num};
use crate::{Canvas, Document, Error, FontId, Rgb};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::Write as _;

/// how a text field's lines sit (/Q)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// the font of a field's text
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FieldFont {
    /// the standard font Helvetica (WinAnsiEncoding, not embedded)
    #[default]
    Helvetica,
    /// a font of the document, embedded in full
    Embedded(FontId),
}

/// what a field looks like
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldStyle {
    /// the border's colour (None: no border) and width
    pub border: Option<Rgb>,
    pub border_width: f64,
    pub background: Option<Rgb>,
    pub text: Rgb,
    pub font: FieldFont,
    /// points; 0 is automatic
    pub size: f64,
}

impl Default for FieldStyle {
    fn default() -> FieldStyle {
        FieldStyle { border: Some(Rgb { r: 0.5, g: 0.5, b: 0.5 }), border_width: 1.0, background: None, text: Rgb::BLACK, font: FieldFont::Helvetica, size: 0.0 }
    }
}

/// a text field
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct TextField<'a> {
    pub value: &'a str,
    pub align: Align,
    pub multiline: bool,
    pub password: bool,
    pub max_len: Option<u32>,
    /// max_len cells of one character each
    pub comb: bool,
    pub read_only: bool,
    pub required: bool,
    pub style: FieldStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Text,
    Check,
    Radio,
    Combo,
    List,
    Push,
    Sig,
}

/// one widget: its page, rectangle, appearances (state name or None for a single one) and the
/// fonts of the document they use
pub(crate) struct Widget {
    pub page: usize,
    pub rect: [f64; 4],
    /// the border's width (/BS /W)
    pub border: f64,
    /// a button's on state: Yes for a check box, its place in the group for a radio button
    /// (its export value is that place of /Opt)
    pub on: Option<String>,
    pub normal: Vec<(Option<String>, appear::Ap)>,
    pub mk: Vec<u8>,
    pub uri: Option<String>,
}

pub(crate) struct FieldData {
    pub name: String,
    pub kind: Kind,
    pub flags: u32,
    pub value: Vec<String>,
    pub options: Vec<String>,
    pub max_len: Option<u32>,
    pub q: u8,
    pub da: Vec<u8>,
    pub font: FieldFont,
    pub widgets: Vec<Widget>,
}

const FF_READ_ONLY: u32 = 1;
const FF_REQUIRED: u32 = 1 << 1;
const FF_MULTILINE: u32 = 1 << 12;
const FF_PASSWORD: u32 = 1 << 13;
const FF_NO_TOGGLE_OFF: u32 = 1 << 14;
const FF_RADIO: u32 = 1 << 15;
const FF_PUSH: u32 = 1 << 16;
const FF_COMBO: u32 = 1 << 17;
const FF_EDIT: u32 = 1 << 18;
const FF_MULTISELECT: u32 = 1 << 21;
const FF_COMB: u32 = 1 << 24;

fn color(c: Option<Rgb>) -> Color {
    match c {
        Some(c) => Color(vec![c.r, c.g, c.b]),
        None => Color::default(),
    }
}

fn frame(style: &FieldStyle, rect: &[f64; 4]) -> Frame {
    let mut f = Frame::new(rect[2] - rect[0], rect[3] - rect[1]);
    f.bc = color(style.border);
    f.bg = color(style.background);
    f.width = if style.border_width.is_finite() { style.border_width.clamp(0.0, 100.0) } else { 1.0 };
    f
}

/// the font's resource name in /DR and the appearances
fn font_name(font: FieldFont) -> Vec<u8> {
    match font {
        FieldFont::Helvetica => b"Helv".to_vec(),
        FieldFont::Embedded(id) => format!("F{}", id.0).into_bytes(),
    }
}

fn da_of(style: &FieldStyle) -> (Da, Vec<u8>) {
    let size = if style.size.is_finite() && style.size > 0.0 { style.size.min(1000.0) } else { 0.0 };
    let da = Da { font: font_name(style.font), size, color: Color(vec![style.text.r, style.text.g, style.text.b]) };
    let mut b = Vec::new();
    obj::name(&mut b, &da.font);
    b.push(b' ');
    num(&mut b, size);
    b.extend_from_slice(b" Tf ");
    let mut c = Vec::new();
    da.color.op(&mut c, false);
    b.extend_from_slice(c.trim_ascii_end());
    (da, b)
}

/// /MK: background, border colour and caption
fn mk(style: &FieldStyle, caption: Option<&[u8]>) -> Vec<u8> {
    let mut b = Vec::new();
    for (k, c) in [(&b"/BG "[..], style.background), (b"/BC ", style.border)] {
        if let Some(c) = c {
            b.extend_from_slice(k);
            obj::nums(&mut b, &[c.r, c.g, c.b]);
            b.push(b' ');
        }
    }
    if let Some(ca) = caption {
        b.extend_from_slice(b"/CA ");
        obj::literal(&mut b, ca);
    }
    b
}

impl Canvas<'_> {
    /// the field `name`, made of `kind` (one name, one kind)
    fn field(&mut self, name: &str, kind: Kind, make: impl FnOnce() -> FieldData) -> usize {
        let doc = self.doc_mut();
        if let Some(&i) = doc.field_ids.get(name) {
            if doc.fields[i].kind != kind || kind != Kind::Radio && kind != Kind::Check {
                doc.form_error.get_or_insert("two fields of one name");
            }
            return i;
        }
        doc.fields.push(make());
        let i = doc.fields.len() - 1;
        doc.field_ids.insert(String::from(name), i);
        i
    }

    /// the text of a field in its font: Helvetica's codes, or the embedded font shaped
    fn field_ap(&mut self, style: &FieldStyle, fr: &Frame, da: &Da, t: &Text, list: Option<(&[String], &[usize])>) -> appear::Ap {
        let doc = self.doc_mut();
        match style.font {
            FieldFont::Embedded(id) if (id.0 as usize) < doc.fonts.len() => {
                let i = id.0 as usize;
                doc.fonts[i].full = true;
                let names: Vec<Vec<u8>> = (0..doc.fonts.len()).map(|k| format!("F{k}").into_bytes()).collect();
                let pick = [i];
                let mut face = Face::Shaped { names: &names, fonts: &mut doc.fonts, pick: &pick };
                match list {
                    Some((o, c)) => appear::list_box(fr, da, &mut face, o, c, 0),
                    None => appear::text_field(fr, da, &mut face, t),
                }
            }
            _ => {
                if matches!(style.font, FieldFont::Embedded(_)) {
                    doc.form_error.get_or_insert("a field's font that is not one of the document's");
                }
                let check: String = match list {
                    Some((o, _)) => o.concat(),
                    None => String::from(t.value),
                };
                if check.chars().any(|c| !matches!(c, '\n' | '\r') && appear::helvetica(c).is_none()) {
                    doc.form_error.get_or_insert("a character outside WinAnsi in a Helvetica field");
                }
                let map = appear::helvetica;
                let mut face = Face::Simple { name: b"Helv", map: &map };
                match list {
                    Some((o, c)) => appear::list_box(fr, da, &mut face, o, c, 0),
                    None => appear::text_field(fr, da, &mut face, t),
                }
            }
        }
    }

    /// a text field on the rectangle x, y, w, h
    pub fn text_field(&mut self, x: f64, y: f64, w: f64, h: f64, name: &str, f: &TextField) {
        let rect = self.page_box(x, y, w, h);
        let page = self.page().0 as usize;
        let (da, da_bytes) = da_of(&f.style);
        // a comb is one line of MaxLen cells, neither multiline nor a password (12.7.4.3)
        let comb = f.comb && f.max_len.is_some() && !f.multiline && !f.password;
        let mut flags = 0;
        for (on, bit) in [(f.read_only, FF_READ_ONLY), (f.required, FF_REQUIRED), (f.multiline, FF_MULTILINE), (f.password, FF_PASSWORD), (comb, FF_COMB)] {
            if on {
                flags |= bit;
            }
        }
        let q = match f.align {
            Align::Left => 0,
            Align::Center => 1,
            Align::Right => 2,
        };
        let value: String = match f.max_len {
            Some(m) => f.value.chars().take(m as usize).collect(),
            None => String::from(f.value),
        };
        let fr = frame(&f.style, &rect);
        let t = Text { value: &value, q, multiline: f.multiline, password: f.password, comb: comb.then_some(f.max_len).flatten() };
        let ap = self.field_ap(&f.style, &fr, &da, &t, None);
        let mkb = mk(&f.style, None);
        let style = f.style;
        let max_len = f.max_len;
        let i = self.field(name, Kind::Text, || FieldData { name: String::from(name), kind: Kind::Text, flags, value: vec![value.clone()], options: Vec::new(), max_len, q, da: da_bytes, font: style.font, widgets: Vec::new() });
        self.add_widget(i, Widget { page, rect, border: fr.width, on: None, normal: vec![(None, ap)], mk: mkb, uri: None });
    }

    fn add_widget(&mut self, i: usize, w: Widget) {
        let doc = self.doc_mut();
        if doc.fields[i].widgets.len() < 1 << 16 {
            doc.fields[i].widgets.push(w);
        }
    }

    /// a button's two appearances: its glyph on (state `on`) and the frame alone (Off)
    fn button_widget(&mut self, rect: [f64; 4], on: &str, style: &FieldStyle, radio: bool) -> Widget {
        let page = self.page().0 as usize;
        let (da, _) = da_of(style);
        let fr = frame(style, &rect);
        let ca = if radio { b'l' } else { b'4' };
        let on_ap = appear::check(&fr, &da, ca, true, radio);
        let off_ap = appear::check(&fr, &da, ca, false, radio);
        Widget { page, rect, border: fr.width, on: Some(String::from(on)), normal: vec![(Some(String::from(on)), on_ap), (Some(String::from("Off")), off_ap)], mk: mk(style, Some(&[ca])), uri: None }
    }

    /// a check box, checked or not
    pub fn check_box(&mut self, x: f64, y: f64, w: f64, h: f64, name: &str, checked: bool, style: &FieldStyle) {
        let rect = self.page_box(x, y, w, h);
        let wd = self.button_widget(rect, "Yes", style, false);
        let (_, da) = da_of(style);
        let i = self.field(name, Kind::Check, || FieldData { name: String::from(name), kind: Kind::Check, flags: 0, value: Vec::new(), options: Vec::new(), max_len: None, q: 0, da, font: FieldFont::Helvetica, widgets: Vec::new() });
        if checked {
            self.doc_mut().fields[i].value = vec![String::from("Yes")];
        }
        self.add_widget(i, wd);
    }

    /// a radio button of the group `name` with the export value `value`; the last one selected
    /// of a group is on.  Its on state is its place in the group ("0", "1", ...), its export
    /// value that place of the group's /Opt (12.7.4.2.4), so any text is an export value
    pub fn radio(&mut self, x: f64, y: f64, w: f64, h: f64, name: &str, value: &str, selected: bool, style: &FieldStyle) {
        let rect = self.page_box(x, y, w, h);
        let (_, da) = da_of(style);
        let i = self.field(name, Kind::Radio, || FieldData { name: String::from(name), kind: Kind::Radio, flags: FF_RADIO | FF_NO_TOGGLE_OFF, value: Vec::new(), options: Vec::new(), max_len: None, q: 0, da, font: FieldFont::Helvetica, widgets: Vec::new() });
        if self.doc_mut().fields[i].kind != Kind::Radio {
            return;
        }
        let state = format!("{}", self.doc_mut().fields[i].widgets.len());
        let wd = self.button_widget(rect, &state, style, true);
        let f = &mut self.doc_mut().fields[i];
        if f.widgets.len() >= 1 << 16 {
            return;
        }
        f.options.push(String::from(value));
        if selected {
            f.value = vec![state];
        }
        self.add_widget(i, wd);
    }

    /// a combo box: one of the options shown, typed text too when editable
    pub fn combo_box(&mut self, x: f64, y: f64, w: f64, h: f64, name: &str, options: &[&str], value: &str, editable: bool, style: &FieldStyle) {
        let rect = self.page_box(x, y, w, h);
        let page = self.page().0 as usize;
        if !editable && !value.is_empty() && !options.contains(&value) {
            self.doc_mut().form_error.get_or_insert("a combo box's value that is none of its options");
        }
        let (da, da_bytes) = da_of(style);
        let fr = frame(style, &rect);
        let ap = self.field_ap(style, &fr, &da, &Text { value, q: 0, multiline: false, password: false, comb: None }, None);
        let opts: Vec<String> = options.iter().map(|s| String::from(*s)).collect();
        let flags = FF_COMBO | if editable { FF_EDIT } else { 0 };
        let font = style.font;
        let v = if value.is_empty() { Vec::new() } else { vec![String::from(value)] };
        let mkb = mk(style, None);
        let i = self.field(name, Kind::Combo, || FieldData { name: String::from(name), kind: Kind::Combo, flags, value: v, options: opts, max_len: None, q: 0, da: da_bytes, font, widgets: Vec::new() });
        self.add_widget(i, Widget { page, rect, border: fr.width, on: None, normal: vec![(None, ap)], mk: mkb, uri: None });
    }

    /// a list box with the options `selected` chosen (several only with `multi`)
    pub fn list_box(&mut self, x: f64, y: f64, w: f64, h: f64, name: &str, options: &[&str], selected: &[&str], multi: bool, style: &FieldStyle) {
        let rect = self.page_box(x, y, w, h);
        let page = self.page().0 as usize;
        let (da, da_bytes) = da_of(style);
        let fr = frame(style, &rect);
        let opts: Vec<String> = options.iter().map(|s| String::from(*s)).collect();
        let mut chosen: Vec<usize> = selected.iter().filter_map(|s| options.iter().position(|o| o == s)).collect();
        chosen.sort_unstable();
        chosen.dedup();
        if !multi {
            chosen.truncate(1);
        }
        let ap = self.field_ap(style, &fr, &da, &Text { value: "", q: 0, multiline: false, password: false, comb: None }, Some((&opts, &chosen)));
        let value: Vec<String> = chosen.iter().map(|&k| opts[k].clone()).collect();
        let flags = if multi { FF_MULTISELECT } else { 0 };
        let font = style.font;
        let mkb = mk(style, None);
        let i = self.field(name, Kind::List, || FieldData { name: String::from(name), kind: Kind::List, flags, value, options: opts, max_len: None, q: 0, da: da_bytes, font, widgets: Vec::new() });
        self.add_widget(i, Widget { page, rect, border: fr.width, on: None, normal: vec![(None, ap)], mk: mkb, uri: None });
    }

    /// a push button with a caption, opening `uri` when pressed
    pub fn push_button(&mut self, x: f64, y: f64, w: f64, h: f64, name: &str, caption: &str, uri: Option<&str>, style: &FieldStyle) {
        let rect = self.page_box(x, y, w, h);
        let page = self.page().0 as usize;
        let (da, da_bytes) = da_of(style);
        let fr = frame(style, &rect);
        let ap = self.field_ap(style, &fr, &da, &Text { value: caption, q: 1, multiline: false, password: false, comb: None }, None);
        let font = style.font;
        let mut cap = Vec::new();
        obj::text(&mut cap, caption);
        let mut mkb = mk(style, None);
        mkb.extend_from_slice(b"/CA ");
        mkb.extend_from_slice(&cap);
        let i = self.field(name, Kind::Push, || FieldData { name: String::from(name), kind: Kind::Push, flags: FF_PUSH, value: Vec::new(), options: Vec::new(), max_len: None, q: 1, da: da_bytes, font, widgets: Vec::new() });
        self.add_widget(i, Widget { page, rect, border: fr.width, on: None, normal: vec![(None, ap)], mk: mkb, uri: uri.map(String::from) });
    }

    /// an empty signature field, to be signed later
    pub fn signature_field(&mut self, x: f64, y: f64, w: f64, h: f64, name: &str) {
        let rect = self.page_box(x, y, w, h);
        let page = self.page().0 as usize;
        let fr = Frame::new(rect[2] - rect[0], rect[3] - rect[1]);
        let ap = appear::check(&fr, &Da::default(), b' ', false, false);
        let i = self.field(name, Kind::Sig, || FieldData { name: String::from(name), kind: Kind::Sig, flags: 0, value: Vec::new(), options: Vec::new(), max_len: None, q: 0, da: Vec::new(), font: FieldFont::Helvetica, widgets: Vec::new() });
        self.add_widget(i, Widget { page, rect, border: 0.0, on: None, normal: vec![(None, ap)], mk: Vec::new(), uri: None });
    }
}

// ---------------------------------------------------------------------- writing

/// the object numbers of the form
pub(crate) struct FormPlan {
    pub acroform: u32,
    /// per field: its terminal object and, with more than one widget, one per widget
    field_obj: Vec<u32>,
    widget_obj: Vec<Vec<u32>>,
    /// per field and widget: the numbers of its appearance streams
    ap_obj: Vec<Vec<Vec<u32>>>,
    /// parent fields: full name -> (number, its kids' names)
    parents: BTreeMap<String, u32>,
    helv: Option<u32>,
    zadb: Option<u32>,
    /// per page: the widgets on it
    pub page_widgets: Vec<Vec<u32>>,
    /// the document fonts the fields use (embedded in full)
    pub fonts: BTreeSet<usize>,
}

/// numbers for the form's objects (None without fields)
pub(crate) fn plan(doc: &Document, take: &mut dyn FnMut(u32) -> u32) -> Result<Option<FormPlan>, Error> {
    if doc.fields.is_empty() {
        return Ok(None);
    }
    if let Some(e) = doc.form_error {
        return Err(Error::Invalid(e));
    }
    // a name that is a field must not be a parent too
    let names: BTreeSet<&str> = doc.fields.iter().map(|f| f.name.as_str()).collect();
    for f in &doc.fields {
        if f.name.is_empty() || f.name.split('.').any(str::is_empty) {
            return Err(Error::Invalid("an empty part in a field's name"));
        }
        let mut p = f.name.as_str();
        while let Some(i) = p.rfind('.') {
            p = &p[..i];
            if names.contains(p) {
                return Err(Error::Invalid("a field's name is the parent of another"));
            }
        }
    }
    let mut fp = FormPlan { acroform: take(1), field_obj: Vec::new(), widget_obj: Vec::new(), ap_obj: Vec::new(), parents: BTreeMap::new(), helv: None, zadb: None, page_widgets: vec![Vec::new(); doc.pages.len()], fonts: BTreeSet::new() };
    for f in &doc.fields {
        let mut p = f.name.as_str();
        while let Some(i) = p.rfind('.') {
            p = &p[..i];
            if !fp.parents.contains_key(p) {
                fp.parents.insert(String::from(p), take(1));
            }
        }
    }
    for f in &doc.fields {
        let n = take(1);
        fp.field_obj.push(n);
        let separate = f.widgets.len() > 1 || f.kind == Kind::Radio;
        let ws: Vec<u32> = f.widgets.iter().map(|_| if separate { take(1) } else { n }).collect();
        for (w, &wn) in f.widgets.iter().zip(&ws) {
            if let Some(pw) = fp.page_widgets.get_mut(w.page) {
                pw.push(wn);
            }
        }
        fp.widget_obj.push(ws);
        fp.ap_obj.push(f.widgets.iter().map(|w| w.normal.iter().map(|_| take(1)).collect()).collect());
        match f.kind {
            Kind::Check | Kind::Radio => fp.zadb = fp.zadb.or_else(|| Some(take(1))),
            Kind::Sig => {}
            _ => match f.font {
                FieldFont::Helvetica => fp.helv = fp.helv.or_else(|| Some(take(1))),
                FieldFont::Embedded(id) => {
                    fp.fonts.insert(id.0 as usize);
                }
            },
        }
    }
    if fp.helv.is_none() {
        // the form's /DA names Helvetica
        fp.helv = Some(take(1));
    }
    Ok(Some(fp))
}

/// the form's objects: (number, dictionary without << >>, stream data or None)
pub(crate) fn objects(doc: &Document, fp: &FormPlan, page_obj: &[u32], font_obj: &BTreeMap<usize, u32>) -> Vec<(u32, Vec<u8>, Option<Vec<u8>>)> {
    let mut out = Vec::new();
    let mut font_res = Vec::new();
    if let Some(h) = fp.helv {
        font_res.extend_from_slice(b"/Helv ");
        obj::r(&mut font_res, h);
        out.push((h, b"/Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding".to_vec(), None));
    }
    if let Some(z) = fp.zadb {
        font_res.extend_from_slice(b" /ZaDb ");
        obj::r(&mut font_res, z);
        out.push((z, b"/Type /Font /Subtype /Type1 /BaseFont /ZapfDingbats".to_vec(), None));
    }
    for &i in &fp.fonts {
        if let Some(&n) = font_obj.get(&i) {
            let _ = write!(obj::Fmt(&mut font_res), " /F{i} ");
            obj::r(&mut font_res, n);
        }
    }
    // the tree: roots and the kids of each parent
    let parent_of = |name: &str| name.rfind('.').map(|i| String::from(&name[..i]));
    let mut kids: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let mut roots = Vec::new();
    for (k, f) in doc.fields.iter().enumerate() {
        match parent_of(&f.name) {
            Some(p) => kids.entry(p).or_default().push(fp.field_obj[k]),
            None => roots.push(fp.field_obj[k]),
        }
    }
    for (p, &n) in &fp.parents {
        match parent_of(p) {
            Some(pp) => kids.entry(pp).or_default().push(n),
            None => roots.push(n),
        }
    }
    let partial = |name: &str| String::from(name.rsplit('.').next().unwrap_or(name));
    for (p, &n) in &fp.parents {
        let mut b = Vec::new();
        b.extend_from_slice(b"/T ");
        obj::text(&mut b, &partial(p));
        if let Some(pp) = parent_of(p) {
            b.extend_from_slice(b" /Parent ");
            obj::r(&mut b, fp.parents[&pp]);
        }
        b.extend_from_slice(b" /Kids [");
        refs(&mut b, kids.get(p).map_or(&[][..], |v| v));
        b.push(b']');
        out.push((n, b, None));
    }
    let res_dict = |b: &mut Vec<u8>| {
        b.extend_from_slice(b" /Resources << /Font << ");
        b.extend_from_slice(&font_res);
        b.extend_from_slice(b" >> >>");
    };
    for (k, f) in doc.fields.iter().enumerate() {
        let n = fp.field_obj[k];
        let mut b = Vec::new();
        b.extend_from_slice(match f.kind {
            Kind::Text => b"/FT /Tx",
            Kind::Check | Kind::Radio | Kind::Push => b"/FT /Btn",
            Kind::Combo | Kind::List => b"/FT /Ch",
            Kind::Sig => b"/FT /Sig",
        });
        b.extend_from_slice(b" /T ");
        obj::text(&mut b, &partial(&f.name));
        if let Some(p) = parent_of(&f.name) {
            b.extend_from_slice(b" /Parent ");
            obj::r(&mut b, fp.parents[&p]);
        }
        if f.flags != 0 {
            let _ = write!(obj::Fmt(&mut b), " /Ff {}", f.flags);
        }
        if !f.da.is_empty() {
            b.extend_from_slice(b" /DA ");
            obj::literal(&mut b, &f.da);
        }
        if f.q != 0 {
            let _ = write!(obj::Fmt(&mut b), " /Q {}", f.q);
        }
        if let Some(m) = f.max_len {
            let _ = write!(obj::Fmt(&mut b), " /MaxLen {m}");
        }
        if !f.options.is_empty() {
            b.extend_from_slice(b" /Opt [");
            for (i, o) in f.options.iter().enumerate() {
                if i > 0 {
                    b.push(b' ');
                }
                obj::text(&mut b, o);
            }
            b.push(b']');
        }
        match f.kind {
            Kind::Check | Kind::Radio => {
                b.extend_from_slice(b" /V ");
                obj::name(&mut b, f.value.first().map_or(b"Off".as_slice(), |v| v.as_bytes()));
            }
            Kind::Text | Kind::Combo if !f.value.is_empty() => {
                b.extend_from_slice(b" /V ");
                obj::text(&mut b, &f.value[0]);
            }
            Kind::List if f.value.len() == 1 => {
                b.extend_from_slice(b" /V ");
                obj::text(&mut b, &f.value[0]);
            }
            Kind::List if f.value.len() > 1 => {
                b.extend_from_slice(b" /V [");
                for (i, v) in f.value.iter().enumerate() {
                    if i > 0 {
                        b.push(b' ');
                    }
                    obj::text(&mut b, v);
                }
                b.push(b']');
            }
            _ => {}
        }
        if f.kind == Kind::List && !f.value.is_empty() {
            b.extend_from_slice(b" /I [");
            let idx: Vec<u32> = f.value.iter().filter_map(|v| f.options.iter().position(|o| o == v)).map(|i| i as u32).collect();
            for (i, v) in idx.iter().enumerate() {
                if i > 0 {
                    b.push(b' ');
                }
                let _ = write!(obj::Fmt(&mut b), "{v}");
            }
            b.push(b']');
        }
        let separate = fp.widget_obj[k].first().is_some_and(|&w| w != n);
        if separate {
            b.extend_from_slice(b" /Kids [");
            refs(&mut b, &fp.widget_obj[k]);
            b.push(b']');
            out.push((n, core::mem::take(&mut b), None));
        }
        for (wi, w) in f.widgets.iter().enumerate() {
            let wn = fp.widget_obj[k][wi];
            let mut wb = if separate {
                let mut v = b"/Parent ".to_vec();
                obj::r(&mut v, n);
                v.push(b' ');
                v
            } else {
                core::mem::take(&mut b)
            };
            if !wb.is_empty() && !wb.ends_with(b" ") {
                wb.push(b' ');
            }
            wb.extend_from_slice(b"/Type /Annot /Subtype /Widget /Rect ");
            obj::nums(&mut wb, &w.rect);
            wb.extend_from_slice(b" /F 4 /P ");
            obj::r(&mut wb, page_obj[w.page]);
            if !w.mk.is_empty() {
                wb.extend_from_slice(b" /MK << ");
                wb.extend_from_slice(&w.mk);
                wb.extend_from_slice(b" >>");
                // the width the appearance has, also for one a viewer or pdf::edit makes again
                wb.extend_from_slice(b" /BS << /W ");
                num(&mut wb, w.border);
                wb.extend_from_slice(b" /S /S >>");
            }
            if let Some(u) = &w.uri {
                wb.extend_from_slice(b" /A << /Type /Action /S /URI /URI ");
                obj::literal(&mut wb, &obj::uri_bytes(u));
                wb.extend_from_slice(b" >>");
            }
            let aps = &fp.ap_obj[k][wi];
            wb.extend_from_slice(b" /AP << /N ");
            if w.on.is_some() {
                wb.extend_from_slice(b"<<");
                for ((state, _), &an) in w.normal.iter().zip(aps) {
                    wb.push(b' ');
                    obj::name(&mut wb, state.as_deref().unwrap_or("Off").as_bytes());
                    wb.push(b' ');
                    obj::r(&mut wb, an);
                }
                wb.extend_from_slice(b" >>");
            } else if let Some(&an) = aps.first() {
                obj::r(&mut wb, an);
            }
            wb.extend_from_slice(b" >>");
            if let Some(on) = &w.on {
                let state = if f.value.first() == Some(on) { on.as_bytes() } else { b"Off".as_slice() };
                wb.extend_from_slice(b" /AS ");
                obj::name(&mut wb, state);
            }
            out.push((wn, wb, None));
            for ((_, ap), &an) in w.normal.iter().zip(aps) {
                let mut d = b"/Type /XObject /Subtype /Form /BBox ".to_vec();
                obj::nums(&mut d, &ap.bbox);
                if let Some(m) = &ap.matrix {
                    d.extend_from_slice(b" /Matrix ");
                    obj::nums(&mut d, m);
                }
                res_dict(&mut d);
                out.push((an, d, Some(ap.content.clone())));
            }
        }
    }
    let mut b = b"/Fields [".to_vec();
    roots.sort_unstable();
    refs(&mut b, &roots);
    b.extend_from_slice(b"] /DR << /Font << ");
    b.extend_from_slice(&font_res);
    b.extend_from_slice(b" >> >> /DA (/Helv 0 Tf 0 g)");
    if doc.fields.iter().any(|f| f.kind == Kind::Sig) {
        b.extend_from_slice(b" /SigFlags 1");
    }
    out.push((fp.acroform, b, None));
    out
}

fn refs(b: &mut Vec<u8>, v: &[u32]) {
    for (i, &n) in v.iter().enumerate() {
        if i > 0 {
            b.push(b' ');
        }
        obj::r(b, n);
    }
}

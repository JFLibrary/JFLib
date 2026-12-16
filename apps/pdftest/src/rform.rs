// rform -- the check group of forms (form): fields the writer makes, read back with pdf::read
// and drawn; fields filled in and flattened with pdf::edit, saved as incremental updates of
// files made here (tables and cross-reference streams with object streams, repaired ones, the
// eight encrypted files of tests/read), and hostile forms.  The fonts are the repository's
// (DejaVu Serif as the fallback font), no check depends on the fonts of the system.  And
// --fill, for tools/pdf_form_check.py.
//
//   build/win/pdftest.exe --form FILE      the writer's form
//   build/win/pdftest.exe --fill IN --out OUT --values FILE [--password PW]
//       FILE: one change a line, tab-separated: T name text (\n for a line break), C name 1|0,
//       L name value<US>value... (a choice; US is 0x1F), F [name<US>name...] (flatten), G lang

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use pdf::edit::{FieldValue, Update};
use pdf::read::{Dict, Document, FieldKind, FontQuery, FontSource, Object, Options, Ref, RenderOptions};
use pdf::{Align, FieldFont, FieldStyle, Origin, TextField};

use crate::rcheck::{flate, stream, timed, Mk, FIX};
use crate::sample::SERIF;
use crate::T;

pub const GROUPS: &[(&str, fn(&mut T))] = &[("form", form)];

/// a FontSource with one font for every query
struct One(&'static [u8]);

impl FontSource for One {
    fn find(&self, _: &FontQuery) -> Option<(Vec<u8>, u32)> {
        Some((self.0.to_vec(), 0))
    }
}

const MINI_TTF: &[u8] = include_bytes!("../../fonttest/tests/fixtures/mini.ttf");

/// drawn with DejaVu Serif for every font the file does not embed
fn opts(annotations: bool) -> RenderOptions {
    RenderOptions { annotations, fonts: Some(Rc::new(One(SERIF))), ..RenderOptions::default() }
}

/// the pixels of page 0 inside the page rectangle r (72 dpi) that `pred` takes (RGB)
fn count(doc: &Document, r: [f64; 4], annotations: bool, pred: impl Fn([u8; 3]) -> bool) -> Option<usize> {
    let Ok(sf) = doc.render(0, &opts(annotations)) else { return None };
    let h = sf.h as f64;
    let mut n = 0;
    for y in (h - r[3]).max(0.0) as usize..((h - r[1]).max(0.0) as usize).min(sf.h as usize) {
        for x in r[0].max(0.0) as usize..(r[2] as usize).min(sf.w as usize) {
            let p = &sf.px[y * sf.stride as usize + x * 4..][..4];
            if p[3] > 128 && pred([p[2], p[1], p[0]]) {
                n += 1;
            }
        }
    }
    Some(n)
}

/// the dark pixels (every channel below 128); None when the page could not be drawn
fn dark(doc: &Document, r: [f64; 4], annotations: bool) -> Option<usize> {
    count(doc, r, annotations, |p| p.iter().all(|&c| c < 128))
}

/// more than n pixels (a page drawn)
fn more(v: Option<usize>, n: usize) -> bool {
    v.is_some_and(|v| v > n)
}

/// the pixel at page point (x, y) as RGB (none of these colours when the page cannot be drawn)
fn pixel(doc: &Document, x: f64, y: f64) -> [u8; 3] {
    let Ok(sf) = doc.render(0, &opts(true)) else { return [1, 2, 3] };
    let (dx, dy) = (x as usize, (sf.h as f64 - y) as usize);
    let p = &sf.px[dy.min(sf.h as usize - 1) * sf.stride as usize + dx.min(sf.w as usize - 1) * 4..][..4];
    [p[2], p[1], p[0]]
}

fn open(data: &[u8]) -> Result<Document, String> {
    Document::open(data.to_vec()).map_err(|e| format!("{e}"))
}

fn value(doc: &Document, name: &str) -> Option<Vec<String>> {
    doc.fields().into_iter().find(|f| f.name == name).map(|f| f.value)
}

/// the writer's form: every kind of field on a page of 200 x 200 points
fn writer_form(font: Option<&[u8]>) -> Result<Vec<u8>, String> {
    writer_form_doc(font)?.write().map_err(|e| format!("{e:?}"))
}

/// the writer's form as a document (rcrypt.rs encrypts it)
pub(crate) fn writer_form_doc(font: Option<&[u8]>) -> Result<pdf::Document, String> {
    let mut d = pdf::Document::new();
    let p = d.add_page(200.0, 200.0);
    let fid = match font {
        Some(b) => Some(d.add_font(b.to_vec(), 0).map_err(|e| format!("{e:?}"))?),
        None => None,
    };
    let style = FieldStyle::default();
    {
        let mut c = d.canvas(p, Origin::BottomLeft);
        c.text_field(10.0, 170.0, 120.0, 20.0, "person.name", &TextField { value: "Jakob", ..TextField::default() });
        c.text_field(10.0, 145.0, 120.0, 20.0, "person.city", &TextField::default());
        c.text_field(10.0, 120.0, 60.0, 20.0, "code", &TextField { value: "AB", max_len: Some(4), comb: true, align: Align::Center, ..TextField::default() });
        c.check_box(140.0, 170.0, 20.0, 20.0, "agree", true, &style);
        c.check_box(170.0, 170.0, 20.0, 20.0, "news", false, &style);
        c.radio(140.0, 145.0, 20.0, 20.0, "size", "S", false, &style);
        c.radio(170.0, 145.0, 20.0, 20.0, "size", "M", true, &style);
        c.combo_box(80.0, 120.0, 50.0, 20.0, "land", &["DE", "AT", "CH"], "AT", false, &style);
        c.combo_box(140.0, 120.0, 50.0, 20.0, "town", &["Wien", "Graz"], "Linz", true, &style);
        c.list_box(10.0, 60.0, 120.0, 55.0, "colours", &["red", "green", "blue"], &["green", "blue"], true, &style);
        c.push_button(140.0, 95.0, 50.0, 20.0, "ok", "OK", Some("https://example.org/"), &style);
        c.signature_field(140.0, 60.0, 50.0, 30.0, "sig");
        c.text_field(10.0, 35.0, 180.0, 20.0, "note", &TextField { value: "", multiline: true, ..TextField::default() });
        if let Some(f) = fid {
            c.text_field(10.0, 8.0, 180.0, 22.0, "uni", &TextField { value: "Привет, мир", style: FieldStyle { font: FieldFont::Embedded(f), ..style }, ..TextField::default() });
        }
    }
    Ok(d)
}

/// a form made by hand: one page, the AcroForm 5 with Helvetica 7 as /Helv, a field 6 that is
/// its own widget (more of its keys in `field`), more objects and page keys
fn hand(field: &str, acro: &str, extra: &[(u32, String)], annots: &str) -> Mk {
    let mut m = Mk::new();
    m.add(1, "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>")
        .add(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
        .add(3, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << >> /Annots [{annots}] >>"))
        .add(4, flate("", b"0 0 1 rg 0 0 5 5 re f"))
        .add(5, format!("<< /Fields [6 0 R] /DR << /Font << /Helv 7 0 R >> >> /DA (/Helv 0 Tf 0 g) {acro} >>"))
        .add(7, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    if !field.is_empty() {
        m.add(6, format!("<< /Type /Annot /Subtype /Widget /Rect [10 40 90 60] /P 3 0 R {field} >>"));
    }
    for (n, b) in extra {
        m.add(*n, b);
    }
    m
}

/// the number after the last startxref
fn startxref(b: &[u8]) -> Option<usize> {
    let p = b.windows(9).rposition(|w| w == b"startxref")?;
    let s: String = b[p + 9..].iter().skip_while(|c| c.is_ascii_whitespace()).take_while(|c| c.is_ascii_digit()).map(|&c| c as char).collect();
    s.parse().ok()
}

fn fill(data: &[u8], f: impl FnOnce(&mut Update) -> Result<(), pdf::read::Error>) -> Result<Vec<u8>, String> {
    let doc = open(data)?;
    let mut up = Update::new(&doc);
    up.set_fonts(Rc::new(One(SERIF)));
    f(&mut up).map_err(|e| format!("{e}"))?;
    up.save().map_err(|e| format!("{e}"))
}

fn form(t: &mut T) {
    writer(t);
    filling(t);
    files(t);
    encrypted(t);
    flattening(t);
    appearances(t);
    review(t);
    hostile(t);
}

// ---------------------------------------------------------------------- the review of PR 57

/// what CodeRabbit's review of the first version found, each kept fixed
fn review(t: &mut T) {
    let base = hand("/FT /Tx /T (name) /V (alt)", "", &[], "6 0 R").table("/Root 1 0 R");
    // a deleted object stays deleted (a free entry is not undone by an older section)
    let added = fill(&base, |u| {
        let mut d = Dict::new();
        d.insert("Probe", Object::Int(7));
        u.add(Object::Dict(d)).map(|_| ())
    });
    if let Some(added) = t.ok("review: an object added", added) {
        let num = open(&added).ok().map(|d| d.trailer().int("Size").unwrap_or(0) as u32 - 1).unwrap_or(0);
        let r = Ref { num, generation: 0 };
        t.check("review: the added object is there", open(&added).ok().is_some_and(|d| d.get(r).as_dict().is_some_and(|x| x.int("Probe") == Some(7))));
        if let Some(gone) = t.ok("review: deleted", fill(&added, |u| {
            u.delete(r);
            Ok(())
        })) {
            t.check("review: a deleted object stays deleted", open(&gone).ok().is_some_and(|d| d.get(r).is_null()));
        }
    }
    // a stream set as it is: its own bytes, closed with endobj
    if let Ok(doc) = open(&base) {
        let r4 = Ref { num: 4, generation: 0 };
        let mut up = Update::new(&doc);
        let set = up.set(r4, doc.get(r4)).and_then(|_| up.save());
        if let Some(out) = t.ok("review: a stream set as it is", set.map_err(|e| format!("{e}"))) {
            t.check("review: endobj after its endstream", out[base.len()..].windows(17).any(|w| w == b"endstream\nendobj\n"));
            let same = open(&out).ok().and_then(|d| d.contents(0).ok()) == doc.contents(0).ok();
            t.check("review: the stream reads as before", same);
        }
    }
    // a failed set_field leaves nothing behind
    if let Ok(doc) = open(&hand("/FT /Tx /T (name) /MaxLen 3", "", &[], "6 0 R").table("/Root 1 0 R")) {
        let mut up = Update::new(&doc);
        up.set_fonts(Rc::new(One(MINI_TTF)));
        t.check("review: longer than MaxLen fails", up.set_field("name", FieldValue::Text("abcd")).is_err());
        t.check("review: no font for the value fails", up.set_field("name", FieldValue::Text("漢字")).is_err());
        t.check("review: and the update is as it was", up.is_empty());
    }
    // /MaxLen and /V a parent gives
    let parent = hand(
        "",
        "",
        &[
            (6, String::from("<< /FT /Tx /T (p) /MaxLen 3 /V (Ada) /Kids [8 0 R] >>")),
            (8, String::from("<< /T (k) /Parent 6 0 R /Type /Annot /Subtype /Widget /Rect [10 40 90 60] /P 3 0 R >>")),
        ],
        "8 0 R",
    )
    .table("/Root 1 0 R");
    if let Ok(doc) = open(&parent) {
        let mut up = Update::new(&doc);
        t.check("review: the parent's MaxLen counts", up.set_field("p.k", FieldValue::Text("abcd")).is_err());
    }
    if let Some(out) = t.ok("review: flattened with the parent's value", fill(&parent, |u| u.flatten(None))) {
        t.check("review: the parent's value drawn", open(&out).ok().is_some_and(|d| more(dark(&d, [12.0, 42.0, 88.0, 58.0], false), 10)));
    }
    // /I chooses between two options of one export value
    let shared = hand("/FT /Ch /T (l) /Opt [[(X) (Nord)] [(X) (Sued)]] /V (X) /I [1] /DA (/Helv 10 Tf 0 g) /Rect [10 40 90 70]", "", &[], "6 0 R").table("/Root 1 0 R");
    if let Some(out) = t.ok("review: a list of shared exports flattened", fill(&shared, |u| u.flatten(None))) {
        if let Some(d) = t.ok("review: it opens", open(&out)) {
            // the rows from the top: Nord at 70 - 1 - 11 .. 70 - 1, Sued below it
            let hl = |y: f64| count(&d, [80.0, y, 88.0, y + 1.0], false, |p| (p[0] as i32 - 153).abs() < 8 && (p[2] as i32 - 219).abs() < 8);
            t.check("review: the second option highlighted, as /I says", more(hl(50.0), 3) && hl(62.0) == Some(0));
        }
    }
    // a widget's optional content stays when it is flattened
    let oc = hand(
        "/FT /Tx /T (n) /V (Hallo) /OC 8 0 R",
        "",
        &[(1, String::from("<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R /OCProperties << /OCGs [8 0 R] /D << /OFF [8 0 R] >> >> >>")), (8, String::from("<< /Type /OCG /Name (aus) >>"))],
        "6 0 R",
    )
    .table("/Root 1 0 R");
    if let Some(out) = t.ok("review: a hidden widget flattened", fill(&oc, |u| u.flatten(None))) {
        if let Some(d) = t.ok("review: it opens", open(&out)) {
            t.eq("review: still hidden in the page", dark(&d, [12.0, 42.0, 88.0, 58.0], false), Some(0));
            t.check("review: its content marked /OC", d.contents(0).is_ok_and(|c| c.windows(4).any(|w| w == b"/OC ")));
        }
    }
    // fields in direct arrays: removed from the inside out
    let direct = hand(
        "",
        "",
        &[
            (5, String::from("<< /Fields [6 0 R << /T (b) /Kids [<< /FT /Tx /T (x) /V (1) /Type /Annot /Subtype /Widget /Rect [10 10 40 20] >>] >> << /T (c) /Kids [<< /FT /Tx /T (y) /V (2) /Type /Annot /Subtype /Widget /Rect [50 10 90 20] >>] >>] /DR << /Font << /Helv 7 0 R >> >> /DA (/Helv 0 Tf 0 g) >>")),
            (6, String::from("<< /FT /Tx /T (a) /V (0) /Type /Annot /Subtype /Widget /Rect [10 40 90 60] /P 3 0 R >>")),
        ],
        "6 0 R",
    )
    .table("/Root 1 0 R");
    if let Some(out) = t.ok("review: direct fields flattened", fill(&direct, |u| u.flatten(Some(&["a", "b.x"])))) {
        let names: Vec<String> = open(&out).ok().map(|d| d.fields().into_iter().map(|f| f.name).collect()).unwrap_or_default();
        t.eq("review: the field not named stays", names, vec![String::from("c.y")]);
    }
    // a multiline value keeps its indent
    let ml = |v: &'static str| {
        fill(&hand("/FT /Tx /T (m) /Ff 4096 /DA (/Helv 10 Tf 0 g)", "", &[], "6 0 R").table("/Root 1 0 R"), move |u| u.set_field("m", FieldValue::Text(v)))
            .ok()
            .and_then(|o| open(&o).ok())
            .and_then(|d| d.render(0, &opts(true)).ok())
            .map(|sf| (0..sf.w as usize).find(|&x| (0..sf.h as usize).any(|y| sf.px[y * sf.stride as usize + x * 4 + 1] < 100 && y > 40 && y < 60)))
    };
    let (plain, indent) = (ml("\nZeile"), ml("\n    Zeile"));
    t.check(&format!("review: an indented line starts further right ({plain:?}, {indent:?})"), matches!((plain, indent), (Some(Some(a)), Some(Some(b))) if b > a + 5));
    // /DA names with #xx
    let named = hand("/FT /Tx /T (n) /DA (/F#31 10 Tf 0 g)", "", &[(5, String::from("<< /Fields [6 0 R] /DR << /Font << /F1 7 0 R >> >> >>"))], "6 0 R").table("/Root 1 0 R");
    if let Some(out) = t.ok("review: a /DA name with #31", fill(&named, |u| u.set_field("n", FieldValue::Text("Eins")))) {
        let font = open(&out).ok().and_then(|d| {
            let w = d.dict_of(Some(&Object::Ref(Ref { num: 6, generation: 0 })));
            let n = d.dict_of(w.get("AP")).get("N").cloned()?;
            let s = d.dict_of(Some(&n));
            d.dict_of(d.dict_of(s.get("Resources")).get("Font")).get("F1").cloned()
        });
        t.eq("review: it names the /DR font F1", font, Some(Object::Ref(Ref { num: 7, generation: 0 })));
    }
    // an appearance made while drawing starts with the page's state (not 3 Tr)
    let tr = {
        let mut m = hand("/FT /Tx /T (n) /V (Hallo)", "", &[], "6 0 R");
        m.add(4, flate("", b"3 Tr 1 0 0 rg"));
        m.table("/Root 1 0 R")
    };
    if let Some(d) = t.ok("review: a page that ends in 3 Tr", open(&tr)) {
        t.check("review: the field's text is drawn", more(dark(&d, [12.0, 42.0, 88.0, 58.0], true), 10));
    }
    // the writer: radio export values of any text, the border width, what it refuses
    let mut w = pdf::Document::new();
    let p = w.add_page(200.0, 100.0);
    let thick = FieldStyle { border_width: 4.0, ..FieldStyle::default() };
    {
        let mut c = w.canvas(p, Origin::BottomLeft);
        c.radio(10.0, 10.0, 20.0, 20.0, "r", "A B", false, &thick);
        c.radio(40.0, 10.0, 20.0, 20.0, "r", "AB", true, &thick);
        c.radio(70.0, 10.0, 20.0, 20.0, "r", "Off", false, &thick);
        c.text_field(10.0, 50.0, 100.0, 30.0, "t", &TextField { value: "x", style: thick, ..TextField::default() });
    }
    if let Some(data) = t.ok("review: radio buttons of any export value", w.write().map_err(|e| format!("{e:?}"))) {
        if let Some(d) = t.ok("review: they open", open(&data)) {
            t.eq("review: AB is on", value(&d, "r"), Some(vec![String::from("AB")]));
            t.check("review: A B is off", more(dark(&d, [43.0, 13.0, 57.0, 27.0], true), 10) && dark(&d, [13.0, 13.0, 27.0, 27.0], true) == dark(&d, [73.0, 13.0, 87.0, 27.0], true));
        }
        let off = fill(&data, |u| u.set_field("r", FieldValue::Choice(&["Off"])));
        if let Some(d) = t.ok("review: the export value Off chosen", off.and_then(|o| open(&o))) {
            t.eq("review: Off is on", value(&d, "r"), Some(vec![String::from("Off")]));
        }
        let refilled = fill(&data, |u| u.set_field("t", FieldValue::Text("neu")));
        if let Some(d) = t.ok("review: a thick field filled", refilled.and_then(|o| open(&o))) {
            // the border (grey) stays 4 points wide: 3 points inside the edge still
            t.check("review: its border width kept", more(count(&d, [11.0, 60.0, 13.0, 70.0], true, |p| p.iter().all(|&c| c < 200)), 10));
        }
    }
    let refuse = |make: &dyn Fn(&mut pdf::Canvas)| {
        let mut d = pdf::Document::new();
        let p = d.add_page(100.0, 100.0);
        make(&mut d.canvas(p, Origin::BottomLeft));
        d.write().is_err()
    };
    t.check("review: a combo box's value that is no option refused", refuse(&|c| c.combo_box(0.0, 0.0, 50.0, 10.0, "c", &["DE", "AT"], "CH", false, &FieldStyle::default())));
    t.check("review: an editable one takes it", !refuse(&|c| c.combo_box(0.0, 0.0, 50.0, 10.0, "c", &["DE", "AT"], "CH", true, &FieldStyle::default())));
    let other = {
        let mut d2 = pdf::Document::new();
        d2.add_font(SERIF.to_vec(), 0).ok()
    };
    if let Some(f) = other {
        t.check("review: a font of another document refused", refuse(&|c| c.text_field(0.0, 0.0, 50.0, 10.0, "t", &TextField { style: FieldStyle { font: FieldFont::Embedded(f), ..FieldStyle::default() }, ..TextField::default() })));
    }
    let mut wc = pdf::Document::new();
    let pc = wc.add_page(100.0, 100.0);
    wc.canvas(pc, Origin::BottomLeft).text_field(0.0, 0.0, 80.0, 20.0, "c", &TextField { max_len: Some(4), comb: true, multiline: true, ..TextField::default() });
    if let Some(d) = wc.write().ok().and_then(|b| open(&b).ok()) {
        t.check("review: no comb flag for a multiline field", d.fields().first().is_some_and(|f| f.flags & (1 << 24) == 0));
    }
    // encrypted files: the encryption dictionary is not a stream to set; strings deeper than
    // encryption reaches are refused
    let (name, data, _, user) = FIX[0];
    if let Ok(doc) = Document::open_with(data.to_vec(), &Options { password: if user { "user".into() } else { String::new() }, ..Options::default() }) {
        let enc = doc.trailer().get("Encrypt").and_then(Object::as_ref);
        let mut up = Update::new(&doc);
        if let Some(e) = enc {
            t.check(&format!("review: {name}: set_stream of /Encrypt refused"), up.set_stream(e, Dict::new(), b"x").is_err());
        }
        let mut o = Object::String(b"geheim".to_vec());
        for _ in 0..101 {
            o = Object::Array(vec![o]);
        }
        t.check(&format!("review: {name}: a string 101 arrays deep refused"), up.add(o).is_err());
        let mut o = Object::String(b"geheim".to_vec());
        for _ in 0..100 {
            o = Object::Array(vec![o]);
        }
        let saved = up.add(o).and_then(|_| up.save());
        t.check(&format!("review: {name}: 100 deep encrypted"), saved.is_ok_and(|b| !b[data.len()..].windows(6).any(|w| w == b"geheim")));
    }
}

// ---------------------------------------------------------------------- the writer

fn writer(t: &mut T) {
    let Some(data) = t.ok("writer: the form", writer_form(Some(SERIF))) else { return };
    let Some(doc) = t.ok("writer: opens", open(&data)) else { return };
    let fields = doc.fields();
    let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
    t.eq("writer: the fields", names, vec!["person.name", "person.city", "code", "agree", "news", "size", "land", "town", "colours", "ok", "sig", "note", "uni"]);
    let kind = |n: &str| fields.iter().find(|f| f.name == n).map(|f| f.kind);
    for (n, k) in [("person.name", FieldKind::Text), ("agree", FieldKind::CheckBox), ("size", FieldKind::Radio), ("land", FieldKind::ComboBox), ("colours", FieldKind::ListBox), ("ok", FieldKind::PushButton), ("sig", FieldKind::Signature)] {
        t.eq(&format!("writer: {n} is a {k:?}"), kind(n), Some(k));
    }
    t.eq("writer: a text field's value", value(&doc, "person.name"), Some(vec![String::from("Jakob")]));
    t.eq("writer: a check box on", value(&doc, "agree"), Some(vec![String::from("Yes")]));
    t.eq("writer: a check box off", value(&doc, "news"), Some(vec![String::from("Off")]));
    t.eq("writer: a radio group", value(&doc, "size"), Some(vec![String::from("M")]));
    t.eq("writer: a combo box", value(&doc, "land"), Some(vec![String::from("AT")]));
    t.eq("writer: an editable combo box's own text", value(&doc, "town"), Some(vec![String::from("Linz")]));
    t.eq("writer: a list box of two", value(&doc, "colours"), Some(vec![String::from("green"), String::from("blue")]));
    t.eq("writer: the options", fields.iter().find(|f| f.name == "land").map(|f| f.options.clone()), Some(vec![String::from("DE"), String::from("AT"), String::from("CH")]));
    t.check("writer: a radio group of two widgets", fields.iter().find(|f| f.name == "size").is_some_and(|f| f.widgets.len() == 2 && f.widgets.iter().all(|w| w.0 == Some(0))));
    t.check("writer: the comb field's flags (MaxLen in Ff 25)", fields.iter().find(|f| f.name == "code").is_some_and(|f| f.flags & (1 << 24) != 0));
    // drawn: text, marks, the highlight of a list
    t.check("writer: the name is drawn", more(dark(&doc, [12.0, 172.0, 128.0, 188.0], true), 20));
    t.eq("writer: the empty field is empty", dark(&doc, [13.0, 148.0, 127.0, 162.0], true), Some(0));
    t.check("writer: the check mark", more(dark(&doc, [143.0, 173.0, 157.0, 187.0], true), 10));
    t.eq("writer: no mark when off", dark(&doc, [173.0, 173.0, 187.0, 187.0], true), Some(0));
    t.check("writer: the radio button M is on", more(dark(&doc, [173.0, 148.0, 187.0, 162.0], true), 10));
    t.eq("writer: the radio button S is off", dark(&doc, [143.0, 148.0, 157.0, 162.0], true), Some(0));
    let hl = pixel(&doc, 125.0, 93.0);
    t.check(&format!("writer: a chosen option highlighted ({hl:?})"), (hl[0] as i32 - 153).abs() < 8 && (hl[2] as i32 - 219).abs() < 8);
    let plain = pixel(&doc, 125.0, 106.0);
    t.eq("writer: the other option not", plain, [255, 255, 255]);
    t.check("writer: the embedded font's text", more(dark(&doc, [12.0, 10.0, 188.0, 28.0], true), 20));
    t.eq("writer: without annotations nothing", dark(&doc, [12.0, 172.0, 128.0, 188.0], false), Some(0));
    // the embedded font is whole: no subset tag
    t.check("writer: the field's font is embedded in full", data.windows(22).any(|w| w == b"/BaseFont /DejaVuSerif") && !data.windows(12).any(|w| w == b"+DejaVuSerif"));
    t.check("writer: the same form gives the same bytes", writer_form(Some(SERIF)).is_ok_and(|b| b == data));
    // what write() refuses
    let refuse = |make: &dyn Fn(&mut pdf::Canvas)| {
        let mut d = pdf::Document::new();
        let p = d.add_page(100.0, 100.0);
        make(&mut d.canvas(p, Origin::BottomLeft));
        d.write().is_err()
    };
    t.check("writer: two fields of one name refused", refuse(&|c| {
        c.text_field(0.0, 0.0, 10.0, 10.0, "a", &TextField::default());
        c.check_box(0.0, 20.0, 10.0, 10.0, "a", false, &FieldStyle::default());
    }));
    t.check("writer: a field that is a parent too refused", refuse(&|c| {
        c.text_field(0.0, 0.0, 10.0, 10.0, "a", &TextField::default());
        c.text_field(0.0, 20.0, 10.0, 10.0, "a.b", &TextField::default());
    }));
    t.check("writer: Helvetica outside WinAnsi refused", refuse(&|c| c.text_field(0.0, 0.0, 50.0, 10.0, "a", &TextField { value: "漢字", ..TextField::default() })));
}

// ---------------------------------------------------------------------- filling in

fn filling(t: &mut T) {
    let Some(data) = t.ok("fill: the writer's form", writer_form(None)) else { return };
    let out = fill(&data, |u| {
        u.set_field("person.city", FieldValue::Text("Berlin"))?;
        u.set_field("news", FieldValue::Check(true))?;
        u.set_field("agree", FieldValue::Check(false))?;
        u.set_field("size", FieldValue::Choice(&["S"]))?;
        u.set_field("land", FieldValue::Choice(&["CH"]))?;
        u.set_field("town", FieldValue::Text("Salzburg"))?;
        u.set_field("colours", FieldValue::Choice(&["red", "blue"]))?;
        u.set_field("note", FieldValue::Text("eins zwei drei vier fünf sechs sieben acht neun zehn elf zwölf\nund eine neue Zeile"))
    });
    let Some(out) = t.ok("fill: the update", out) else { return };
    t.check("fill: the file before is a prefix", out.starts_with(&data));
    let Some(doc) = t.ok("fill: opens", open(&out)) else { return };
    t.check("fill: not repaired", !doc.was_repaired());
    t.eq("fill: /Prev is the file's section", doc.trailer().int("Prev").map(|p| p as usize), startxref(&data));
    for (n, v) in [("person.city", vec!["Berlin"]), ("news", vec!["Yes"]), ("agree", vec!["Off"]), ("size", vec!["S"]), ("land", vec!["CH"]), ("town", vec!["Salzburg"]), ("colours", vec!["red", "blue"]), ("person.name", vec!["Jakob"])] {
        t.eq(&format!("fill: {n}"), value(&doc, n), Some(v.into_iter().map(String::from).collect()));
    }
    t.check("fill: the city drawn", more(dark(&doc, [12.0, 147.0, 128.0, 163.0], true), 20));
    t.check("fill: news checked", more(dark(&doc, [173.0, 173.0, 187.0, 187.0], true), 10));
    t.eq("fill: agree unchecked", dark(&doc, [143.0, 173.0, 157.0, 187.0], true), Some(0));
    t.check("fill: S on", more(dark(&doc, [143.0, 148.0, 157.0, 162.0], true), 10));
    t.eq("fill: M off", dark(&doc, [173.0, 148.0, 187.0, 162.0], true), Some(0));
    t.check("fill: two lines of the multiline field", more(dark(&doc, [12.0, 46.0, 188.0, 54.0], true), 10) && more(dark(&doc, [12.0, 37.0, 188.0, 45.0], true), 10));
    let hl = pixel(&doc, 125.0, 106.0);
    t.check(&format!("fill: red highlighted ({hl:?})"), (hl[0] as i32 - 153).abs() < 8);
    t.eq("fill: green no longer", pixel(&doc, 125.0, 93.0), [255, 255, 255]);
    // the second update goes over the first
    let Some(again) = t.ok("fill: a second update", fill(&out, |u| u.set_field("person.city", FieldValue::Text("Hamburg")))) else { return };
    t.check("fill: the first update is a prefix", again.starts_with(&out));
    if let Some(d2) = t.ok("fill: opens again", open(&again)) {
        t.eq("fill: the second value", value(&d2, "person.city"), Some(vec![String::from("Hamburg")]));
        t.eq("fill: the first update's values stay", value(&d2, "land"), Some(vec![String::from("CH")]));
        t.eq("fill: its /Prev", d2.trailer().int("Prev").map(|p| p as usize), startxref(&out));
    }
    // what it refuses
    let err = |f: &dyn Fn(&mut Update) -> Result<(), pdf::read::Error>| {
        let doc = Document::open(data.clone()).ok();
        doc.map(|d| {
            let mut u = Update::new(&d);
            f(&mut u).is_err()
        })
    };
    t.eq("fill: no such field", err(&|u| u.set_field("nope", FieldValue::Text("x"))), Some(true));
    t.eq("fill: text for a check box", err(&|u| u.set_field("agree", FieldValue::Text("x"))), Some(true));
    t.eq("fill: a value the combo box lacks", err(&|u| u.set_field("land", FieldValue::Choice(&["FR"]))), Some(true));
    t.eq("fill: two values without MultiSelect", err(&|u| u.set_field("land", FieldValue::Choice(&["DE", "AT"]))), Some(true));
    t.eq("fill: an editable combo box takes its own", err(&|u| u.set_field("town", FieldValue::Choice(&["Innsbruck"]))), Some(false));
    t.eq("fill: longer than MaxLen", err(&|u| u.set_field("code", FieldValue::Text("ABCDE"))), Some(true));
    t.eq("fill: up to MaxLen", err(&|u| u.set_field("code", FieldValue::Text("ABCD"))), Some(false));
    t.eq("fill: a signature field", err(&|u| u.set_field("sig", FieldValue::Text("x"))), Some(true));
    t.eq("fill: a push button", err(&|u| u.set_field("ok", FieldValue::Check(true))), Some(true));
    t.eq("fill: a radio button no button has", err(&|u| u.set_field("size", FieldValue::Choice(&["XL"]))), Some(true));
    t.eq("fill: a radio group with NoToggleToOff off", err(&|u| u.set_field("size", FieldValue::Check(false))), Some(true));
    // nothing changed: the same bytes
    if let Some(doc) = t.ok("fill: the form opens", open(&data)) {
        t.check("fill: no change, the same file", Update::new(&doc).save().is_ok_and(|b| b == data));
    }
    // a value outside Helvetica: the fallback font, embedded as a subset in the appearance
    let cyr = fill(&data, |u| u.set_field("person.city", FieldValue::Text("Москва")));
    if let Some(cyr) = t.ok("fill: Cyrillic", cyr) {
        if let Some(d) = t.ok("fill: Cyrillic opens", open(&cyr)) {
            t.eq("fill: the Cyrillic value", value(&d, "person.city"), Some(vec![String::from("Москва")]));
            t.check("fill: the Cyrillic drawn", more(dark(&d, [12.0, 147.0, 128.0, 163.0], true), 20));
            t.check("fill: a subset of the fallback font", cyr[data.len()..].windows(12).any(|w| w == b"+DejaVuSerif"));
        }
    }
    let none = Document::open(data.clone()).ok().map(|d| {
        let mut u = Update::new(&d);
        u.set_fonts(Rc::new(One(MINI_TTF)));
        u.set_field("person.city", FieldValue::Text("漢字")).is_err()
    });
    t.eq("fill: no font for the characters", none, Some(true));
}

// ---------------------------------------------------------------------- kinds of files

fn files(t: &mut T) {
    let base = hand("/FT /Tx /T (name) /V (alt)", "/XFA 8 0 R", &[(8, ascii(stream("", b"<xdp/>")))], "6 0 R");
    let cases: [(&str, Vec<u8>); 3] = [("table", base.table("/Root 1 0 R")), ("xref stream", base.xref_stream("/Root 1 0 R", false)), ("object stream", base.xref_stream("/Root 1 0 R", true))];
    for (name, data) in cases {
        let Some(out) = t.ok(&format!("{name}: filled"), fill(&data, |u| u.set_field("name", FieldValue::Text("neu")))) else { continue };
        let Some(doc) = t.ok(&format!("{name}: opens"), open(&out)) else { continue };
        t.eq(&format!("{name}: the value"), value(&doc, "name"), Some(vec![String::from("neu")]));
        let tail = &out[data.len()..];
        let stream_section = tail.windows(10).any(|w| w == b"/Type/XRef") || tail.windows(11).any(|w| w == b"/Type /XRef");
        t.eq(&format!("{name}: the section is of the file's kind"), stream_section, name != "table");
        t.check(&format!("{name}: drawn"), more(dark(&doc, [12.0, 42.0, 88.0, 58.0], true), 10));
        let form = doc.dict_of(doc.catalog().get("AcroForm"));
        t.check(&format!("{name}: /XFA dropped"), !form.contains("XFA") && form.contains("Fields"));
    }
    // a repaired file: the update lists every object, the file is whole again
    let mut data = base.table("/Root 1 0 R");
    let p = data.windows(9).rposition(|w| w == b"startxref").unwrap_or(0);
    data.truncate(p);
    data.extend_from_slice(b"startxref\n9\n%%EOF\n");
    if let Some(doc) = t.ok("repaired: opens", open(&data)) {
        t.check("repaired: it was", doc.was_repaired());
    }
    if let Some(out) = t.ok("repaired: filled", fill(&data, |u| u.set_field("name", FieldValue::Text("heil")))) {
        if let Some(doc) = t.ok("repaired: opens after", open(&out)) {
            t.check("repaired: whole again", !doc.was_repaired());
            t.eq("repaired: the value", value(&doc, "name"), Some(vec![String::from("heil")]));
            t.eq("repaired: no /Prev", doc.trailer().get("Prev").cloned(), None);
        }
    }
    // a parent with an inherited /FT and /DA, its kid field, a widget of its own
    let kids = hand("", "", &[(6, String::from("<< /FT /Tx /T (a) /DA (/Helv 10 Tf 1 0 0 rg) /Kids [8 0 R] >>")), (8, String::from("<< /T (b) /Parent 6 0 R /Kids [9 0 R] >>")), (9, String::from("<< /Type /Annot /Subtype /Widget /Parent 8 0 R /Rect [10 40 90 60] /P 3 0 R >>"))], "9 0 R");
    if let Some(out) = t.ok("kids: filled", fill(&kids.table("/Root 1 0 R"), |u| u.set_field("a.b", FieldValue::Text("Kind")))) {
        if let Some(doc) = t.ok("kids: opens", open(&out)) {
            t.eq("kids: the value", value(&doc, "a.b"), Some(vec![String::from("Kind")]));
            let px = count(&doc, [12.0, 42.0, 88.0, 58.0], true, |p| p[0] > 200 && p[1] < 80 && p[2] < 80);
            t.check(&format!("kids: red from the parent's /DA ({px:?})"), more(px, 10));
        }
    }
    // a field that is not an indirect object: changed inside the AcroForm
    let direct = hand("", "", &[(5, String::from("<< /Fields [<< /FT /Tx /T (d) /Kids [6 0 R] >>] /DR << /Font << /Helv 7 0 R >> >> /DA (/Helv 0 Tf 0 g) >>")), (6, String::from("<< /Type /Annot /Subtype /Widget /Rect [10 40 90 60] /P 3 0 R >>"))], "6 0 R");
    if let Some(out) = t.ok("direct: filled", fill(&direct.table("/Root 1 0 R"), |u| u.set_field("d", FieldValue::Text("direkt")))) {
        if let Some(doc) = t.ok("direct: opens", open(&out)) {
            t.eq("direct: the value", value(&doc, "d"), Some(vec![String::from("direkt")]));
            t.check("direct: drawn", more(dark(&doc, [12.0, 42.0, 88.0, 58.0], true), 10));
        }
    }
    // a "signed" file: its bytes and its signature stay
    let signed = hand(
        "/FT /Tx /T (name)",
        "",
        &[
            (5, String::from("<< /Fields [6 0 R 8 0 R] /DR << /Font << /Helv 7 0 R >> >> /DA (/Helv 0 Tf 0 g) /SigFlags 3 >>")),
            (8, String::from("<< /FT /Sig /T (s) /V 9 0 R /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /P 3 0 R >>")),
            (9, String::from("<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /ByteRange [0 10 20 30] /Contents <0102> >>")),
        ],
        "6 0 R 8 0 R",
    );
    let s = signed.table("/Root 1 0 R");
    let sig = |d: &Document| d.fields().into_iter().find(|f| f.name == "s").and_then(|f| f.signature).map(|g| (g.byte_range, g.contents));
    let before = open(&s).ok().and_then(|d| sig(&d));
    if let Some(out) = t.ok("signed: filled", fill(&s, |u| u.set_field("name", FieldValue::Text("nach")))) {
        t.check("signed: the signed bytes stay", out.starts_with(&s));
        if let Some(doc) = t.ok("signed: opens", open(&out)) {
            t.check("signed: the signature as it was", before.is_some() && sig(&doc) == before);
            t.eq("signed: the other field filled", value(&doc, "name"), Some(vec![String::from("nach")]));
        }
    }
}

trait DictOf {
    fn dict_of(&self, o: Option<&Object>) -> Dict;
}

impl DictOf for Document {
    fn dict_of(&self, o: Option<&Object>) -> Dict {
        match o.map(|o| self.resolve(o)) {
            Some(Object::Dict(d)) => d,
            Some(Object::Stream(s)) => s.dict,
            _ => Dict::new(),
        }
    }
}

// ---------------------------------------------------------------------- encrypted files

fn encrypted(t: &mut T) {
    for &(name, data, _, user) in FIX {
        let pw = if user { "user" } else { "" };
        let with = |b: &[u8]| Document::open_with(b.to_vec(), &Options { password: pw.into(), ..Options::default() }).map_err(|e| format!("{e}"));
        let Some(doc) = t.ok(&format!("{name}: opens"), with(data)) else { continue };
        // a form added with the general calls: a font, a field, the AcroForm, a /Lang
        let made = (|| -> Result<Vec<u8>, pdf::read::Error> {
            let root = doc.trailer().get("Root").and_then(Object::as_ref).ok_or(pdf::read::Error::Damaged("root"))?;
            let page = doc.pages()[0].obj.ok_or(pdf::read::Error::Damaged("page"))?;
            let mut up = Update::new(&doc);
            let mut font = Dict::new();
            font.insert("Type", Object::name("Font"));
            font.insert("Subtype", Object::name("Type1"));
            font.insert("BaseFont", Object::name("Helvetica"));
            font.insert("Encoding", Object::name("WinAnsiEncoding"));
            let fref = up.add(Object::Dict(font))?;
            let mut w = Dict::new();
            w.insert("Type", Object::name("Annot"));
            w.insert("Subtype", Object::name("Widget"));
            w.insert("FT", Object::name("Tx"));
            w.insert("T", Object::String(b"enc".to_vec()));
            w.insert("Rect", Object::Array(vec![Object::Int(20), Object::Int(20), Object::Int(200), Object::Int(60)]));
            w.insert("P", Object::Ref(page));
            w.insert("DA", Object::String(b"/Helv 0 Tf 0 g".to_vec()));
            let wref = up.add(Object::Dict(w))?;
            let mut fonts = Dict::new();
            fonts.insert("Helv", Object::Ref(fref));
            let mut dr = Dict::new();
            dr.insert("Font", Object::Dict(fonts));
            let mut acro = Dict::new();
            acro.insert("Fields", Object::Array(vec![Object::Ref(wref)]));
            acro.insert("DR", Object::Dict(dr));
            let aref = up.add(Object::Dict(acro))?;
            let mut cat = match up.get(root) {
                Object::Dict(d) => d,
                _ => Dict::new(),
            };
            cat.insert("AcroForm", Object::Ref(aref));
            cat.insert("Lang", Object::String(b"de-AT".to_vec()));
            up.set(root, Object::Dict(cat))?;
            let mut pd = match up.get(page) {
                Object::Dict(d) => d,
                _ => Dict::new(),
            };
            let mut annots = match pd.get("Annots").map(|o| up.resolve(o)) {
                Some(Object::Array(a)) => a,
                _ => Vec::new(),
            };
            annots.push(Object::Ref(wref));
            pd.insert("Annots", Object::Array(annots));
            up.set(page, Object::Dict(pd))?;
            up.save()
        })();
        let Some(made) = t.ok(&format!("{name}: a form added"), made.map_err(|e| format!("{e}"))) else { continue };
        let Some(d1) = t.ok(&format!("{name}: opens with the form"), with(&made)) else { continue };
        t.check(&format!("{name}: still encrypted"), d1.is_encrypted());
        t.eq(&format!("{name}: /Lang written encrypted"), d1.language(), Some(String::from("de-AT")));
        t.eq(&format!("{name}: the field"), d1.fields().into_iter().map(|f| f.name).collect::<Vec<_>>(), vec![String::from("enc")]);
        let filled = (|| -> Result<Vec<u8>, pdf::read::Error> {
            let mut up = Update::new(&d1);
            up.set_field("enc", FieldValue::Text("geheim ÄÖÜ"))?;
            up.save()
        })();
        let Some(filled) = t.ok(&format!("{name}: filled"), filled.map_err(|e| format!("{e}"))) else { continue };
        if let Some(d2) = t.ok(&format!("{name}: opens filled"), with(&filled)) {
            t.eq(&format!("{name}: the value"), value(&d2, "enc"), Some(vec![String::from("geheim ÄÖÜ")]));
            let (w, h) = d2.pages()[0].size();
            t.check(&format!("{name}: the appearance decrypts and draws"), w > 60.0 && h > 60.0 && more(dark(&d2, [22.0, 22.0, 198.0, 58.0], true), 20));
            t.check(&format!("{name}: the strings are not in the clear"), !filled[made.len()..].windows(6).any(|w| w == b"geheim"));
        }
    }
}

// ---------------------------------------------------------------------- flattening

fn flattening(t: &mut T) {
    let Some(data) = t.ok("flatten: the writer's form", writer_form(None)) else { return };
    let Some(doc) = t.ok("flatten: opens", open(&data)) else { return };
    let before = dark(&doc, [0.0, 0.0, 200.0, 200.0], true);
    let Some(out) = t.ok("flatten: all", fill(&data, |u| u.flatten(None))) else { return };
    let Some(flat) = t.ok("flatten: opens after", open(&out)) else { return };
    let names: Vec<String> = flat.fields().into_iter().map(|f| f.name).collect();
    t.eq("flatten: only the signature field stays", names, vec![String::from("sig")]);
    let widgets = flat.annotations(0).map(|a| a.iter().filter(|x| x.subtype == "Widget").count()).unwrap_or(99);
    t.eq("flatten: one widget left on the page", widgets, 1);
    let after = dark(&flat, [0.0, 0.0, 200.0, 200.0], false);
    let alike = match (before, after) {
        (Some(b), Some(a)) => a + a / 20 >= b && a <= b + b / 20,
        _ => false,
    };
    t.check(&format!("flatten: the page shows the fields without annotations ({before:?} -> {after:?})"), alike);
    t.check("flatten: the name in the content", more(dark(&flat, [12.0, 172.0, 128.0, 188.0], false), 20));
    // some of them, by a parent's name
    if let Some(out) = t.ok("flatten: some", fill(&data, |u| u.flatten(Some(&["person", "agree"])))) {
        if let Some(d) = t.ok("flatten: some opens", open(&out)) {
            let names: Vec<String> = d.fields().into_iter().map(|f| f.name).collect();
            t.check("flatten: the others stay", !names.iter().any(|n| n.starts_with("person") || n == "agree") && names.iter().any(|n| n == "news") && names.len() == 9);
            t.check("flatten: person.name in the content", more(dark(&d, [12.0, 172.0, 128.0, 188.0], false), 20));
        }
    }
    // a form of only text fields loses its AcroForm; inherited resources stay
    let m = {
        let mut m = Mk::new();
        m.add(1, "<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>")
            .add(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 /Resources << /XObject << /B 8 0 R >> >> >>")
            .add(3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Annots [6 0 R] >>")
            .add(4, flate("", b"1 0 0 1 50 0 cm /B Do"))
            .add(5, "<< /Fields [6 0 R] /DA (/Helv 0 Tf 0 g) >>")
            .add(6, "<< /FT /Tx /T (x) /V (Text) /Type /Annot /Subtype /Widget /Rect [10 40 40 60] /P 3 0 R >>")
            .add(8, stream("/Type /XObject /Subtype /Form /BBox [0 0 10 10]", b"0 0 0 rg 0 0 10 10 re f"));
        m.table("/Root 1 0 R")
    };
    if let Some(out) = t.ok("flatten: text only", fill(&m, |u| u.flatten(None))) {
        if let Some(d) = t.ok("flatten: text only opens", open(&out)) {
            t.check("flatten: no AcroForm left", !d.catalog().contains("AcroForm") && d.fields().is_empty());
            t.check("flatten: the inherited XObject still drawn", more(dark(&d, [51.0, 1.0, 59.0, 9.0], false), 40));
            t.check("flatten: the field's text drawn", more(dark(&d, [11.0, 41.0, 39.0, 59.0], false), 10));
        }
    }
}

// ---------------------------------------------------------------------- drawing without appearances

fn appearances(t: &mut T) {
    // no /AP: drawn from /V, as Poppler does
    let m = hand("/FT /Tx /T (n) /V (Hallo)", "", &[], "6 0 R");
    if let Some(doc) = t.ok("the form opens", open(&m.table("/Root 1 0 R"))) {
        t.check("no AP: the value drawn", more(dark(&doc, [12.0, 42.0, 88.0, 58.0], true), 10));
    }
    // NeedAppearances: an empty appearance gives way to the value
    let m = hand("/FT /Tx /T (n) /V (Hallo) /AP << /N 8 0 R >>", "/NeedAppearances true", &[(8, ascii(stream("/Type /XObject /Subtype /Form /BBox [0 0 80 20]", b"")))], "6 0 R");
    if let Some(doc) = t.ok("the form opens", open(&m.table("/Root 1 0 R"))) {
        t.check("NeedAppearances: the value drawn", more(dark(&doc, [12.0, 42.0, 88.0, 58.0], true), 10));
    }
    let m = hand("/FT /Tx /T (n) /V (Hallo) /AP << /N 8 0 R >>", "", &[(8, ascii(stream("/Type /XObject /Subtype /Form /BBox [0 0 80 20]", b"")))], "6 0 R");
    if let Some(doc) = t.ok("the form opens", open(&m.table("/Root 1 0 R"))) {
        t.eq("without NeedAppearances: the appearance as it is", dark(&doc, [12.0, 42.0, 88.0, 58.0], true), Some(0));
    }
    // filled under NeedAppearances: the other fields get their appearances, the flag goes
    let m = hand(
        "/FT /Tx /T (n) /V (Hallo)",
        "",
        &[
            (5, String::from("<< /Fields [6 0 R 8 0 R] /DR << /Font << /Helv 7 0 R >> >> /DA (/Helv 0 Tf 0 g) /NeedAppearances true >>")),
            (8, String::from("<< /FT /Tx /T (m) /V (Welt) /Type /Annot /Subtype /Widget /Rect [10 10 90 30] /P 3 0 R >>")),
        ],
        "6 0 R 8 0 R",
    );
    if let Some(out) = t.ok("NeedAppearances: filled", fill(&m.table("/Root 1 0 R"), |u| u.set_field("n", FieldValue::Text("Привет")))) {
        if let Some(doc) = t.ok("NeedAppearances: opens", open(&out)) {
            t.check("NeedAppearances: the flag is gone", !doc.dict_of(doc.catalog().get("AcroForm")).contains("NeedAppearances"));
            t.check("NeedAppearances: the fallback font's text drawn", more(dark(&doc, [12.0, 42.0, 88.0, 58.0], true), 20));
            let other = doc.dict_of(Some(&Object::Ref(Ref { num: 8, generation: 0 })));
            let n = doc.dict_of(other.get("AP")).get("N").cloned();
            t.check("NeedAppearances: the other field's appearance is in the file", n.is_some_and(|n| matches!(doc.resolve(&n), Object::Stream(_))));
            t.check("NeedAppearances: and drawn", more(dark(&doc, [12.0, 12.0, 88.0, 28.0], true), 10));
            let other = doc.fields().into_iter().find(|f| f.name == "m").map(|f| f.value);
            t.eq("NeedAppearances: the other value as it was", other, Some(vec![String::from("Welt")]));
        }
    }
    // a check box without appearances checked: it gets /Yes and both appearances (a cross for
    // /MK /CA 8)
    let m = hand("/FT /Btn /T (c) /MK << /BC [0 0 0] /CA (8) >>", "", &[], "6 0 R");
    if let Some(out) = t.ok("no AP: a check box checked", fill(&m.table("/Root 1 0 R"), |u| u.set_field("c", FieldValue::Check(true)))) {
        if let Some(doc) = t.ok("no AP: the check box opens", open(&out)) {
            t.eq("no AP: its value", value(&doc, "c"), Some(vec![String::from("Yes")]));
            t.check("no AP: the cross drawn", more(dark(&doc, [41.0, 42.0, 59.0, 58.0], true), 10));
        }
    }
    // a check box without appearances, on by /AS; a list box with /V
    let m = hand("/FT /Btn /T (c) /V /Yes /AS /Yes /MK << /BC [0 0 0] >>", "", &[], "6 0 R");
    if let Some(doc) = t.ok("the form opens", open(&m.table("/Root 1 0 R"))) {
        t.check("no AP: a check box's mark", more(dark(&doc, [35.0, 42.0, 65.0, 58.0], true), 10));
    }
    // a rotated field: the text turned with the widget
    let m = hand("/FT /Tx /T (n) /V (IIIIIIII) /MK << /R 90 >>", "", &[], "6 0 R");
    if let Some(doc) = t.ok("the form opens", open(&m.table("/Root 1 0 R"))) {
        t.check("rotated: drawn", more(dark(&doc, [10.0, 40.0, 90.0, 60.0], true), 10));
    }
    // a password field shows stars, a comb its cells
    let pw = fill(&hand("/FT /Tx /T (p) /Ff 8192", "", &[], "6 0 R").table("/Root 1 0 R"), |u| u.set_field("p", FieldValue::Text("geheim")));
    let stars = fill(&hand("/FT /Tx /T (p)", "", &[], "6 0 R").table("/Root 1 0 R"), |u| u.set_field("p", FieldValue::Text("******")));
    if let (Some(out), Some(stars)) = (t.ok("password: filled", pw), t.ok("password: six stars", stars)) {
        let (doc, reference) = (open(&out).ok(), open(&stars).ok());
        let ink = |d: &Option<Document>| d.as_ref().and_then(|d| dark(d, [12.0, 42.0, 88.0, 58.0], true));
        t.check("password: drawn as six stars are", more(ink(&doc), 5) && ink(&doc) == ink(&reference));
        t.eq("password: the value", doc.as_ref().and_then(|d| value(d, "p")), Some(vec![String::from("geheim")]));
    }
}

// ---------------------------------------------------------------------- hostile forms

fn hostile(t: &mut T) {
    // a field that is its own kid
    let m = hand("", "", &[(6, String::from("<< /FT /Tx /T (a) /Kids [6 0 R 8 0 R] >>")), (8, String::from("<< /T (b) /Parent 6 0 R /Kids [6 0 R] >>"))], "");
    let r = timed(t, "hostile: kids in a cycle", || fill(&m.table("/Root 1 0 R"), |u| u.set_field("a.b", FieldValue::Text("x"))));
    t.check("hostile: kids in a cycle end", r.is_ok() || r.is_err());
    // a chain of 200 parents
    let mut extra = Vec::new();
    for i in 0..200u32 {
        let kid = if i + 1 < 200 { format!("/Kids [{} 0 R]", 11 + i) } else { String::from("/FT /Tx /Type /Annot /Subtype /Widget /Rect [0 0 50 20]") };
        extra.push((10 + i, format!("<< /T (p{i}) {kid} >>")));
    }
    extra.push((5, String::from("<< /Fields [10 0 R] >>")));
    let deep = hand("", "", &extra, "");
    let r = timed(t, "hostile: 200 parents", || fill(&deep.table("/Root 1 0 R"), |u| u.set_field("p0.p1", FieldValue::Text("x"))));
    t.check("hostile: 200 parents give an error", r.is_err());
    // a /DA of a megabyte, a value of a megabyte
    let big_da = format!("/FT /Tx /T (n) /DA ({})", "1 0 0 rg ".repeat(120_000));
    let r = timed(t, "hostile: a huge /DA", || fill(&hand(&big_da, "", &[], "6 0 R").table("/Root 1 0 R"), |u| u.set_field("n", FieldValue::Text("x"))));
    t.check("hostile: a huge /DA filled", r.is_ok());
    let big = "Wort ".repeat(200_000);
    let r = timed(t, "hostile: a value of a megabyte", || fill(&hand("/FT /Tx /T (n) /Ff 4096", "", &[], "6 0 R").table("/Root 1 0 R"), |u| u.set_field("n", FieldValue::Text(&big))));
    t.check("hostile: a value of a megabyte filled", r.is_ok());
    // MaxLen 2^31 with a comb, a rectangle of huge numbers
    let r = timed(t, "hostile: MaxLen 2^31", || fill(&hand("/FT /Tx /T (n) /Ff 16777216 /MaxLen 2147483647", "", &[], "6 0 R").table("/Root 1 0 R"), |u| u.set_field("n", FieldValue::Text("abc"))));
    t.check("hostile: MaxLen 2^31 filled", r.is_ok());
    let r = timed(t, "hostile: a rectangle of 1e300", || fill(&hand("/FT /Tx /T (n) /Rect [0 0 1e300 -1e300]", "", &[], "6 0 R").table("/Root 1 0 R"), |u| u.set_field("n", FieldValue::Text("abc"))));
    t.check("hostile: a rectangle of 1e300 filled", r.is_ok());
    // 100 000 direct widgets of one field
    let mut kids = String::with_capacity(100_000 * 60);
    for i in 0..100_000 {
        kids.push_str(&format!("<</Type/Annot/Subtype/Widget/Rect[{} 0 {} 5]>>", i % 90, i % 90 + 5));
    }
    let many = hand("", "", &[(6, format!("<< /FT /Tx /T (m) /Kids [{kids}] >>"))], "");
    let r = timed(t, "hostile: 100 000 widgets", || fill(&many.table("/Root 1 0 R"), |u| u.set_field("m", FieldValue::Text("x"))));
    t.check("hostile: 100 000 widgets filled", r.is_ok());
    // the writer's form cut at every 997th byte, filled and flattened: no panic
    if let Some(data) = t.ok("hostile: the writer's form", writer_form(None)) {
        let mut n = 0;
        for cut in (100..data.len()).step_by(997) {
            let d = &data[..cut];
            let _ = fill(d, |u| {
                let _ = u.set_field("person.city", FieldValue::Text("x"));
                u.flatten(None)
            });
            n += 1;
        }
        t.check(&format!("hostile: {n} cut files filled without a panic"), n > 5);
    }
}

// ---------------------------------------------------------------------- --form, --fill

/// --form FILE: the writer's form (every kind of field, one in DejaVu Serif)
pub fn form_cli(path: &str) -> i32 {
    match writer_form(Some(SERIF)) {
        Ok(b) if plat::write_file(path, &b) => {
            plat::write_stdout(format!("pdftest: {} bytes -> {path}\n", b.len()).as_bytes());
            0
        }
        Ok(_) => {
            plat::write_stdout(format!("pdftest: cannot write {path}\n").as_bytes());
            1
        }
        Err(e) => {
            plat::write_stdout(format!("pdftest: the form failed: {e}\n").as_bytes());
            1
        }
    }
}

/// --fill IN --out OUT --values FILE [--password PW]
pub fn fill_cli(path: &str) -> i32 {
    let fail = |m: String| {
        plat::write_stdout(format!("pdftest: {m}\n").as_bytes());
        1
    };
    let Some(data) = plat::read_file(path) else { return fail(format!("cannot read {path}")) };
    let Some(out) = plat::arg_value("--out") else { return fail(String::from("--out is missing")) };
    let Some(vpath) = plat::arg_value("--values") else { return fail(String::from("--values is missing")) };
    let Some(values) = plat::read_file(&vpath) else { return fail(format!("cannot read {vpath}")) };
    let Ok(text) = String::from_utf8(values) else { return fail(format!("{vpath} is not UTF-8")) };
    let pw = plat::arg_value("--password").unwrap_or_default();
    let doc = match Document::open_with(data, &Options { password: pw, ..Options::default() }) {
        Ok(d) => d,
        Err(e) => return fail(format!("{e}")),
    };
    let mut up = Update::new(&doc);
    for (no, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.splitn(3, '\t').collect();
        let r = match parts.as_slice() {
            ["T", name, v] => up.set_field(name, FieldValue::Text(&v.replace("\\n", "\n"))),
            ["C", name, "1"] => up.set_field(name, FieldValue::Check(true)),
            ["C", name, "0"] => up.set_field(name, FieldValue::Check(false)),
            ["L", name, v] => {
                let list: Vec<&str> = if v.is_empty() { Vec::new() } else { v.split('\u{1F}').collect() };
                up.set_field(name, FieldValue::Choice(&list))
            }
            ["L", name] => up.set_field(name, FieldValue::Choice(&[])),
            ["F"] | ["F", ""] => up.flatten(None),
            ["F", names] => {
                let list: Vec<&str> = names.split('\u{1F}').collect();
                up.flatten(Some(&list))
            }
            ["G", lang] => {
                up.set_lang(lang);
                Ok(())
            }
            _ => return fail(format!("{vpath} line {}: not a change ({line})", no + 1)),
        };
        if let Err(e) = r {
            return fail(format!("{vpath} line {}: {line}: {e}", no + 1));
        }
    }
    match up.save() {
        Ok(b) if plat::write_file(&out, &b) => {
            plat::write_stdout(format!("pdftest: {} bytes -> {out}\n", b.len()).as_bytes());
            0
        }
        Ok(_) => fail(format!("cannot write {out}")),
        Err(e) => fail(format!("{e}")),
    }
}

/// an object of ASCII bytes as text (stream() of ASCII data)
fn ascii(b: Vec<u8>) -> String {
    String::from_utf8_lossy(&b).into_owned()
}

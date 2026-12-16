// header_footer -- (JD22, PR-04) the headers and footers of printed sheets: the HeaderFooter
// element of document.xml (VSDX) and of the VisioDocument element (.vdx), typed
//
//   HeaderFooter { header, footer, header_margin, footer_margin, color, font, ... }
//   HeaderFooter::parse(xml) -> Option<HeaderFooter>   the element as the model keeps it (an
//                                     item of doc.extras, the file's XML)
//   hf.to_xml() -> String             the element again: everything it did not know kept
//   read(&doc) -> Option<HeaderFooter>   the document's (None: it has none, or one that does
//                                     not parse)
//   write(tx, Some(&hf) | None)       the document's element replaced, added or removed, in the
//                                     caller's transaction (Transaction::set_doc_extras: one undo
//                                     step with the rest); unchanged values keep the element's
//                                     XML byte for byte
//   Fields { page, pages, page_name, file, extension, date_short, date_long, time }
//   expand(text, &fields) -> String   the escape codes replaced by what they stand for
//
// The element ([MS-VSDX] HeaderFooter_Type, Visio's XML reference): the attribute
// HeaderFooterColor ("#RRGGBB"), the children HeaderMargin and FooterMargin (the distance of the
// text from the paper's edge in inches, the unit it is shown in as Unit='MM'), HeaderLeft,
// HeaderCenter, HeaderRight, FooterLeft, FooterCenter, FooterRight (texts with escape codes) and
// HeaderFooterFont (a GDI LOGFONT: Height, Width, Escapement, Orientation, Weight, Italic,
// Underline, StrikeOut, CharSet, OutPrecision, ClipPrecision, Quality, PitchAndFamily,
// FaceName).  [MS-VSDX] calls it unused for its readers; desktop Visio prints it (Datei ›
// Drucken, Document.HeaderLeft ...).  The children are written in that order, every one of them,
// as Visio's .vdx files have them; unknown attributes and children stay where they were
// (attributes after the known ones, children after the known ones).
//
// The font's size: Height is lfHeight, negative for the character height in logical units of
// 96 per inch (Annahme: -13 is Visio's default Arial at 10 pt); points = -Height * 72 / 96.
// Escape codes (Visio's documentation of Document.FooterLeft): &p the page number, &P the
// number of printed pages, &n the page's name, &f the file's name, &e its extension (&f&e the
// name with it), &d the date short, &D long, &t or &T the time, && an ampersand.  Any other
// code stays as written (Annahme).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{Document, EditError, Extra, ExtraItem, Extras, Place, Transaction};

use crate::write::escape;
use crate::xml::{Event, Reader};

/// the default distance of the header and the footer from the paper's edge: a quarter inch
/// (Visio's default, as its .vdx files show)
pub const DEFAULT_MARGIN: f64 = 0.25;

/// the font of headers and footers (LOGFONT fields)
#[derive(Clone, Debug, PartialEq)]
pub struct HfFont {
    /// FaceName
    pub face: String,
    /// lfHeight: negative, the character height in 96ths of an inch
    pub height: i32,
    /// lfWeight: 400 regular, 700 bold
    pub weight: i32,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// the other attributes in file order (Width, Escapement, Orientation, CharSet ...)
    pub other: Vec<(String, String)>,
}

impl Default for HfFont {
    fn default() -> HfFont {
        let zero = |n: &str| (String::from(n), String::from("0"));
        HfFont {
            face: String::from("Arial"),
            height: -13,
            weight: 400,
            italic: false,
            underline: false,
            strike: false,
            other: ["Width", "Escapement", "Orientation", "CharSet", "OutPrecision", "ClipPrecision", "Quality", "PitchAndFamily"].iter().map(|n| zero(n)).collect(),
        }
    }
}

impl HfFont {
    /// the size in points
    pub fn points(&self) -> f64 {
        (self.height.unsigned_abs() as f64 * 72.0 / 96.0).max(1.0)
    }

    /// the size given in points
    pub fn set_points(&mut self, pt: f64) {
        let h = (pt.clamp(1.0, 400.0) * 96.0 / 72.0 + 0.5) as i32;
        self.height = -h;
    }

    /// bold (Weight 600 and more)
    pub fn bold(&self) -> bool {
        self.weight >= 600
    }
}

/// a document's headers and footers
#[derive(Clone, Debug, PartialEq)]
pub struct HeaderFooter {
    /// left, centre, right
    pub header: [String; 3],
    pub footer: [String; 3],
    /// the distance of the header and the footer from the paper's edge (inches)
    pub header_margin: f64,
    pub footer_margin: f64,
    /// the unit the margins are shown in (their Unit attribute: "MM", "IN" ...)
    pub header_unit: Option<String>,
    pub footer_unit: Option<String>,
    /// 0xRRGGBB
    pub color: u32,
    pub font: HfFont,
    /// the element's other attributes, its other children (XML as written)
    pub attrs: Vec<(String, String)>,
    pub children: Vec<String>,
}

impl Default for HeaderFooter {
    fn default() -> HeaderFooter {
        HeaderFooter {
            header: Default::default(),
            footer: Default::default(),
            header_margin: DEFAULT_MARGIN,
            footer_margin: DEFAULT_MARGIN,
            header_unit: None,
            footer_unit: None,
            color: 0,
            font: HfFont::default(),
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }
}

// the text of a simple child just started (None: it has child elements)
fn text(r: &mut Reader, empty: bool) -> Option<String> {
    let mut s = String::new();
    if empty {
        r.next().ok()?;
        return Some(s);
    }
    loop {
        match r.next().ok()? {
            Event::Text(t) => s.push_str(&t),
            Event::End { .. } => return Some(s),
            _ => return None,
        }
    }
}

const TEXTS: [&str; 6] = ["HeaderLeft", "HeaderCenter", "HeaderRight", "FooterLeft", "FooterCenter", "FooterRight"];

fn hex(s: &str) -> Option<u32> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    u32::from_str_radix(h, 16).ok()
}

fn flag(s: &str) -> bool {
    s.trim().parse::<i64>().is_ok_and(|v| v != 0)
}

impl HeaderFooter {
    /// the element from its XML (None: not a HeaderFooter element, or broken)
    pub fn parse(xml: &str) -> Option<HeaderFooter> {
        let mut r = Reader::new(xml, 8, 64);
        let Ok(Event::Start(root)) = r.next() else { return None };
        if root.local != "HeaderFooter" {
            return None;
        }
        let mut hf = HeaderFooter::default();
        for a in &root.attrs {
            match a.local {
                "HeaderFooterColor" if a.qname == a.local => hf.color = hex(&a.value).unwrap_or(0),
                _ => hf.attrs.push((String::from(a.qname), String::from(&*a.value))),
            }
        }
        if root.empty {
            return matches!(r.next(), Ok(Event::End { .. })).then_some(hf);
        }
        loop {
            let c = match r.next().ok()? {
                Event::Start(c) => c,
                Event::Text(_) => continue,
                Event::End { .. } => break,
                Event::Eof => return None,
            };
            let known = c.qname == c.local;
            if let (true, Some(k)) = (known, TEXTS.iter().position(|n| *n == c.local)) {
                let t = text(&mut r, c.empty)?;
                if k < 3 {
                    hf.header[k] = t;
                } else {
                    hf.footer[k - 3] = t;
                }
            } else if known && (c.local == "HeaderMargin" || c.local == "FooterMargin") {
                let unit = c.attrs.iter().find(|a| a.local == "Unit").map(|a| String::from(&*a.value));
                if c.attrs.iter().any(|a| a.local != "Unit") {
                    // something more than Visio writes: kept as it is
                    hf.children.push(String::from(r.skip(&c).ok()?));
                    continue;
                }
                let v = text(&mut r, c.empty)?.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(DEFAULT_MARGIN);
                if c.local == "HeaderMargin" {
                    hf.header_margin = v;
                    hf.header_unit = unit;
                } else {
                    hf.footer_margin = v;
                    hf.footer_unit = unit;
                }
            } else if known && c.local == "HeaderFooterFont" {
                let mut f = HfFont { other: Vec::new(), ..HfFont::default() };
                for a in &c.attrs {
                    let v = &*a.value;
                    match a.local {
                        "FaceName" => f.face = String::from(v),
                        "Height" => f.height = v.trim().parse().unwrap_or(-13),
                        "Weight" => f.weight = v.trim().parse().unwrap_or(400),
                        "Italic" => f.italic = flag(v),
                        "Underline" => f.underline = flag(v),
                        "StrikeOut" => f.strike = flag(v),
                        _ => f.other.push((String::from(a.qname), String::from(v))),
                    }
                }
                hf.font = f;
                // (children inside the font are not Visio's: left out)
                if c.empty {
                    r.next().ok()?;
                } else {
                    r.skip(&c).ok()?;
                }
            } else {
                hf.children.push(String::from(r.skip(&c).ok()?));
            }
        }
        Some(hf)
    }

    /// the element as XML (Visio's order of the children, unknown items after the known ones)
    pub fn to_xml(&self) -> String {
        let mut o = String::from("<HeaderFooter");
        let attr = |o: &mut String, n: &str, v: &str| {
            o.push(' ');
            o.push_str(n);
            o.push_str("='");
            escape(o, v, true);
            o.push('\'');
        };
        attr(&mut o, "HeaderFooterColor", &format!("#{:06x}", self.color & 0xFF_FFFF));
        for (n, v) in &self.attrs {
            attr(&mut o, n, v);
        }
        o.push('>');
        for (name, v, unit) in [("HeaderMargin", self.header_margin, &self.header_unit), ("FooterMargin", self.footer_margin, &self.footer_unit)] {
            o.push('<');
            o.push_str(name);
            if let Some(u) = unit {
                attr(&mut o, "Unit", u);
            }
            o.push_str(&format!(">{v}</{name}>"));
        }
        for (k, name) in TEXTS.iter().enumerate() {
            let t = if k < 3 { &self.header[k] } else { &self.footer[k - 3] };
            o.push('<');
            o.push_str(name);
            o.push('>');
            escape(&mut o, t, false);
            o.push_str("</");
            o.push_str(name);
            o.push('>');
        }
        let f = &self.font;
        o.push_str("<HeaderFooterFont");
        attr(&mut o, "Height", &format!("{}", f.height));
        // the LOGFONT order Visio writes: Height, Width, Escapement, Orientation, Weight,
        // Italic, Underline, StrikeOut, CharSet ... PitchAndFamily, FaceName
        let other = |o: &mut String, names: &[&str]| {
            for n in names {
                if let Some((k, v)) = f.other.iter().find(|(k, _)| k == n) {
                    attr(o, k, v);
                }
            }
        };
        other(&mut o, &["Width", "Escapement", "Orientation"]);
        attr(&mut o, "Weight", &format!("{}", f.weight));
        attr(&mut o, "Italic", if f.italic { "1" } else { "0" });
        attr(&mut o, "Underline", if f.underline { "1" } else { "0" });
        attr(&mut o, "StrikeOut", if f.strike { "1" } else { "0" });
        other(&mut o, &["CharSet", "OutPrecision", "ClipPrecision", "Quality", "PitchAndFamily"]);
        attr(&mut o, "FaceName", &f.face);
        for (k, v) in &f.other {
            if !matches!(k.as_str(), "Width" | "Escapement" | "Orientation" | "CharSet" | "OutPrecision" | "ClipPrecision" | "Quality" | "PitchAndFamily") {
                attr(&mut o, k, v);
            }
        }
        o.push_str("/>");
        for c in &self.children {
            o.push_str(c);
        }
        o.push_str("</HeaderFooter>");
        o
    }

    /// whether it prints anything
    pub fn is_empty(&self) -> bool {
        self.header.iter().chain(self.footer.iter()).all(|s| s.trim().is_empty())
    }
}

// whether an item of doc.extras is a HeaderFooter element
fn is_hf(doc: &Document, e: &Extra) -> bool {
    match e.item {
        ExtraItem::Element(x) => {
            let s = doc.str(x).trim_start();
            let name = s.strip_prefix('<').unwrap_or("");
            let end = name.find(|c: char| c.is_whitespace() || c == '>' || c == '/').unwrap_or(name.len());
            let name = &name[..end];
            name == "HeaderFooter" || name.rsplit(':').next() == Some("HeaderFooter") && name.contains(':')
        }
        _ => false,
    }
}

// the element's name
fn element_name(doc: &Document, e: &Extra) -> Option<String> {
    let ExtraItem::Element(x) = e.item else { return None };
    let s = doc.str(x).trim_start().strip_prefix('<')?;
    let end = s.find(|c: char| c.is_whitespace() || c == '>' || c == '/').unwrap_or(s.len());
    Some(String::from(s[..end].rsplit(':').next().unwrap_or("")))
}

/// the document's headers and footers (None: it has none, or its element does not parse)
pub fn read(doc: &Document) -> Option<HeaderFooter> {
    let e = doc.extras.items().iter().find(|e| is_hf(doc, e))?;
    let ExtraItem::Element(x) = e.item else { return None };
    HeaderFooter::parse(doc.str(x))
}

/// the children of VisioDocument that come after HeaderFooter ([MS-VSDX] VisioDocument_Type)
const AFTER: [&str; 2] = ["PublishSettings", "Comments"];

/// the document's element replaced by `hf` (None: removed), added where Visio has it (after
/// DocumentSheet and EventList, before PublishSettings) when there is none; an element whose
/// values do not change keeps its XML
pub fn write(tx: &mut Transaction, hf: Option<&HeaderFooter>) -> Result<(), EditError> {
    let doc = tx.doc();
    let items: Vec<Extra> = doc.extras.items().to_vec();
    let at = items.iter().position(|e| is_hf(doc, e));
    if let (Some(k), Some(hf)) = (at, hf) {
        if let ExtraItem::Element(x) = items[k].item {
            if HeaderFooter::parse(doc.str(x)).as_ref() == Some(hf) {
                return Ok(());
            }
        }
    }
    if at.is_none() && hf.is_none() {
        return Ok(());
    }
    // the place of a new element: after the document's known children (DocumentSettings,
    // Colors and FaceNames when written, StyleSheets, DocumentSheet; write.rs counts them so)
    let known = 3 + (!doc.colors.is_empty() || !doc.colors_extras.is_empty()) as u32 + (!doc.faces.is_empty() || !doc.faces_extras.is_empty()) as u32;
    let names: Vec<Option<String>> = items.iter().map(|e| element_name(doc, e)).collect();
    let mut out: Vec<Extra> = Vec::with_capacity(items.len() + 1);
    let new = hf.map(|h| {
        let xml = h.to_xml();
        tx.intern(&xml)
    });
    match at {
        Some(k) => {
            for (i, e) in items.iter().enumerate() {
                if i != k {
                    out.push(*e);
                } else if let Some(x) = new {
                    out.push(Extra { place: e.place, item: ExtraItem::Element(x) });
                }
            }
        }
        None => {
            let x = new.expect("checked above");
            // before the first element that comes after it, else at the end
            let pos = names
                .iter()
                .zip(items.iter())
                .position(|(n, e)| matches!(e.place, Place::AfterChild(p) if p >= known) && n.as_deref().is_some_and(|n| AFTER.contains(&n)))
                .unwrap_or(items.len());
            out.extend_from_slice(&items[..pos]);
            out.push(Extra { place: Place::AfterChild(known), item: ExtraItem::Element(x) });
            out.extend_from_slice(&items[pos..]);
        }
    }
    let mut extras = Extras::new();
    for e in out {
        extras.push(e);
    }
    tx.set_doc_extras(extras)
}

/// what the escape codes stand for on one printed sheet
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fields {
    /// &p: the number of the printed sheet
    pub page: String,
    /// &P: how many sheets print
    pub pages: String,
    /// &n
    pub page_name: String,
    /// &f: the file's name without its extension
    pub file: String,
    /// &e: the extension with its dot (".vsdx")
    pub extension: String,
    /// &d, &D: the date short and long; &t: the time
    pub date_short: String,
    pub date_long: String,
    pub time: String,
}

/// the text with its escape codes replaced
pub fn expand(text: &str, f: &Fields) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c != '&' {
            out.push(c);
            continue;
        }
        let rep = match it.peek() {
            Some('p') => Some(&f.page),
            Some('P') => Some(&f.pages),
            Some('n') => Some(&f.page_name),
            Some('f') => Some(&f.file),
            Some('e') => Some(&f.extension),
            Some('d') => Some(&f.date_short),
            Some('D') => Some(&f.date_long),
            Some('t') | Some('T') => Some(&f.time),
            Some('&') => {
                it.next();
                out.push('&');
                continue;
            }
            _ => None,
        };
        match rep {
            Some(r) => {
                it.next();
                out.push_str(r);
            }
            None => out.push('&'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use diagram_core::DocKind;

    // the element as the .vdx sample (Visio's way of writing it) has it
    const VISIO: &str = "<HeaderFooter HeaderFooterColor='#000000'><HeaderMargin Unit='MM'>0.25</HeaderMargin><FooterMargin Unit='MM'>0.25</FooterMargin><HeaderLeft>JD16</HeaderLeft><HeaderCenter></HeaderCenter><HeaderRight>&amp;p</HeaderRight><FooterLeft></FooterLeft><FooterCenter>&amp;f</FooterCenter><FooterRight></FooterRight><HeaderFooterFont Height='-13' Width='0' Escapement='0' Orientation='0' Weight='400' Italic='0' Underline='0' StrikeOut='0' CharSet='0' OutPrecision='0' ClipPrecision='0' Quality='0' PitchAndFamily='0' FaceName='Arial'/></HeaderFooter>";

    #[test]
    fn parse_and_round_trip() {
        let hf = HeaderFooter::parse(VISIO).unwrap();
        assert_eq!(hf.header, [String::from("JD16"), String::new(), String::from("&p")]);
        assert_eq!(hf.footer[1], "&f");
        assert_eq!((hf.header_margin, hf.header_unit.as_deref()), (0.25, Some("MM")));
        assert_eq!((hf.font.face.as_str(), hf.font.height, hf.font.weight, hf.font.points()), ("Arial", -13, 400, 9.75));
        assert_eq!(hf.color, 0);
        // written again: the same bytes
        assert_eq!(hf.to_xml(), VISIO);
        assert_eq!(HeaderFooter::parse(&hf.to_xml()), Some(hf));
    }

    #[test]
    fn unknown_items_stay() {
        let xml = "<HeaderFooter HeaderFooterColor='#FF0000' Extra='1'><HeaderLeft>a &amp; b</HeaderLeft><Zusatz><x/></Zusatz><HeaderFooterFont Height='-16' Weight='700' Italic='1' FaceName='Calibri' Neu='2'/></HeaderFooter>";
        let mut hf = HeaderFooter::parse(xml).unwrap();
        assert_eq!(hf.color, 0xFF0000);
        assert_eq!(hf.header[0], "a & b");
        assert!(hf.font.bold() && hf.font.italic);
        assert_eq!(hf.font.points(), 12.0);
        assert_eq!(hf.attrs, [(String::from("Extra"), String::from("1"))]);
        assert_eq!(hf.children, [String::from("<Zusatz><x/></Zusatz>")]);
        hf.footer[2] = String::from("&P <x>");
        let out = hf.to_xml();
        assert!(out.contains("Extra='1'") && out.contains("<Zusatz><x/></Zusatz>") && out.contains("Neu='2'"));
        assert!(out.contains("<FooterRight>&amp;P &lt;x&gt;</FooterRight>"));
        let again = HeaderFooter::parse(&out).unwrap();
        assert_eq!(again, hf);
        assert_eq!(again.to_xml(), out);
        assert!(HeaderFooter::parse("<Other/>").is_none());
        assert!(HeaderFooter::parse("<HeaderFooter><HeaderLeft>").is_none());
    }

    #[test]
    fn points() {
        let mut f = HfFont::default();
        f.set_points(12.0);
        assert_eq!(f.height, -16);
        f.set_points(10.0);
        assert_eq!(f.height, -13);
        assert_eq!(f.points(), 9.75);
    }

    #[test]
    fn codes() {
        let f = Fields {
            page: String::from("2"),
            pages: String::from("5"),
            page_name: String::from("Netz"),
            file: String::from("Plan"),
            extension: String::from(".vsdx"),
            date_short: String::from("01.12.2026"),
            date_long: String::from("Dienstag, 1. Dezember 2026"),
            time: String::from("14:30"),
        };
        assert_eq!(expand("Seite &p von &P", &f), "Seite 2 von 5");
        assert_eq!(expand("&f&e – &n", &f), "Plan.vsdx – Netz");
        assert_eq!(expand("&d|&D|&t|&T", &f), "01.12.2026|Dienstag, 1. Dezember 2026|14:30|14:30");
        assert_eq!(expand("A && B &x &", &f), "A & B &x &");
    }

    #[test]
    fn write_into_the_document() {
        let mut doc = diagram_core::Document::new(DocKind::Drawing);
        // an EventList before and PublishSettings after where Visio has them
        let ev = doc.intern("<EventList><EventItem/></EventList>");
        let ps = doc.intern("<PublishSettings/>");
        doc.extras.push(Extra { place: Place::AfterChild(3), item: ExtraItem::Element(ev) });
        doc.extras.push(Extra { place: Place::AfterChild(3), item: ExtraItem::Element(ps) });
        assert_eq!(read(&doc), None);
        let mut hf = HeaderFooter::default();
        hf.header[1] = String::from("&n");
        let mut tx = doc.transaction("Kopf- und Fußzeile");
        write(&mut tx, Some(&hf)).unwrap();
        let mut change = tx.commit().unwrap();
        assert_eq!(read(&doc), Some(hf.clone()));
        let names: Vec<String> = doc.extras.items().iter().filter_map(|e| element_name(&doc, e)).collect();
        assert_eq!(names, ["EventList", "HeaderFooter", "PublishSettings"]);
        assert_eq!(doc.extras.items()[1].place, Place::AfterChild(3));
        // the same values: nothing changes
        let mut tx = doc.transaction("Kopf- und Fußzeile");
        write(&mut tx, Some(&hf)).unwrap();
        assert!(tx.commit().is_none());
        // changed in place, then undone
        hf.footer[0] = String::from("&p");
        let mut tx = doc.transaction("Kopf- und Fußzeile");
        write(&mut tx, Some(&hf)).unwrap();
        let mut second = tx.commit().unwrap();
        assert_eq!(read(&doc).map(|h| h.footer[0].clone()), Some(String::from("&p")));
        assert!(second.undo(&mut doc));
        assert_eq!(read(&doc).map(|h| h.footer[0].clone()), Some(String::new()));
        assert!(change.undo(&mut doc));
        assert_eq!(read(&doc), None);
        assert_eq!(doc.extras.items().len(), 2);
    }

    #[test]
    fn vsdx_round_trip() {
        let mut doc = crate::vsdx::new_document(DocKind::Drawing, crate::vsdx::Measure::Metric);
        let mut hf = HeaderFooter::default();
        hf.header = [String::from("Links"), String::from("&n"), String::from("&p / &P")];
        hf.footer[2] = String::from("&f&e");
        hf.header_unit = Some(String::from("MM"));
        hf.color = 0x1F4E79;
        hf.font.set_points(12.0);
        let mut tx = doc.transaction("Kopf- und Fußzeile");
        write(&mut tx, Some(&hf)).unwrap();
        tx.commit();
        let bytes = crate::vsdx::write(&doc, &crate::vsdx::WriteOptions::DEFAULT).unwrap();
        let back = crate::vsdx::read(&bytes, &crate::vsdx::Limits::VSDX).unwrap();
        assert_eq!(read(&back.doc), Some(hf));
        let again = crate::vsdx::write(&back.doc, &crate::vsdx::WriteOptions::DEFAULT).unwrap();
        assert_eq!(again, bytes);
    }
}

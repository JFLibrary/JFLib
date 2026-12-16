// parts -- (JD22 designs) one component of another design on the pages, an own colour set,
// the embellishment level (TH-05, RW-06)
//
//   Kind::{Colors, Effects, Connectors, Fonts}   a component and its index cell
//   component_id(part, kind) / component_name(part, kind)
//   splice(base, src, kind) -> Option<bytes>     theme part `base` with src's component
//   apply_part(tx, eng, kind, part, scope)       the component of theme part `part` on the pages
//   ColorSet { name, guid, colors }              an own colour set: dark, light, accent 1 .. 6,
//                                                background; ColorSet::variants(), guid_for(..)
//   apply_colors(tx, eng, set, scope)            an own colour set on the pages
//   color_set_part(base, set)                    theme part `base` with the set's colours
//   file_color_sets(doc) / page_color_guid(doc, page)
//   set_embellishment(tx, eng, scope, level) / embellishment(doc, page)
//
// How Visio keeps a mix (the user's Visio 16 drawings, [MS-VSDX] 2.2.7.4): a page that mixes
// components names a theme part of its own that holds exactly its five components -- the theme
// "Linear" (34) with the colours "Sequenz" (41), the format scheme "Einfach" (37), the connector
// scheme "Parallel" (40) and the fonts of 34 in one part.  Applying a component therefore makes,
// for each page, the part the page shows (apply::page_part) with that component replaced:
//   Colors      a:clrScheme (with vt:schemeID, vt:bkgnd, vt:variationClrSchemeLst)
//   Effects     a:fmtScheme, vt:fmtSchemeEx, vt:fillStyles, vt:fmtSchemeLineStyles, vt:fontStyles
//   Connectors  vt:fmtConnectorScheme, vt:fmtConnectorSchemeEx, vt:fmtConnectorSchemeLineStyles,
//               vt:connectorFontStyles
//   Fonts       a:fontScheme
// The theme itself (its name, vt:themeScheme, vt:variationStyleSchemeLst) stays the page's
// (assumed: which design a mixed page's variant styles come from is not documented).  Such a
// part carries MIX_MARK (an XML comment) so that apply::prune may drop it once no page needs
// it.  The component's index cell gets its number; the shapes' own formatting of that kind gives
// way as for a design (colours; line, fill and shadow; a connector's line; typefaces), the other
// index cells, the variant and the embellishment stay.  A design applied afterwards sets all
// five numbers again (Visio's Page.SetTheme with one argument does the same).
//
// An own colour set is a colour scheme with a number of its own (SET_FIRST .. SET_LAST) in the
// page's part: a clrScheme with the set's name, colours and vt:schemeID schemeEnum=number (dk2,
// lt2, hlink, folHlink of the page's scheme kept; the four variants' colours made from the set,
// an own rule: the accents in order and turned by one and two, then a dark variant);
// ColorSchemeIndex is that number.  Visio 16 shows such a page in the set's colours and keeps
// number, name and colours when it saves (2026-12-02), so the number is what a set is known by
// (ColorSet::guid carries it).  Visio's own custom colour scheme ([MS-VSDX] 2.2.7.4.8, 2.4.4.58,
// 2.5.3.172: ColorSchemeIndex 65535 = USE("{GUID}"), a master with that UniqueID and the User
// rows msvThemeDarkColor, msvThemeLightColor, msvThemeAccentColor, ..2 .. 6,
// msvThemeBackgroundColor) is read, shown and applied to further pages; written by us Visio 16
// took it for no theme (nine variants of the master tried), so a new set is never one.
//
// Embellishment ([MS-VSDX] 2.2.7.4.10 and EmbellishmentIndex; Visio's Page.SetThemeVariant
// takes 1 low .. 3 high): the page's EmbellishmentIndex, 0 the variant's own
// (vt:variationStyleScheme@embellishment).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::{Formula, Value};
use crate::document::{Document, MasterRef, Owner, PageRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::{same_guid, Engine, CUSTOM, MASTER_ROWS};
use crate::shape::ShapeKind;

use super::apply::{self, Ids, Scope, R_COLORS, R_CONNECTOR_LINES, R_EFFECTS, R_FONTS, R_LINES};
use super::{uri, NS_VT};

/// the numbers of colour schemes that are own colour sets
pub const SET_FIRST: u32 = 62_000;
/// the last of them
pub const SET_LAST: u32 = 64_999;
// "JFDC", then the number
const SET_GUID: &str = "{4A464443-";

/// whether a colour scheme's number is an own colour set's
pub fn is_set_number(id: u32) -> bool {
    (SET_FIRST..=SET_LAST).contains(&id)
}

/// the mark of a mixed theme part JFDiagrammer made (after the XML declaration)
pub const MIX_MARK: &str = "<!--JFDiagrammer: mixed design-->";

/// whether a theme part is a mixed one JFDiagrammer made
pub fn is_mix(data: &[u8]) -> bool {
    let head = &data[..data.len().min(512)];
    head.windows(MIX_MARK.len()).any(|w| w == MIX_MARK.as_bytes())
}

/// a component of a design
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// the colour scheme (ColorSchemeIndex)
    Colors,
    /// the format scheme of shapes (EffectSchemeIndex)
    Effects,
    /// the format scheme of connectors (ConnectorSchemeIndex)
    Connectors,
    /// the font scheme (FontSchemeIndex)
    Fonts,
}

impl Kind {
    /// all four
    pub const ALL: [Kind; 4] = [Kind::Colors, Kind::Effects, Kind::Connectors, Kind::Fonts];

    /// its place in apply::INDEX_CELLS and Ids::ids
    pub fn index(self) -> usize {
        match self {
            Kind::Colors => 1,
            Kind::Effects => 2,
            Kind::Connectors => 3,
            Kind::Fonts => 4,
        }
    }

    // the elements that make it, the first named
    fn elements(self) -> &'static [&'static str] {
        match self {
            Kind::Colors => &["clrScheme"],
            Kind::Effects => &["fmtScheme", "fmtSchemeEx", "fillStyles", "fmtSchemeLineStyles", "fontStyles"],
            Kind::Connectors => &["fmtConnectorScheme", "fmtConnectorSchemeEx", "fmtConnectorSchemeLineStyles", "connectorFontStyles"],
            Kind::Fonts => &["fontScheme"],
        }
    }

    // what the shapes give up (apply::R_*)
    fn reset(self) -> u8 {
        match self {
            Kind::Colors => R_COLORS,
            Kind::Effects => R_LINES | R_EFFECTS,
            Kind::Connectors => R_CONNECTOR_LINES,
            Kind::Fonts => R_FONTS,
        }
    }
}

/// the scheme number of a part's component (None: it has none)
pub fn component_id(part: &[u8], kind: Kind) -> Option<u32> {
    Some(Ids::of_part(part)?.ids[kind.index()]).filter(|v| *v != 0)
}

/// the name of a part's component (its element's name attribute; "" without one)
pub fn component_name(part: &[u8], kind: Kind) -> String {
    let Ok(text) = core::str::from_utf8(part) else { return String::new() };
    span(text, kind.elements()[0]).and_then(|(s, _)| attr_at(text, s, "name")).unwrap_or_default()
}

// ---------------------------------------------------------------- the XML of a part

// the byte span of the first element with local name `name` (start tag .. end tag)
fn span(text: &str, name: &str) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    let mut i = 0;
    let mut start: Option<usize> = None;
    let mut depth = 0usize;
    while let Some(off) = text[i..].find('<') {
        let lt = i + off;
        let rest = &text[lt..];
        if rest.starts_with("<!--") {
            i = lt + rest.find("-->").map_or(rest.len(), |e| e + 3);
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") {
            i = lt + rest.find('>').map_or(rest.len(), |e| e + 1);
            continue;
        }
        // the end of the tag, outside quoted values
        let mut j = lt + 1;
        let mut quote = 0u8;
        while j < b.len() {
            let c = b[j];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if c == b'"' || c == b'\'' {
                quote = c;
            } else if c == b'>' {
                break;
            }
            j += 1;
        }
        if j >= b.len() {
            return None;
        }
        let gt = j;
        let closing = b.get(lt + 1) == Some(&b'/');
        let empty = b[gt - 1] == b'/';
        let from = lt + 1 + usize::from(closing);
        let tag_end = text[from..gt].find(|c: char| c.is_whitespace() || c == '/' || c == '>').map_or(gt, |e| from + e);
        let tag = &text[from..tag_end];
        let local = tag.rsplit_once(':').map_or(tag, |(_, l)| l);
        if local == name {
            match (start, closing, empty) {
                (None, false, true) => return Some((lt, gt + 1)),
                (None, false, false) => {
                    start = Some(lt);
                    depth = 1;
                }
                (Some(_), false, false) => depth += 1,
                (Some(s), true, _) => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((s, gt + 1));
                    }
                }
                _ => {}
            }
        }
        i = gt + 1;
    }
    None
}

// an attribute of the start tag at `at`, entities of the value decoded
fn attr_at(text: &str, at: usize, name: &str) -> Option<String> {
    let gt = at + text[at..].find('>')?;
    let tag = &text[at..gt];
    let key = format!(" {name}=\"");
    let p = tag.find(&key)? + key.len();
    let e = tag[p..].find('"')?;
    Some(crate::render::unescape(&tag[p..p + e]))
}

// base with each named element replaced by the same element of `src` (an element src lacks
// stays); None when the base lacks one src has
fn replace_elements(base: &str, src: &str, names: &[&str]) -> Option<String> {
    let mut out = String::from(base);
    for n in names {
        let Some((s0, s1)) = span(src, n) else { continue };
        let (b0, b1) = span(&out, n)?;
        out.replace_range(b0..b1, &src[s0..s1]);
    }
    Some(out)
}

// the mark after the XML declaration (once)
fn mark(mut text: String) -> String {
    if text.contains(MIX_MARK) {
        return text;
    }
    let at = if text.starts_with("<?") { text.find("?>").map_or(0, |e| e + 2) } else { 0 };
    text.insert_str(at, MIX_MARK);
    text
}

/// the theme part `base` with the component `kind` of theme part `src`, marked as mixed
/// (None: not a theme part, or base lacks one of the component's elements)
pub fn splice(base: &[u8], src: &[u8], kind: Kind) -> Option<Vec<u8>> {
    let b = core::str::from_utf8(base).ok()?;
    let s = core::str::from_utf8(src).ok()?;
    span(s, kind.elements()[0])?;
    let out = replace_elements(b, s, kind.elements())?;
    Some(mark(out).into_bytes())
}

// ---------------------------------------------------------------- applying a component

// the pages of the scope that show a design, with the part each shows
fn design_pages(doc: &Document, scope: Scope) -> Vec<(PageRef, usize)> {
    apply::pages_of(doc, scope).into_iter().filter_map(|p| Some((p, apply::page_part(doc, p)?))).collect()
}

/// the component `kind` of theme part `part` on the pages of `scope` that show a design (the
/// others stay) -> the sheets recalculated; Invalid when `part` has no such component
pub fn apply_part(tx: &mut Transaction, eng: &mut Engine, kind: Kind, part: &[u8], scope: Scope) -> Result<Vec<SheetRef>, EditError> {
    let src = Ids::of_part(part).ok_or(EditError::Invalid)?;
    let id = src.ids[kind.index()];
    if id == 0 || (id >= 65534 && !(id == CUSTOM && kind == Kind::Colors && src.guid.is_some())) {
        return Err(EditError::Invalid);
    }
    let pages = design_pages(tx.doc(), scope);
    for &(p, k) in &pages {
        let base = tx.doc().themes.get(k).map(|t| t.data.clone()).ok_or(EditError::Invalid)?;
        let mixed = splice(&base, part, kind).ok_or(EditError::Invalid)?;
        apply::install(tx, &mixed)?;
        let ps = SheetRef::Page(p);
        match (kind, src.guid.as_deref()) {
            (Kind::Colors, Some(g)) if id == CUSTOM => apply::set_color_use(tx, ps, g)?,
            _ => apply::set_num(tx, ps, apply::INDEX_CELLS[kind.index()], id as f64)?,
        }
        reset_shapes(tx, eng, p, kind.reset())?;
    }
    finish(tx, eng, &pages)
}

fn reset_shapes(tx: &mut Transaction, eng: &mut Engine, page: PageRef, what: u8) -> Result<(), EditError> {
    let shapes: Vec<_> = tx.doc().all_shapes(Owner::Page(page)).collect();
    for s in shapes {
        apply::reset_shape(tx, eng, s, what)?;
    }
    Ok(())
}

fn finish(tx: &mut Transaction, eng: &mut Engine, pages: &[(PageRef, usize)]) -> Result<Vec<SheetRef>, EditError> {
    apply::prune(tx)?;
    let pages: Vec<PageRef> = pages.iter().map(|(p, _)| *p).collect();
    apply::finish(tx, eng, &pages)
}

// ---------------------------------------------------------------- own colour sets

/// an own colour set: the colours the dialog "Neue Designfarben erstellen" names, 0xRRGGBB
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ColorSet {
    /// the name shown (the master's name, the clrScheme's name)
    pub name: String,
    /// what the set is known by: "{4A464443-NNNN-...}" with its colour scheme's number, or the
    /// master's UniqueID of a custom colour scheme of Visio's
    pub guid: String,
    /// dark (text), light, accent 1 .. 6, background
    pub colors: [u32; 9],
}

fn mix(a: u32, b: u32, t: f64) -> u32 {
    let ch = |s: u32| -> u32 {
        let (x, y) = (((a >> s) & 255) as f64, ((b >> s) & 255) as f64);
        (crate::formula::math::round(x + (y - x) * t) as u32).min(255) << s
    };
    ch(16) | ch(8) | ch(0)
}

impl ColorSet {
    /// the GUID of a set of one's own made from text (the same text, the same number)
    pub fn guid_for(parts: &[&str]) -> String {
        let h = crate::datagraphic::guid(parts).bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
        ColorSet::guid_of(SET_FIRST + h % (SET_LAST - SET_FIRST + 1))
    }

    /// the GUID that carries colour scheme `number`
    pub fn guid_of(number: u32) -> String {
        format!("{SET_GUID}{:04X}-4000-8E40-00608CF305B2}}", number & 0xFFFF)
    }

    /// the colour scheme's number (None: a custom colour scheme of Visio's)
    pub fn number(&self) -> Option<u32> {
        let n = self.guid.get(..SET_GUID.len()).filter(|h| h.eq_ignore_ascii_case(SET_GUID)).and_then(|_| self.guid.get(SET_GUID.len()..SET_GUID.len() + 4))?;
        u32::from_str_radix(n, 16).ok().filter(|n| is_set_number(*n))
    }

    /// the colours of the four variants (varColor1 .. 7 each): the accents in order, turned by
    /// one, turned by two, then a dark one; the seventh a grey made from dark and light (an own
    /// rule: Visio's dialog sets nine colours only)
    pub fn variants(&self) -> [[u32; 7]; 4] {
        let [d, l, a1, a2, a3, a4, a5, a6, _] = self.colors;
        let g = mix(d, l, 0.25);
        [
            [a1, a2, a3, a4, a5, a6, g],
            [a2, a3, a4, a5, a6, a1, g],
            [a3, a4, a5, a6, a1, a2, g],
            [g, a1, a2, a3, a4, a5, mix(d, l, 0.45)],
        ]
    }

    // the clrScheme of the set; dk2, lt2, hlink, folHlink from `base` (a clrScheme) when given
    fn clr_scheme(&self, base: Option<&str>) -> String {
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
        let srgb = |c: u32| format!("<a:srgbClr val=\"{:06X}\"/>", c & 0xFF_FFFF);
        let el = |n: &str, c: u32| format!("<a:{n}>{}</a:{n}>", srgb(c));
        let keep = |n: &str, c: u32| base.and_then(|b| span(b, n).map(|(s, e)| String::from(&b[s..e]))).unwrap_or_else(|| el(n, c));
        let [d, l, a1, a2, a3, a4, a5, a6, bg] = self.colors;
        let mut o = format!("<a:clrScheme name=\"{}\">", esc(&self.name));
        o.push_str(&el("dk1", d));
        o.push_str(&el("lt1", l));
        o.push_str(&keep("dk2", mix(d, l, 0.25)));
        o.push_str(&keep("lt2", mix(l, d, 0.08)));
        for (k, c) in [a1, a2, a3, a4, a5, a6].iter().enumerate() {
            o.push_str(&el(&format!("accent{}", k + 1), *c));
        }
        o.push_str(&keep("hlink", a1));
        o.push_str(&keep("folHlink", a5));
        o.push_str("<a:extLst>");
        let zero = "{00000000-0000-0000-0000-000000000000}";
        o.push_str(&format!(
            "<a:ext uri=\"{}\"><vt:schemeID xmlns:vt=\"{NS_VT}\" schemeEnum=\"{}\" schemeGUID=\"{}\"/></a:ext>",
            uri::COLOR_ID,
            self.number().unwrap_or(CUSTOM),
            esc(if self.number().is_some() { zero } else { &self.guid })
        ));
        o.push_str(&format!("<a:ext uri=\"{}\"><vt:bkgnd xmlns:vt=\"{NS_VT}\">{}</vt:bkgnd></a:ext>", uri::BACKGROUND, srgb(bg)));
        o.push_str(&format!("<a:ext uri=\"{}\"><vt:variationClrSchemeLst xmlns:vt=\"{NS_VT}\">", uri::VARIANT_COLORS));
        for v in self.variants() {
            o.push_str("<vt:variationClrScheme>");
            for (k, c) in v.iter().enumerate() {
                o.push_str(&format!("<vt:varColor{n}>{}</vt:varColor{n}>", srgb(*c), n = k + 1));
            }
            o.push_str("</vt:variationClrScheme>");
        }
        o.push_str("</vt:variationClrSchemeLst></a:ext></a:extLst></a:clrScheme>");
        o
    }
}

/// theme part `base` with the colours of `set` (its number, or the custom colour scheme 65535
/// and its GUID), marked as mixed (None: not a theme part)
pub fn color_set_part(base: &[u8], set: &ColorSet) -> Option<Vec<u8>> {
    let b = core::str::from_utf8(base).ok()?;
    let (s, e) = span(b, "clrScheme")?;
    let clr = set.clr_scheme(Some(&b[s..e]));
    let mut out = String::from(b);
    out.replace_range(s..e, &clr);
    Some(mark(out).into_bytes())
}

// the master of a custom colour scheme
fn master_of(doc: &Document, guid: &str) -> Option<MasterRef> {
    doc.masters().find(|&m| doc.master(m).and_then(|x| x.header.unique_id).is_some_and(|u| same_guid(Some(doc.str(u)), Some(guid))))
}

fn rgb_formula(c: u32) -> String {
    format!("RGB({},{},{})", (c >> 16) & 255, (c >> 8) & 255, c & 255)
}

// the master of the set (made, or its colours brought up to date) -> the sheets to recalculate
fn ensure_master(tx: &mut Transaction, set: &ColorSet) -> Result<Vec<SheetRef>, EditError> {
    let m = match master_of(tx.doc(), &set.guid) {
        Some(m) => m,
        None => {
            let name = crate::datagraphic::unique_name(tx.doc(), &set.name);
            let m = tx.add_master(&name, &name)?;
            let mut h = tx.doc().master(m).ok_or(EditError::NoMaster)?.header.clone();
            let hidden = (tx.intern("Hidden"), tx.intern("1"));
            h.attrs.push(hidden);
            h.unique_id = Some(tx.intern(&set.guid));
            h.base_id = Some(tx.intern(&set.guid));
            tx.set_master_header(m, h)?;
            let s = tx.add_shape(Owner::Master(m), None, ShapeKind::Shape)?;
            let ss = SheetRef::Shape(s);
            for (c, v) in [("PinX", 0.5), ("PinY", 0.5), ("Width", 1.0), ("Height", 1.0)] {
                let a = tx.single(c);
                tx.set_constant(ss, &a, Value::Num(v), None)?;
            }
            for (c, f) in [("LocPinX", "Width*0.5"), ("LocPinY", "Height*0.5")] {
                let a = tx.single(c);
                tx.set_formula(ss, &a, f)?;
            }
            m
        }
    };
    let shapes: Vec<_> = tx.doc().all_shapes(Owner::Master(m)).collect();
    let s = *shapes.first().ok_or(EditError::NoShape)?;
    let ss = SheetRef::Shape(s);
    for (row, c) in MASTER_ROWS.iter().zip(set.colors) {
        let f = rgb_formula(c);
        let same = tx.doc().user_cells(ss).into_iter().any(|r| r.name() == Some(*row) && matches!(r.get("Value").formula(), Formula::Expr(x) if tx.doc().str(x) == f));
        if !same {
            tx.set_user_formula(ss, row, &f)?;
        }
    }
    Ok(alloc::vec![ss])
}

/// the own colour set on the pages of `scope` that show a design (one undo step with the
/// caller's transaction) -> the sheets recalculated
pub fn apply_colors(tx: &mut Transaction, eng: &mut Engine, set: &ColorSet, scope: Scope) -> Result<Vec<SheetRef>, EditError> {
    // (a number another set of the file has already: the next free one)
    let free = set.number().map(|n| {
        let taken = |n: u32| tx.doc().themes.iter().any(|t| component_id(&t.data, Kind::Colors) == Some(n) && component_name(&t.data, Kind::Colors) != set.name);
        (0..=SET_LAST - SET_FIRST).map(|k| SET_FIRST + (n - SET_FIRST + k) % (SET_LAST - SET_FIRST + 1)).find(|&m| !taken(m)).unwrap_or(n)
    });
    let set = &free.map_or_else(|| set.clone(), |n| ColorSet { guid: ColorSet::guid_of(n), ..set.clone() });
    if free.is_none() {
        let master = ensure_master(tx, set)?;
        eng.recalc(tx, &master)?;
    }
    let pages = design_pages(tx.doc(), scope);
    for &(p, k) in &pages {
        let base = tx.doc().themes.get(k).map(|t| t.data.clone()).ok_or(EditError::Invalid)?;
        let part = color_set_part(&base, set).ok_or(EditError::Invalid)?;
        apply::install(tx, &part)?;
        match free {
            Some(n) => apply::set_num(tx, SheetRef::Page(p), "ColorSchemeIndex", n as f64)?,
            None => apply::set_color_use(tx, SheetRef::Page(p), &set.guid)?,
        }
        reset_shapes(tx, eng, p, R_COLORS)?;
    }
    finish(tx, eng, &pages)
}

// a colour value as stored ("#rrggbb") or its formula RGB(r,g,b)
fn stored_color(doc: &Document, v: Value, f: Formula) -> Option<u32> {
    if let Value::Text(t) = v {
        let h = doc.str(t).trim().trim_start_matches('#');
        if h.len() == 6 {
            if let Ok(c) = u32::from_str_radix(h, 16) {
                return Some(c);
            }
        }
    }
    let Formula::Expr(s) = f else { return None };
    let t = doc.str(s).trim();
    let inner = t.get(..4).filter(|h| h.eq_ignore_ascii_case("RGB("))?;
    let _ = inner;
    let nums: Vec<u32> = t[4..].trim_end_matches(')').split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (nums.len() == 3 && nums.iter().all(|n| *n < 256)).then(|| nums[0] << 16 | nums[1] << 8 | nums[2])
}

// the own colour set a theme part holds
fn set_of_part(part: &[u8]) -> Option<ColorSet> {
    let n = component_id(part, Kind::Colors).filter(|n| is_set_number(*n))?;
    let info = crate::render::ThemeInfo::parse(part)?;
    let c = |i: usize| info.color(i);
    let colors = [c(0), c(1), c(4), c(5), c(6), c(7), c(8), c(9), info.background.unwrap_or_else(|| c(1))].map(|c| c & 0xFF_FFFF);
    Some(ColorSet { name: component_name(part, Kind::Colors), guid: ColorSet::guid_of(n), colors })
}

/// the colour sets the file carries: the numbered ones of its theme parts, the custom colour
/// schemes of Visio's masters
pub fn file_color_sets(doc: &Document) -> Vec<ColorSet> {
    let mut out: Vec<ColorSet> = Vec::new();
    for s in doc.themes.iter().filter_map(|t| set_of_part(&t.data)) {
        if !out.iter().any(|x| x.guid == s.guid) {
            out.push(s);
        }
    }
    for m in doc.masters() {
        let Some(ms) = doc.master(m) else { continue };
        let Some(uid) = ms.header.unique_id else { continue };
        for s in doc.all_shapes(Owner::Master(m)) {
            let rows = doc.user_cells(SheetRef::Shape(s));
            let mut colors = [None; 9];
            for r in &rows {
                if let Some(k) = r.name().and_then(|n| MASTER_ROWS.iter().position(|x| x.eq_ignore_ascii_case(n))) {
                    let c = r.get("Value");
                    colors[k] = stored_color(doc, c.value(), c.formula());
                }
            }
            // dark, light and the first accent at least
            if colors[0].is_none() || colors[1].is_none() || colors[2].is_none() {
                continue;
            }
            let name = ms.header.name.or(ms.header.name_u).map_or_else(String::new, |n| String::from(doc.str(n)));
            let first = colors[2].unwrap_or(0);
            let light = colors[1].unwrap_or(0xFFFFFF);
            let colors = colors.map(|c| c.unwrap_or(first));
            let mut colors = colors;
            if colors[8] == first {
                colors[8] = light;
            }
            out.push(ColorSet { name, guid: String::from(doc.str(uid)), colors });
            break;
        }
    }
    out
}

/// the GUID of the own colour set a page shows (None: a design's colours)
pub fn page_color_guid(doc: &Document, page: PageRef) -> Option<String> {
    let ids = apply::page_ids(doc, page)?;
    if is_set_number(ids.ids[1]) {
        return Some(ColorSet::guid_of(ids.ids[1]));
    }
    (ids.ids[1] == CUSTOM).then_some(ids.guid).flatten()
}

// ---------------------------------------------------------------- embellishment

/// the embellishment level of a page: 0 the variant's own, 1 low, 2 medium, 3 high
pub fn embellishment(doc: &Document, page: PageRef) -> u32 {
    apply::num(doc, SheetRef::Page(page), "EmbellishmentIndex").filter(|v| (0.0..=3.0).contains(v)).map_or(0, |v| v as u32)
}

/// the embellishment level (0 .. 3) on the pages of `scope` that show a design -> the sheets
/// recalculated
pub fn set_embellishment(tx: &mut Transaction, eng: &mut Engine, scope: Scope, level: u32) -> Result<Vec<SheetRef>, EditError> {
    if level > 3 {
        return Err(EditError::Invalid);
    }
    let pages: Vec<PageRef> = apply::pages_of(tx.doc(), scope).into_iter().filter(|p| apply::page_ids(tx.doc(), *p).is_some()).collect();
    for &p in &pages {
        apply::set_num(tx, SheetRef::Page(p), "EmbellishmentIndex", level as f64)?;
    }
    apply::finish(tx, eng, &pages)
}

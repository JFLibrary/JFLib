// theme -- THEMEVAL and its relatives over the document's themes (FX-08, TH-01)
//
// A document keeps its theme parts as a pool (Document::themes); a sheet picks five parts of
// them by number ([MS-VSDX] 2.2.7.4): ColorSchemeIndex the colour scheme, FontSchemeIndex the
// font scheme, EffectSchemeIndex the format scheme (fill, line and effect style lists),
// ConnectorSchemeIndex the connector scheme, ThemeIndex the theme as a whole -- each the
// component whose vt:schemeID schemeEnum has that number, in any part.  65534 means "the
// page's value", 0 no theme (also when any of the five is 0; a master has no page, so its
// shapes are unthemed).
//
// Within the components the shape's quick style cells choose: QuickStyleLineColor /
// FillColor / ShadowColor / FontColor a colour (0 dk1, 1 lt1, 2..7 accent1..6, 8 background,
// 100..106 the variant colours of VariationColorIndex), QuickStyleLineMatrix / FillMatrix /
// EffectsMatrix / FontMatrix an entry of the style lists (1..6; 100..103 the variant style of
// VariationStyleIndex; 0 the root style sheet).  A DrawingML style colours its placeholder
// (phClr) with the chosen colour, through the modifiers it carries (lumMod, satMod, tint ...).
//
//   THEMEVAL()               the theme's value for the cell it stands in: V stores "Themed"
//   THEMEVAL(name [,dflt])   a named value (colours, line, fill, shadow, font properties);
//                            unthemed: dflt, else the "No Theme" colour or the root style's
//                            cell; numbers name quick style colours (THEMEVAL(QuickStyleFillColor))
//   THEMEPROP("MultiFormat" | "Embellishment"), ISTHEMED(), CELLISTHEMED(b), THEMERESTORE(x)
//
// Settled in JD11 (jd11-research-estimates.md: [MS-VSDX], Office's notes, a Visio 16 file
// with computed theme values): Visio's vt:lineStyles lists lead with an entry for
// matrix 0 (the root style's), so matrix i reads entry i; the "Connector..." names choose the
// scheme as the "Line..." ones do; cap rnd 0, flat 1, sq 2, a missing cap is flat; compound
// sng 0, dbl 1, thickThin 2, thinThick 3, tri 4; colour transforms chain in floating point and
// round once.  Still estimated: text takes the minor font (the major one when the minor is
// empty; Visio's own themes have both equal).  design::apply applies themes.
//
// Measured in Visio 16.0.14334 (2026-12-02, every file with a scheme number of its own: Visio
// keeps a design by its number across the documents of a session and ignores a later part with
// the same number):
//   - The style lists (line, fill, effect, font) know the scheme colours dk1, lt1, accent1 .. 6
//     and the placeholder phClr.  Every other name -- dk2, lt2, tx1, tx2, bg1, bg2, hlink,
//     folHlink -- is the placeholder there too, with the transforms it carries.  srgbClr and
//     transforms on any of them work.
//   - FillColor2 (FillBkgnd) is a theme part's only for a pattFill: its bgClr (FillForegnd the
//     fgClr).  Else, for a scheme number Visio does not know
//     (all designs but its own, 1 .. 59), it is the fill colour slice with 30 % of luminance
//     added, whatever the fill style, the variant, the background.  For its own numbers it has
//     values of its own, see fill_color2.
//   - tint and shade work in linear sRGB (each step; 240 measured colours, chains among them,
//     agree within 1), the lum, sat and hue transforms in HLS of the sRGB values.
//   - A gradFill in the fill or line list: FillForegnd, LineColor and their transparencies are
//     the plain slice, opaque; the stops are the FillGradient rows' (Visio enables no line
//     gradient from a theme).
//   - A variant with monotone="1" makes the quick style colours 100 .. 106 all its colour 1
//     (cells and THEMEVAL(102)); the names VariantColor1 .. 7 keep their colours.
//   - QuickStyleType chooses the lists for line, fill and font alike: 0 the connectors' for a
//     1-D shape and the shapes' for a 2-D one, 1 and 3 the connectors', 2 the shapes'; neither
//     the style "Connector" nor ObjType changes that.  A matrix past the connectors' three
//     entries gives the plain slice and the root style's values.  The connector scheme's line
//     ends come only with type 3, or 0 on a 1-D shape with ObjType 2 (a dynamic connector).
//   - A style without a shadow gives zeros for the shadow cells (type 1), the magnification too,
//     so that a shape that only says ShdwPattern 1 shows none; Visio's own designs (1 .. 59) give
//     the root style's values, some of them the magnification 0 (fn flat).
//   - A part without variants (Visio's older designs): the quick style colours 100, 101 are the
//     accents 1, 2 (so taken up to 6), the variant styles 100 .. 103 the style 1.
//
// (JD22 designs) A page that mixes components (design::parts) names a theme part that holds
// exactly its five numbers, as Visio writes it: the part whose five scheme numbers are the
// sheet's is taken first, else each component from any part.  A custom colour scheme
// ([MS-VSDX] 2.2.7.4.8, 2.4.4.58): ColorSchemeIndex 65535 with the formula USE("{GUID}") (the
// page's, for a shape with 65534); the colours dk1, lt1, accent1 .. 6 and the background come
// from the User rows msvThemeDarkColor, msvThemeLightColor, msvThemeAccentColor,
// msvThemeAccentColor2 .. 6, msvThemeBackgroundColor of the master whose UniqueID is the GUID,
// everything else of the colour scheme (dk2, lt2, the variant colours) from the clrScheme whose
// vt:schemeID has schemeEnum 65535 and that schemeGUID; without the master that clrScheme
// gives all colours.  USE() in ColorSchemeIndex is 65535, as Visio stores it (funcs.rs).

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::color::{hls_to_rgb_f, rgbf_to_hls, Color};
use super::engine::cell_value;
use super::eval::{page_of, Ev, R};
use super::math;
use super::parse::{Func, Node};
use super::val::{Axis, Val};
use super::xml::Tree;
use crate::cell::{CellError, Formula};
use crate::document::{Document, Owner, ShapeRef, SheetRef};
use crate::strings::Sym;
use crate::names;
use crate::sheet::{CellAddr, RowKey, SecKey};

type Rgb = (u8, u8, u8);

/// a theme part read for formulas: its element tree and the components it carries
#[derive(Clone, Debug, Default)]
pub struct Theme {
    /// the element tree
    pub tree: Tree,
    clr: Option<u32>,
    clr_id: Option<u32>,
    /// (JD22 designs) the schemeGUID of a custom colour scheme (schemeEnum 65535)
    clr_guid: Option<String>,
    font: Option<u32>,
    font_id: Option<u32>,
    fmt: Option<u32>,
    fmt_id: Option<u32>,
    conn: Option<u32>,
    conn_id: Option<u32>,
    theme_id: Option<u32>,
    ext: Option<u32>,
}

/// (JD22 designs) the ColorSchemeIndex of a custom colour scheme ([MS-VSDX] 2.4.4.58)
pub const CUSTOM: u32 = 65535;

/// (JD22 designs) two GUIDs are the same (braces and case aside)
pub fn same_guid(a: Option<&str>, b: Option<&str>) -> bool {
    let norm = |s: &str| -> String { s.trim().trim_start_matches('{').trim_end_matches('}').to_ascii_uppercase() };
    match (a, b) {
        (Some(a), Some(b)) => norm(a) == norm(b),
        _ => false,
    }
}

/// (JD22 designs) the master name or GUID of a formula USE("...") (None: no USE at the top)
pub fn use_argument(formula: &str) -> Option<String> {
    let f = formula.trim().trim_start_matches('=').trim_start();
    let head = f.get(..4)?;
    if !head.eq_ignore_ascii_case("USE(") {
        return None;
    }
    let rest = f[4..].trim_start().strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(String::from(&rest[..end]))
}

fn scheme_id(t: &Tree, i: Option<u32>) -> Option<u32> {
    let s = t.find(i?, "schemeID")?;
    t.attr(s, "schemeEnum")?.parse().ok()
}

impl Theme {
    /// read a theme part
    pub fn parse(data: &[u8]) -> Theme {
        let tree = Tree::parse(data);
        let mut th = Theme::default();
        if let Some(te) = tree.path(0, &["themeElements"]) {
            th.clr = tree.child(te, "clrScheme");
            th.clr_id = th.clr.and_then(|c| scheme_id(&tree, tree.child(c, "extLst")));
            if th.clr_id == Some(CUSTOM) {
                th.clr_guid = th.clr.and_then(|c| tree.find(c, "schemeID")).and_then(|s| tree.attr(s, "schemeGUID")).map(String::from);
            }
            th.font = tree.child(te, "fontScheme");
            th.font_id = th.font.and_then(|c| scheme_id(&tree, tree.child(c, "extLst")));
            th.fmt = tree.child(te, "fmtScheme");
            th.ext = tree.child(te, "extLst");
            if let Some(ext) = th.ext {
                th.fmt_id = scheme_id(&tree, tree.find(ext, "fmtSchemeEx"));
                th.conn = tree.find(ext, "fmtConnectorScheme");
                th.conn_id = scheme_id(&tree, tree.find(ext, "fmtConnectorSchemeEx"));
                th.theme_id = scheme_id(&tree, tree.find(ext, "themeScheme"));
            }
        }
        th.tree = tree;
        th
    }

    /// the scheme numbers of its components: the theme (vt:themeScheme), the colours, the
    /// format scheme (vt:fmtSchemeEx), the connector scheme, the fonts -- in the order of the
    /// cells ThemeIndex, ColorSchemeIndex, EffectSchemeIndex, ConnectorSchemeIndex,
    /// FontSchemeIndex
    pub fn scheme_ids(&self) -> [Option<u32>; 5] {
        [self.theme_id, self.clr_id, self.fmt_id, self.conn_id, self.font_id]
    }

    /// (JD22 designs) the schemeGUID of its custom colour scheme (schemeEnum 65535)
    pub fn custom_guid(&self) -> Option<&str> {
        self.clr_guid.as_deref()
    }

    // the part holds exactly these five numbers (and this custom colour scheme)
    fn is_exactly(&self, ids: &[u32; 5], guid: Option<&str>) -> bool {
        self.scheme_ids().iter().zip(ids).all(|(a, b)| *a == Some(*b)) && (ids[1] != CUSTOM || same_guid(self.clr_guid.as_deref(), guid))
    }

    fn ext_list(&self, name: &str) -> Vec<u32> {
        let t = &self.tree;
        match self.ext.and_then(|e| t.find(e, name)) {
            Some(l) => t.get(l).map(|e| e.children.clone()).unwrap_or_default(),
            None => Vec::new(),
        }
    }
}

/// the parsed themes of a document (by index into Document::themes), and the theme context
/// of each sheet during one calculation (with the cells it read, for the dependencies)
#[derive(Clone, Default)]
pub(crate) struct Themes {
    parsed: Vec<Option<Rc<Theme>>>,
    done: bool,
    // the parts parsed (to see a change of Document::themes: a design applied, undone), and
    // whether this run compared them already
    src: Vec<Vec<u8>>,
    checked: bool,
    sheets: alloc::collections::BTreeMap<SheetRef, (Rc<Ctx>, Vec<super::engine::NodeKey>)>,
}

impl core::fmt::Debug for Themes {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Themes({} parts)", self.parsed.len())
    }
}

impl Themes {
    /// forget the sheets' contexts (a new calculation)
    pub(crate) fn new_run(&mut self) {
        self.sheets.clear();
        self.checked = false;
    }
}

impl Themes {
    pub(crate) fn all(&mut self, doc: &Document) -> Vec<Rc<Theme>> {
        if self.done && !self.checked {
            let same = self.src.len() == doc.themes.len() && self.src.iter().zip(&doc.themes).all(|(a, t)| *a == t.data);
            if !same {
                self.done = false;
                self.sheets.clear();
            }
        }
        self.checked = true;
        if !self.done {
            self.parsed = doc.themes.iter().map(|t| Some(Rc::new(Theme::parse(&t.data)))).collect();
            self.src = doc.themes.iter().map(|t| t.data.clone()).collect();
            self.done = true;
        }
        self.parsed.iter().flatten().cloned().collect()
    }
}

// ---- the theme of a sheet

const NO_THEME: [Rgb; 9] = [
    (0, 0, 0), (255, 255, 255), (0xc0, 0x50, 0x46), (0x9d, 0xbb, 0x61), (0xab, 0x9a, 0xc0), (0x4b, 0xac, 0xc6),
    (0xf5, 0x9d, 0x56), (0xff, 0xc0, 0x00), (255, 255, 255),
];

struct Ctx {
    themed: bool,
    clr: Option<(Rc<Theme>, u32)>,
    // (JD22 designs) a custom colour scheme's master colours: dk1, lt1, accent1 .. 6, background
    custom: Option<[Option<Rgb>; 9]>,
    font: Option<(Rc<Theme>, u32)>,
    fmt: Option<(Rc<Theme>, u32)>,
    conn: Option<(Rc<Theme>, u32)>,
    // the numbers of the effect and the connector scheme (EffectSchemeIndex, ConnectorSchemeIndex)
    effect: u32,
    connectors: u32,
    var_color: u32,
    var_style: u32,
    embellishment: u32,
    q: [u32; 10],
    // the connector scheme's lists and font styles, not the shapes' (QuickStyleType)
    connector: bool,
    // the connector scheme's line ends show
    ends: bool,
}

// quick style cells in the order of Ctx::q
const QUICK: [&str; 10] = [
    "QuickStyleLineColor", "QuickStyleFillColor", "QuickStyleShadowColor", "QuickStyleFontColor", "QuickStyleLineMatrix",
    "QuickStyleFillMatrix", "QuickStyleEffectsMatrix", "QuickStyleFontMatrix", "QuickStyleType", "QuickStyleVariation",
];

fn read_num(ev: &mut Ev, sheet: SheetRef, name: &str) -> Option<f64> {
    let c = ev.doc.sym(name)?;
    match cell_value(ev.doc, ev.run, sheet, &CellAddr::single(c)) {
        Val::Err(_) => None,
        v => v.num(Axis::X).ok(),
    }
}

// a theme index cell: 65534 is the page's value
fn index_cell(ev: &mut Ev, name: &str) -> u32 {
    let v = read_num(ev, ev.sheet, name).unwrap_or(0.0);
    let v = if v == 65534.0 {
        match page_of(ev.sheet) {
            Some(p) if p != ev.sheet => read_num(ev, p, name).unwrap_or(0.0),
            _ => 0.0,
        }
    } else {
        v
    };
    if v == 65534.0 { 0 } else { v.clamp(0.0, 65535.0) as u32 }
}

fn pick(parts: &[Rc<Theme>], id: u32, get: fn(&Theme) -> (Option<u32>, Option<u32>)) -> Option<(Rc<Theme>, u32)> {
    if id == 0 {
        return None;
    }
    parts.iter().find_map(|p| match get(p) {
        (Some(el), Some(i)) if i == id => Some((p.clone(), el)),
        _ => None,
    })
}

// a 1-D shape has BeginX (as IS1D() sees it)
fn one_d(doc: &Document, sheet: SheetRef) -> bool {
    matches!(sheet, SheetRef::Shape(_)) && doc.resolve(sheet, &CellAddr::single(names::BEGIN_X)).exists()
}

// the theme context of the evaluated sheet, once per sheet and calculation; a cached one
// still records the cells it was made from
fn ctx(ev: &mut Ev) -> Rc<Ctx> {
    if let Some((c, keys)) = ev.run.themes.sheets.get(&ev.sheet) {
        let (c, keys) = (c.clone(), keys.clone());
        for k in keys {
            ev.run.record_key(k);
        }
        return c;
    }
    let mark = ev.run.reads_len();
    let c = Rc::new(make_ctx(ev));
    let keys = ev.run.reads_since(mark);
    ev.run.themes.sheets.insert(ev.sheet, (c.clone(), keys));
    c
}

fn make_ctx(ev: &mut Ev) -> Ctx {
    make_ctx_with(ev, true)
}

// (JD29) `quick`: whether the sheet's quick style cells are read; THEMEPROP needs only the theme
// and its variant (a quick style cell may ask for THEMEPROP("Embellishment") without a cycle)
fn make_ctx_with(ev: &mut Ev, quick: bool) -> Ctx {
    let ids = [
        index_cell(ev, "ThemeIndex"),
        index_cell(ev, "ColorSchemeIndex"),
        index_cell(ev, "EffectSchemeIndex"),
        index_cell(ev, "ConnectorSchemeIndex"),
        index_cell(ev, "FontSchemeIndex"),
    ];
    let var_color = index_cell(ev, "VariationColorIndex");
    let var_style = index_cell(ev, "VariationStyleIndex");
    let embellishment = index_cell(ev, "EmbellishmentIndex");
    let mut q = [0u32; 10];
    if quick {
        for (i, n) in QUICK.iter().enumerate() {
            q[i] = read_num(ev, ev.sheet, n).unwrap_or(0.0).clamp(0.0, 65535.0) as u32;
        }
    }
    let parts = ev.run.themes.all(ev.doc);
    let themed = ids.iter().all(|&i| i != 0) && !parts.is_empty();
    let line = quick && one_d(ev.doc, ev.sheet);
    let (connector, ends) = match q[8] {
        1 => (true, false),
        2 => (false, false),
        3 => (true, true),
        _ => (line, line && read_num(ev, ev.sheet, "ObjType") == Some(2.0)),
    };
    // (JD22 designs) a custom colour scheme names its master by USE("{GUID}")
    let guid = if ids[1] == CUSTOM { custom_guid(ev) } else { None };
    let custom = guid.as_deref().and_then(|g| master_colors(ev, g));
    // the part with exactly the sheet's numbers (a mixed page), else each component anywhere
    let exact = parts.iter().find(|p| p.is_exactly(&ids, guid.as_deref())).cloned();
    let of = |get: fn(&Theme) -> Option<u32>| exact.as_ref().and_then(|p| get(p).map(|el| (p.clone(), el)));
    let clr = match of(|t| t.clr) {
        Some(c) => Some(c),
        None if ids[1] == CUSTOM => parts.iter().find(|p| p.clr_id == Some(CUSTOM) && same_guid(p.clr_guid.as_deref(), guid.as_deref())).and_then(|p| p.clr.map(|el| (p.clone(), el))),
        None => pick(&parts, ids[1], |t| (t.clr, t.clr_id)),
    };
    Ctx {
        themed,
        clr,
        custom,
        font: of(|t| t.font).or_else(|| pick(&parts, ids[4], |t| (t.font, t.font_id))),
        fmt: of(|t| t.fmt).or_else(|| pick(&parts, ids[2], |t| (t.fmt, t.fmt_id))),
        conn: of(|t| t.conn).or_else(|| pick(&parts, ids[3], |t| (t.conn, t.conn_id))),
        effect: ids[2],
        connectors: ids[3],
        var_color,
        var_style,
        embellishment,
        q,
        connector,
        ends,
    }
}

// (JD22 designs) the GUID of the custom colour scheme: the USE() argument of the
// ColorSchemeIndex cell that says 65535 (the sheet's own, the page's for 65534)
fn custom_guid(ev: &mut Ev) -> Option<String> {
    let c = ev.doc.sym("ColorSchemeIndex")?;
    let a = CellAddr::single(c);
    let own = read_num(ev, ev.sheet, "ColorSchemeIndex");
    let sheet = if own == Some(65534.0) { page_of(ev.sheet).filter(|p| *p != ev.sheet)? } else { ev.sheet };
    match ev.doc.resolve(sheet, &a).formula() {
        Formula::Expr(s) => use_argument(ev.doc.str(s)),
        _ => None,
    }
}

/// (JD22 designs) the User rows of a custom colour scheme's master, in the order dk1, lt1,
/// accent1 .. 6, background ([MS-VSDX] 2.2.7.4.8)
pub const MASTER_ROWS: [&str; 9] = [
    "msvThemeDarkColor", "msvThemeLightColor", "msvThemeAccentColor", "msvThemeAccentColor2", "msvThemeAccentColor3", "msvThemeAccentColor4",
    "msvThemeAccentColor5", "msvThemeAccentColor6", "msvThemeBackgroundColor",
];

// the colours of the master whose UniqueID is `guid` (None: no such master or no row)
fn master_colors(ev: &mut Ev, guid: &str) -> Option<[Option<Rgb>; 9]> {
    let doc = ev.doc;
    let m = doc.masters().find(|&m| doc.master(m).and_then(|x| x.header.unique_id).is_some_and(|u| same_guid(Some(doc.str(u)), Some(guid))))?;
    let (user, value) = (doc.sym("User")?, doc.sym("Value")?);
    let rows: Vec<Option<Sym>> = MASTER_ROWS.iter().map(|n| doc.sym(n)).collect();
    let shapes: Vec<ShapeRef> = doc.all_shapes(Owner::Master(m)).collect();
    let mut out = [None; 9];
    let mut any = false;
    for (k, row) in rows.iter().enumerate() {
        let Some(row) = *row else { continue };
        let addr = CellAddr::row(SecKey::one(user), RowKey::Named(row), value);
        for &s in &shapes {
            let sheet = SheetRef::Shape(s);
            let has = doc.sheet(sheet).is_some_and(|sh| sh.sections.iter().any(|x| x.key().name == user && x.rows.iter().any(|r| r.key == RowKey::Named(row))));
            if !has {
                continue;
            }
            let c = match cell_value(ev.doc, ev.run, sheet, &addr).plain() {
                Val::Color(Color::Rgb(r, g, b)) => Some((*r, *g, *b)),
                Val::Str(t) => hex(t.trim().trim_start_matches('#')),
                _ => None,
            };
            if c.is_some() {
                out[k] = c;
                any = true;
                break;
            }
        }
    }
    any.then_some(out)
}

// ---- colours of the scheme

fn hex(s: &str) -> Option<Rgb> {
    match Color::parse(&alloc::format!("#{s}"))? {
        Color::Rgb(r, g, b) => Some((r, g, b)),
        _ => None,
    }
}

const SCHEME: [&str; 12] = ["dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"];

impl Ctx {
    fn scheme_color(&self, name: &str) -> Option<Rgb> {
        let name = match name {
            "tx1" => "dk1",
            "bg1" => "lt1",
            "tx2" => "dk2",
            "bg2" => "lt2",
            n => n,
        };
        // (JD22 designs) a custom colour scheme's master first
        if let Some(cu) = &self.custom {
            let k = match name {
                "dk1" => Some(0),
                "lt1" => Some(1),
                n => n.strip_prefix("accent").and_then(|d| d.parse::<usize>().ok()).filter(|d| (1..=6).contains(d)).map(|d| d + 1),
            };
            if let Some(c) = k.and_then(|k| cu[k]) {
                return Some(c);
            }
        }
        let (t, c) = self.clr.as_ref()?;
        let el = t.tree.child(*c, name)?;
        let first = *t.tree.get(el)?.children.first()?;
        color_of(&t.tree, first, None, self)
    }

    fn background(&self) -> Option<Rgb> {
        if let Some(c) = self.custom.as_ref().and_then(|cu| cu[8]) {
            return Some(c);
        }
        let (t, c) = self.clr.as_ref()?;
        let b = t.tree.find(*c, "bkgnd")?;
        let first = *t.tree.get(b)?.children.first()?;
        color_of(&t.tree, first, None, self)
    }

    fn variation(&self) -> Option<(Rc<Theme>, u32)> {
        let (t, c) = self.clr.as_ref()?;
        let list = t.tree.find(*c, "variationClrSchemeLst")?;
        let v = t.tree.children(list, "variationClrScheme").nth(self.var_color as usize)?;
        Some((t.clone(), v))
    }

    fn variant_color(&self, k: u32) -> Option<Rgb> {
        let Some((t, v)) = self.variation() else {
            // a part without variants: the accents
            let none = self.clr.as_ref().is_some_and(|(t, c)| t.tree.find(*c, "variationClrSchemeLst").is_none());
            return if none { self.scheme_color(SCHEME[4 + k.min(5) as usize]) } else { None };
        };
        let el = t.tree.child(v, &alloc::format!("varColor{}", k + 1))?;
        let first = *t.tree.get(el)?.children.first()?;
        color_of(&t.tree, first, None, self)
    }

    // the variant has one colour (monotone="1")
    fn monotone(&self) -> bool {
        self.variation().is_some_and(|(t, v)| matches!(t.tree.attr(v, "monotone"), Some("1" | "true")))
    }

    // a quick style colour number: 0 dk1, 1 lt1, 2..7 accents, 8 background, 100.. variants (all
    // of them the variant's colour 1 when it is monotone)
    fn slice(&self, n: u32) -> Option<Rgb> {
        if !self.themed {
            return match n {
                0..=8 => Some(NO_THEME[n as usize]),
                100..=105 => Some(NO_THEME[2 + (n - 100) as usize]),
                106 => Some((0, 0, 0)),
                _ => None,
            };
        }
        match n {
            0 => self.scheme_color("dk1"),
            1 => self.scheme_color("lt1"),
            2..=7 => self.scheme_color(SCHEME[(n + 2) as usize]),
            8 => self.background().or_else(|| self.scheme_color("lt1")),
            100..=106 => self.variant_color(if self.monotone() { 0 } else { n - 100 }),
            _ => None,
        }
    }

    // the style list index of a matrix cell: 1..6 as such, 100..103 through the variant style
    fn matrix(&self, which: usize) -> u32 {
        let m = self.q[4 + which];
        if (100..=103).contains(&m) {
            if let Some((t, _)) = self.fmt.as_ref().or(self.clr.as_ref()) {
                let lst = t.ext_list("variationStyleSchemeLst");
                if lst.is_empty() {
                    return 1;
                }
                if let Some(&scheme) = lst.get(self.var_style as usize) {
                    if let Some(vs) = t.tree.children(scheme, "varStyle").nth((m - 100) as usize) {
                        let attr = ["lineIdx", "fillIdx", "effectIdx", "fontIdx"][which];
                        return t.tree.attr(vs, attr).and_then(|v| v.parse().ok()).unwrap_or(0);
                    }
                }
            }
            return 0;
        }
        m
    }

    // the format scheme for line, fill and effects (QuickStyleType, see the file header)
    fn scheme_for(&self) -> Option<&(Rc<Theme>, u32)> {
        if self.connector { self.conn.as_ref().or(self.fmt.as_ref()) } else { self.fmt.as_ref() }
    }
}

// FillColor2: see the file header.  Visio's own designs by the number of their effect scheme,
// measured over eight colours, all fill styles and the four variants (2026-12-02): the slice,
// the slice or the dark colour lighter by 30 %, the dark or the light colour -- all of the
// values, or four fifths of them at least (33, 36, 37, 41, 46, 56, 57, 59: some fill styles
// differ).  The rest of its designs mixes transforms a file does not name; there the slice is
// the closest.
fn fill_color2(cx: &Ctx) -> Option<Rgb> {
    let slice = cx.slice(cx.q[1]);
    if let Some((t, fill)) = fill_style(cx).filter(|(t, f)| t.tree.get(*f).is_some_and(|e| e.name == "pattFill")) {
        let bg = t.tree.child(fill, "bgClr").and_then(|b| t.tree.get(b)?.children.first().copied());
        if let Some(c) = bg.and_then(|el| color_of(&t.tree, el, slice, cx)) {
            return Some(c);
        }
    }
    let dark = || cx.slice(0);
    match cx.effect {
        42 | 43 | 47 | 48 | 50 => slice,
        18 | 32 | 33 | 34 | 40 | 59 => dark().map(|c| lighter(c, 0.3)),
        19 | 23 | 29 | 36 | 37 | 41 | 46 => dark(),
        56 | 57 => cx.slice(1),
        24..=28 | 30 | 31 | 35 | 38 | 44 | 45 | 51..=54 | 58 => slice,
        _ => slice.map(|c| lighter(c, 0.3)),
    }
}

// whether one of Visio's own designs gives ShapeShdwScaleFactor 0 in the style `i` without a
// shadow (measured for every number; its part does not say)
fn flat(number: u32, connector: bool, i: u32) -> bool {
    match number {
        24 | 31 | 35 | 38 => true,
        44 if connector => i < 3,
        45 => connector && i == 2,
        _ if connector => false,
        25 | 27..=29 | 43 | 46 | 50 | 52 | 53 => true,
        44 => i >= 3,
        26 | 51 => i >= 5,
        _ => false,
    }
}

// the fill style the shape's matrix chooses: an element of the scheme's fillStyleLst
fn fill_style(cx: &Ctx) -> Option<(Rc<Theme>, u32)> {
    let (t, f) = cx.scheme_for()?;
    let l = t.tree.child(*f, "fillStyleLst")?;
    let fill = *t.tree.get(l)?.children.get(cx.matrix(1).checked_sub(1)? as usize)?;
    Some((t.clone(), fill))
}

// a colour with `by` added to its luminance (0 .. 1)
fn lighter(c: Rgb, by: f64) -> Rgb {
    let (h, l, s) = rgbf_to_hls(c.0 as f64 / 255.0, c.1 as f64 / 255.0, c.2 as f64 / 255.0);
    let (r, g, b) = hls_to_rgb_f(h, (l + by).clamp(0.0, 1.0), s);
    let q = |x: f64| (math::round(x.clamp(0.0, 1.0) * 255.0)) as u8;
    (q(r), q(g), q(b))
}

// the scheme colours Visio's style lists know (see the file header)
fn in_lists(name: &str) -> bool {
    matches!(name, "dk1" | "lt1" | "accent1" | "accent2" | "accent3" | "accent4" | "accent5" | "accent6")
}

// a DrawingML colour element with its modifiers; phClr is `ph` (Some in the style lists)
fn color_of(t: &Tree, el: u32, ph: Option<Rgb>, cx: &Ctx) -> Option<Rgb> {
    let e = t.get(el)?;
    let base = match e.name.as_str() {
        "srgbClr" => hex(t.attr(el, "val")?)?,
        "sysClr" => hex(t.attr(el, "lastClr").unwrap_or("000000"))?,
        "schemeClr" => match t.attr(el, "val")? {
            "phClr" => ph?,
            v => match ph {
                Some(p) if !in_lists(v) => p,
                _ => cx.scheme_color(v)?,
            },
        },
        "prstClr" => match t.attr(el, "val")? {
            "black" => (0, 0, 0),
            "white" => (255, 255, 255),
            _ => return None,
        },
        _ => return None,
    };
    Some(modify(t, el, base))
}

// the alpha of a colour element (1 opaque)
fn alpha_of(t: &Tree, el: u32) -> f64 {
    t.child(el, "alpha").and_then(|a| t.attr(a, "val")).and_then(|v| v.parse::<f64>().ok()).map_or(1.0, |v| v / 100_000.0)
}

// the sRGB transfer curve and back
fn linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { math::pow((c + 0.055) / 1.055, 2.4) }
}

fn srgb(c: f64) -> f64 {
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * math::pow(c, 1.0 / 2.4) - 0.055 }
}

// ECMA-376 colour transforms in the order written (tint, shade, lum/sat/hue mod and off)
fn modify(t: &Tree, el: u32, c: Rgb) -> Rgb {
    let mut rgb = (c.0 as f64 / 255.0, c.1 as f64 / 255.0, c.2 as f64 / 255.0);
    let Some(e) = t.get(el) else { return c };
    for &m in &e.children {
        let Some(me) = t.get(m) else { continue };
        let v = t.attr(m, "val").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 100_000.0;
        match me.name.as_str() {
            // in linear sRGB
            "tint" | "shade" => {
                let add = if me.name == "tint" { 1.0 - v } else { 0.0 };
                let f = |c: f64| srgb((linear(c.clamp(0.0, 1.0)) * v + add).clamp(0.0, 1.0));
                rgb = (f(rgb.0), f(rgb.1), f(rgb.2));
            }
            n @ ("lumMod" | "lumOff" | "satMod" | "satOff" | "hueMod" | "hueOff") => {
                // in floating point, rounded once at the end (a Visio 16 file's computed line
                // colours: rounding each step is one off in a channel)
                let (mut h, mut l, mut s) = rgbf_to_hls(rgb.0.clamp(0.0, 1.0), rgb.1.clamp(0.0, 1.0), rgb.2.clamp(0.0, 1.0));
                match n {
                    "lumMod" => l *= v,
                    "lumOff" => l += v,
                    "satMod" => s *= v,
                    "satOff" => s += v,
                    // hue in 60000ths of a degree: the value read is /100000, so * 100000 / 60000 / 360
                    "hueMod" => h *= v,
                    _ => h += v * 100_000.0 / 60_000.0 / 360.0,
                }
                rgb = hls_to_rgb_f(math::modulus(h, 1.0), l.clamp(0.0, 1.0), s.clamp(0.0, 1.0));
            }
            _ => {}
        }
    }
    let q = |x: f64| (math::round(x.clamp(0.0, 1.0) * 255.0)) as u8;
    (q(rgb.0), q(rgb.1), q(rgb.2))
}

// the colour element of a solid fill or line element, a pattern's foreground; None for a
// gradient: its colour and transparency are the slice's (see the file header)
fn fill_color_el(t: &Tree, fill: u32) -> Option<u32> {
    let f = t.get(fill)?;
    match f.name.as_str() {
        "solidFill" => f.children.first().copied(),
        "pattFill" => t.get(t.child(fill, "fgClr")?)?.children.first().copied(),
        "ln" => fill_color_el(t, t.child(fill, "solidFill")?),
        _ => None,
    }
}

// ---- named values

#[derive(Copy, Clone, PartialEq, Debug)]
enum Prop {
    Color(u32),
    /// a variant's colour by its name (VariantColor1 is 0): not changed by a monotone variant
    Variant(u32),
    TextColor,
    FillColor,
    FillColor2,
    LineColor(bool),
    ShadowColor,
    Font(u8),
    TextStyle,
    Line(&'static str, bool),
    Fill(&'static str),
    Shadow(&'static str),
    Stop(bool, u32, u8),
    Root(&'static str),
}

// the named values ([MS-VSDX] 2.5.9.12 and the ShapeSheet reference; names in any case)
fn prop_of(name: &str) -> Option<Prop> {
    let n = name.to_ascii_lowercase();
    let line = |s: &str| -> Option<&'static str> {
        Some(match s {
            "weight" => "LineWeight",
            "pattern" => "LinePattern",
            "cap" => "LineCap",
            "rounding" => "Rounding",
            "transparency" | "colortrans" => "LineColorTrans",
            "compoundtype" => "CompoundType",
            "begin" => "BeginArrow",
            "end" => "EndArrow",
            "beginsize" => "BeginArrowSize",
            "endsize" => "EndArrowSize",
            _ => return None,
        })
    };
    if let Some(rest) = n.strip_prefix("accentcolor") {
        return match rest {
            "" => Some(Prop::Color(2)),
            d => d.parse::<u32>().ok().filter(|k| (2..=6).contains(k)).map(|k| Prop::Color(k + 1)),
        };
    }
    if let Some(d) = n.strip_prefix("variantcolor") {
        return d.parse::<u32>().ok().filter(|k| (1..=7).contains(k)).map(|k| Prop::Variant(k - 1));
    }
    for (pre, line_kind) in [("linestop", true), ("fillstop", false)] {
        if let Some(rest) = n.strip_prefix(pre) {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let k: u32 = digits.parse().ok()?;
            let what = match &rest[digits.len()..] {
                "color" => 0,
                "transparency" => 1,
                "position" => 2,
                _ => return None,
            };
            return (1..=10).contains(&k).then_some(Prop::Stop(line_kind, k - 1, what));
        }
    }
    if let Some(rest) = n.strip_prefix("connector") {
        return match rest {
            "color" => Some(Prop::LineColor(true)),
            r => line(r).map(|c| Prop::Line(c, true)),
        };
    }
    if let Some(rest) = n.strip_prefix("line") {
        match rest {
            "color" => return Some(Prop::LineColor(false)),
            "rounding" => return Some(Prop::Line("Rounding", false)),
            r => {
                if let Some(c) = line(r) {
                    return Some(Prop::Line(c, false));
                }
            }
        }
    }
    Some(match n.as_str() {
        "dark" => Prop::Color(0),
        "light" => Prop::Color(1),
        "backgroundcolor" => Prop::Color(8),
        "textcolor" | "charactercolor" => Prop::TextColor,
        "fillcolor" => Prop::FillColor,
        "fillcolor2" => Prop::FillColor2,
        "shadowcolor" => Prop::ShadowColor,
        "latinfont" => Prop::Font(0),
        "asianfont" => Prop::Font(1),
        "complexfont" => Prop::Font(2),
        "textstyle" => Prop::TextStyle,
        "filltransparency" => Prop::Fill("FillForegndTrans"),
        "filltransparencybkgnd" => Prop::Fill("FillBkgndTrans"),
        "fillpattern" => Prop::Fill("FillPattern"),
        "shadowtransparency" => Prop::Shadow("ShdwForegndTrans"),
        "shadowpattern" => Prop::Shadow("ShdwPattern"),
        "shadowstyle" | "shadowtype" => Prop::Shadow("ShapeShdwType"),
        "shadowxoffset" => Prop::Shadow("ShapeShdwOffsetX"),
        "shadowyoffset" => Prop::Shadow("ShapeShdwOffsetY"),
        "shadowmagnification" => Prop::Shadow("ShapeShdwScaleFactor"),
        "shadowdirection" => Prop::Shadow("ShapeShdwObliqueAngle"),
        "shadowblur" => Prop::Shadow("ShapeShdwBlur"),
        "linegradientenabled" => Prop::Root("LineGradientEnabled"),
        "linegradientdir" => Prop::Root("LineGradientDir"),
        "linegradientangle" => Prop::Root("LineGradientAngle"),
        "fillgradientenabled" => Prop::Fill("FillGradientEnabled"),
        "fillgradientdir" => Prop::Root("FillGradientDir"),
        "fillgradientangle" => Prop::Root("FillGradientAngle"),
        "rotategradientwithshape" => Prop::Root("RotateGradientWithShape"),
        "usegroupgradient" => Prop::Root("UseGroupGradient"),
        "beveltoptype" => Prop::Root("BevelTopType"),
        "beveltopwidth" => Prop::Root("BevelTopWidth"),
        "beveltopheight" => Prop::Root("BevelTopHeight"),
        "bevelcontourcolor" => Prop::Root("BevelContourColor"),
        "bevelcontoursize" => Prop::Root("BevelContourSize"),
        "bevelmaterial" => Prop::Root("BevelMaterialType"),
        "bevellightingtype" | "bevellighting" => Prop::Root("BevelLightingType"),
        "bevellightingangle" => Prop::Root("BevelLightingAngle"),
        "glowsize" => Prop::Root("GlowSize"),
        "glowcolor" => Prop::Root("GlowColor"),
        "glowcolortrans" | "glowtransparency" => Prop::Root("GlowColorTrans"),
        "reflectionblur" => Prop::Root("ReflectionBlur"),
        "reflectiondist" => Prop::Root("ReflectionDist"),
        "reflectionsize" => Prop::Root("ReflectionSize"),
        "reflectiontrans" => Prop::Root("ReflectionTrans"),
        "softedgessize" => Prop::Root("SoftEdgesSize"),
        "sketchamount" => Prop::Root("SketchAmount"),
        "sketchenabled" => Prop::Root("SketchEnabled"),
        "sketchfillchange" => Prop::Root("SketchFillChange"),
        "sketchlinechange" => Prop::Root("SketchLineChange"),
        "sketchlineweight" => Prop::Root("SketchLineWeight"),
        _ => return None,
    })
}

// the value THEMEVAL() stands for in a cell
fn host_prop(doc: &Document, cell: &str, addr: &CellAddr, connector: bool) -> Option<Prop> {
    if let Some(sk) = addr.section {
        let sec = doc.str(sk.name);
        let ix = match addr.row {
            Some(RowKey::Index(i)) => i,
            _ => 0,
        };
        return match (sec, cell) {
            ("Character", "Color") => Some(Prop::TextColor),
            ("Character", "Font") => Some(Prop::Font(0)),
            ("Character", "AsianFont") => Some(Prop::Font(1)),
            ("Character", "ComplexScriptFont") => Some(Prop::Font(2)),
            ("Character", "Style") => Some(Prop::TextStyle),
            ("FillGradient" | "LineGradient", c) => {
                let what = match c {
                    "GradientStopColor" => 0,
                    "GradientStopColorTrans" => 1,
                    "GradientStopPosition" => 2,
                    _ => return None,
                };
                Some(Prop::Stop(sec == "LineGradient", ix, what))
            }
            _ => None,
        };
    }
    Some(match cell {
        "LineColor" => Prop::LineColor(connector),
        "LineWeight" | "LinePattern" | "LineCap" | "Rounding" | "LineColorTrans" | "CompoundType" | "BeginArrow" | "EndArrow"
        | "BeginArrowSize" | "EndArrowSize" => Prop::Line(static_name(cell)?, connector),
        "FillForegnd" => Prop::FillColor,
        "FillBkgnd" => Prop::FillColor2,
        "FillForegndTrans" | "FillBkgndTrans" | "FillPattern" | "FillGradientEnabled" => Prop::Fill(static_name(cell)?),
        "ShdwForegnd" => Prop::ShadowColor,
        "ShdwForegndTrans" | "ShdwPattern" | "ShapeShdwType" | "ShapeShdwOffsetX" | "ShapeShdwOffsetY" | "ShapeShdwScaleFactor"
        | "ShapeShdwObliqueAngle" | "ShapeShdwBlur" => Prop::Shadow(static_name(cell)?),
        c => Prop::Root(static_name(c)?),
    })
}

// the cell names the module refers to, as 'static
fn static_name(c: &str) -> Option<&'static str> {
    const NAMES: &[&str] = &[
        "LineWeight", "LinePattern", "LineCap", "Rounding", "LineColorTrans", "CompoundType", "BeginArrow", "EndArrow", "BeginArrowSize",
        "EndArrowSize", "FillForegndTrans", "FillBkgndTrans", "FillPattern", "FillGradientEnabled", "ShdwForegndTrans", "ShdwPattern",
        "ShapeShdwType", "ShapeShdwOffsetX", "ShapeShdwOffsetY", "ShapeShdwScaleFactor", "ShapeShdwObliqueAngle", "ShapeShdwBlur",
        "LineGradientEnabled", "LineGradientDir", "LineGradientAngle", "FillGradientDir", "FillGradientAngle", "RotateGradientWithShape",
        "UseGroupGradient", "BevelTopType", "BevelTopWidth", "BevelTopHeight", "BevelBottomType", "BevelBottomWidth", "BevelBottomHeight",
        "BevelDepthColor", "BevelDepthSize", "BevelContourColor", "BevelContourSize", "BevelMaterialType", "BevelLightingType",
        "BevelLightingAngle", "GlowSize", "GlowColor", "GlowColorTrans", "ReflectionBlur", "ReflectionDist", "ReflectionSize",
        "ReflectionTrans", "SoftEdgesSize", "SketchAmount", "SketchEnabled", "SketchFillChange", "SketchLineChange", "SketchLineWeight",
        "SketchSeed", "ShapeShdwShow", "LineColor", "FillForegnd", "FillBkgnd", "ShdwForegnd", "TextBkgnd", "TextBkgndTrans",
    ];
    NAMES.iter().find(|n| **n == c).copied()
}

// the root style sheet's value of a cell (the "No Style" style, ID 0)
fn root(ev: &mut Ev, addr: CellAddr) -> Val {
    match ev.doc.style_by_id(0) {
        Some(st) => cell_value(ev.doc, ev.run, SheetRef::Style(st), &addr),
        None => Val::Num(0.0),
    }
}

fn root_single(ev: &mut Ev, name: &str) -> Val {
    match ev.doc.sym(name) {
        Some(c) => root(ev, CellAddr::single(c)),
        None => Val::Num(0.0),
    }
}

fn root_char(ev: &mut Ev, name: &str) -> Val {
    match (ev.doc.sym("Character"), ev.doc.sym(name)) {
        (Some(s), Some(c)) => root(ev, CellAddr::row(SecKey::one(s), RowKey::Index(0), c)),
        _ => Val::Num(0.0),
    }
}

const EMU: f64 = 914_400.0;

fn attr_num(t: &Tree, el: u32, a: &str) -> Option<f64> {
    t.attr(el, a)?.parse().ok()
}

// the luminance fix of QuickStyleVariation ([MS-VSDX] 2.4.4.278): a colour too close to
// the background gives way
fn contrast(ev: &mut Ev, cx: &Ctx, which: u32, c: Rgb) -> Rgb {
    if cx.q[9] & which == 0 {
        return c;
    }
    let Some(bg) = cx.slice(8) else { return c };
    let l = |x: Rgb| super::color::rgb_to_hsl(x.0, x.1, x.2).2;
    if (l(bg) - l(c)).abs() >= 40 {
        return c;
    }
    if l(bg) <= 175 {
        return (255, 255, 255);
    }
    let _ = ev;
    let cands = [cx.slice(cx.q[1]), cx.slice(cx.q[0])];
    cands.into_iter().flatten().max_by_key(|x| (l(*x) - l(bg)).abs()).unwrap_or(c)
}

fn rgb(c: Rgb) -> Val {
    Val::Color(Color::Rgb(c.0, c.1, c.2))
}

// the themed value of a property (None: the theme has none; the caller falls back)
fn themed_value(ev: &mut Ev, cx: &Ctx, p: Prop) -> Option<Val> {
    match p {
        Prop::Color(n) => cx.slice(n).map(rgb),
        Prop::Variant(k) => cx.variant_color(k).map(rgb),
        Prop::LineColor(_) => {
            let slice = cx.slice(cx.q[0])?;
            // "ConnectorColor" chooses the scheme as "LineColor" does (QuickStyleType)
            let scheme = cx.scheme_for();
            let i = cx.matrix(0);
            let c = scheme.and_then(|(t, f)| {
                let l = t.tree.child(*f, "lnStyleLst")?;
                let ln = t.tree.children(l, "ln").nth(i.checked_sub(1)? as usize)?;
                let el = fill_color_el(&t.tree, ln)?;
                color_of(&t.tree, el, Some(slice), cx)
            });
            let c = c.unwrap_or(slice);
            Some(rgb(contrast(ev, cx, 4, c)))
        }
        Prop::FillColor2 => fill_color2(cx).map(rgb),
        Prop::FillColor => {
            let slice = cx.slice(cx.q[1])?;
            let c = fill_style(cx).and_then(|(t, fill)| {
                let el = fill_color_el(&t.tree, fill)?;
                color_of(&t.tree, el, Some(slice), cx)
            });
            let c = c.unwrap_or(slice);
            Some(rgb(contrast(ev, cx, 8, c)))
        }
        Prop::ShadowColor => {
            // the effect style's shadow colour; without a shadow there black (the files)
            let slice = cx.slice(cx.q[2])?;
            let i = cx.matrix(2);
            let c = cx.scheme_for().and_then(|(t, f)| {
                let l = t.tree.child(*f, "effectStyleLst")?;
                let es = t.tree.children(l, "effectStyle").nth(i.checked_sub(1)? as usize);
                if es.is_none() && cx.connector {
                    return None;
                }
                match es.and_then(|es| t.tree.find(es, "outerShdw")) {
                    Some(sh) => {
                        let el = *t.tree.get(sh)?.children.first()?;
                        color_of(&t.tree, el, Some(slice), cx)
                    }
                    None => Some((0, 0, 0)),
                }
            });
            Some(rgb(c.unwrap_or(slice)))
        }
        Prop::TextColor => {
            let slice = cx.slice(cx.q[3])?;
            let i = cx.matrix(3);
            let c = font_props(cx, i).and_then(|(t, fp)| {
                let col = t.tree.child(fp, "color")?;
                let el = *t.tree.get(col)?.children.first()?;
                color_of(&t.tree, el, Some(slice), cx)
            });
            Some(rgb(contrast(ev, cx, 2, c.unwrap_or(slice))))
        }
        Prop::TextStyle => {
            let i = cx.matrix(3);
            let (t, fp) = font_props(cx, i)?;
            attr_num(&t.tree, fp, "style").map(Val::Num)
        }
        Prop::Font(k) => {
            let (t, f) = cx.font.as_ref()?;
            let face_of = |which: &str| -> Option<&str> {
                let el = t.tree.child(t.tree.child(*f, which)?, ["latin", "ea", "cs"][k as usize])?;
                t.tree.attr(el, "typeface").filter(|v| !v.is_empty())
            };
            face_of("minorFont").or_else(|| face_of("majorFont")).map(|face| Val::Font(Rc::from(face)))
        }
        Prop::Line(cell, _) => line_value(cx, cell),
        Prop::Fill(cell) => {
            let i = cx.matrix(1);
            if i == 0 {
                return None;
            }
            let (t, f) = cx.scheme_for()?;
            let tr = &t.tree;
            let l = tr.child(*f, "fillStyleLst")?;
            let fill = *tr.get(l)?.children.get(i as usize - 1)?;
            match cell {
                "FillPattern" => {
                    let props = t.ext_list("fillStyles");
                    props.get(i as usize - 1).and_then(|&fp| attr_num(tr, fp, "pattern")).map(Val::Num)
                }
                "FillGradientEnabled" => Some(Val::bool(tr.get(fill)?.name == "gradFill")),
                "FillForegndTrans" | "FillBkgndTrans" => {
                    Some(Val::Num(fill_color_el(tr, fill).map_or(0.0, |el| 1.0 - alpha_of(tr, el))))
                }
                _ => None,
            }
        }
        Prop::Shadow(cell) => {
            // the type is 1 in every design
            let root = (cell == "ShapeShdwType").then_some(Val::Num(1.0));
            let i = cx.matrix(2);
            if i == 0 {
                return root;
            }
            let (t, f) = cx.scheme_for()?;
            let tr = &t.tree;
            let l = tr.child(*f, "effectStyleLst")?;
            let es = tr.children(l, "effectStyle").nth(i as usize - 1);
            if es.is_none() && cx.connector {
                return root;
            }
            // no shadow there (an innerShdw, type 3 in Visio, is not drawn: taken as none)
            let Some(s) = es.and_then(|es| tr.find(es, "outerShdw")) else {
                let number = if cx.connector { cx.connectors } else { cx.effect };
                return match cell {
                    _ if !(1..=59).contains(&number) => root.or(Some(Val::Num(0.0))),
                    "ShdwPattern" => Some(Val::Num(0.0)),
                    "ShapeShdwScaleFactor" if flat(number, cx.connector, i) => Some(Val::Num(0.0)),
                    "ShapeShdwType" if cx.connector => None,
                    _ => root,
                };
            };
            // a map other than a plain magnification is an oblique shadow: its height sy, its
            // lean kx (taken in radians, not its tangent)
            let sy = attr_num(tr, s, "sy").unwrap_or(100_000.0) / 100_000.0;
            let sx = attr_num(tr, s, "sx").unwrap_or(100_000.0) / 100_000.0;
            let kx = attr_num(tr, s, "kx").unwrap_or(0.0) / 60_000.0 * core::f64::consts::PI / 180.0;
            match cell {
                "ShapeShdwType" => Some(Val::Num(if sx == sy && kx == 0.0 { 1.0 } else { 2.0 })),
                "ShdwPattern" => Some(Val::Num(1.0)),
                "ShapeShdwOffsetX" | "ShapeShdwOffsetY" => {
                    let dist = attr_num(tr, s, "dist").unwrap_or(0.0) / EMU;
                    let dir = attr_num(tr, s, "dir").unwrap_or(0.0) / 60_000.0 * core::f64::consts::PI / 180.0;
                    let (sn, cs) = math::sincos(dir);
                    Some(Val::Num(if cell == "ShapeShdwOffsetX" { dist * cs } else { -dist * sn }))
                }
                "ShapeShdwBlur" => Some(Val::Num(attr_num(tr, s, "blurRad").unwrap_or(0.0) / EMU)),
                "ShapeShdwScaleFactor" => Some(Val::Num(if kx == 0.0 { sy } else { math::sqrt(sy * sy + kx * kx) })),
                "ShapeShdwObliqueAngle" => Some(Val::Num(if kx == 0.0 { 0.0 } else { -math::atan2(kx, sy) })),
                "ShdwForegndTrans" => {
                    let el = *tr.get(s)?.children.first()?;
                    Some(Val::Num(1.0 - alpha_of(tr, el)))
                }
                _ => None,
            }
        }
        Prop::Stop(line, k, what) => {
            let (t, f) = cx.scheme_for()?;
            let tr = &t.tree;
            let i = cx.matrix(if line { 0 } else { 1 });
            let style = if line {
                let l = tr.child(*f, "lnStyleLst")?;
                let ln = tr.children(l, "ln").nth(i.checked_sub(1)? as usize)?;
                tr.child(ln, "gradFill")?
            } else {
                let l = tr.child(*f, "fillStyleLst")?;
                *tr.get(l)?.children.get(i.checked_sub(1)? as usize)?
            };
            let gs = tr.child(style, "gsLst")?;
            let stop = tr.children(gs, "gs").nth(k as usize)?;
            match what {
                2 => attr_num(tr, stop, "pos").map(|p| Val::Num(p / 100_000.0)),
                w => {
                    let el = *tr.get(stop)?.children.first()?;
                    let slice = cx.slice(cx.q[if line { 0 } else { 1 }])?;
                    if w == 0 {
                        color_of(tr, el, Some(slice), cx).map(rgb)
                    } else {
                        Some(Val::Num(1.0 - alpha_of(tr, el)))
                    }
                }
            }
        }
        Prop::Root(_) => None,
    }
}

// a line cell of the entry of the line lists the shape's matrix chooses (Prop::Line)
fn line_value(cx: &Ctx, cell: &str) -> Option<Val> {
    let i = cx.matrix(0);
    if i == 0 {
        return None;
    }
    let (t, f) = cx.scheme_for()?;
    let is_conn = cx.conn.as_ref().is_some_and(|c| Rc::ptr_eq(&c.0, t) && c.1 == *f);
    let l = t.tree.child(*f, "lnStyleLst")?;
    let ln = t.tree.children(l, "ln").nth(i as usize - 1)?;
    // Visio's lists have an entry for matrix 0 first: matrix i is entry i
    let ex = t.ext_list(if is_conn { "fmtConnectorSchemeLineStyles" } else { "fmtSchemeLineStyles" });
    let line_ex = ex.get(i as usize).and_then(|&ls| t.tree.child(ls, "lineEx"));
    let tr = &t.tree;
    let exn = |a: &str| line_ex.and_then(|e| attr_num(tr, e, a));
    match cell {
        "LineWeight" => attr_num(tr, ln, "w").map(|w| Val::Num(w / EMU)),
        // Visio: 0 round, 1 square (ends at the point), 2 extended (half the weight beyond)
        // [MS-VSDX] 0 rounded, 1 square (ends at the point), 2 extended; a missing cap
        // is flat (Office's notes on ECMA-376)
        "LineCap" => Some(Val::Num(match tr.attr(ln, "cap").unwrap_or("flat") {
            "rnd" => 0.0,
            "sq" => 2.0,
            _ => 1.0,
        })),
        "CompoundType" => tr.attr(ln, "cmpd").map(|c| Val::Num(match c {
            "dbl" => 1.0,
            "thickThin" => 2.0,
            "thinThick" => 3.0,
            "tri" => 4.0,
            _ => 0.0,
        })),
        "LineColorTrans" => {
            Some(Val::Num(fill_color_el(tr, ln).map_or(0.0, |el| 1.0 - alpha_of(tr, el))))
        }
        "LinePattern" => exn("pattern").map(Val::Num),
        "Rounding" => exn("rndg").map(|r| Val::Num(r / EMU)),
        "BeginArrow" | "EndArrow" if cx.connector && !cx.ends => Some(Val::Num(0.0)),
        "BeginArrow" => exn("start").map(Val::Num),
        "EndArrow" => exn("end").map(Val::Num),
        "BeginArrowSize" => exn("startSize").map(Val::Num),
        "EndArrowSize" => exn("endSize").map(Val::Num),
        _ => None,
    }
}

/// (JD28 follow-up) the line of the document's style "Connector" on `page`, as a dynamic connector
/// shows it there: BeginArrow, BeginArrowSize, EndArrow, EndArrowSize and LineWeight (inches).
/// Visio's router keeps bends and obstacles off by these line ends (glue::opts_for), whatever a
/// connector's own cells say (measured in Visio 16, 2026-12-03).  A cell of the style that is
/// THEMEVAL() takes the page's connector scheme -- the entry of the style's QuickStyleLineMatrix
/// -- unthemed (a theme index 0, no theme part) or without an entry the root style's value; any
/// other cell its value.  None: the document has no style "Connector".  `parts` gives the
/// document's theme parts, asked only when a cell is themed.
pub(crate) fn connector_line(doc: &Document, page: SheetRef, parts: &mut dyn FnMut() -> Vec<Rc<Theme>>) -> Option<[f64; 5]> {
    const CELLS: [&str; 5] = ["BeginArrow", "BeginArrowSize", "EndArrow", "EndArrowSize", "LineWeight"];
    let style = SheetRef::Style(doc.style_by_name_u("Connector")?);
    let num_of = |sheet: SheetRef, name: &str| doc.sym(name).and_then(|c| doc.resolve(sheet, &CellAddr::single(c)).num());
    let root = |name: &str| doc.style_by_id(0).and_then(|r| num_of(SheetRef::Style(r), name));
    let mut cx: Option<Option<Ctx>> = None;
    let mut out = [0.0, 2.0, 0.0, 2.0, 0.0];
    for (k, name) in CELLS.into_iter().enumerate() {
        let Some(sym) = doc.sym(name) else { continue };
        let r = doc.resolve(style, &CellAddr::single(sym));
        let themed = match r.formula() {
            Formula::Expr(f) => is_plain_themeval(doc.str(f)),
            _ => false,
        };
        let v = if themed {
            let cx = cx.get_or_insert_with(|| page_ctx(doc, page, style, parts()));
            cx.as_ref().and_then(|cx| line_value(cx, name)).and_then(|v| v.num(Axis::X).ok()).or_else(|| root(name))
        } else {
            r.num()
        };
        if let Some(v) = v.filter(|v| v.is_finite()) {
            out[k] = v;
        }
    }
    Some(out)
}

// "THEMEVAL()", spaces and case aside
fn is_plain_themeval(f: &str) -> bool {
    let t: String = f.chars().filter(|c| !c.is_whitespace()).collect();
    t.eq_ignore_ascii_case("THEMEVAL()")
}

// the theme context of a dynamic connector of the style `style` on `page` (None: unthemed), as
// make_ctx_with makes it for a sheet, without a calculation
fn page_ctx(doc: &Document, page: SheetRef, style: SheetRef, parts: Vec<Rc<Theme>>) -> Option<Ctx> {
    let num_of = |sheet: SheetRef, name: &str| doc.sym(name).and_then(|c| doc.resolve(sheet, &CellAddr::single(c)).num());
    let index = |name: &str| match num_of(page, name).unwrap_or(0.0) {
        v if v == 65534.0 => 0,
        v => v.clamp(0.0, 65535.0) as u32,
    };
    let ids = [index("ThemeIndex"), index("ColorSchemeIndex"), index("EffectSchemeIndex"), index("ConnectorSchemeIndex"), index("FontSchemeIndex")];
    if ids.contains(&0) || parts.is_empty() {
        return None;
    }
    let exact = parts.iter().find(|p| p.is_exactly(&ids, None)).cloned();
    let of = |get: fn(&Theme) -> Option<u32>| exact.as_ref().and_then(|p| get(p).map(|el| (p.clone(), el)));
    let mut q = [0u32; 10];
    q[4] = num_of(style, "QuickStyleLineMatrix").unwrap_or(0.0).clamp(0.0, 65535.0) as u32;
    Some(Ctx {
        themed: true,
        clr: of(|t| t.clr).or_else(|| pick(&parts, ids[1], |t| (t.clr, t.clr_id))),
        custom: None,
        font: None,
        fmt: of(|t| t.fmt).or_else(|| pick(&parts, ids[2], |t| (t.fmt, t.fmt_id))),
        conn: of(|t| t.conn).or_else(|| pick(&parts, ids[3], |t| (t.conn, t.conn_id))),
        effect: ids[2],
        connectors: ids[3],
        var_color: index("VariationColorIndex"),
        var_style: index("VariationStyleIndex"),
        embellishment: index("EmbellishmentIndex"),
        q,
        connector: true,
        ends: true,
    })
}

/// (JD28 follow-up) the document's theme parts, parsed (for connector_line without an engine)
pub(crate) fn parse_parts(doc: &Document) -> Vec<Rc<Theme>> {
    doc.themes.iter().map(|t| Rc::new(Theme::parse(&t.data))).collect()
}

fn font_props(cx: &Ctx, i: u32) -> Option<(Rc<Theme>, u32)> {
    let (t, _) = cx.fmt.as_ref().or(cx.clr.as_ref())?;
    let list = t.ext_list(if cx.connector { "connectorFontStyles" } else { "fontStyles" });
    let fp = *list.get(i.checked_sub(1)? as usize)?;
    Some((t.clone(), fp))
}

// the value without a theme: THEMEVAL() the root style's value of its cell, a name the
// "No Theme" colour or the root style's cell
fn unthemed(ev: &mut Ev, cx: &Ctx, p: Prop, addr: Option<CellAddr>) -> Val {
    if let Some(a) = addr {
        return root(ev, a);
    }
    match p {
        Prop::Color(n) => cx.slice(n).map_or(Val::Num(0.0), rgb),
        Prop::Variant(k) => cx.slice(100 + k).map_or(Val::Num(0.0), rgb),
        Prop::TextColor => rgb((0, 0, 0)),
        Prop::FillColor => rgb((0x96, 0xaf, 0xcf)),
        Prop::FillColor2 => rgb((0xbf, 0xce, 0xe1)),
        Prop::LineColor(_) => rgb((0x1f, 0x47, 0x7d)),
        Prop::ShadowColor => rgb((0x46, 0x46, 0x46)),
        Prop::Font(k) => root_char(ev, ["Font", "AsianFont", "ComplexScriptFont"][k as usize]),
        Prop::TextStyle => root_char(ev, "Style"),
        Prop::Line(c, _) | Prop::Fill(c) | Prop::Shadow(c) | Prop::Root(c) => root_single(ev, c),
        Prop::Stop(..) => Val::Num(0.0),
    }
}

pub(crate) fn call(ev: &mut Ev, f: Func, a: &[u32]) -> R {
    match f {
        Func::ThemeVal => themeval(ev, a),
        Func::ThemeProp => {
            if a.len() != 1 {
                return Err(CellError::Value);
            }
            let name = ev.text(a[0])?.to_ascii_lowercase();
            let cx = make_ctx_with(ev, false);
            if name != "multiformat" && name != "embellishment" {
                return Err(CellError::Value);
            }
            if !cx.themed {
                return Ok(Val::Num(0.0));
            }
            if name == "embellishment" {
                if cx.embellishment != 0 {
                    return Ok(Val::Num(cx.embellishment as f64));
                }
                let v = cx.fmt.as_ref().or(cx.clr.as_ref()).and_then(|(t, _)| {
                    let lst = t.ext_list("variationStyleSchemeLst");
                    attr_num(&t.tree, *lst.get(cx.var_style as usize)?, "embellishment")
                });
                return Ok(Val::Num(v.unwrap_or(0.0)));
            }
            // several colours unless the variant is monotone (the files: no monotone attribute
            // gives MultiFormat true)
            Ok(Val::bool(!cx.monotone()))
        }
        Func::IsThemed => {
            let cx = ctx(ev);
            Ok(Val::bool(cx.themed))
        }
        Func::CellIsThemed => {
            if a.len() != 1 {
                return Err(CellError::Value);
            }
            Ok(Val::bool(ev.truth(a[0])?))
        }
        Func::ThemeRestore => Ok(Val::Num(0.0)),
        _ => Err(CellError::Value),
    }
}

fn themeval(ev: &mut Ev, a: &[u32]) -> R {
    if a.len() > 2 {
        return Err(CellError::Value);
    }
    let cx = ctx(ev);
    if a.is_empty() {
        // the cell's own theme value; V stores "Themed"
        let doc = ev.doc;
        let addr = CellAddr { section: None, row: None, cell: ev.cell };
        let host_addr = super::eval::host_addr(ev);
        let cell = doc.str(ev.cell);
        let Some(p) = host_prop(doc, cell, host_addr.as_ref().unwrap_or(&addr), cx.connector) else {
            return Err(CellError::Value);
        };
        let v = if cx.themed { themed_value(ev, &cx, p) } else { None };
        let v = match v {
            Some(v) => v,
            None => unthemed(ev, &cx, p, host_addr),
        };
        return Ok(Val::Themed(Rc::new(v)));
    }
    // a name or a quick style colour number
    let arg = ev.eval(a[0])?;
    let p = match arg.plain() {
        Val::Str(s) => prop_of(s).ok_or(CellError::Value)?,
        v => Prop::Color(v.num(Axis::X)?.clamp(0.0, 65535.0) as u32),
    };
    let has_default = a.len() == 2 && ev.node(a[1]) != Node::Missing;
    if cx.themed {
        if let Some(v) = themed_value(ev, &cx, p) {
            return Ok(v);
        }
    }
    // a font the theme lacks (typeface "") or a font number as default: the root style's font
    // (the files: THEMEVAL("ComplexFont",4) is "Calibri" with and without a theme; Visio's
    // font numbers belong to the machine)
    if let Prop::Font(_) = p {
        let numeric = has_default && !matches!(ev.eval(a[1]), Ok(Val::Str(_)));
        if cx.themed || numeric || !has_default {
            return Ok(root_char(ev, "Font"));
        }
    }
    if has_default {
        return ev.eval(a[1]);
    }
    Ok(unthemed(ev, &cx, p, None))
}

// apply -- a design or a variant on a page or on every page (TH-02, TH-04)
//
//   apply(tx, eng, id, part, scope, variant)   the design whose theme part is `part` (its
//                                              scheme number `id`) with a variant 0 .. 3
//   set_variant(tx, eng, scope, variant)       another variant of the design the pages have
//   remove(tx, eng, scope)                     no design ("Kein Design": the index cells 0)
//   page_design(doc, page) -> Some((id, variant))
//   part_id(bytes) / find_part(doc, id)        the scheme number of a theme part, and back
//   Ids::of_part(bytes) / page_ids(doc, page)  (JD22) the five numbers of a part or a page
//   page_part(doc, page)                       (JD22) the part a page shows
//   set_color_use(tx, sheet, guid)             (JD22) ColorSchemeIndex = USE("{GUID}"), 65535
//
// What applying does, in one transaction (one undo step; a live preview is that transaction
// taken back):
// 1. The theme part goes into the document: a part with the same scheme number is replaced,
//    else it is added as /visio/theme/themeN.xml.  Parts of JFLib's own designs that no page
//    or shape names any more are dropped again; parts read from a file (Visio's designs) stay
//    -- they are shown, kept and saved, never shipped.
// 2. Each page of the scope gets the scheme numbers of the part's components in ThemeIndex,
//    ColorSchemeIndex, EffectSchemeIndex, ConnectorSchemeIndex and FontSchemeIndex (the own
//    designs use one number for all; Visio's parts mix them), the variant in
//    VariationColorIndex and VariationStyleIndex, EmbellishmentIndex 0 (the variant's).
// 3. Each shape of these pages (also inside groups) loses its own formatting of the cells a
//    design sets, so that the theme shows -- as Visio does: a design overrides formatting made
//    by hand.  Kept are: cells whose formula is protected (THEMEGUARD or GUARD at the top),
//    cells of a kind the shape locks (LockThemeColors: colours; LockThemeEffects: line, fill
//    and shadow properties; LockThemeFonts: typeface and font style; LockThemeConnectors:
//    the line of a connector), the shape's own index cells while LockThemeIndex is set, and
//    the QuickStyle cells (they choose within any design).  Removing a cell lets the shape
//    inherit again -- from its master or its style.
// 4. The engine forgets the parsed theme parts and recalculates the pages and their shapes.
//
// (JD22 designs) Parts are told apart by their five scheme numbers (Ids: the theme, colours,
// effects, connectors, fonts, and a custom colour scheme's GUID), not by the theme's number
// alone: a page that mixes components (design::parts) has a part of its own with exactly its
// numbers, as Visio writes it.  Installing replaces the part with the same five numbers, else
// adds one.  Pruning drops a part of JFLib's (a theme number from FIRST_ID on, or a mixed part
// JFDiagrammer made, marked by design::parts::MIX_MARK) when no sheet names its five numbers and
// no sheet needs one of its components that no kept part has; parts read from a file stay.  A
// design whose colour scheme is a custom one (65535 and a GUID) gives ColorSchemeIndex the
// formula USE("{GUID}") with the value 65535, as Visio stores it.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::{Formula, Value};
use crate::document::{Document, Owner, PageRef, ShapeRef, SheetRef, Theme};
use crate::edit::{EditError, Transaction};
use crate::formula::{same_guid, use_argument, Engine, CUSTOM};
use crate::render::ThemeInfo;
use crate::sheet::{CellAddr, SecKey};

use super::FIRST_ID;

/// (JD22 designs) the five scheme numbers of a theme part or a sheet, in the order of
/// INDEX_CELLS (0: none), and the GUID of a custom colour scheme (colours 65535)
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Ids {
    pub ids: [u32; 5],
    pub guid: Option<String>,
}

impl Ids {
    /// the numbers of a theme part (None: no theme part, no scheme numbers)
    pub fn of_part(data: &[u8]) -> Option<Ids> {
        let th = crate::formula::Theme::parse(data);
        let s = th.scheme_ids();
        if s.iter().all(|v| v.is_none()) {
            return None;
        }
        Some(Ids { ids: s.map(|v| v.unwrap_or(0)), guid: th.custom_guid().map(String::from) })
    }

    /// the same five numbers (and the same custom colour scheme)
    pub fn same(&self, o: &Ids) -> bool {
        self.ids == o.ids && (self.ids[1] != CUSTOM || same_guid(self.guid.as_deref(), o.guid.as_deref()))
    }

    /// component k (0 .. 4, INDEX_CELLS) has the number `want` names
    pub fn provides(&self, k: usize, want: &Ids) -> bool {
        want.ids[k] != 0 && self.ids[k] == want.ids[k] && (k != 1 || want.ids[1] != CUSTOM || same_guid(self.guid.as_deref(), want.guid.as_deref()))
    }

    /// the components come from more than one design
    pub fn mixed(&self) -> bool {
        self.ids.iter().any(|&i| i != self.ids[0])
    }
}

/// (JD22 designs) the numbers a page names (None: no design, ThemeIndex 0)
pub fn page_ids(doc: &Document, page: PageRef) -> Option<Ids> {
    let ids = sheet_ids(doc, SheetRef::Page(page), None)?;
    (ids.ids[0] != 0).then_some(ids)
}

// the numbers of a sheet; 65534 is the page's (None: all 0)
fn sheet_ids(doc: &Document, sheet: SheetRef, page: Option<&Ids>) -> Option<Ids> {
    let mut out = Ids::default();
    for (k, n) in INDEX_CELLS.iter().enumerate() {
        let v = num(doc, sheet, n).unwrap_or(0.0);
        out.ids[k] = if v == 65534.0 {
            page.map_or(0, |p| p.ids[k])
        } else if (0.0..=65535.0).contains(&v) {
            v as u32
        } else {
            0
        };
        if k == 1 && v == 65534.0 {
            out.guid = page.and_then(|p| p.guid.clone());
        } else if k == 1 && out.ids[1] == CUSTOM {
            out.guid = color_use(doc, sheet);
        }
    }
    out.ids.iter().any(|&i| i != 0).then_some(out)
}

// the GUID the ColorSchemeIndex formula USE("{GUID}") names
fn color_use(doc: &Document, sheet: SheetRef) -> Option<String> {
    let c = doc.sym("ColorSchemeIndex")?;
    match doc.resolve(sheet, &CellAddr::single(c)).formula() {
        Formula::Expr(s) => use_argument(doc.str(s)),
        _ => None,
    }
}

/// (JD22 designs) the index into Document::themes of the part a page shows: the one with
/// exactly its numbers, else the one of its ThemeIndex (find_part)
pub fn page_part(doc: &Document, page: PageRef) -> Option<usize> {
    let ids = page_ids(doc, page)?;
    doc.themes.iter().position(|t| Ids::of_part(&t.data).is_some_and(|x| x.same(&ids))).or_else(|| find_part(doc, ids.ids[0]))
}

/// (JD22 designs) ColorSchemeIndex = USE("{GUID}") with Visio's value 65535
pub fn set_color_use(tx: &mut Transaction, sheet: SheetRef, guid: &str) -> Result<(), EditError> {
    let a = tx.single("ColorSchemeIndex");
    let f = format!("USE(\"{guid}\")");
    let same = matches!(tx.doc().resolve(sheet, &a).formula(), Formula::Expr(s) if tx.doc().str(s) == f);
    if !same {
        tx.force_formula(sheet, &a, &f)?;
    }
    tx.set_result(sheet, &a, Value::Num(CUSTOM as f64), None)
}

/// which pages a design goes to
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    /// one page (with the galleries' background page behind it, background::target)
    Page(PageRef),
    /// every page, foreground and background
    All,
}

/// the index cells that choose the design's parts
pub const INDEX_CELLS: [&str; 5] = ["ThemeIndex", "ColorSchemeIndex", "EffectSchemeIndex", "ConnectorSchemeIndex", "FontSchemeIndex"];

/// the index cells of the variant
pub const VARIANT_CELLS: [&str; 2] = ["VariationColorIndex", "VariationStyleIndex"];

// the cells a design sets, by the lock that keeps them
const COLORS: [&str; 4] = ["LineColor", "FillForegnd", "FillBkgnd", "ShdwForegnd"];
const LINE: [&str; 10] =
    ["LineWeight", "LinePattern", "LineCap", "Rounding", "CompoundType", "LineColorTrans", "BeginArrow", "EndArrow", "BeginArrowSize", "EndArrowSize"];
const EFFECTS: [&str; 12] = [
    "FillPattern", "FillForegndTrans", "FillBkgndTrans", "FillGradientEnabled", "ShdwPattern", "ShdwForegndTrans", "ShapeShdwType",
    "ShapeShdwOffsetX", "ShapeShdwOffsetY", "ShapeShdwScaleFactor", "ShapeShdwBlur", "ShapeShdwObliqueAngle",
];
const CHAR_COLORS: [&str; 1] = ["Color"];
const CHAR_FONTS: [&str; 4] = ["Font", "AsianFont", "ComplexScriptFont", "Style"];

/// the scheme number of a theme part (its vt:themeScheme), None without one
pub fn part_id(data: &[u8]) -> Option<u32> {
    ThemeInfo::parse(data)?.scheme_ids[3]
}

/// the index into Document::themes of the part with this scheme number (a part whose
/// components all have it first: a mixed part names the theme too)
pub fn find_part(doc: &Document, id: u32) -> Option<usize> {
    let pure = doc.themes.iter().position(|t| Ids::of_part(&t.data).is_some_and(|x| x.ids[0] == id && !x.mixed()));
    pure.or_else(|| doc.themes.iter().position(|t| part_id(&t.data) == Some(id)))
}

pub(crate) fn num(doc: &Document, sheet: SheetRef, name: &str) -> Option<f64> {
    let c = doc.sym(name)?;
    doc.resolve(sheet, &CellAddr::single(c)).num()
}

/// the design a page shows: its ThemeIndex and VariationColorIndex (None: no design)
pub fn page_design(doc: &Document, page: PageRef) -> Option<(u32, u32)> {
    let ps = SheetRef::Page(page);
    let id = num(doc, ps, "ThemeIndex").filter(|v| *v > 0.0 && *v < 65534.0)? as u32;
    let var = num(doc, ps, "VariationColorIndex").filter(|v| (0.0..4.0).contains(v)).unwrap_or(0.0) as u32;
    Some((id, var))
}

pub(crate) fn pages_of(doc: &Document, scope: Scope) -> Vec<PageRef> {
    match scope {
        // (JD22) with the page of its background and border, as Visio's Page.SetTheme does
        Scope::Page(p) => core::iter::once(p).chain(crate::background::target(doc, p).filter(|&b| b != p)).collect(),
        Scope::All => doc.pages().collect(),
    }
}

// the part goes in: it replaces one with its five numbers, else it is added as themeN.xml
pub(crate) fn install(tx: &mut Transaction, data: &[u8]) -> Result<(), EditError> {
    let mut themes = tx.doc().themes.clone();
    let ids = Ids::of_part(data);
    match themes.iter().position(|t| matches!((&ids, Ids::of_part(&t.data)), (Some(a), Some(b)) if a.same(&b))) {
        Some(i) if themes[i].data == data => return Ok(()),
        Some(i) => themes[i].data = data.to_vec(),
        None => {
            let name = {
                let doc = tx.doc();
                (1..)
                    .map(|n| alloc::format!("/visio/theme/theme{n}.xml"))
                    .find(|nm| !themes.iter().any(|t| doc.str(t.part).eq_ignore_ascii_case(nm)))
                    .unwrap_or_default()
            };
            let part = tx.intern(&name);
            themes.push(Theme { part, data: data.to_vec() });
        }
    }
    tx.set_themes(themes)
}

// the numbers any page or shape names
fn used_ids(doc: &Document) -> Vec<Ids> {
    let mut out: Vec<Ids> = Vec::new();
    for p in doc.pages() {
        let page = sheet_ids(doc, SheetRef::Page(p), None);
        let mut found: Vec<Ids> = page.iter().cloned().collect();
        for s in doc.all_shapes(Owner::Page(p)) {
            found.extend(sheet_ids(doc, SheetRef::Shape(s), page.as_ref()));
        }
        for f in found {
            if !out.iter().any(|o| o.same(&f)) {
                out.push(f);
            }
        }
    }
    out
}

// a part JFLib may drop: an own design's (its theme number from FIRST_ID on) or a mixed part
// JFDiagrammer made
fn droppable(data: &[u8], ids: &Ids) -> bool {
    ids.ids[0] >= FIRST_ID && ids.ids[0] < 65534 || super::parts::is_mix(data)
}

// drop the parts of JFLib nobody needs (see the module comment); Page::theme indices follow
pub(crate) fn prune(tx: &mut Transaction) -> Result<(), EditError> {
    let doc = tx.doc();
    let used = used_ids(doc);
    let info: Vec<Option<Ids>> = doc.themes.iter().map(|t| Ids::of_part(&t.data)).collect();
    let can_drop: Vec<bool> = doc.themes.iter().zip(&info).map(|(t, i)| i.as_ref().is_some_and(|i| droppable(&t.data, i))).collect();
    let mut keep: Vec<bool> = can_drop.iter().map(|d| !d).collect();
    // a part with exactly the numbers of a sheet (the first of equal ones)
    for i in 0..info.len() {
        let Some(me) = info[i].as_ref().filter(|_| can_drop[i]) else { continue };
        let twin = (0..i).any(|j| keep[j] && info[j].as_ref().is_some_and(|o| o.same(me)));
        if !twin && used.iter().any(|u| u.same(me)) {
            keep[i] = true;
        }
    }
    // every component a sheet names, from some kept part
    for u in &used {
        for k in 0..5 {
            if u.ids[k] == 0 || (0..info.len()).any(|j| keep[j] && info[j].as_ref().is_some_and(|o| o.provides(k, u))) {
                continue;
            }
            if let Some(j) = (0..info.len()).find(|&j| info[j].as_ref().is_some_and(|o| o.provides(k, u))) {
                keep[j] = true;
            }
        }
    }
    if keep.iter().all(|k| *k) {
        return Ok(());
    }
    let mut map = Vec::with_capacity(keep.len());
    let mut n = 0u32;
    for k in &keep {
        map.push(k.then_some(n));
        n += u32::from(*k);
    }
    let fixes: Vec<(PageRef, Option<u32>)> = doc
        .pages()
        .filter_map(|p| {
            let t = doc.page(p)?.theme?;
            Some((p, map.get(t as usize).copied().flatten()))
        })
        .collect();
    let themes: Vec<Theme> = doc.themes.iter().zip(&keep).filter(|(_, k)| **k).map(|(t, _)| t.clone()).collect();
    for (p, t) in fixes {
        tx.set_page_theme(p, t)?;
    }
    tx.set_themes(themes)
}

pub(crate) fn set_num(tx: &mut Transaction, sheet: SheetRef, name: &str, v: f64) -> Result<(), EditError> {
    let addr = tx.single(name);
    if tx.doc().resolve(sheet, &addr).num() == Some(v) && tx.doc().sheet(sheet).is_some_and(|s| s.cells.iter().any(|c| c.name == addr.cell)) {
        return Ok(());
    }
    tx.force_constant(sheet, &addr, Value::Num(v), None)
}

// whether a shape's line style chain has the style "Connector"
fn is_connector(doc: &Document, s: ShapeRef) -> bool {
    let Some(sh) = doc.shape(s) else { return false };
    let mut cur = sh.header().styles.line;
    let mut n = 0;
    while let (Some(id), true) = (cur, n < 32) {
        let Some(st) = doc.style_by_id(id).and_then(|r| doc.style(r)) else { break };
        if st.header.name_u.is_some_and(|nm| doc.str(nm) == "Connector") {
            return true;
        }
        cur = st.header.based_on.line;
        n += 1;
    }
    false
}

// (JD22 designs) what a reset of a shape's own formatting takes away: colours, the line of a
// shape, the line of a connector, fill and shadow properties, fonts, the index cells
pub(crate) const R_COLORS: u8 = 1;
pub(crate) const R_LINES: u8 = 2;
pub(crate) const R_CONNECTOR_LINES: u8 = 4;
pub(crate) const R_EFFECTS: u8 = 8;
pub(crate) const R_FONTS: u8 = 16;
const R_INDEX: u8 = 32;
const R_ALL: u8 = 63;

// the shape's own formatting of themed cells gives way (see the module comment); `what`: the
// kinds of cells (R_*)
pub(crate) fn reset_shape(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, what: u8) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(s);
    let locks = eng.locks(tx.doc(), sheet);
    let locked = |n: &str| locks.contains(&n);
    let connector = is_connector(tx.doc(), s);
    let mut names: Vec<&str> = Vec::new();
    if what & R_COLORS != 0 && !locked("LockThemeColors") {
        names.extend(COLORS);
    }
    let (line_lock, line_bit) = if connector { ("LockThemeConnectors", R_CONNECTOR_LINES) } else { ("LockThemeEffects", R_LINES) };
    if what & line_bit != 0 && !locked(line_lock) {
        names.extend(LINE);
    }
    if what & R_EFFECTS != 0 && !locked("LockThemeEffects") {
        names.extend(EFFECTS);
    }
    if what & R_INDEX != 0 && !locked("LockThemeIndex") {
        names.extend(INDEX_CELLS);
        names.extend(VARIANT_CELLS);
        names.push("EmbellishmentIndex");
    }
    let mut addrs: Vec<CellAddr> = Vec::new();
    {
        let doc = tx.doc();
        let Some(sh) = doc.sheet(sheet) else { return Ok(()) };
        for c in &sh.cells {
            if names.contains(&doc.str(c.name)) && c.formula != Formula::Inherited {
                addrs.push(CellAddr::single(c.name));
            }
        }
        let mut char_names: Vec<&str> = Vec::new();
        if what & R_COLORS != 0 && !locked("LockThemeColors") {
            char_names.extend(CHAR_COLORS);
        }
        // the typefaces belong to the font scheme, the text style to the effect scheme's font
        // styles; both keep under LockThemeFonts
        if !locked("LockThemeFonts") {
            if what & R_FONTS != 0 {
                char_names.extend(&CHAR_FONTS[..3]);
            }
            if what & R_EFFECTS != 0 {
                char_names.push(CHAR_FONTS[3]);
            }
        }
        if let Some(ch) = doc.sym("Character") {
            for sec in sh.sections.iter().filter(|x| x.key().name == ch) {
                for row in &sec.rows {
                    for c in &row.cells {
                        if char_names.contains(&doc.str(c.name)) && c.formula != Formula::Inherited {
                            addrs.push(CellAddr::row(SecKey::one(ch), row.key, c.name));
                        }
                    }
                }
            }
        }
    }
    for a in addrs {
        if eng.theme_guarded(tx.doc(), sheet, &a) {
            continue;
        }
        tx.inherit_cell(sheet, &a)?;
    }
    Ok(())
}

// every sheet of the pages: the pages and all their shapes
fn sheets_of(doc: &Document, pages: &[PageRef]) -> Vec<SheetRef> {
    let mut v = Vec::new();
    for &p in pages {
        v.push(SheetRef::Page(p));
        v.extend(doc.all_shapes(Owner::Page(p)).map(SheetRef::Shape));
    }
    v
}

pub(crate) fn finish(tx: &mut Transaction, eng: &mut Engine, pages: &[PageRef]) -> Result<Vec<SheetRef>, EditError> {
    eng.themes_changed();
    let sheets = sheets_of(tx.doc(), pages);
    eng.recalc(tx, &sheets)?;
    Ok(sheets)
}

/// apply the design whose theme part is `part` (scheme number `id`) with variant 0 .. 3 to
/// the pages of `scope` -> the sheets recalculated
pub fn apply(tx: &mut Transaction, eng: &mut Engine, id: u32, part: &[u8], scope: Scope, variant: u32) -> Result<Vec<SheetRef>, EditError> {
    if id == 0 || id >= 65534 {
        return Err(EditError::Invalid);
    }
    install(tx, part)?;
    // each component by its own number (Visio's parts mix them: colours 41, format 37 ...);
    // a component without one, or with 0, is taken from any part with the theme's number;
    // (JD22 designs) a custom colour scheme by USE("{GUID}")
    let th = crate::formula::Theme::parse(part);
    let guid = th.custom_guid().map(String::from);
    let ids = th.scheme_ids().map(|i| i.filter(|v| *v != 0 && (*v < 65534 || (*v == CUSTOM && guid.is_some()))).unwrap_or(id));
    let pages = pages_of(tx.doc(), scope);
    let variant = variant.min(3) as f64;
    for &p in &pages {
        let ps = SheetRef::Page(p);
        for (k, (n, i)) in INDEX_CELLS.iter().zip(ids).enumerate() {
            match (k, i, guid.as_deref()) {
                (1, CUSTOM, Some(g)) => set_color_use(tx, ps, g)?,
                _ => set_num(tx, ps, n, i as f64)?,
            }
        }
        for n in VARIANT_CELLS {
            set_num(tx, ps, n, variant)?;
        }
        set_num(tx, ps, "EmbellishmentIndex", 0.0)?;
        let shapes: Vec<ShapeRef> = tx.doc().all_shapes(Owner::Page(p)).collect();
        for s in shapes {
            reset_shape(tx, eng, s, R_ALL)?;
        }
    }
    prune(tx)?;
    finish(tx, eng, &pages)
}

/// another variant of the design each page of `scope` shows (pages without one stay)
pub fn set_variant(tx: &mut Transaction, eng: &mut Engine, scope: Scope, variant: u32) -> Result<Vec<SheetRef>, EditError> {
    let pages: Vec<PageRef> = pages_of(tx.doc(), scope).into_iter().filter(|p| page_design(tx.doc(), *p).is_some()).collect();
    let variant = variant.min(3) as f64;
    for &p in &pages {
        let ps = SheetRef::Page(p);
        for n in VARIANT_CELLS {
            set_num(tx, ps, n, variant)?;
        }
        let shapes: Vec<ShapeRef> = tx.doc().all_shapes(Owner::Page(p)).collect();
        for s in shapes {
            reset_shape(tx, eng, s, R_ALL)?;
        }
    }
    finish(tx, eng, &pages)
}

/// no design on the pages of `scope`: the index cells 0, themed cells fall back to the
/// root style ("Kein Design")
pub fn remove(tx: &mut Transaction, eng: &mut Engine, scope: Scope) -> Result<Vec<SheetRef>, EditError> {
    let pages = pages_of(tx.doc(), scope);
    for &p in &pages {
        let ps = SheetRef::Page(p);
        for n in INDEX_CELLS {
            set_num(tx, ps, n, 0.0)?;
        }
    }
    prune(tx)?;
    finish(tx, eng, &pages)
}

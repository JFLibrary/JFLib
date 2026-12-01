// a11y -- (JD20) accessibility of a drawing: a shape's alternative text, its reading order and its
// QuickInfo as Visio keeps them, and the checks that list what makes a drawing hard to follow with
// a screen reader or hard to read (FEATURES RU-03, ZF-18, HL-03)
//
//   alt_text(doc, sheet) -> AltText          title and description: User.visAltText and
//                                            User.visAltDescription (inherited from the master)
//   set_alt_text(tx, sheet, title, desc)     both rows as Visio writes them: Value a string
//                                            (U='STR'), an empty Prompt; an empty field drops an
//                                            own row (or overrides an inherited text with "")
//   nav_order(doc, shape) / set_nav_order    User.visNavOrder (a number, Visio's 1000, 2000 ...)
//   reading_order(doc, page) -> Vec<ShapeRef>   the page's top-level shapes as a screen reader
//                                            reads them: by visNavOrder, the shapes without one
//                                            after them in z-order
//   number_reading_order(tx, page)           visNavOrder 1000, 2000 ... in that order
//   comment(doc, shape) / set_comment        (HL-03) the Comment cell (Miscellaneous): the text
//                                            Visio shows when the pointer rests on the shape
//   needs_alt_text(doc, shape)               a top-level shape that a screen reader cannot name
//   is_default_page_name(name)               "Seite-1", "Page-3", "Zeichenblatt-2" ... (5 languages)
//   contrast(a, b) / luminance(rgb)          the WCAG 2 contrast ratio of two colours (1 .. 21)
//   text_contrast(drawing) -> Vec<Contrast>  per shape with text, its run that reads worst against
//                                            what is drawn under it
//   check(doc, measure) -> Vec<Finding>      every rule over the drawing, errors first
//
// The rules are JFLib's own, after WCAG 2.2 (1.1.1 non-text content, 1.4.3 contrast, 1.3.2
// meaningful sequence, 2.4.2 / 2.4.6 titles and labels); they are not Visio's checker:
//
//   MissingAltText (error)    a top-level shape of a foreground page with neither alternative
//                             text nor text of its own: pictures (Foreign) always, groups without
//                             own text, shapes that draw geometry but say nothing.  Left out as
//                             meaningless for a screen reader: 1-D shapes (connectors, lines,
//                             dimension lines -- they relate shapes that carry the names; their
//                             text is read as text), guides, shapes that draw nothing (no
//                             geometry, no text), and every shape of a background page (borders,
//                             titles and backgrounds: decoration repeated under each page).
//   LowContrast (warning)     a run of text against what lies under its middle (the page's colour,
//                             the fills drawn before it, blended by their alpha; gradients by
//                             their middle colour): below 4.5 : 1, or 3 : 1 for large text (18 pt,
//                             or 14 pt bold, at the printed size).  Text over a picture is not
//                             judged (its colours are unknown here).  The colours come from the
//                             display list (render::build), so themes, variants and formulas are
//                             resolved as the page draws them.
//   DefaultPageName (tip)     a foreground page that kept the name it was made with: a screen
//                             reader announces pages by name.
//   ReadingOrderDuplicate / ReadingOrderIncomplete (tip)   two top-level shapes of a page with the
//                             same visNavOrder, or a page where some shapes have one and others
//                             not (shapes added by programs that do not write it): the order is
//                             then a guess.  A page without any visNavOrder reads in z-order.
//
// A finding names its page and, where it is about one, its shape; the app words it.

use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::Value;
use crate::document::{Document, Owner, PageRef, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::math;
use crate::names;
use crate::render::{self, Drawing, ItemKind, Measure, Paint};
use crate::shape::ShapeKind;
use crate::sheet::{CellAddr, RowKey, SecKey};
use crate::units::Unit;

/// the User row of a shape's alternative text (the title a screen reader says)
pub const ALT_TEXT: &str = "visAltText";
/// the User row of the longer description
pub const ALT_DESCRIPTION: &str = "visAltDescription";
/// the User row of the reading order
pub const NAV_ORDER: &str = "visNavOrder";
/// the cell of a shape's QuickInfo (section Miscellaneous)
pub const COMMENT: &str = "Comment";

/// WCAG's minimum contrast of normal text
pub const MIN_CONTRAST: f64 = 4.5;
/// WCAG's minimum contrast of large text
pub const MIN_CONTRAST_LARGE: f64 = 3.0;
// large text: 18 pt, or 14 pt bold (inches)
const LARGE: f64 = 18.0 / 72.0;
const LARGE_BOLD: f64 = 14.0 / 72.0;

/// a shape's alternative text
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AltText {
    /// visAltText: the short name
    pub title: String,
    /// visAltDescription: what the shape shows
    pub description: String,
}

impl AltText {
    /// neither a title nor a description (blanks count as nothing)
    pub fn is_empty(&self) -> bool {
        self.title.trim().is_empty() && self.description.trim().is_empty()
    }
}

// a value as text: a string, a number written short
fn value_text(doc: &Document, v: Value) -> String {
    match v {
        Value::Text(s) => String::from(doc.str(s)),
        Value::Num(x) if x.is_finite() => alloc::format!("{x}"),
        _ => String::new(),
    }
}

fn user_addr(doc: &Document, row: &str) -> Option<CellAddr> {
    Some(CellAddr::row(SecKey::one(names::USER), RowKey::Named(doc.sym(row)?), names::VALUE))
}

// a User row's value as text, with inheritance ("" when there is none)
fn user_text(doc: &Document, sheet: SheetRef, row: &str) -> String {
    match user_addr(doc, row) {
        Some(a) => value_text(doc, doc.resolve(sheet, &a).value()),
        None => String::new(),
    }
}

/// the alternative text of a sheet (a shape, also a page sheet), inherited from the master
pub fn alt_text(doc: &Document, sheet: SheetRef) -> AltText {
    AltText { title: user_text(doc, sheet, ALT_TEXT), description: user_text(doc, sheet, ALT_DESCRIPTION) }
}

// the text a sheet's parent gives a cell (what it would show without the sheet's own cell)
fn inherited_text(doc: &Document, sheet: SheetRef, addr: &CellAddr) -> Option<String> {
    let parent = doc.parent_sheet(sheet, doc.category(addr))?;
    let r = doc.resolve(parent, addr);
    r.exists().then(|| value_text(doc, r.value()))
}

// set a User row to a string as Visio writes it (Value U='STR', Prompt V=''); "" drops an own
// row, or overrides an inherited text with ""
fn set_user_text(tx: &mut Transaction, sheet: SheetRef, row: &str, value: &str) -> Result<(), EditError> {
    let sk = SecKey::one(names::USER);
    let rk = RowKey::Named(tx.intern(row));
    let addr = CellAddr::row(sk, rk, names::VALUE);
    let now = value_text(tx.doc(), tx.doc().resolve(sheet, &addr).value());
    if now == value {
        return Ok(());
    }
    let parent = tx.doc().parent_sheet(sheet, tx.doc().category(&addr));
    let inherited = parent.is_some_and(|p| tx.doc().has_row(p, sk, rk));
    if value.is_empty() && !inherited {
        return if tx.doc().has_row(sheet, sk, rk) { tx.delete_row(sheet, sk, rk) } else { Ok(()) };
    }
    let (sk, rk) = tx.ensure_named_row(sheet, names::USER, row)?;
    tx.set_string(sheet, &CellAddr::row(sk, rk, names::VALUE), value)?;
    let prompt = CellAddr::row(sk, rk, names::PROMPT);
    if !tx.doc().resolve(sheet, &prompt).exists() {
        let empty = Value::Text(tx.intern(""));
        tx.set_constant(sheet, &prompt, empty, None)?;
    }
    Ok(())
}

/// give a sheet its alternative text (one step of the transaction; blanks at the ends go)
pub fn set_alt_text(tx: &mut Transaction, sheet: SheetRef, title: &str, description: &str) -> Result<(), EditError> {
    tx.atomic(|tx| {
        set_user_text(tx, sheet, ALT_TEXT, title.trim())?;
        set_user_text(tx, sheet, ALT_DESCRIPTION, description.trim())
    })
}

/// a shape's place in the reading order (User.visNavOrder)
pub fn nav_order(doc: &Document, shape: ShapeRef) -> Option<f64> {
    let a = user_addr(doc, NAV_ORDER)?;
    let v = doc.resolve(SheetRef::Shape(shape), &a).value();
    match v {
        Value::Num(x) if x.is_finite() => Some(x),
        Value::Text(s) => doc.str(s).trim().parse::<f64>().ok().filter(|x| x.is_finite()),
        _ => None,
    }
}

/// set a shape's place in the reading order (a number without unit, as Visio writes it)
pub fn set_nav_order(tx: &mut Transaction, shape: ShapeRef, order: f64) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(shape);
    if nav_order(tx.doc(), shape) == Some(order) {
        return Ok(());
    }
    tx.atomic(|tx| {
        let (sk, rk) = tx.ensure_named_row(sheet, names::USER, NAV_ORDER)?;
        tx.set_constant(sheet, &CellAddr::row(sk, rk, names::VALUE), Value::Num(order), None)?;
        let prompt = CellAddr::row(sk, rk, names::PROMPT);
        if !tx.doc().resolve(sheet, &prompt).exists() {
            let empty = Value::Text(tx.intern(""));
            tx.set_constant(sheet, &prompt, empty, None)?;
        }
        Ok(())
    })
}

// the page's top-level shapes a reader goes through (no guides, no deleted subshapes)
fn readable(doc: &Document, page: PageRef) -> Vec<ShapeRef> {
    doc.top_shapes(Owner::Page(page))
        .filter(|&s| doc.shape(s).is_some_and(|sh| !sh.is_deleted() && !matches!(sh.header().kind, ShapeKind::Guide | ShapeKind::Unspecified)))
        .collect()
}

/// the page's top-level shapes in reading order: by visNavOrder, then the ones without it in
/// z-order (guides left out)
pub fn reading_order(doc: &Document, page: PageRef) -> Vec<ShapeRef> {
    let mut v: Vec<(f64, usize, ShapeRef)> = readable(doc, page).into_iter().enumerate().map(|(z, s)| (nav_order(doc, s).unwrap_or(f64::INFINITY), z, s)).collect();
    v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    v.into_iter().map(|x| x.2).collect()
}

/// number the page's top-level shapes 1000, 2000 ... in their reading order (duplicates and
/// shapes without a number get theirs) -> how many shapes changed
pub fn number_reading_order(tx: &mut Transaction, page: PageRef) -> Result<usize, EditError> {
    let order = reading_order(tx.doc(), page);
    tx.atomic(|tx| {
        let mut n = 0;
        for (k, s) in order.iter().enumerate() {
            let want = (k as f64 + 1.0) * 1000.0;
            if nav_order(tx.doc(), *s) != Some(want) {
                set_nav_order(tx, *s, want)?;
                n += 1;
            }
        }
        Ok(n)
    })
}

/// a shape's QuickInfo: its Comment cell (inherited from the master), "" when there is none
pub fn comment(doc: &Document, shape: ShapeRef) -> String {
    match doc.sym(COMMENT) {
        Some(c) => value_text(doc, doc.resolve(SheetRef::Shape(shape), &CellAddr::single(c)).value()),
        None => String::new(),
    }
}

/// give a shape its QuickInfo: a string constant as Visio's masters keep it (V='…'; U='STR' only
/// when the text would read as a number); "" removes the shape's own cell, or overrides a
/// master's text with ""
pub fn set_comment(tx: &mut Transaction, shape: ShapeRef, text: &str) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(shape);
    let addr = CellAddr::single(tx.intern(COMMENT));
    if comment(tx.doc(), shape) == text {
        return Ok(());
    }
    let inherited = inherited_text(tx.doc(), sheet, &addr).is_some_and(|t| !t.is_empty());
    if text.is_empty() && !inherited {
        return tx.inherit_cell(sheet, &addr);
    }
    let v = Value::Text(tx.intern(text));
    let numeric = text.trim().parse::<f64>().is_ok();
    tx.set_constant(sheet, &addr, v, numeric.then_some(Unit::Str))
}

/// whether a top-level shape of a page needs an alternative text it does not have (see the
/// file header: pictures, groups without own text, shapes that draw but say nothing)
pub fn needs_alt_text(doc: &Document, shape: ShapeRef) -> bool {
    let Some(sh) = doc.shape(shape) else { return false };
    if sh.is_deleted() || sh.parent().is_some() {
        return false;
    }
    let kind = sh.header().kind;
    if matches!(kind, ShapeKind::Guide | ShapeKind::Unspecified) || crate::glue::is_one_d(doc, shape) {
        return false;
    }
    if !alt_text(doc, SheetRef::Shape(shape)).is_empty() {
        return false;
    }
    let text = !crate::field::plain(doc, shape).trim().is_empty();
    match kind {
        ShapeKind::Foreign => true,
        ShapeKind::Group => !text,
        _ => !text && !doc.geometry(SheetRef::Shape(shape)).is_empty(),
    }
}

// the names pages get when they are made, in German, English, Spanish, Italian and French (and
// Visio's older German "Zeichenblatt"); a number follows after a hyphen or a blank
const PAGE_WORDS: [&str; 5] = ["seite", "zeichenblatt", "page", "página", "pagina"];

/// whether a page name is one a page gets when it is made ("Seite-1", "Page-3", "Página-2" ...)
pub fn is_default_page_name(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    PAGE_WORDS.iter().any(|w| {
        n.strip_prefix(w).is_some_and(|rest| {
            let rest = rest.strip_prefix(['-', ' ']).unwrap_or(rest);
            !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
        })
    })
}

/// the relative luminance of 0xRRGGBB (WCAG 2: sRGB linearised, 0 black .. 1 white)
pub fn luminance(rgb: u32) -> f64 {
    let lin = |c: u32| {
        let c = (c & 255) as f64 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { math::pow((c + 0.055) / 1.055, 2.4) }
    };
    0.2126 * lin(rgb >> 16) + 0.7152 * lin(rgb >> 8) + 0.0722 * lin(rgb)
}

/// the WCAG 2 contrast ratio of two colours (0xRRGGBB): 1 (the same) .. 21 (black on white)
pub fn contrast(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

// 0xAARRGGBB over an opaque 0xRRGGBB -> 0xRRGGBB
fn over(top: u32, under: u32) -> u32 {
    let a = ((top >> 24) & 255) as f64 / 255.0;
    let mut out = 0;
    for s in [16, 8, 0] {
        let t = ((top >> s) & 255) as f64;
        let u = ((under >> s) & 255) as f64;
        out |= (((t * a + u * (1.0 - a)) + 0.5) as u32).min(255) << s;
    }
    out
}

/// how the text of one shape reads: its worst run
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contrast {
    /// the shape whose text it is (a subshape too)
    pub shape: ShapeRef,
    /// the ratio of that run against what lies under it
    pub ratio: f64,
    /// the ratio it needs (4.5, or 3 for large text)
    pub needed: f64,
    /// the run's colour (blended over what lies under it), 0xRRGGBB
    pub text: u32,
    /// the colour under it, 0xRRGGBB
    pub back: u32,
    /// the run is large text
    pub large: bool,
}

impl Contrast {
    /// below what WCAG asks
    pub fn too_low(&self) -> bool {
        self.ratio + 1e-9 < self.needed
    }
}

// the colour under a point of the page before item `before` (None: a picture lies under it);
// `near` the candidate items, ascending
fn under(d: &Drawing, before: usize, p: [f64; 2], near: &[u32]) -> Option<u32> {
    let mut c: Option<u32> = Some(d.color & 0xFF_FFFF);
    for &j in near {
        let j = j as usize;
        if j >= before {
            break;
        }
        let it = &d.items[j];
        if !crate::hit::item_at(it, p, 0.0) {
            continue;
        }
        match &it.kind {
            ItemKind::Fill { paint, .. } => {
                let top = match paint {
                    Paint::Solid(x) => *x,
                    Paint::Gradient(g) => g.at(0.5),
                    // lines over a background item of their own: that one counts
                    Paint::Hatch { .. } => continue,
                };
                if top >> 24 == 255 {
                    c = Some(top & 0xFF_FFFF);
                } else if let Some(u) = c {
                    c = Some(over(top, u));
                }
            }
            ItemKind::Image(_) => c = None,
            _ => {}
        }
    }
    c
}

/// per shape with text on the drawing, its run that reads worst (smallest ratio against the
/// ratio it needs), in the drawing's order
pub fn text_contrast(d: &Drawing) -> Vec<Contrast> {
    let mut out: Vec<Contrast> = Vec::new();
    let mut near: Vec<u32> = Vec::new();
    for (i, it) in d.items.iter().enumerate() {
        let ItemKind::Text(t) = &it.kind else { continue };
        for run in &t.runs {
            if run.text.trim().is_empty() || run.color >> 24 == 0 {
                continue;
            }
            let p = t.xform.apply([run.at[0] + run.width * 0.5, run.at[1] + run.size * 0.3]);
            near.clear();
            d.query([p[0] - 1e-3, p[1] - 1e-3, p[0] + 1e-3, p[1] + 1e-3], &mut near);
            near.sort_unstable();
            let Some(back) = under(d, i, p, &near) else { continue };
            let text = over(run.color, back);
            let large = run.size >= LARGE - 1e-9 || (run.bold && run.size >= LARGE_BOLD - 1e-9);
            let needed = if large { MIN_CONTRAST_LARGE } else { MIN_CONTRAST };
            let c = Contrast { shape: it.shape, ratio: contrast(text, back), needed, text, back, large };
            match out.iter_mut().find(|x| x.shape == it.shape) {
                Some(x) if c.ratio / c.needed < x.ratio / x.needed => *x = c,
                Some(_) => {}
                None => out.push(c),
            }
        }
    }
    out
}

/// how much a finding matters (the groups of Office's checker)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Tip,
}

/// what a finding is about
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// the shape has no alternative text and nothing else names it
    MissingAltText,
    /// the shape's text is hard to read against what lies under it
    LowContrast(Contrast),
    /// the page has the name it was made with
    DefaultPageName,
    /// `shapes` top-level shapes of the page share their visNavOrder with another
    ReadingOrderDuplicate { shapes: u32 },
    /// `shapes` top-level shapes of the page have no visNavOrder while others have
    ReadingOrderIncomplete { shapes: u32 },
}

impl Rule {
    /// the group it is listed in
    pub fn severity(&self) -> Severity {
        match self {
            Rule::MissingAltText => Severity::Error,
            Rule::LowContrast(_) => Severity::Warning,
            _ => Severity::Tip,
        }
    }
}

/// one thing the check found
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finding {
    pub rule: Rule,
    pub severity: Severity,
    /// the page it is on (a shape of a background page: that page)
    pub page: PageRef,
    /// the shape it is about (a page's rule: the first shape concerned, or None)
    pub shape: Option<ShapeRef>,
}

impl Finding {
    fn new(rule: Rule, page: PageRef, shape: Option<ShapeRef>) -> Finding {
        Finding { rule, severity: rule.severity(), page, shape }
    }
}

// the page a shape lies on
fn page_of(s: ShapeRef) -> Option<PageRef> {
    match s.owner {
        Owner::Page(p) => Some(p),
        _ => None,
    }
}

/// every rule over the drawing's foreground pages (see the file header): errors, then warnings,
/// then tips, each in page order and the shapes in z-order; `measure` lays the texts out as the
/// page draws them (render::ApproxMeasure is enough for the colours and sizes)
pub fn check(doc: &Document, measure: &mut dyn Measure) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let mut seen: Vec<ShapeRef> = Vec::new();
    let pages: Vec<PageRef> = doc.foreground_pages().collect();
    for &page in &pages {
        // the page's name
        let name = doc.page(page).and_then(|p| p.header.name.or(p.header.name_u)).map(|s| doc.str(s));
        if name.is_none_or(is_default_page_name) {
            out.push(Finding::new(Rule::DefaultPageName, page, None));
        }
        // shapes without a name for screen readers
        let tops = readable(doc, page);
        for &s in &tops {
            if needs_alt_text(doc, s) {
                out.push(Finding::new(Rule::MissingAltText, page, Some(s)));
            }
        }
        // the reading order
        let orders: Vec<(ShapeRef, Option<f64>)> = tops.iter().map(|&s| (s, nav_order(doc, s))).collect();
        let with = orders.iter().filter(|o| o.1.is_some()).count();
        if with > 0 && with < orders.len() {
            let first = orders.iter().find(|o| o.1.is_none()).map(|o| o.0);
            out.push(Finding::new(Rule::ReadingOrderIncomplete { shapes: (orders.len() - with) as u32 }, page, first));
        }
        let dup: Vec<ShapeRef> = orders.iter().filter(|o| o.1.is_some_and(|n| orders.iter().filter(|x| x.1 == Some(n)).count() > 1)).map(|o| o.0).collect();
        if !dup.is_empty() {
            out.push(Finding::new(Rule::ReadingOrderDuplicate { shapes: dup.len() as u32 }, page, dup.first().copied()));
        }
        // text that reads badly: the page as it draws, its background pages under it
        let d = render::build(doc, page, measure, &render::Options::default());
        for c in text_contrast(&d) {
            if c.too_low() && !seen.contains(&c.shape) {
                seen.push(c.shape);
                out.push(Finding::new(Rule::LowContrast(c), page_of(c.shape).unwrap_or(page), Some(c.shape)));
            }
        }
    }
    out.sort_by_key(|f| f.severity);
    out
}

#[cfg(test)]
#[path = "a11y_tests.rs"]
mod tests;

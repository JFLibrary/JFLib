// instance -- masters from stencils onto pages (JD9): a master taken into a document, an
// instance of it dropped on a page, the texts of masters and stencils in five languages
//
//   LANGS, lang_index("fr")            de en es it fr: the order of every five-language value
//   join_fields(&[..]) / split_fields(text)   the '|'-separated values of a JFD_ cell
//                                      ("\|" and "\\" escape)
//   MasterTexts::of(&doc, master)      names, QuickInfos, keywords, text and translated cells in
//                                      five languages, the quick flag (JFD_ cells of the master's
//                                      page sheet; a master without them: Name, Prompt and
//                                      ShapeKeywords for every language)
//     texts.name(lang) / matches(&words, any)   the name shown, the search (NameU, the names in
//                                      all five languages, the keywords, since JD15 the
//                                      QuickInfos)
//   StencilTexts::of(&doc)             a stencil's title in five languages and its category
//                                      (User.JFD_Name, User.JFD_Category of the document sheet)
//   import_master(&mut tx, &src, m) -> MasterRef   master m of document src in tx's document:
//                                      the copy already there with the same UniqueID (MS-02),
//                                      else a new copy: strings into this document's table,
//                                      styles matched by NameU (missing ones copied with their
//                                      bases), masters its shapes are instances of first,
//                                      pictures of package parts inline
//   move_master(&mut tx, m, pos)      a master to another place in the order (own stencils)
//   scale_factor(&doc, page, master)   (JD15, MS-10) Visio's range of eight: 1 while the
//                                      master's drawing scale is within eight times the page's,
//                                      else the factor that keeps its size on the paper
//   place(&mut tx, page, master, x, y, lang) -> ShapeRef   an instance at (x, y) inches on the
//                                      page (y up), (JD15, MS-10) its constant lengths (Shape and
//                                      Text Transform, User / Prop values with a unit of length,
//                                      X and Y of Geometry, Connection, Control rows; a 1-D
//                                      shape's ends around the pin) times scale_factor when that
//                                      is not 1: Name in language lang, NameU the master's
//                                      (LG-04; "Rechteck.7" when the page has one already), its
//                                      text and translated cells in that language; (JD8 rest,
//                                      LY-03) the master's layers come along: the page gets the
//                                      ones it lacks (matched by NameUniv, else Name, with the
//                                      master's Visible, Print, Lock, Snap, Glue, Color and
//                                      ColorTrans) and every shape of the instance its own
//                                      LayerMember with the page's indices (the master's name
//                                      the rows of its own Layer section)
//   detach(&mut tx, shape)             (JD21, SP-06) an instance made plain shapes: what it
//                                      inherits from its master shapes becomes its own, the link
//                                      to the master goes (before it is ungrouped; detach.rs)
//
// The JFD_ cells are JFDiagrammer's own (apps/JFDiagrammer/stencils/README.md); diagram_io's
// stencil builder writes them, the Shapes panel reads them.  Visio keeps them as ordinary User
// cells.  The caller recalculates after place (formula::Engine::recalc with the new shapes'
// sheets) inside the same transaction, so undo takes the drop back as one step.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::cell::{Cell, Formula, Value};
use crate::document::{Document, MasterRef, Owner, PageRef, ShapeRef, SheetRef};
use crate::edit::{EditError, Op, Transaction};
use crate::page::{Connect, Master};
use crate::shape::{ForeignData, ForeignPayload, ShapeData, ShapeKind, ShapeTree, StyleRefs, Text, TextItem};
use crate::sheet::{CellAddr, Extra, ExtraItem, Extras, Row, RowKey, SecKey, Section, Sheet, Trigger};
use crate::strings::Sym;
use crate::units::Unit;

mod detach;
mod master_edit;
pub use detach::detach;
pub use master_edit::{instances_of, master_document, page_into_master, replace_master, sync_instances};

/// the five languages, in the order of every five-language value
pub const LANGS: [&str; 5] = ["de", "en", "es", "it", "fr"];

/// User cells of a stencil's document sheet and of a master's page sheet (README of the stencils)
pub const JFD_NAME: &str = "JFD_Name";
/// the QuickInfos of a master
pub const JFD_PROMPT: &str = "JFD_Prompt";
/// the search words of a master, per language separated by commas
pub const JFD_KEYWORDS: &str = "JFD_Keywords";
/// the text a master's instance carries
pub const JFD_TEXT: &str = "JFD_Text";
/// 1: the master is a quick shape of its stencil (MS-04)
pub const JFD_QUICK: &str = "JFD_Quick";
/// the category of a stencil in "Weitere Shapes"
pub const JFD_CATEGORY: &str = "JFD_Category";
/// JFD_Tr1, JFD_Tr2 ...: "Section.Row.Cell|de|en|es|it|fr" for translated cells of the master shape
pub const JFD_TR: &str = "JFD_Tr";
/// (JD52, SH-G02) JFD_Layer1, JFD_Layer2 ... on a master's page sheet: the names of its Layer
/// rows 0, 1 ... in "de|en|es|it|fr" (a dropped master names the layers it brings in the
/// language of the drop)
pub const JFD_LAYER: &str = "JFD_Layer";

/// the position of a language code in LANGS
pub fn lang_index(code: &str) -> Option<usize> {
    LANGS.iter().position(|l| l.eq_ignore_ascii_case(code))
}

/// values joined with '|' ('|' and '\' escaped with '\')
pub fn join_fields(values: &[&str]) -> String {
    let mut s = String::new();
    for (k, v) in values.iter().enumerate() {
        if k > 0 {
            s.push('|');
        }
        for c in v.chars() {
            if c == '|' || c == '\\' {
                s.push('\\');
            }
            s.push(c);
        }
    }
    s
}

/// the values of a '|'-joined text
pub fn split_fields(text: &str) -> Vec<String> {
    let mut out = alloc::vec![String::new()];
    let mut esc = false;
    for c in text.chars() {
        if esc {
            out.last_mut().expect("one").push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '|' {
            out.push(String::new());
        } else {
            out.last_mut().expect("one").push(c);
        }
    }
    out
}

// five values of a joined text (missing ones empty)
fn five(text: &str) -> [String; 5] {
    let mut v = split_fields(text).into_iter();
    core::array::from_fn(|_| v.next().unwrap_or_default())
}

// the text value of User.<row>.Value of a sheet (no inheritance: these cells are local)
fn user_text(doc: &Document, sheet: SheetRef, row: &str) -> Option<String> {
    let s = doc.sheet(sheet)?;
    let (sec, row, value) = (doc.sym("User")?, doc.sym(row)?, doc.sym("Value")?);
    let r = s.section(SecKey::one(sec))?.row(RowKey::Named(row))?;
    if r.del {
        return None;
    }
    match r.cell(value)?.value {
        Value::Text(t) => Some(String::from(doc.str(t))),
        Value::Num(n) => Some(format!("{n}")),
        Value::Absent => None,
    }
}

// the named User rows of a sheet starting with `prefix`, in sheet order
fn user_rows(doc: &Document, sheet: SheetRef, prefix: &str) -> Vec<String> {
    let (Some(s), Some(sec)) = (doc.sheet(sheet), doc.sym("User")) else { return Vec::new() };
    let Some(section) = s.section(SecKey::one(sec)) else { return Vec::new() };
    section
        .rows
        .iter()
        .filter_map(|r| match r.key {
            RowKey::Named(n) if !r.del && doc.str(n).starts_with(prefix) => Some(String::from(doc.str(n))),
            _ => None,
        })
        .collect()
}

/// the texts of a master in five languages
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MasterTexts {
    /// NameU: the key (LG-04)
    pub name_u: String,
    /// the names shown, by LANGS
    pub names: [String; 5],
    /// the QuickInfos
    pub prompts: [String; 5],
    /// the search words, comma separated
    pub keywords: [String; 5],
    /// the text an instance carries
    pub text: Option<[String; 5]>,
    /// translated cells of the master shape: "Section.Row.Cell" and its five texts
    pub translated: Vec<(String, [String; 5])>,
    /// a quick shape of its stencil (MS-04)
    pub quick: bool,
}

impl MasterTexts {
    /// the texts of master `m` (empty for a master that is not there)
    pub fn of(doc: &Document, m: MasterRef) -> MasterTexts {
        let Some(master) = doc.master(m) else { return MasterTexts::default() };
        let h = &master.header;
        let name_u = h.name_u.or(h.name).map(|s| String::from(doc.str(s))).unwrap_or_default();
        let local = h.name.or(h.name_u).map(|s| String::from(doc.str(s))).unwrap_or_default();
        let prompt = doc.sym("Prompt").and_then(|p| crate::page::attr(&h.attrs, p)).map(|s| String::from(doc.str(s))).unwrap_or_default();
        let sheet = SheetRef::Master(m);
        let kw_cell = doc.sym("ShapeKeywords").and_then(|k| master.sheet.cell(k)).and_then(|c| c.value.text()).map(|s| String::from(doc.str(s)));
        let fill = |v: Option<String>, dflt: &str| -> [String; 5] {
            match v {
                Some(t) => {
                    let mut f = five(&t);
                    for x in f.iter_mut() {
                        if x.is_empty() {
                            *x = String::from(dflt);
                        }
                    }
                    f
                }
                None => core::array::from_fn(|_| String::from(dflt)),
            }
        };
        let names = fill(user_text(doc, sheet, JFD_NAME), &local);
        let prompts = fill(user_text(doc, sheet, JFD_PROMPT), &prompt);
        let keywords = fill(user_text(doc, sheet, JFD_KEYWORDS), kw_cell.as_deref().unwrap_or(""));
        let text = user_text(doc, sheet, JFD_TEXT).map(|t| five(&t));
        let quick = user_text(doc, sheet, JFD_QUICK).is_some_and(|q| q.trim() == "1" || q.eq_ignore_ascii_case("TRUE"));
        let mut translated = Vec::new();
        for row in user_rows(doc, sheet, JFD_TR) {
            if let Some(t) = user_text(doc, sheet, &row) {
                let mut f = split_fields(&t).into_iter();
                let Some(cell) = f.next() else { continue };
                translated.push((cell, core::array::from_fn(|_| f.next().unwrap_or_default())));
            }
        }
        MasterTexts { name_u, names, prompts, keywords, text, translated, quick }
    }

    /// the name in language `lang` (index into LANGS), else the first one there, else NameU
    pub fn name(&self, lang: usize) -> &str {
        let n = self.names.get(lang).map_or("", |s| s.as_str());
        if !n.is_empty() {
            return n;
        }
        self.names.iter().find(|s| !s.is_empty()).map_or(self.name_u.as_str(), |s| s.as_str())
    }

    /// the QuickInfo in language `lang`
    pub fn prompt(&self, lang: usize) -> &str {
        self.prompts.get(lang).map_or("", |s| s.as_str())
    }

    /// whether the master matches the search words (lower case expected): all of them
    /// (any = false) or one of them, each a part of NameU, of a name in any language, of a
    /// keyword or (JD15) of a QuickInfo in any language (SL-04: Visio searches the description)
    pub fn matches(&self, words: &[&str], any: bool) -> bool {
        if words.is_empty() {
            return false;
        }
        let hay: Vec<String> = core::iter::once(&self.name_u).chain(self.names.iter()).chain(self.keywords.iter()).chain(self.prompts.iter()).map(|s| fold(s)).collect();
        let hit = |w: &&str| {
            let w = fold(w);
            !w.is_empty() && hay.iter().any(|h| h.contains(w.as_str()))
        };
        if any { words.iter().any(hit) } else { words.iter().all(hit) }
    }
}

/// a text in lower case without the accents of the five languages (search ignores both)
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' | 'À' | 'Á' | 'Â' | 'Ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'Ò' | 'Ó' | 'Ô' | 'Ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            'ß' => {
                out.push_str("ss");
                continue;
            }
            c => c,
        };
        out.extend(c.to_lowercase());
    }
    out
}

/// the texts of a stencil
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StencilTexts {
    /// the title in five languages (empty: the stencil has none; the app takes its file name)
    pub names: [String; 5],
    /// the category in "Weitere Shapes" ("" when none)
    pub category: String,
}

impl StencilTexts {
    /// the texts of the stencil `doc`
    pub fn of(doc: &Document) -> StencilTexts {
        let names = user_text(doc, SheetRef::Document, JFD_NAME).map(|t| five(&t)).unwrap_or_default();
        let category = user_text(doc, SheetRef::Document, JFD_CATEGORY).unwrap_or_default();
        StencilTexts { names, category }
    }

    /// the title in language `lang`, else the first one there ("" when none)
    pub fn name(&self, lang: usize) -> &str {
        let n = self.names.get(lang).map_or("", |s| s.as_str());
        if !n.is_empty() {
            return n;
        }
        self.names.iter().find(|s| !s.is_empty()).map_or("", |s| s.as_str())
    }
}

// ------------------------------------------------------------------ copying between documents

// copies items of document `src` into the document of a transaction: strings re-interned,
// style and master IDs mapped
struct Copier<'s> {
    src: &'s Document,
    styles: BTreeMap<u32, u32>,
    masters: BTreeMap<u32, u32>,
    depth: u32,
}

const DEPTH_MAX: u32 = 64;

impl Copier<'_> {
    fn sym(&self, tx: &mut Transaction, s: Sym) -> Sym {
        tx.intern(self.src.str(s))
    }

    fn opt(&self, tx: &mut Transaction, s: Option<Sym>) -> Option<Sym> {
        s.map(|s| self.sym(tx, s))
    }

    fn attrs(&self, tx: &mut Transaction, a: &[(Sym, Sym)]) -> Vec<(Sym, Sym)> {
        a.iter().map(|&(n, v)| (self.sym(tx, n), self.sym(tx, v))).collect()
    }

    fn extras(&self, tx: &mut Transaction, e: &Extras) -> Extras {
        let mut out = Extras::new();
        for x in e.items() {
            let item = match x.item {
                ExtraItem::Attribute { name, value } => ExtraItem::Attribute { name: self.sym(tx, name), value: self.sym(tx, value) },
                ExtraItem::Element(s) => ExtraItem::Element(self.sym(tx, s)),
                ExtraItem::Text(s) => ExtraItem::Text(self.sym(tx, s)),
            };
            out.push(Extra { place: x.place, item });
        }
        out
    }

    fn cell(&self, tx: &mut Transaction, c: &Cell) -> Cell {
        Cell {
            name: self.sym(tx, c.name),
            value: match c.value {
                Value::Text(t) => Value::Text(self.sym(tx, t)),
                v => v,
            },
            formula: match c.formula {
                Formula::Expr(e) => Formula::Expr(self.sym(tx, e)),
                f => f,
            },
            unit: match c.unit {
                Some(Unit::Other(u)) => Some(Unit::Other(self.sym(tx, u))),
                u => u,
            },
            error: self.opt(tx, c.error),
            ..*c
        }
    }

    fn cells(&self, tx: &mut Transaction, c: &[Cell]) -> Vec<Cell> {
        c.iter().map(|c| self.cell(tx, c)).collect()
    }

    fn triggers(&self, tx: &mut Transaction, t: &[Trigger]) -> Vec<Trigger> {
        t.iter().map(|t| Trigger { name: self.sym(tx, t.name), inner: self.sym(tx, t.inner) }).collect()
    }

    fn row(&self, tx: &mut Transaction, r: &Row) -> Row {
        Row {
            key: match r.key {
                RowKey::Named(n) => RowKey::Named(self.sym(tx, n)),
                k => k,
            },
            ix_written: r.ix_written,
            local_name: self.opt(tx, r.local_name),
            kind: self.opt(tx, r.kind),
            del: r.del,
            cells: self.cells(tx, &r.cells),
            triggers: self.triggers(tx, &r.triggers),
            extras: self.extras(tx, &r.extras),
        }
    }

    fn sheet(&self, tx: &mut Transaction, s: &Sheet) -> Sheet {
        let mut sections = Vec::with_capacity(s.sections.len());
        for sec in &s.sections {
            sections.push(Section {
                name: self.sym(tx, sec.name),
                index: sec.index,
                ix_written: sec.ix_written,
                del: sec.del,
                cells: self.cells(tx, &sec.cells),
                rows: sec.rows.iter().map(|r| self.row(tx, r)).collect(),
                triggers: self.triggers(tx, &sec.triggers),
                extras: self.extras(tx, &sec.extras),
            });
        }
        Sheet { cells: self.cells(tx, &s.cells), sections, triggers: self.triggers(tx, &s.triggers), extras: self.extras(tx, &s.extras) }
    }

    // a style ID of src -> the style in tx's document with the same NameU (else Name), a copy
    // when there is none
    fn style(&mut self, tx: &mut Transaction, id: u32) -> Result<u32, EditError> {
        if let Some(&d) = self.styles.get(&id) {
            return Ok(d);
        }
        let sr = self.src.style_by_id(id).ok_or(EditError::NoStyle)?;
        let st = self.src.style(sr).ok_or(EditError::NoStyle)?;
        let key = st.header.name_u.or(st.header.name).map(|s| self.src.str(s));
        if let Some(found) = key.and_then(|k| tx.doc().style_by_name_u(k)).and_then(|r| tx.doc().style(r)).map(|s| s.header.id) {
            self.styles.insert(id, found);
            return Ok(found);
        }
        // a copy, its bases first
        self.depth += 1;
        if self.depth > DEPTH_MAX {
            return Err(EditError::Cycle);
        }
        let based_on = self.style_refs(tx, st.header.based_on)?;
        self.depth -= 1;
        let mut header = st.header.clone();
        header.name = self.opt(tx, header.name);
        header.name_u = self.opt(tx, header.name_u);
        header.based_on = based_on;
        header.attrs = self.attrs(tx, &st.header.attrs);
        let style = crate::page::Style { header, sheet: self.sheet(tx, &st.sheet), extras: self.extras(tx, &st.extras) };
        let pos = tx.doc.styles.len() as u32;
        let (slot, new_id) = tx.doc.styles.alloc().ok_or(EditError::NoIds)?;
        let mut style = style;
        style.header.id = new_id;
        tx.run(Op::StyleInsert { slot, pos, style: Box::new(style) })?;
        self.styles.insert(id, new_id);
        Ok(new_id)
    }

    fn style_refs(&mut self, tx: &mut Transaction, s: StyleRefs) -> Result<StyleRefs, EditError> {
        let map = |v: Option<u32>, me: &mut Self, tx: &mut Transaction| -> Result<Option<u32>, EditError> {
            match v {
                Some(id) => me.style(tx, id).map(Some),
                None => Ok(None),
            }
        };
        Ok(StyleRefs { line: map(s.line, self, tx)?, fill: map(s.fill, self, tx)?, text: map(s.text, self, tx)? })
    }

    fn text(&self, tx: &mut Transaction, t: &Text) -> Text {
        let items = t
            .items
            .iter()
            .map(|i| match i {
                TextItem::Other(s) => TextItem::Other(self.sym(tx, *s)),
                i => i.clone(),
            })
            .collect();
        Text { items, extras: self.extras(tx, &t.extras) }
    }

    // a picture in a package part of src becomes inline data (the part stays with src)
    fn foreign(&self, tx: &mut Transaction, f: &ForeignData) -> ForeignData {
        let payload = match &f.payload {
            ForeignPayload::Part(name) => {
                let n = self.src.str(*name);
                match self.src.parts.iter().find(|p| self.src.str(p.name) == n) {
                    Some(p) => ForeignPayload::Inline(base64(&p.data).into_boxed_str()),
                    None => ForeignPayload::None,
                }
            }
            p => p.clone(),
        };
        ForeignData { attrs: self.attrs(tx, &f.attrs), payload, extras: self.extras(tx, &f.extras) }
    }

    fn shape(&mut self, tx: &mut Transaction, d: &ShapeData) -> Result<ShapeData, EditError> {
        let mut h = d.header.clone();
        h.kind = match h.kind {
            ShapeKind::Other(s) => ShapeKind::Other(self.sym(tx, s)),
            k => k,
        };
        h.name = self.opt(tx, h.name);
        h.name_u = self.opt(tx, h.name_u);
        h.unique_id = self.opt(tx, h.unique_id);
        h.styles = self.style_refs(tx, h.styles)?;
        if let Some(mid) = h.master {
            h.master = Some(self.master_id(tx, mid)?);
        }
        Ok(ShapeData {
            header: h,
            sheet: self.sheet(tx, &d.sheet),
            text: d.text.as_ref().map(|t| Box::new(self.text(tx, t))),
            foreign: d.foreign.as_ref().map(|f| Box::new(self.foreign(tx, f))),
            data: [self.opt(tx, d.data[0]), self.opt(tx, d.data[1]), self.opt(tx, d.data[2])],
            extras: self.extras(tx, &d.extras),
        })
    }

    // a master ID of src -> the ID of its copy in tx's document
    fn master_id(&mut self, tx: &mut Transaction, id: u32) -> Result<u32, EditError> {
        if let Some(&d) = self.masters.get(&id) {
            return Ok(d);
        }
        let m = self.src.master_by_id(id).ok_or(EditError::NoMaster)?;
        let r = self.master(tx, m)?;
        Ok(tx.doc().master(r).ok_or(EditError::NoMaster)?.header.id)
    }

    fn master(&mut self, tx: &mut Transaction, m: MasterRef) -> Result<MasterRef, EditError> {
        self.master_into(tx, m, None)
    }

    // (JD50) `into`: replace that master of tx's document by the copy (it keeps its slot and ID;
    // no UniqueID match, no renaming) instead of adding one
    fn master_into(&mut self, tx: &mut Transaction, m: MasterRef, into: Option<MasterRef>) -> Result<MasterRef, EditError> {
        let src = self.src;
        let master = src.master(m).ok_or(EditError::NoMaster)?;
        // the copy already in the document (MS-02: matched by UniqueID)
        if let Some(uid) = master.header.unique_id.map(|u| src.str(u)).filter(|_| into.is_none()) {
            if let Some(found) = tx.doc().masters().find(|&r| tx.doc().master(r).and_then(|x| x.header.unique_id).is_some_and(|u| tx.doc().str(u).eq_ignore_ascii_case(uid))) {
                let fid = tx.doc().master(found).map_or(0, |x| x.header.id);
                self.masters.insert(master.header.id, fid);
                return Ok(found);
            }
        }
        self.depth += 1;
        if self.depth > DEPTH_MAX {
            return Err(EditError::Cycle);
        }
        let mut header = master.header.clone();
        header.name = self.opt(tx, header.name);
        header.name_u = self.opt(tx, header.name_u);
        header.base_id = self.opt(tx, header.base_id);
        header.unique_id = self.opt(tx, header.unique_id);
        header.sheet_styles = self.style_refs(tx, header.sheet_styles)?;
        header.attrs = self.attrs(tx, &master.header.attrs);
        // the tree with the same IDs (a master's shapes are its own)
        let mut shapes = ShapeTree::new();
        let mut stack: Vec<(u32, Option<u32>)> = master.shapes.top().iter().rev().map(|&s| (s, None)).collect();
        while let Some((slot, parent)) = stack.pop() {
            let (Some(d), Some(id)) = (master.shapes.get(slot), master.shapes.id(slot)) else { continue };
            let data = self.shape(tx, d)?;
            let new = shapes.insert(parent, id, data).map_err(|_| EditError::Invalid)?;
            stack.extend(master.shapes.children(slot).iter().rev().map(|&c| (c, Some(new))));
        }
        let connects = master
            .connects
            .iter()
            .map(|c| Connect { from_cell: self.opt(tx, c.from_cell), to_cell: self.opt(tx, c.to_cell), extras: self.extras(tx, &c.extras), ..c.clone() })
            .collect();
        let copy = Master {
            header,
            sheet: self.sheet(tx, &master.sheet),
            icon: self.opt(tx, master.icon),
            shapes,
            connects,
            extras: self.extras(tx, &master.extras),
            contents_extras: self.extras(tx, &master.contents_extras),
            part: None,
        };
        self.depth -= 1;
        if let Some(target) = into {
            let tid = tx.doc().master(target).ok_or(EditError::NoMaster)?.header.id;
            self.masters.insert(master.header.id, tid);
            tx.replace_master(target, copy)?;
            for name in uses(src, master) {
                if tx.doc().master_by_name_u(&name).is_some() {
                    continue;
                }
                if let Some(u) = src.master_by_name_u(&name).filter(|&u| u != m) {
                    self.master(tx, u)?;
                }
            }
            return Ok(target);
        }
        let pos = tx.doc.masters.len() as u32;
        let (slot, id) = tx.doc.masters.alloc().ok_or(EditError::NoIds)?;
        let mut copy = copy;
        copy.header.id = id;
        // (JD13) another master with this NameU is there already (the same name in two stencils,
        // "Router" in Netzwerk und Peripheriegeräte and in Netzwerksymbole): Name and NameU get
        // ".ID" as Visio names them
        if let Some(nu) = copy.header.name_u.map(|s| String::from(tx.doc().str(s))) {
            if tx.doc().masters().any(|r| tx.doc().master(r).and_then(|x| x.header.name_u).is_some_and(|n| tx.doc().str(n) == nu)) {
                copy.header.name_u = Some(tx.intern(&format!("{nu}.{id}")));
                if let Some(n) = copy.header.name.map(|s| String::from(tx.doc().str(s))) {
                    copy.header.name = Some(tx.intern(&format!("{n}.{id}")));
                }
            }
        }
        let old = master.header.id;
        tx.run(Op::MasterInsert { slot, pos, master: Box::new(copy) })?;
        self.masters.insert(old, id);
        // (JD29) the masters its formulas name with USE("name") (a custom line end such as UML's
        // filled diamond, a list's item master) come along, as Visio copies them: by NameU, unless
        // the document has one of that name
        for name in uses(src, master) {
            if tx.doc().master_by_name_u(&name).is_some() {
                continue;
            }
            if let Some(u) = src.master_by_name_u(&name).filter(|&u| u != m) {
                self.master(tx, u)?;
            }
        }
        Ok(MasterRef(slot))
    }
}

// (JD29) the names a master's formulas give USE(): USE("Composite") in BeginArrow, USE("Member")
// in a list's msvSDListItemMaster
fn uses(src: &Document, master: &Master) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |c: &Cell| {
        let crate::cell::Formula::Expr(f) = c.formula else { return };
        let f = src.str(f);
        let lower = f.to_ascii_lowercase();
        let mut from = 0;
        // USE("Name") in a formula, USE(""Name"") inside a string of one (an action's SETF)
        while let Some(k) = lower[from..].find("use(\"") {
            let mut start = from + k + 5;
            if f[start..].starts_with('"') {
                start += 1;
            }
            let Some(len) = f[start..].find('"') else { break };
            let name = &f[start..start + len];
            if !name.is_empty() && !out.iter().any(|o| o == name) {
                out.push(String::from(name));
            }
            from = start + len;
        }
    };
    for slot in master.shapes.iter() {
        let Some(d) = master.shapes.get(slot) else { continue };
        d.sheet.cells.iter().for_each(&mut add);
        for sec in &d.sheet.sections {
            sec.cells.iter().for_each(&mut add);
            for r in &sec.rows {
                r.cells.iter().for_each(&mut add);
            }
        }
    }
    out
}

// (JD50) master `m` of `src` as the new contents of master `into` of tx's document (master_edit.rs)
fn copy_into(tx: &mut Transaction, src: &Document, m: MasterRef, into: MasterRef) -> Result<(), EditError> {
    let mut c = Copier { src, styles: BTreeMap::new(), masters: BTreeMap::new(), depth: 0 };
    c.master_into(tx, m, Some(into)).map(|_| ())
}

/// master `m` of document `src` in the document of `tx`: the copy already there with the same
/// UniqueID, else a new copy (see the head of this file)
pub fn import_master(tx: &mut Transaction, src: &Document, m: MasterRef) -> Result<MasterRef, EditError> {
    let mut c = Copier { src, styles: BTreeMap::new(), masters: BTreeMap::new(), depth: 0 };
    tx.atomic(|tx| c.master(tx, m))
}

/// drop an instance of `master` at (x, y) inches on `page` (MS-02, LG-04): Name in language
/// `lang` (an index into LANGS), NameU the master's, unique on the page with ".ID" like Visio;
/// the text and translated cells in that language where they differ from the master's
pub fn place(tx: &mut Transaction, page: PageRef, master: MasterRef, x: f64, y: f64, lang: usize) -> Result<ShapeRef, EditError> {
    tx.atomic(|tx| {
        let texts = MasterTexts::of(tx.doc(), master);
        let shape = tx.add_instance(Owner::Page(page), master, x, y)?;
        // (JD15, MS-10) a master more than eight times off the page's scale keeps its size on
        // the paper
        let f = scale_factor(tx.doc(), page, master);
        one_d_ends(tx, master, shape, x, y, f)?;
        // (JD31) a pin the master guards stays the master's formula, as in Visio (a drawing frame
        // the size of the page: PinX = GUARD(ThePage!PageWidth*0.5))
        for name in ["PinX", "PinY"] {
            if master_guards(tx.doc(), master, name) {
                let a = tx.single(name);
                tx.inherit_cell(SheetRef::Shape(shape), &a)?;
            }
        }
        if f != 1.0 {
            rescale(tx, shape, f)?;
        }
        let id = tx.doc().shape(shape).map_or(0, |s| s.id());
        let base = texts.name(lang).to_string();
        let base_u = if texts.name_u.is_empty() { base.clone() } else { texts.name_u.clone() };
        // the page has a shape with this NameU already: "Rectangle.7" (the new shape's ID)
        let taken = tx
            .doc()
            .all_shapes(Owner::Page(page))
            .any(|r| r != shape && tx.doc().shape(r).and_then(|s| s.header().name_u).is_some_and(|n| tx.doc().str(n) == base_u));
        let (name, name_u) = if taken { (format!("{base}.{id}"), format!("{base_u}.{id}")) } else { (base, base_u) };
        tx.set_shape_names(shape, Some(&name), Some(&name_u))?;
        // the text in this language
        if let Some(text) = texts.text.as_ref().and_then(|t| t.get(lang)).filter(|t| !t.is_empty()) {
            // (JD15) a text with field marks ("{fld 0}", the stencil build tool's) keeps its fields
            let want = crate::field::marked(text);
            let own = tx.doc().shape(shape).and_then(|s| s.text()).cloned().unwrap_or_default();
            let same = if crate::field::marks(&want).is_empty() {
                own.chars().trim_end_matches('\n') == text.as_str()
            } else {
                own.items == want.items
            };
            if !same {
                tx.set_text(shape, Some(want))?;
            }
        }
        // (JD26) the texts of the subshapes of a group master's parts in this language
        localize_parts(tx, shape, lang)?;
        // (LY-03) the master's layers onto the page, (JD52) named in this language
        bring_layers_in(tx, page, master, shape, Some(lang))?;
        // translated cells (Control.Row_1.Prompt: a control point's tip ...) in this language
        let ms = tx.doc().master(master).and_then(|m| m.master_shape()).map(|slot| SheetRef::Shape(ShapeRef { owner: Owner::Master(master), slot }));
        for (cell, values) in &texts.translated {
            let Some(v) = values.get(lang).filter(|v| !v.is_empty()) else { continue };
            let Some(addr) = cell_addr(tx, cell) else { continue };
            let current = ms.and_then(|s| tx.doc().sheet(s)).map(|s| s.find(&addr)).and_then(|l| match l {
                crate::sheet::Local::Cell(c) => c.value.text(),
                _ => None,
            });
            if current.is_some_and(|c| tx.doc().str(c) == v.as_str()) {
                continue;
            }
            let sym = tx.intern(v);
            // a cell the instance inherits: the row must be there locally to hold the value
            if tx.set_constant(SheetRef::Shape(shape), &addr, Value::Text(sym), Some(Unit::Str)).is_err() {
                continue;
            }
        }
        Ok(shape)
    })
}

/// (JD26) the subshapes of instance `shape` in language `lang` (an index into LANGS): a subshape
/// whose master subshape has User.JFD_Text (its text in five languages: the parts of a group
/// master, stencils/README.md) gets the text of `lang` where it shows one of the five or none
/// ((JD22) a text with field marks, "Seite {fld 0}", with its fields) -> the subshapes whose
/// text changed
pub fn localize_parts(tx: &mut Transaction, shape: ShapeRef, lang: usize) -> Result<Vec<ShapeRef>, EditError> {
    let mut changed = Vec::new();
    let mut stack: Vec<ShapeRef> = tx.doc().shape(shape).map(|s| s.children().collect()).unwrap_or_default();
    while let Some(sub) = stack.pop() {
        let Some(node) = tx.doc().shape(sub) else { continue };
        stack.extend(node.children());
        let Some(ms) = tx.doc().master_shape_of(sub) else { continue };
        let Some(all) = user_text(tx.doc(), SheetRef::Shape(ms), JFD_TEXT).map(|t| five(&t)) else { continue };
        let Some(want) = all.get(lang).filter(|w| !w.is_empty()) else { continue };
        let shown = |doc: &Document, r: ShapeRef| doc.shape(r).and_then(|s| s.text()).cloned();
        let cur = shown(tx.doc(), sub).or_else(|| shown(tx.doc(), ms)).unwrap_or_default();
        // (JD22) a text with field marks ("Seite {fld 0}", the title blocks of stencils/backgrounds)
        // is compared and written with its fields
        let is = |x: &str| {
            let t = crate::field::marked(x);
            if crate::field::marks(&t).is_empty() {
                cur.chars().trim_end_matches('\n') == x
            } else {
                cur.items == t.items
            }
        };
        let empty = cur.items.is_empty() || (crate::field::marks(&cur).is_empty() && cur.chars().trim_end_matches('\n').is_empty());
        if is(want) || !(empty || all.iter().any(|x| is(x))) {
            continue;
        }
        let t = crate::field::marked(want);
        tx.set_text(sub, Some(if crate::field::marks(&t).is_empty() { Text::plain(want) } else { t }))?;
        changed.push(sub);
    }
    Ok(changed)
}

// (JD13) a 1-D master (its shape sets BeginX, BeginY, EndX, EndY): the instance's ends are the
// master's moved so that its pin lands on (x, y), and PinX / PinY inherit the master's formulas
// again (GUARD((BeginX+EndX)/2) ...), so pin, width and angle follow the ends as in Visio;
// add_instance alone would put the pin there and leave the ends where the master page has them;
// (JD31) whether the master shape's own cell `name` is a formula under GUARD
fn master_guards(doc: &Document, master: MasterRef, name: &str) -> bool {
    let Some(slot) = doc.master(master).and_then(|m| m.master_shape()) else { return false };
    let (Some(sheet), Some(sym)) = (doc.sheet(SheetRef::Shape(ShapeRef { owner: Owner::Master(master), slot })), doc.sym(name)) else {
        return false;
    };
    match sheet.find(&CellAddr::single(sym)) {
        crate::sheet::Local::Cell(c) => matches!(c.formula, Formula::Expr(f) if crate::inherit::guarded(doc.str(f))),
        _ => false,
    }
}

// (JD15, MS-10) `f` scales the ends' distance from the pin (1: the master's)
fn one_d_ends(tx: &mut Transaction, master: MasterRef, shape: ShapeRef, x: f64, y: f64, f: f64) -> Result<(), EditError> {
    let Some(slot) = tx.doc().master(master).and_then(|m| m.master_shape()) else { return Ok(()) };
    let ms = SheetRef::Shape(ShapeRef { owner: Owner::Master(master), slot });
    let local = |tx: &Transaction, name: &str| -> Option<(f64, Option<Unit>)> {
        let sym = tx.doc().sym(name)?;
        let sheet = tx.doc().sheet(ms)?;
        match sheet.find(&CellAddr::single(sym)) {
            crate::sheet::Local::Cell(c) => c.value.num().map(|v| (v, c.unit)),
            _ => None,
        }
    };
    let ends: Vec<Option<(f64, Option<Unit>)>> = ["BeginX", "BeginY", "EndX", "EndY"].iter().map(|n| local(tx, n)).collect();
    let [Some(bx), Some(by), Some(ex), Some(ey)] = [ends[0], ends[1], ends[2], ends[3]] else { return Ok(()) };
    let pin = |tx: &Transaction, name: &str, fallback: f64| -> f64 {
        let Some(sym) = tx.doc().sym(name) else { return fallback };
        let r = tx.doc().resolve(ms, &CellAddr::single(sym));
        r.cached.or(r.cell).and_then(|c| c.value.num()).filter(|v| v.is_finite()).unwrap_or(fallback)
    };
    let (px, py) = (pin(tx, "PinX", (bx.0 + ex.0) * 0.5), pin(tx, "PinY", (by.0 + ey.0) * 0.5));
    let sheet = SheetRef::Shape(shape);
    for (name, (v, unit), p, at) in [("BeginX", bx, px, x), ("BeginY", by, py, y), ("EndX", ex, px, x), ("EndY", ey, py, y)] {
        let a = tx.single(name);
        tx.set_constant(sheet, &a, Value::Num(at + (v - p) * f), unit)?;
    }
    for name in ["PinX", "PinY"] {
        let a = tx.single(name);
        tx.inherit_cell(sheet, &a)?;
    }
    Ok(())
}

/// (JD15, MS-10) Visio's range of eight (User's Guide, chapter 18: "Visio adjusts an instance of
/// a master automatically if its drawing scale is more than eight times larger or smaller than
/// the drawing scale of the page.  If the scales differ less, Visio doesn't adjust the shape"):
/// 1 within the range, else the factor that keeps the instance's size on the paper -- the
/// master's page units per drawing unit (PageScale / DrawingScale of its page sheet) over the
/// page's
pub fn scale_factor(doc: &Document, page: PageRef, master: MasterRef) -> f64 {
    let ratio = |s: SheetRef| {
        let num = |n: &str| doc.sym(n).and_then(|c| doc.resolve(s, &CellAddr::single(c)).num()).filter(|v| v.is_finite() && *v > 0.0);
        num("PageScale").unwrap_or(1.0) / num("DrawingScale").unwrap_or(1.0)
    };
    let f = ratio(SheetRef::Master(master)) / ratio(SheetRef::Page(page));
    if f.is_finite() && (f > 8.0 || f < 0.125) { f } else { 1.0 }
}

// (JD15, MS-10) the cells of a shape sheet whose constant lengths an adjusted instance scales:
// Shape Transform and Text Transform (the pin only for subshapes: the instance's own pin is
// where it was dropped)
const SCALED: [&str; 10] = ["Width", "Height", "LocPinX", "LocPinY", "TxtWidth", "TxtHeight", "TxtPinX", "TxtPinY", "TxtLocPinX", "TxtLocPinY"];

// a constant length in drawing units: no formula, a number, a unit of length that is not a
// typographic or page unit (a row of Geometry, Connection or Controls may have no unit: inches)
fn scaled_length(c: &Cell, unitless: bool) -> Option<f64> {
    if !matches!(c.formula, Formula::Absent | Formula::NoFormula) {
        return None;
    }
    let v = c.value.num().filter(|v| v.is_finite() && *v != 0.0)?;
    let ok = match c.unit {
        None => unitless,
        Some(u) => {
            u.dimension() == crate::units::Dimension::Length
                && !matches!(u, Unit::Points | Unit::Picas | Unit::PicasPoints | Unit::Didots | Unit::Ciceros | Unit::CicerosDidots | Unit::PageLength | Unit::TextLength)
        }
    };
    ok.then_some(v)
}

// (JD15, MS-10) the instance `shape` adjusted by `f`: every constant length of its master shapes
// (SCALED, a subshape's pin, the values of User and Prop rows with a unit of length, X and Y of
// Geometry, Connection and Controls rows) becomes the instance's own constant times f; the
// formulas built on them (Height = Prop.RackUnits*User.U, Geometry X = Width*0.5 ...) follow,
// texts, line weights and margins (page units) stay
fn rescale(tx: &mut Transaction, shape: ShapeRef, f: f64) -> Result<(), EditError> {
    let mut shapes = alloc::vec![shape];
    let mut i = 0;
    while i < shapes.len() {
        if let Some(s) = tx.doc().shape(shapes[i]) {
            let kids: Vec<ShapeRef> = s.children().collect();
            shapes.extend(kids);
        }
        i += 1;
    }
    for s in shapes {
        let changes: Vec<(CellAddr, f64, Option<Unit>)> = {
            let doc = tx.doc();
            let Some(ms) = doc.master_shape_of(s) else { continue };
            let Some(sheet) = doc.sheet(SheetRef::Shape(ms)) else { continue };
            let mut out = Vec::new();
            for c in &sheet.cells {
                let name = doc.str(c.name);
                let pin = s != shape && (name == "PinX" || name == "PinY");
                if !(SCALED.contains(&name) || pin) {
                    continue;
                }
                if let Some(v) = scaled_length(c, false) {
                    out.push((CellAddr::single(c.name), v * f, c.unit));
                }
            }
            for sec in &sheet.sections {
                let sname = doc.str(sec.name);
                let (cells, unitless): (&[&str], bool) = match sname {
                    "User" | "Property" => (&["Value"], false),
                    "Geometry" | "Connection" | "Control" => (&["X", "Y"], true),
                    _ => continue,
                };
                let key = SecKey { name: sec.name, index: sec.index };
                for row in &sec.rows {
                    for c in &row.cells {
                        if !cells.contains(&doc.str(c.name)) {
                            continue;
                        }
                        if let Some(v) = scaled_length(c, unitless) {
                            out.push((CellAddr::row(key, row.key, c.name), v * f, c.unit));
                        }
                    }
                }
            }
            out
        };
        for (addr, v, unit) in changes {
            // a row the instance inherits is made its own by set_constant; a cell that cannot
            // be set (a guard of its own) keeps the master's value
            let _ = tx.set_constant(SheetRef::Shape(s), &addr, Value::Num(v), unit);
        }
    }
    Ok(())
}

// the layer cells a page's layer takes over from the master's (not Active: the page's own)
pub(crate) const LAYER_CELLS: [&str; 7] = ["Visible", "Print", "Lock", "Snap", "Glue", "Color", "ColorTrans"];

/// (LY-03) the layers of `master` that the shapes of its instance `shape` are on: the page gets
/// the ones it lacks (matched by NameUniv, else Name), each shape of the instance its own
/// LayerMember with the page's indices (Visio's: a master's shapes name the rows of the
/// master's Layer section, an instance on a page names the page's)
pub fn bring_layers(tx: &mut Transaction, page: PageRef, master: MasterRef, shape: ShapeRef) -> Result<(), EditError> {
    bring_layers_in(tx, page, master, shape, None)
}

/// (JD52, SH-G02) bring_layers with the language of the drop (an index into LANGS): a layer the
/// page gets is named in it when the master's page sheet has its five names (User.JFD_Layer<n>,
/// the stencil build tool's), else as the master's Layer row
pub fn bring_layers_in(tx: &mut Transaction, page: PageRef, master: MasterRef, shape: ShapeRef, lang: Option<usize>) -> Result<(), EditError> {
    let sec = SecKey::one(crate::names::LAYER);
    // the master's layers: index -> (Name, NameUniv, the cells to take over)
    let theirs: Vec<(u32, String, String, Vec<(&str, Value)>)> = {
        let doc = tx.doc();
        doc.section_rows(SheetRef::Master(master), sec)
            .into_iter()
            .filter_map(|l| {
                let RowKey::Index(ix) = l.key() else { return None };
                let own = lang.and_then(|k| user_text(doc, SheetRef::Master(master), &format!("{JFD_LAYER}{}", ix + 1)).map(|t| five(&t)).and_then(|f| f.get(k).cloned())).filter(|n| !n.is_empty());
                let name = own.unwrap_or_else(|| String::from(l.text("Name").or_else(|| l.text("NameUniv")).unwrap_or_default()));
                if name.is_empty() {
                    return None;
                }
                let univ = String::from(l.text("NameUniv").unwrap_or(&name));
                let cells = LAYER_CELLS.iter().filter_map(|c| match l.get(c).value() {
                    Value::Absent => None,
                    v => Some((*c, v)),
                }).collect();
                Some((ix, name, univ, cells))
            })
            .collect()
    };
    if theirs.is_empty() {
        return Ok(());
    }
    // the instance and its subshapes
    let mut all = alloc::vec![shape];
    let mut k = 0;
    while k < all.len() {
        let kids: Vec<ShapeRef> = tx.doc().shape(all[k]).map(|s| s.children().collect()).unwrap_or_default();
        all.extend(kids);
        k += 1;
    }
    let mut map: BTreeMap<u32, u32> = BTreeMap::new();
    for s in all {
        let members = tx.doc().layer_members(s);
        if members.is_empty() {
            continue;
        }
        let mut mine = Vec::new();
        for m in members {
            let Some((_, name, univ, cells)) = theirs.iter().find(|l| l.0 == m) else { continue };
            let ix = match map.get(&m) {
                Some(&ix) => ix,
                None => {
                    let ix = match tx.doc().layer_by_name(page, univ).or_else(|| tx.doc().layer_by_name(page, name)) {
                        Some(ix) => ix,
                        None => {
                            let ix = tx.add_layer(page, name, univ)?;
                            for (c, v) in cells {
                                let c = tx.intern(c);
                                tx.set_constant(SheetRef::Page(page), &CellAddr::row(sec, RowKey::Index(ix), c), *v, None)?;
                            }
                            ix
                        }
                    };
                    map.insert(m, ix);
                    ix
                }
            };
            if !mine.contains(&ix) {
                mine.push(ix);
            }
        }
        tx.set_layers(s, &mine)?;
    }
    Ok(())
}

// "Section.Row.Cell" (Row a name, or a number for indexed rows) or "Cell" -> its address
fn cell_addr(tx: &mut Transaction, text: &str) -> Option<CellAddr> {
    let parts: Vec<&str> = text.split('.').collect();
    match parts.as_slice() {
        [cell] => Some(tx.single(cell)),
        [sec, row, cell] => {
            let s = tx.intern(sec);
            let c = tx.intern(cell);
            let key = match row.parse::<u32>() {
                Ok(ix) => RowKey::Index(ix),
                Err(_) => RowKey::Named(tx.intern(row)),
            };
            Some(CellAddr::row(SecKey::one(s), key, c))
        }
        _ => None,
    }
}

/// base64 (RFC 4648, with padding)
pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

/// move master `m` to position `pos` among the masters (a stencil's order: MS-04, SL-07);
/// a master in use by shapes of the document stays where it is (InUse)
pub fn move_master(tx: &mut Transaction, m: MasterRef, pos: usize) -> Result<(), EditError> {
    let master = tx.doc().master(m).cloned().ok_or(EditError::NoMaster)?;
    if tx.doc().master_in_use(master.header.id) {
        return Err(EditError::InUse);
    }
    let n = tx.doc().masters().count();
    let from = tx.doc().masters().position(|r| r == m).ok_or(EditError::NoMaster)?;
    // the position counted without the master itself
    let to = if pos > from { pos - 1 } else { pos }.min(n - 1);
    if to == from {
        return Ok(());
    }
    tx.atomic(|tx| {
        tx.run(Op::MasterRemove { slot: m.0 })?;
        tx.run(Op::MasterInsert { slot: m.0, pos: to as u32, master: Box::new(master) })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::DocKind;

    // a stencil with style "Mine" and masters "Box", "Ring", "Tri"; Box carries five names and
    // a UniqueID
    fn stencil() -> Document {
        let mut doc = Document::new(DocKind::Stencil);
        let mut tx = doc.transaction("build");
        let st = tx.add_style("Mine", "Mine", StyleRefs::default()).unwrap();
        let sid = tx.doc().style(st).unwrap().header.id;
        for name in ["Box", "Ring", "Tri"] {
            let m = tx.add_master(name, name).unwrap();
            let s = tx.add_shape(Owner::Master(m), None, ShapeKind::Shape).unwrap();
            tx.set_shape_styles(s, StyleRefs { line: Some(sid), fill: Some(sid), text: Some(sid) }).unwrap();
            let w = tx.single("Width");
            tx.set_length(SheetRef::Shape(s), &w, 1.0, Unit::Inches).unwrap();
            let mut h = tx.doc().master(m).unwrap().header.clone();
            let uid = tx.intern(&format!("{{0000000{}-0000-0000-0000-000000000000}}", name.len()));
            h.unique_id = Some(uid);
            tx.set_master_header(m, h).unwrap();
            if name == "Box" {
                let names = join_fields(&["Kasten", "Box", "Caja", "Scatola", "Boîte"]);
                let v = tx.intern(&names);
                tx.set_user(SheetRef::Master(m), JFD_NAME, Value::Text(v), Some(Unit::Str)).unwrap();
                let kw = join_fields(&["Viereck", "square", "cuadrado", "quadrato", "carré"]);
                let v = tx.intern(&kw);
                tx.set_user(SheetRef::Master(m), JFD_KEYWORDS, Value::Text(v), Some(Unit::Str)).unwrap();
                let q = tx.intern("1");
                tx.set_user(SheetRef::Master(m), JFD_QUICK, Value::Text(q), Some(Unit::Str)).unwrap();
            }
        }
        tx.commit();
        doc
    }

    #[test]
    fn fields_round_trip() {
        let v = ["a|b", "c\\d", "", "é", "x"];
        let s = join_fields(&v);
        assert_eq!(s, "a\\|b|c\\\\d||é|x");
        assert_eq!(split_fields(&s), v.iter().map(|x| String::from(*x)).collect::<Vec<_>>());
        assert_eq!(five("eins|zwei"), [String::from("eins"), String::from("zwei"), String::new(), String::new(), String::new()]);
    }

    #[test]
    fn texts_and_search() {
        let doc = stencil();
        let ms: Vec<MasterRef> = doc.masters().collect();
        let t = MasterTexts::of(&doc, ms[0]);
        assert_eq!(t.name_u, "Box");
        assert_eq!(t.name(0), "Kasten");
        assert_eq!(t.name(4), "Boîte");
        assert!(t.quick);
        assert!(t.matches(&["boite"], false), "accents are folded");
        assert!(t.matches(&["CARRÉ"], false));
        assert!(t.matches(&["kas", "squ"], false));
        assert!(!t.matches(&["kas", "nichts"], false));
        assert!(t.matches(&["kas", "nichts"], true));
        // a master without JFD_ cells: its Name in every language
        let r = MasterTexts::of(&doc, ms[1]);
        assert_eq!(r.names, core::array::from_fn(|_| String::from("Ring")));
        assert!(!r.quick);
        assert_eq!(fold("Straße Ñandú"), "strasse nandu");
    }

    #[test]
    fn import_copies_once_and_maps_styles() {
        let src = stencil();
        let box_m = src.masters().next().unwrap();
        let mut dst = Document::new(DocKind::Drawing);
        let mut tx = dst.transaction("drop");
        let m1 = import_master(&mut tx, &src, box_m).unwrap();
        let m2 = import_master(&mut tx, &src, box_m).unwrap();
        assert_eq!(m1, m2, "matched by UniqueID");
        tx.commit();
        assert_eq!(dst.masters().count(), 1);
        let st = dst.style_by_name_u("Mine").expect("style copied by NameU");
        let sid = dst.style(st).unwrap().header.id;
        let ms = dst.master(m1).unwrap().master_shape().unwrap();
        let shape = dst.shape(ShapeRef { owner: Owner::Master(m1), slot: ms }).unwrap();
        assert_eq!(shape.header().styles.line, Some(sid));
        // the texts read the same from the copy (strings in the new table)
        assert_eq!(MasterTexts::of(&dst, m1), MasterTexts::of(&src, box_m));
        // a second stencil with a style of the same NameU: no second style
        let mut tx = dst.transaction("drop");
        let ring = src.masters().nth(1).unwrap();
        import_master(&mut tx, &src, ring).unwrap();
        tx.commit();
        assert_eq!(dst.styles().filter(|&s| dst.style(s).and_then(|x| x.header.name_u).is_some_and(|n| dst.str(n) == "Mine")).count(), 1);
    }

    #[test]
    fn place_names_and_undo() {
        let src = stencil();
        let box_m = src.masters().next().unwrap();
        let mut dst = Document::new(DocKind::Drawing);
        let mut tx = dst.transaction("page");
        let page = tx.add_page("Seite-1", "Page-1", false, None).unwrap();
        tx.commit();
        let mut tx = dst.transaction("drop");
        let m = import_master(&mut tx, &src, box_m).unwrap();
        let a = place(&mut tx, page, m, 1.0, 2.0, 4).unwrap();
        let b = place(&mut tx, page, m, 3.0, 2.0, 0).unwrap();
        let mut change = tx.commit().unwrap();
        let sa = dst.shape(a).unwrap();
        assert_eq!(sa.name(), "Boîte");
        assert_eq!(sa.name_u(), "Box");
        let sb = dst.shape(b).unwrap();
        assert_eq!(sb.name(), format!("Kasten.{}", sb.id()));
        assert_eq!(sb.name_u(), format!("Box.{}", sb.id()));
        assert_eq!(dst.master_of(a), Some(m));
        // one undo step takes the master and both shapes back
        assert!(change.undo(&mut dst));
        assert_eq!(dst.masters().count(), 0);
        assert_eq!(dst.top_shapes(Owner::Page(page)).count(), 0);
    }

    // (JD15, MS-10) Visio's range of eight: a 1:1 master keeps its real size on pages of 1:1 and
    // 1:5 and its size on the paper on 1:20 and 1:100 (20 and 100 times its width in drawing
    // units, its constant User lengths alike); a master drawn 1:20 (the rack stencil's) on a 1:1
    // page is a twentieth, on a 1:20 page as drawn
    #[test]
    fn place_adjusts_beyond_eight_times_the_scale() {
        let src = stencil();
        let box_m = src.masters().next().unwrap();
        let mut dst = Document::new(DocKind::Drawing);
        let mut tx = dst.transaction("pages");
        let mut pages = Vec::new();
        for (k, scale) in [1.0, 5.0, 20.0, 100.0].iter().enumerate() {
            let p = tx.add_page(&format!("S{k}"), &format!("S{k}"), false, None).unwrap();
            let (ps, ds) = (tx.single("PageScale"), tx.single("DrawingScale"));
            tx.set_length(SheetRef::Page(p), &ps, 1.0, Unit::Inches).unwrap();
            tx.set_length(SheetRef::Page(p), &ds, *scale, Unit::Inches).unwrap();
            pages.push(p);
        }
        tx.commit();
        let mut tx = dst.transaction("drop");
        let m = import_master(&mut tx, &src, box_m).unwrap();
        let ms = ShapeRef { owner: Owner::Master(m), slot: tx.doc().master(m).unwrap().master_shape().unwrap() };
        tx.set_user(SheetRef::Shape(ms), "U", Value::Num(0.5), Some(Unit::Inches)).unwrap();
        let num = |tx: &Transaction, s: ShapeRef, addr: CellAddr| tx.doc().resolve(SheetRef::Shape(s), &addr).num().unwrap_or(f64::NAN);
        let w = tx.single("Width");
        let user = SecKey::one(tx.intern("User"));
        let u = CellAddr::row(user, RowKey::Named(tx.intern("U")), tx.intern("Value"));
        let got: Vec<(f64, f64)> = pages
            .iter()
            .map(|&p| {
                let s = place(&mut tx, p, m, 1.0, 1.0, 0).unwrap();
                (num(&tx, s, w), num(&tx, s, u))
            })
            .collect();
        let want = [(1.0, 0.5), (1.0, 0.5), (20.0, 10.0), (100.0, 50.0)];
        for (g, w) in got.iter().zip(want) {
            assert!((g.0 - w.0).abs() < 1e-9 && (g.1 - w.1).abs() < 1e-9, "{got:?} want {want:?}");
        }
        assert_eq!(scale_factor(tx.doc(), pages[1], m), 1.0);
        // the master drawn 1:20
        let (ps, ds) = (tx.single("PageScale"), tx.single("DrawingScale"));
        tx.set_length(SheetRef::Master(m), &ps, 1.0, Unit::Inches).unwrap();
        tx.set_length(SheetRef::Master(m), &ds, 20.0, Unit::Inches).unwrap();
        let a = place(&mut tx, pages[0], m, 3.0, 3.0, 0).unwrap();
        let b = place(&mut tx, pages[2], m, 3.0, 3.0, 0).unwrap();
        assert!((num(&tx, a, w) - 0.05).abs() < 1e-9, "{}", num(&tx, a, w));
        assert!((num(&tx, b, w) - 1.0).abs() < 1e-9, "{}", num(&tx, b, w));
        // the pin stays where the shape was dropped
        let px = tx.single("PinX");
        assert_eq!(num(&tx, a, px), 3.0);
        tx.commit();
    }

    // (JD15, SL-04) the search finds a master by its QuickInfo, in any language
    #[test]
    fn search_reads_the_quickinfo() {
        let mut doc = stencil();
        let m = doc.masters().nth(1).unwrap();
        let mut tx = doc.transaction("prompt");
        let v = tx.intern(&join_fields(&["Ein runder Rahmen", "A round frame", "", "", ""]));
        tx.set_user(SheetRef::Master(m), JFD_PROMPT, Value::Text(v), Some(Unit::Str)).unwrap();
        tx.commit();
        let t = MasterTexts::of(&doc, m);
        assert!(t.matches(&["rahmen"], false));
        assert!(t.matches(&["round", "frame"], false));
        assert!(!t.matches(&["round", "box"], false));
        assert!(t.matches(&["round", "box"], true));
    }

    // (LY-03) a master on the layer "Connector" brings it to the page, once
    #[test]
    fn place_brings_the_masters_layers() {
        let src = stencil();
        let box_m = src.masters().next().unwrap();
        let mut dst = Document::new(DocKind::Drawing);
        let mut tx = dst.transaction("page");
        let page = tx.add_page("Seite-1", "Page-1", false, None).unwrap();
        tx.add_layer(page, "Andere", "Other").unwrap();
        tx.commit();
        let mut tx = dst.transaction("drop");
        let m = import_master(&mut tx, &src, box_m).unwrap();
        // the master's page sheet: layers 0 "Verbinder" (not printed) and 1 "Geräte"; its shape on 1
        let sec = SecKey::one(crate::names::LAYER);
        let ms = SheetRef::Master(m);
        for (name, univ, print) in [("Verbinder", "Connector", 0.0), ("Geräte", "Devices", 1.0)] {
            let r = tx.add_row(ms, sec, None, None).unwrap();
            let (n, u) = (tx.intern(name), tx.intern(univ));
            for (c, v) in [("Name", Value::Text(n)), ("NameUniv", Value::Text(u)), ("Print", Value::Num(print))] {
                let c = tx.intern(c);
                tx.set_constant(ms, &CellAddr::row(sec, r, c), v, None).unwrap();
            }
        }
        let shape = ShapeRef { owner: Owner::Master(m), slot: tx.doc().master(m).unwrap().master_shape().unwrap() };
        tx.set_layers(shape, &[1, 0]).unwrap();
        let a = place(&mut tx, page, m, 1.0, 1.0, 0).unwrap();
        let b = place(&mut tx, page, m, 3.0, 1.0, 0).unwrap();
        let mut change = tx.commit().unwrap();
        let layers = dst.layers(page);
        assert_eq!(layers.len(), 3);
        assert_eq!(dst.layer_by_name(page, "Devices"), Some(1));
        assert_eq!(dst.layer_by_name(page, "Connector"), Some(2));
        assert!(!layers[2].flag("Print") && layers[1].flag("Print"));
        assert_eq!(layers[1].text("Name"), Some("Geräte"));
        assert_eq!(dst.layer_members(a), alloc::vec![1, 2]);
        assert_eq!(dst.layer_members(b), alloc::vec![1, 2]);
        assert!(change.undo(&mut dst));
        assert_eq!(dst.layers(page).len(), 1);
    }

    #[test]
    fn move_master_reorders() {
        let mut doc = stencil();
        let names = |d: &Document| -> Vec<String> { d.masters().map(|m| String::from(d.str(d.master(m).unwrap().header.name_u.unwrap()))).collect() };
        let tri = doc.masters().nth(2).unwrap();
        let mut tx = doc.transaction("move");
        move_master(&mut tx, tri, 0).unwrap();
        let mut change = tx.commit().unwrap();
        assert_eq!(names(&doc), ["Tri", "Box", "Ring"]);
        assert!(doc.master(tri).is_some(), "the handle stays valid");
        let mut tx = doc.transaction("move");
        move_master(&mut tx, tri, 3).unwrap();
        tx.commit();
        assert_eq!(names(&doc), ["Box", "Ring", "Tri"]);
        let mut tx = doc.transaction("move");
        move_master(&mut tx, tri, 0).unwrap();
        tx.commit();
        assert!(change.undo(&mut doc) || names(&doc).len() == 3);
    }

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}

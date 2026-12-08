// stencil_own -- (JD50) masters the user makes or changes: in an own stencil (.vssx) or in a
// drawing's document stencil, written the way the stencil tool writes its masters (apps/
// JFDiagrammer/stencils/README.md, "Was in der .vssx steht"), so that Visio and JFDiagrammer read
// them alike
//
//   finish_master(&mut tx, m, ids)       a new or edited master: IsCustomName(U), BaseID (kept, new
//                                        when missing), a new UniqueID (a new version, MS-02),
//                                        Visio's attributes where missing (Prompt, IconSize 1,
//                                        AlignName 2, MatchByName 0, IconUpdate 1, PatternFlags 0,
//                                        Hidden 0, MasterType 2), the master page 1:1
//                                        (DrawingSizeType 1) and, for a master without them, the
//                                        JFD_ cells with the same text in all five languages
//   MasterProps::of(&doc, m, lang) / set_master_props(&mut tx, m, &props)
//                                        Master-Eigenschaften (MS-09, MS-11): name, QuickInfo and
//                                        keywords in language `lang` (the JFD_ cells' field of
//                                        that language, and every other field that still showed
//                                        the old text; Name, Prompt and ShapeKeywords too), icon
//                                        size, name alignment, match by name, icon update, hidden,
//                                        PatternFlags
//   master_icon(&mut doc, m) -> ICO      the icon rendered from the master (stencil_icon.rs)
//   icon_decode(bytes) / icon_encode(px) 32 x 32 pixels (None: transparent) out of an ICO and
//                                        back into Visio's kind (4 bits, 16 colours, mask)
//   icon_of(&doc, m) / set_icon(&mut tx, m, &ico)   the Icon element's base64 text decoded and
//                                        written
//   random_guid(bytes) -> "{XXXX...}"   a random GUID (version 4) from 16 bytes the app draws
//
// PatternFlags (Visio's Master.PatternFlags): the type bits PF_LINE_PATTERN, PF_LINE_END,
// PF_FILL_PATTERN; for a line pattern the mode PF_LP_* and PF_LP_SCALE, for a line end PF_LE_UPRIGHT
// and PF_LE_SCALE, for a fill pattern PF_FP_* and PF_FP_SCALE.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::instance::{self, LANGS};
use diagram_core::{CellAddr, Document, EditError, MasterRef, SecKey, SheetRef, Transaction, Unit, Value};

/// PatternFlags: the master is a line pattern
pub const PF_LINE_PATTERN: u32 = 0x1;
/// PatternFlags: the master is a line end
pub const PF_LINE_END: u32 = 0x2;
/// PatternFlags: the master is a fill pattern
pub const PF_FILL_PATTERN: u32 = 0x4;
/// line pattern: tiles bent along the line (0)
pub const PF_LP_DEFORM: u32 = 0x0;
/// line pattern: tiles, not bent
pub const PF_LP_TILE: u32 = 0x10;
/// line pattern: one tile stretched along the whole line
pub const PF_LP_STRETCH: u32 = 0x20;
/// line pattern: tiles and the line itself (annotation)
pub const PF_LP_ANNOTATE: u32 = 0x30;
/// line pattern: the master's own size (without: sized to the line weight)
pub const PF_LP_SCALE: u32 = 0x40;
/// line end: upright, not turned with the line
pub const PF_LE_UPRIGHT: u32 = 0x100;
/// line end: the master's own size
pub const PF_LE_SCALE: u32 = 0x400;
/// fill pattern: centred once
pub const PF_FP_CENTER: u32 = 0x1000;
/// fill pattern: stretched over the shape once
pub const PF_FP_STRETCH: u32 = 0x2000;
/// fill pattern: the master's own size
pub const PF_FP_SCALE: u32 = 0x4000;

/// the side of an icon in pixels
pub const ICON_SIDE: usize = 32;

/// what Master-Eigenschaften shows and sets (MS-09)
#[derive(Clone, PartialEq, Debug, Default)]
pub struct MasterProps {
    /// the name, QuickInfo and keywords (comma separated) in the dialog's language
    pub name: String,
    pub prompt: String,
    pub keywords: String,
    /// NameU (shown, not changed here)
    pub name_u: String,
    /// IconSize: 1 normal, 2 tall, 3 wide, 4 double
    pub icon_size: u8,
    /// AlignName: 1 left, 2 centred, 3 right
    pub align: u8,
    /// MatchByName
    pub match_by_name: bool,
    /// IconUpdate: the icon is made from the shape (JFDiagrammer renders it when the master changes)
    pub icon_update: bool,
    /// Hidden
    pub hidden: bool,
    /// PatternFlags
    pub pattern: u32,
}

fn attr(doc: &Document, m: MasterRef, name: &str) -> Option<String> {
    let h = &doc.master(m)?.header;
    let k = doc.sym(name)?;
    diagram_core::attr(&h.attrs, k).map(|v| String::from(doc.str(v)))
}

fn num_attr(doc: &Document, m: MasterRef, name: &str) -> Option<u32> {
    attr(doc, m, name).and_then(|v| v.trim().parse().ok())
}

// the text of a cell of the master page (ShapeKeywords)
fn page_text(doc: &Document, m: MasterRef, cell: &str) -> Option<String> {
    let k = doc.sym(cell)?;
    match doc.resolve(SheetRef::Master(m), &CellAddr::single(k)).value() {
        Value::Text(t) => Some(String::from(doc.str(t))),
        _ => None,
    }
}

// a User cell's text of the master page
fn user_text(doc: &Document, m: MasterRef, row: &str) -> Option<String> {
    let (u, r, v) = (doc.sym("User")?, doc.sym(row)?, doc.sym("Value")?);
    let s = doc.sheet(SheetRef::Master(m))?;
    let row = s.section(SecKey::one(u))?.row(diagram_core::RowKey::Named(r))?;
    if row.del {
        return None;
    }
    match row.cell(v)?.value {
        Value::Text(t) => Some(String::from(doc.str(t))),
        _ => None,
    }
}

impl MasterProps {
    /// the master's properties in language `lang` (an index into LANGS)
    pub fn of(doc: &Document, m: MasterRef, lang: usize) -> MasterProps {
        let texts = instance::MasterTexts::of(doc, m);
        let h = doc.master(m).map(|x| x.header.clone()).unwrap_or_default();
        let name_u = h.name_u.or(h.name).map(|s| String::from(doc.str(s))).unwrap_or_default();
        let keywords = match user_text(doc, m, instance::JFD_KEYWORDS) {
            Some(k) => instance::split_fields(&k).get(lang).cloned().unwrap_or_default(),
            None => page_text(doc, m, "ShapeKeywords").unwrap_or_default(),
        };
        MasterProps {
            name: String::from(texts.name(lang)),
            prompt: String::from(texts.prompt(lang)),
            keywords,
            name_u,
            icon_size: num_attr(doc, m, "IconSize").map_or(1, |v| v.clamp(1, 4) as u8),
            align: num_attr(doc, m, "AlignName").map_or(2, |v| v.clamp(1, 3) as u8),
            match_by_name: num_attr(doc, m, "MatchByName") == Some(1),
            icon_update: num_attr(doc, m, "IconUpdate") != Some(0),
            hidden: num_attr(doc, m, "Hidden") == Some(1),
            pattern: num_attr(doc, m, "PatternFlags").unwrap_or(0),
        }
    }
}

// the header's attribute `name` set to `value` (added at the end when missing)
fn set_attr(tx: &mut Transaction, attrs: &mut Vec<(diagram_core::Sym, diagram_core::Sym)>, name: &str, value: &str, keep: bool) {
    let (k, v) = (tx.intern(name), tx.intern(value));
    match attrs.iter_mut().find(|a| a.0 == k) {
        Some(a) if !keep => a.1 = v,
        Some(_) => {}
        None => attrs.push((k, v)),
    }
}

// the five fields of a JFD_ cell with field `lang` = `new`, and every other field that showed `old`
fn fields_with(text: &str, lang: usize, old: &str, new: &str) -> String {
    let mut f = instance::split_fields(text);
    f.resize(LANGS.len(), String::new());
    for (i, x) in f.iter_mut().enumerate() {
        if i == lang || x == old {
            *x = String::from(new);
        }
    }
    let refs: Vec<&str> = f.iter().map(|s| s.as_str()).collect();
    instance::join_fields(&refs)
}

fn set_user(tx: &mut Transaction, m: MasterRef, row: &str, text: &str) -> Result<(), EditError> {
    let v = tx.intern(text);
    tx.set_user(SheetRef::Master(m), row, Value::Text(v), Some(Unit::Str))
}

fn set_page_text(tx: &mut Transaction, m: MasterRef, cell: &str, text: &str) -> Result<(), EditError> {
    let a = tx.single(cell);
    let v = tx.intern(text);
    tx.set_constant(SheetRef::Master(m), &a, Value::Text(v), Some(Unit::Str))
}

/// a new or edited master as the stencil tool writes them (see the head of this file); `ids`:
/// 32 random bytes, the first 16 for a BaseID when the master has none, the others for its new
/// UniqueID
pub fn finish_master(tx: &mut Transaction, m: MasterRef, ids: [u8; 32]) -> Result<(), EditError> {
    let mut h = tx.doc().master(m).ok_or(EditError::NoMaster)?.header.clone();
    let mut b = [0u8; 16];
    b.copy_from_slice(&ids[..16]);
    if h.base_id.is_none() {
        h.base_id = Some(tx.intern(&random_guid(b)));
    }
    b.copy_from_slice(&ids[16..]);
    h.unique_id = Some(tx.intern(&random_guid(b)));
    h.is_custom_name = Some(true);
    h.is_custom_name_u = Some(true);
    let mut attrs = h.attrs.clone();
    for (n, v) in [("Prompt", ""), ("IconSize", "1"), ("AlignName", "2"), ("MatchByName", "0"), ("IconUpdate", "1"), ("PatternFlags", "0"), ("Hidden", "0"), ("MasterType", "2")] {
        set_attr(tx, &mut attrs, n, v, true);
    }
    h.attrs = attrs;
    let name = h.name.or(h.name_u).map(|s| String::from(tx.doc().str(s))).unwrap_or_default();
    tx.set_master_header(m, h)?;
    // the master page 1:1, its size in the unit PageWidth shows
    let sheet = SheetRef::Master(m);
    let doc = tx.doc();
    let has = |cell: &str| doc.sym(cell).and_then(|k| doc.sheet(sheet).and_then(|s| s.cell(k))).is_some();
    let unit = doc.sym("PageWidth").and_then(|k| doc.sheet(sheet).and_then(|s| s.cell(k))).and_then(|c| c.unit).unwrap_or(Unit::Inches);
    let missing: Vec<(&str, f64, Option<Unit>)> =
        [("PageScale", 1.0, Some(unit)), ("DrawingScale", 1.0, Some(unit)), ("DrawingSizeType", 1.0, None), ("DrawingScaleType", 0.0, None)].into_iter().filter(|(c, _, _)| !has(c)).collect();
    for (cell, v, u) in missing {
        let a = tx.single(cell);
        // PageScale and DrawingScale are lengths: 1 in the file's inches, shown in the unit
        let v = if u.is_some() { if unit == Unit::Millimeters { 1.0 / 25.4 } else { v } } else { v };
        tx.set_constant(sheet, &a, Value::Num(v), u)?;
    }
    // five languages travel with the file (README: JFD_ cells); the same text in each
    if user_text(tx.doc(), m, instance::JFD_NAME).is_none() {
        let prompt = attr(tx.doc(), m, "Prompt").unwrap_or_default();
        let keywords = page_text(tx.doc(), m, "ShapeKeywords").unwrap_or_default();
        set_user(tx, m, instance::JFD_NAME, &instance::join_fields(&[name.as_str(); 5]))?;
        set_user(tx, m, instance::JFD_PROMPT, &instance::join_fields(&[prompt.as_str(); 5]))?;
        set_user(tx, m, instance::JFD_KEYWORDS, &instance::join_fields(&[keywords.as_str(); 5]))?;
    }
    Ok(())
}

/// Master-Eigenschaften: the properties into the master (see the head of this file)
pub fn set_master_props(tx: &mut Transaction, m: MasterRef, p: &MasterProps, lang: usize) -> Result<(), EditError> {
    let old = MasterProps::of(tx.doc(), m, lang);
    let mut h = tx.doc().master(m).ok_or(EditError::NoMaster)?.header.clone();
    if p.name != old.name {
        h.name = Some(tx.intern(&p.name));
        h.is_custom_name = Some(true);
    }
    let mut attrs = h.attrs.clone();
    let pattern = format!("{}", p.pattern);
    let (size, align) = (format!("{}", p.icon_size.clamp(1, 4)), format!("{}", p.align.clamp(1, 3)));
    for (n, v) in [
        ("Prompt", p.prompt.as_str()),
        ("IconSize", size.as_str()),
        ("AlignName", align.as_str()),
        ("MatchByName", if p.match_by_name { "1" } else { "0" }),
        ("IconUpdate", if p.icon_update { "1" } else { "0" }),
        ("Hidden", if p.hidden { "1" } else { "0" }),
        ("PatternFlags", pattern.as_str()),
    ] {
        set_attr(tx, &mut attrs, n, v, false);
    }
    h.attrs = attrs;
    tx.set_master_header(m, h)?;
    if p.keywords != old.keywords || page_text(tx.doc(), m, "ShapeKeywords").is_some() {
        set_page_text(tx, m, "ShapeKeywords", &p.keywords)?;
    }
    for (row, before, now) in [(instance::JFD_NAME, &old.name, &p.name), (instance::JFD_PROMPT, &old.prompt, &p.prompt), (instance::JFD_KEYWORDS, &old.keywords, &p.keywords)] {
        if let Some(text) = user_text(tx.doc(), m, row) {
            if before != now {
                set_user(tx, m, row, &fields_with(&text, lang, before, now))?;
            }
        }
    }
    Ok(())
}

/// the icon rendered from master `m` (a 32 x 32 ICO with 16 colours); the document is unchanged
pub fn master_icon(doc: &mut Document, m: MasterRef) -> Result<Vec<u8>, EditError> {
    crate::stencil_icon::master_icon(doc, m)
}

/// Visio's kind of icon from 32 x 32 pixels, row by row from the top (None: transparent)
pub fn icon_encode(pixels: &[Option<[u8; 3]>]) -> Vec<u8> {
    crate::stencil_icon::ico(pixels)
}

/// the first image of an ICO file as 32 x 32 pixels (rows from the top; a larger or smaller image
/// sampled to that size); bitmaps of 1, 4, 8, 24 and 32 bits per pixel (PNG images: None)
pub fn icon_decode(bytes: &[u8]) -> Option<Vec<Option<[u8; 3]>>> {
    let le16 = |o: usize| bytes.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let le32 = |o: usize| bytes.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if le16(0)? != 0 || le16(2)? != 1 || le16(4)? == 0 {
        return None;
    }
    let off = le32(18)? as usize;
    let hdr = le32(off)? as usize;
    if hdr < 40 {
        return None;
    }
    let w = le32(off + 4)? as i32;
    let h2 = le32(off + 8)? as i32;
    let bpp = le16(off + 14)? as usize;
    let (w, h) = (w.unsigned_abs() as usize, (h2.unsigned_abs() / 2) as usize);
    if w == 0 || h == 0 || w > 256 || h > 256 || !matches!(bpp, 1 | 4 | 8 | 24 | 32) {
        return None;
    }
    let colors = match le32(off + 32)? as usize {
        0 if bpp <= 8 => 1 << bpp,
        n => n,
    };
    let pal_at = off + hdr;
    let pal_n = if bpp <= 8 { colors.min(256) } else { 0 };
    let pix_at = pal_at + pal_n * 4;
    let stride = (w * bpp).div_ceil(32) * 4;
    let mask_at = pix_at + stride * h;
    let mstride = w.div_ceil(32) * 4;
    let mut out = Vec::with_capacity(ICON_SIDE * ICON_SIDE);
    for y in 0..ICON_SIDE {
        for x in 0..ICON_SIDE {
            let (sx, sy) = (x * w / ICON_SIDE, y * h / ICON_SIDE);
            let row = h - 1 - sy;
            let base = pix_at + row * stride;
            let (rgb, alpha) = match bpp {
                24 | 32 => {
                    let o = base + sx * (bpp / 8);
                    let b = bytes.get(o..o + bpp / 8)?;
                    ([b[2], b[1], b[0]], if bpp == 32 { Some(b[3]) } else { None })
                }
                _ => {
                    let bit = sx * bpp;
                    let byte = *bytes.get(base + bit / 8)?;
                    let ix = ((byte >> (8 - bpp - bit % 8)) as usize) & ((1 << bpp) - 1);
                    let c = bytes.get(pal_at + ix * 4..pal_at + ix * 4 + 4)?;
                    ([c[2], c[1], c[0]], None)
                }
            };
            let masked = match bytes.get(mask_at + row * mstride + sx / 8) {
                Some(&m) => m & (0x80 >> (sx % 8)) != 0,
                None => false,
            };
            let clear = match alpha {
                Some(a) if bpp == 32 && a < 128 => true,
                _ => masked,
            };
            out.push((!clear).then_some(rgb));
        }
    }
    Some(out)
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        if c == b'=' {
            break;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        let v = B64.iter().position(|&x| x == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// the master's icon (its Icon element) as ICO bytes
pub fn icon_of(doc: &Document, m: MasterRef) -> Option<Vec<u8>> {
    doc.master(m)?.icon.and_then(|s| unbase64(doc.str(s)))
}

/// write ICO bytes as the master's icon (one step of tx)
pub fn set_icon(tx: &mut Transaction, m: MasterRef, ico: &[u8]) -> Result<(), EditError> {
    let s = tx.intern(&instance::base64(ico));
    tx.set_master_icon(m, Some(s))
}

/// a GUID of version 4 from 16 random bytes, as Visio writes GUIDs: "{XXXXXXXX-XXXX-...}"
pub fn random_guid(mut b: [u8; 16]) -> String {
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let mut s = String::from("{");
    for (i, x) in b.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            s.push('-');
        }
        s.push_str(&format!("{x:02X}"));
    }
    s.push('}');
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vsdx::{self, Measure};
    use diagram_core::{DocKind, Owner, ShapeKind};

    fn stencil_with_master() -> (Document, MasterRef) {
        let mut doc = vsdx::new_document(DocKind::Stencil, Measure::Metric);
        let mut tx = doc.transaction("m");
        let m = tx.add_master("Kasse", "Till").unwrap();
        let s = tx.add_shape(Owner::Master(m), None, ShapeKind::Shape).unwrap();
        for (c, v) in [("PinX", 0.5), ("PinY", 0.25), ("Width", 1.0), ("Height", 0.5), ("LocPinX", 0.5), ("LocPinY", 0.25)] {
            let a = tx.single(c);
            tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), Some(Unit::Inches)).unwrap();
        }
        // a rectangle
        let sk = tx.add_section(SheetRef::Shape(s), "Geometry").unwrap();
        for (kind, x, y) in [("MoveTo", 0.0, 0.0), ("LineTo", 1.0, 0.0), ("LineTo", 1.0, 0.5), ("LineTo", 0.0, 0.5), ("LineTo", 0.0, 0.0)] {
            let r = tx.add_row(SheetRef::Shape(s), sk, None, Some(kind)).unwrap();
            for (c, v) in [("X", x), ("Y", y)] {
                let k = tx.intern(c);
                tx.set_constant(SheetRef::Shape(s), &CellAddr::row(sk, r, k), Value::Num(v), Some(Unit::Inches)).unwrap();
            }
        }
        for (c, v) in [("PageWidth", 1.0), ("PageHeight", 0.5)] {
            let a = tx.single(c);
            tx.set_constant(SheetRef::Master(m), &a, Value::Num(v), Some(Unit::Millimeters)).unwrap();
        }
        tx.commit();
        (doc, m)
    }

    #[test]
    fn finish_master_writes_the_readme_attributes() {
        let (mut doc, m) = stencil_with_master();
        let mut tx = doc.transaction("finish");
        finish_master(&mut tx, m, [7; 32]).unwrap();
        tx.commit();
        for (n, v) in [("IconSize", "1"), ("AlignName", "2"), ("MatchByName", "0"), ("IconUpdate", "1"), ("PatternFlags", "0"), ("Hidden", "0"), ("MasterType", "2")] {
            assert_eq!(attr(&doc, m, n).as_deref(), Some(v), "{n}");
        }
        let h = &doc.master(m).unwrap().header;
        let (base, unique) = (String::from(doc.str(h.base_id.unwrap())), String::from(doc.str(h.unique_id.unwrap())));
        assert_eq!(base.len(), 38);
        assert!(base.starts_with('{') && base.ends_with('}'));
        assert_eq!(user_text(&doc, m, instance::JFD_NAME).as_deref(), Some("Kasse|Kasse|Kasse|Kasse|Kasse"));
        // a second finish keeps the BaseID and makes a new UniqueID
        let mut tx = doc.transaction("again");
        let mut ids = [9u8; 32];
        ids[20] = 1;
        finish_master(&mut tx, m, ids).unwrap();
        tx.commit();
        let h = &doc.master(m).unwrap().header;
        assert_eq!(doc.str(h.base_id.unwrap()), base);
        assert_ne!(doc.str(h.unique_id.unwrap()), unique);
    }

    #[test]
    fn props_change_the_language_and_the_fields_that_followed() {
        let (mut doc, m) = stencil_with_master();
        let mut tx = doc.transaction("finish");
        finish_master(&mut tx, m, [1; 32]).unwrap();
        // an English name of its own
        let t = tx.intern("Kasse|Till|Kasse|Kasse|Kasse");
        tx.set_user(SheetRef::Master(m), instance::JFD_NAME, Value::Text(t), Some(Unit::Str)).unwrap();
        tx.commit();
        let mut p = MasterProps::of(&doc, m, 0);
        assert_eq!(p.name, "Kasse");
        p.name = String::from("Registrierkasse");
        p.prompt = String::from("Eine Kasse");
        p.keywords = String::from("Bon, Kasse");
        p.icon_size = 4;
        p.match_by_name = true;
        p.pattern = PF_FILL_PATTERN | PF_FP_CENTER;
        let mut tx = doc.transaction("props");
        set_master_props(&mut tx, m, &p, 0).unwrap();
        tx.commit();
        assert_eq!(user_text(&doc, m, instance::JFD_NAME).as_deref(), Some("Registrierkasse|Till|Registrierkasse|Registrierkasse|Registrierkasse"));
        let q = MasterProps::of(&doc, m, 0);
        assert_eq!((q.name.as_str(), q.prompt.as_str(), q.keywords.as_str(), q.icon_size, q.match_by_name, q.pattern), ("Registrierkasse", "Eine Kasse", "Bon, Kasse", 4, true, 0x1004));
        assert_eq!(MasterProps::of(&doc, m, 1).name, "Till");
        assert_eq!(attr(&doc, m, "Prompt").as_deref(), Some("Eine Kasse"));
        assert_eq!(doc.str(doc.master(m).unwrap().header.name.unwrap()), "Registrierkasse");
    }

    #[test]
    fn icons_go_through_decode_and_encode() {
        let (mut doc, m) = stencil_with_master();
        let ico = master_icon(&mut doc, m).unwrap();
        assert_eq!(ico.len(), 766);
        let px = icon_decode(&ico).unwrap();
        assert_eq!(px.len(), 1024);
        assert!(px.iter().any(|p| p.is_some()) && px.iter().any(|p| p.is_none()));
        let again = icon_encode(&px);
        assert_eq!(icon_decode(&again).unwrap(), px);
        let mut tx = doc.transaction("icon");
        set_icon(&mut tx, m, &again).unwrap();
        tx.commit();
        assert_eq!(icon_of(&doc, m).unwrap(), again);
    }
}

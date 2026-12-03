// pdf::edit -- changing a document that pdf::read opened, saved as an incremental update (ISO
// 32000-1, 7.5.6): the bytes of the file stay as they are, the objects that change and the new
// ones follow with a cross-reference section and a trailer of their own.  Or written again in
// full (full.rs: save_full, with its encryption, decrypted, or encrypted anew).  An incremental
// update (save) keeps the bytes a signature covers as they are, so it still verifies over them
// (whether a certification's DocMDP permissions allow the change is the verifier's judgement:
// /P 1 allows none), and an encrypted file stays encrypted with its key; save_full writes new
// bytes, so signatures break (it asks for Full::break_signatures) and the encryption is what
// Full::security says.
//
//   let doc = read::Document::open(bytes)?;
//   let mut up = edit::Update::new(&doc);
//   up.set_field("person.name", FieldValue::Text("Jakob"))?;   // form.rs: fill in a form
//   up.flatten(None)?;                                        // the fields into the pages
//   let r = up.add(Object::Dict(d))?;                         // any object -> its Ref
//   up.set(page_ref, Object::Dict(changed))?;                 // replace one
//   let s = up.add_stream(dict, &data)?;                      // FlateDecode
//   let out: Vec<u8> = up.save()?;                            // the file and the update
//   let all: Vec<u8> = up.save_full(&Full::default())?;       // or a new file of it all
//
// set_field and flatten change all they would or, when they fail, nothing.
//
//   Update       new, document, get / resolve (as the update will have it), add / add_stream /
//                add_stream_raw / set / set_stream / delete, save; set_field / flatten /
//                set_fonts / set_lang (form.rs); save_full (full.rs)
//   FieldValue   Text, Check, Choice
//   Full         security (Security::Keep / None / Encrypt(&Encryption)), break_signatures
//
// The section: a cross-reference stream when the newest section of the file is one, else a
// table; /Prev is that section.  A file that was repaired (its cross-reference rebuilt from its
// objects) gets a section that lists every object, and no /Prev: it is whole again (a stream
// when objects lie in object streams).  The trailer keeps /Root, /Info and /Encrypt; /ID keeps
// its first string, the second is a hash of what was added (the same update gives the same
// bytes).  In an encrypted file the strings and streams of what is written are encrypted with
// the document's key (crypt.rs: RC4, AES-128, AES-256); cross-reference streams, a signature's
// /Contents and metadata a file keeps clear (EncryptMetadata false) are not.
//
// An existing stream is written again only as set_stream / set gives it: its data as it is in
// the file when it stays the same object (its key is its number), else decrypted first.

pub(crate) mod form;
mod full;
pub(crate) mod ser;

pub use form::FieldValue;
pub use full::{Full, Security};
pub(crate) use form::{widget_ap, CodeCache};

use crate::font::FontData;
use crate::read::xref::Entry;
use crate::read::{crypt, Dict, Document, Error, Object, Ref, Stream};
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use compress::zlib;
use core::fmt::Write as _;

/// the largest object number (ISO 32000-1, Annex C)
const MAX_NUM: u32 = 8_388_607;

#[derive(Clone)]
enum Item {
    Obj(Object),
    /// a stream: its dictionary (without /Length) and its data, encoded by the dictionary's
    /// filters, not yet encrypted
    Stream(Dict, Vec<u8>),
    /// an existing stream of this same object: its dictionary and its bytes as the file has
    /// them (encrypted with this object's key, if at all)
    Raw(Dict, usize, usize),
    Free,
}

/// what a transaction found before it changed anything: the next number then, each existing
/// object it changed as it was, and the state of the form's work
struct Journal {
    next: u32,
    saved: BTreeMap<u32, Option<(u16, Item)>>,
    fonts: usize,
    filled: bool,
}

/// the changes to one document, written by save() as an incremental update
pub struct Update<'a> {
    doc: &'a Document,
    objs: BTreeMap<u32, (u16, Item)>,
    next: u32,
    pub(crate) fonts: Option<Rc<dyn crate::read::FontSource>>,
    pub(crate) lang: Option<String>,
    /// a field was set: the AcroForm loses /XFA
    pub(crate) filled: bool,
    /// the fonts of the FontSource appearances use, each with its key and the five objects it
    /// becomes (Type0, CIDFont, FontDescriptor, program, ToUnicode); written by save()
    pub(crate) fallback_fonts: Vec<FontData>,
    pub(crate) fallback_meta: Vec<(String, [Ref; 5])>,
    /// the transactions under way (set_field, flatten): all or nothing
    journals: Vec<Journal>,
    /// the signature dictionary to sign (sign.rs) and the bytes /Contents keeps for it: save
    /// writes /ByteRange and /Contents of it as placeholders
    pub(crate) sig: Option<(Ref, usize)>,
}

/// where save put the placeholders of a signature: the offset and length of /ByteRange's array
/// and of /Contents's hex string (with its brackets)
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slot {
    pub range_at: usize,
    pub range_len: usize,
    pub contents_at: usize,
    pub contents_len: usize,
}

/// the placeholder of /ByteRange: four numbers of ten digits fit
const RANGE_PLACEHOLDER: &[u8] = b"[0 0000000000 0000000000 0000000000]";
/// the most bytes a signature's /Contents may keep (its hex twice as many)
pub(crate) const MAX_RESERVE: usize = 64 << 20;
/// what stream_data decodes at most
const MAX_STREAM_DATA: usize = 256 << 20;

impl<'a> Update<'a> {
    /// no changes yet
    pub fn new(doc: &'a Document) -> Update<'a> {
        // object numbers past MAX_NUM (a scan takes any header) give no room: take() says so
        let last = doc.xref_entries().keys().next_back().map_or(0, |&n| n.saturating_add(1));
        let size = doc.trailer().int("Size").and_then(|s| u32::try_from(s).ok()).unwrap_or(0).min(MAX_NUM + 1);
        let last = last.min(MAX_NUM + 1);
        Update { doc, objs: BTreeMap::new(), next: last.max(size).max(1), fonts: None, lang: None, filled: false, fallback_fonts: Vec::new(), fallback_meta: Vec::new(), journals: Vec::new(), sig: None }
    }

    /// the document the update changes
    pub fn document(&self) -> &'a Document {
        self.doc
    }

    /// an object as the update will have it: changed, added, or as in the file (Null when
    /// deleted or missing; a stream added here gives its dictionary)
    pub fn get(&self, r: Ref) -> Object {
        match self.objs.get(&r.num) {
            Some((g, item)) if *g == r.generation => match item {
                Item::Obj(o) => o.clone(),
                Item::Stream(d, _) | Item::Raw(d, _, _) => Object::Dict(d.clone()),
                Item::Free => Object::Null,
            },
            Some(_) => Object::Null,
            None => self.doc.get(r),
        }
    }

    /// follow references until an object that is none (Null after too many)
    pub fn resolve(&self, o: &Object) -> Object {
        let mut cur = o.clone();
        for _ in 0..32 {
            match cur {
                Object::Ref(r) => cur = self.get(r),
                _ => return cur,
            }
        }
        Object::Null
    }

    /// a dictionary (a stream's), resolved; empty when it is none
    pub(crate) fn dict(&self, o: &Object) -> Dict {
        match self.resolve(o) {
            Object::Dict(d) => d,
            Object::Stream(s) => s.dict,
            _ => Dict::new(),
        }
    }

    fn take(&mut self) -> Result<Ref, Error> {
        if self.next > MAX_NUM {
            return Err(Error::Limit("more objects than a PDF file can number"));
        }
        let r = Ref { num: self.next, generation: 0 };
        self.next += 1;
        Ok(r)
    }

    /// an object about to change: each transaction under way keeps it as it was first
    fn note(&mut self, num: u32) {
        for j in &mut self.journals {
            if num < j.next && !j.saved.contains_key(&num) {
                j.saved.insert(num, self.objs.get(&num).cloned());
            }
        }
    }

    /// `f`'s changes, all of them or (when it fails) none: the objects it added are gone, those
    /// it changed are as they were
    pub(crate) fn transaction<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, Error>) -> Result<T, Error> {
        self.journals.push(Journal { next: self.next, saved: BTreeMap::new(), fonts: self.fallback_fonts.len(), filled: self.filled });
        let r = f(self);
        let Some(j) = self.journals.pop() else { return r };
        if r.is_err() {
            let added: Vec<u32> = self.objs.range(j.next..).map(|(&n, _)| n).collect();
            for n in added {
                self.objs.remove(&n);
            }
            for (n, before) in j.saved {
                match before {
                    Some(b) => {
                        self.objs.insert(n, b);
                    }
                    None => {
                        self.objs.remove(&n);
                    }
                }
            }
            self.next = j.next;
            self.fallback_fonts.truncate(j.fonts);
            self.fallback_meta.truncate(j.fonts);
            self.filled = j.filled;
        }
        r
    }

    /// a new object (not a stream: add_stream), and its reference
    pub fn add(&mut self, o: Object) -> Result<Ref, Error> {
        let r = self.take()?;
        self.set(r, o)?;
        Ok(r)
    }

    /// a new stream of `data`, compressed with FlateDecode (dict: its other keys)
    pub fn add_stream(&mut self, dict: Dict, data: &[u8]) -> Result<Ref, Error> {
        let r = self.take()?;
        self.set_stream(r, dict, data)?;
        Ok(r)
    }

    /// a new stream whose data is encoded already as the filters of `dict` say
    pub fn add_stream_raw(&mut self, dict: Dict, encoded: Vec<u8>) -> Result<Ref, Error> {
        let r = self.take()?;
        let mut dict = dict;
        dict.remove("Length");
        self.note(r.num);
        self.objs.insert(r.num, (r.generation, Item::Stream(dict, encoded)));
        Ok(r)
    }

    /// object r becomes `o`.  A stream from the document keeps its data (decrypted first when
    /// it was another object's)
    pub fn set(&mut self, r: Ref, o: Object) -> Result<(), Error> {
        if r.num == 0 || r.num > MAX_NUM {
            return Err(Error::Invalid("an object number outside 1 to 8388607"));
        }
        if self.doc.encrypt_ref() == Some(r) {
            return Err(Error::Invalid("the encryption dictionary"));
        }
        let item = match o {
            Object::Stream(s) => self.stream_item(r, *s)?,
            o => {
                // an object that holds itself or a stream is not written
                let mut probe = Vec::new();
                ser::object(&mut probe, &o)?;
                Item::Obj(o)
            }
        };
        if r.num >= self.next {
            self.next = r.num + 1;
        }
        self.note(r.num);
        self.objs.insert(r.num, (r.generation, item));
        Ok(())
    }

    fn stream_item(&self, r: Ref, s: Stream) -> Result<Item, Error> {
        let mut dict = s.dict.clone();
        dict.remove("Length");
        let data = self.doc.data();
        if s.end > data.len() || s.start > s.end {
            return Err(Error::Damaged("a stream outside the file"));
        }
        if s.owner == Some(r) || !self.doc.is_encrypted() {
            return Ok(Item::Raw(dict, s.start, s.end));
        }
        if dict.get("Filter").is_some_and(|f| f.as_name() == Some(b"Crypt") || f.as_array().is_some_and(|a| a.first().and_then(Object::as_name) == Some(b"Crypt"))) {
            return Err(Error::Unsupported("moving a stream with a /Crypt filter"));
        }
        let plain = match (self.doc.crypt(), s.owner) {
            (Some(c), Some(o)) if !exempt(c, &dict) => c.stream(o, &data[s.start..s.end], None, dict.is("Type", "EmbeddedFile")),
            _ => data[s.start..s.end].to_vec(),
        };
        Ok(Item::Stream(dict, plain))
    }

    /// stream r becomes `data`, compressed with FlateDecode (dict: its other keys)
    pub fn set_stream(&mut self, r: Ref, dict: Dict, data: &[u8]) -> Result<(), Error> {
        if r.num == 0 || r.num > MAX_NUM {
            return Err(Error::Invalid("an object number outside 1 to 8388607"));
        }
        if self.doc.encrypt_ref() == Some(r) {
            return Err(Error::Invalid("the encryption dictionary"));
        }
        let mut dict = dict;
        dict.remove("Length");
        dict.remove("DecodeParms");
        dict.insert("Filter", Object::name("FlateDecode"));
        let z = zlib::compress(data, 6);
        if r.num >= self.next {
            self.next = r.num + 1;
        }
        self.note(r.num);
        self.objs.insert(r.num, (r.generation, Item::Stream(dict, z)));
        Ok(())
    }

    /// object r is gone (a free entry with the next generation)
    pub fn delete(&mut self, r: Ref) {
        if r.num != 0 && r.num <= MAX_NUM && self.doc.encrypt_ref() != Some(r) {
            self.note(r.num);
            self.objs.insert(r.num, (r.generation, Item::Free));
        }
    }

    /// nothing changed
    pub fn is_empty(&self) -> bool {
        self.objs.is_empty()
    }

    /// object r is a stream (one of the file's, or one this update adds)
    pub(crate) fn is_stream(&self, r: Ref) -> bool {
        match self.objs.get(&r.num) {
            Some((g, item)) if *g == r.generation => matches!(item, Item::Stream(..) | Item::Raw(..)),
            Some(_) => false,
            None => matches!(self.doc.get(r), Object::Stream(_)),
        }
    }

    /// a stream's data as the update has it, decoded: one it adds, else the file's (None: no
    /// stream, or one that does not decode)
    pub(crate) fn stream_data(&self, r: Ref) -> Option<Vec<u8>> {
        let file = || match self.doc.get(r) {
            Object::Stream(s) => self.doc.decode(&s).ok(),
            _ => None,
        };
        match self.objs.get(&r.num) {
            Some((g, Item::Stream(d, data))) if *g == r.generation => match crate::read::filter::apply(&crate::read::filter::chain(d), data.clone(), MAX_STREAM_DATA) {
                Ok((out, None)) => Some(out),
                _ => None,
            },
            Some((g, Item::Raw(..))) if *g == r.generation => file(),
            Some(_) => None,
            None => file(),
        }
    }

    /// the objects of the fallback fonts, subset to the glyphs their appearances drew
    fn font_items(&self) -> Result<Vec<(Ref, Item)>, Error> {
        let mut out = Vec::new();
        for (fd, (_, refs)) in self.fallback_fonts.iter().zip(&self.fallback_meta) {
            let base = Object::Name(crate::read::Name(fd.base_font()));
            let mut t0 = Dict::new();
            t0.insert("Type", Object::name("Font"));
            t0.insert("Subtype", Object::name("Type0"));
            t0.insert("BaseFont", base.clone());
            t0.insert("Encoding", Object::name("Identity-H"));
            t0.insert("DescendantFonts", Object::Array(alloc::vec![Object::Ref(refs[1])]));
            t0.insert("ToUnicode", Object::Ref(refs[4]));
            out.push((refs[0], Item::Obj(Object::Dict(t0))));
            let mut cid = Dict::new();
            cid.insert("Type", Object::name("Font"));
            cid.insert("Subtype", Object::name(if fd.cff { "CIDFontType0" } else { "CIDFontType2" }));
            cid.insert("BaseFont", base);
            let mut info = Dict::new();
            info.insert("Registry", Object::String(b"Adobe".to_vec()));
            info.insert("Ordering", Object::String(b"Identity".to_vec()));
            info.insert("Supplement", Object::Int(0));
            cid.insert("CIDSystemInfo", Object::Dict(info));
            cid.insert("FontDescriptor", Object::Ref(refs[2]));
            cid.insert("W", parse(&fd.widths())?);
            if !fd.cff {
                cid.insert("CIDToGIDMap", Object::name("Identity"));
            }
            out.push((refs[1], Item::Obj(Object::Dict(cid))));
            let mut desc = b"<<".to_vec();
            fd.descriptor(&mut desc);
            desc.extend_from_slice(b">>");
            let Object::Dict(mut desc) = parse(&desc)? else { return Err(Error::Invalid("a font descriptor")) };
            desc.insert(if fd.cff { "FontFile3" } else { "FontFile2" }, Object::Ref(refs[3]));
            out.push((refs[2], Item::Obj(Object::Dict(desc))));
            let prog = fd.program().map_err(|_| Error::Invalid("a fallback font that cannot be embedded"))?;
            let mut pd = Dict::new();
            if fd.cff {
                pd.insert("Subtype", Object::name("CIDFontType0C"));
            } else {
                pd.insert("Length1", Object::Int(prog.len() as i64));
            }
            pd.insert("Filter", Object::name("FlateDecode"));
            out.push((refs[3], Item::Stream(pd, zlib::compress(&prog, 6))));
            let mut td = Dict::new();
            td.insert("Filter", Object::name("FlateDecode"));
            out.push((refs[4], Item::Stream(td, zlib::compress(&fd.to_unicode(), 6))));
        }
        Ok(out)
    }

    /// the file with the update after it (the file as it was when nothing changed)
    pub fn save(&self) -> Result<Vec<u8>, Error> {
        if self.sig.is_some() {
            return Err(Error::Invalid("a signature is prepared: sign() saves it"));
        }
        Ok(self.save_slot()?.0)
    }

    /// the file and the update, and where the signature's placeholders are (sign.rs)
    pub(crate) fn save_slot(&self) -> Result<(Vec<u8>, Option<Slot>), Error> {
        let doc = self.doc;
        let mut out = doc.data().to_vec();
        let mut slot = None;
        if self.objs.is_empty() {
            return Ok((out, None));
        }
        let base = out.len();
        if !matches!(out.last(), Some(b'\n' | b'\r')) {
            out.push(b'\n');
        }
        let crypt = doc.crypt();
        // (offset or None for free, generation)
        let mut written: BTreeMap<u32, (Option<usize>, u16)> = BTreeMap::new();
        let fonts = self.font_items()?;
        let mut items: BTreeMap<u32, (u16, &Item)> = self.objs.iter().map(|(&n, (g, it))| (n, (*g, it))).collect();
        for (r, it) in &fonts {
            items.insert(r.num, (r.generation, it));
        }
        for (&num, &(generation, item)) in &items {
            let generation = &generation;
            let r = Ref { num, generation: *generation };
            match item {
                Item::Free => {
                    written.insert(num, (None, generation.saturating_add(1)));
                    continue;
                }
                Item::Obj(o) => {
                    written.insert(num, (Some(out.len()), *generation));
                    let _ = write!(crate::obj::Fmt(&mut out), "{num} {generation} obj\n");
                    let mut o = o.clone();
                    let sig = self.sig.filter(|s| s.0 == r);
                    if let (Some(_), Object::Dict(d)) = (sig, &mut o) {
                        // a signature: /ByteRange and /Contents last, as placeholders of a
                        // width that does not change when they are filled in
                        d.remove("ByteRange");
                        d.remove("Contents");
                    }
                    if let Some(c) = crypt {
                        c.seal_strings(r, &mut o);
                    }
                    if let Some((_, reserve)) = sig {
                        if reserve > MAX_RESERVE {
                            return Err(Error::Limit("more bytes kept for a signature than 64 MiB"));
                        }
                        let mut body = Vec::new();
                        ser::object(&mut body, &o)?;
                        if !body.ends_with(b">>") {
                            return Err(Error::Invalid("a signature that is no dictionary"));
                        }
                        out.extend_from_slice(&body[..body.len() - 2]);
                        out.extend_from_slice(b"/ByteRange ");
                        let range_at = out.len();
                        out.extend_from_slice(RANGE_PLACEHOLDER);
                        out.extend_from_slice(b"/Contents ");
                        let contents_at = out.len();
                        out.push(b'<');
                        out.resize(out.len() + 2 * reserve, b'0');
                        out.push(b'>');
                        out.extend_from_slice(b">>");
                        slot = Some(Slot { range_at, range_len: RANGE_PLACEHOLDER.len(), contents_at, contents_len: 2 * reserve + 2 });
                    } else {
                        ser::object(&mut out, &o)?;
                    }
                }
                Item::Stream(d, data) => {
                    written.insert(num, (Some(out.len()), *generation));
                    let mut dict = Object::Dict(d.clone());
                    let sealed;
                    let body: &[u8] = match crypt {
                        Some(c) => {
                            c.seal_strings(r, &mut dict);
                            if exempt(c, d) {
                                data
                            } else {
                                sealed = c.seal_stream(r, data, d.is("Type", "EmbeddedFile"));
                                &sealed
                            }
                        }
                        None => data,
                    };
                    stream_obj(&mut out, r, &dict, body)?;
                }
                Item::Raw(d, start, end) => {
                    written.insert(num, (Some(out.len()), *generation));
                    let mut dict = Object::Dict(d.clone());
                    if let Some(c) = crypt {
                        c.seal_strings(r, &mut dict);
                    }
                    let raw = doc.data()[*start..*end].to_vec();
                    stream_obj(&mut out, r, &dict, &raw)?;
                }
            }
            out.extend_from_slice(b"\nendobj\n");
        }
        self.xref(&mut out, base, written)?;
        Ok((out, slot))
    }

    /// the cross-reference section and trailer after the objects
    fn xref(&self, out: &mut Vec<u8>, base: usize, written: BTreeMap<u32, (Option<usize>, u16)>) -> Result<(), Error> {
        let doc = self.doc;
        let start = doc.xref_start();
        // what the section lists: the objects written, and for a repaired file all the others
        #[derive(Clone, Copy)]
        enum E {
            At(usize, u16),
            InStream(u32, u32),
            Free(u16),
        }
        let mut list: BTreeMap<u32, E> = BTreeMap::new();
        if start.is_none() {
            for (&n, &(e, g)) in doc.xref_entries() {
                match e {
                    Entry::At(o) => list.insert(n, E::At(o, g)),
                    Entry::InStream(s, i) => list.insert(n, E::InStream(s, i)),
                    Entry::Free => None,
                };
            }
        }
        for (n, (o, g)) in written {
            list.insert(n, match o {
                Some(o) => E::At(o, g),
                None => E::Free(g),
            });
        }
        let in_streams = list.values().any(|e| matches!(e, E::InStream(..)));
        let as_stream = start.map(|s| s.1).unwrap_or(false) || in_streams;
        let mut size = self.next.max(list.keys().next_back().map_or(1, |&n| n + 1));
        let xref_num = size;
        if as_stream {
            size += 1;
        }
        // the trailer's keys
        let t = doc.trailer();
        let mut tr = Dict::new();
        tr.insert("Size", Object::Int(size as i64));
        if let Some((off, _)) = start {
            tr.insert("Prev", Object::Int(off as i64));
        }
        for k in ["Root", "Info", "Encrypt"] {
            if let Some(v) = t.get(k) {
                tr.insert(k, v.clone());
            }
        }
        let first = match t.get("ID") {
            Some(Object::Array(a)) => a.first().and_then(Object::as_bytes).map(<[u8]>::to_vec),
            _ => None,
        };
        let new_id = crypto::md5(&out[base..]).to_vec();
        tr.insert("ID", Object::Array(alloc::vec![Object::String(first.unwrap_or_else(|| new_id.clone())), Object::String(new_id)]));
        let at = out.len();
        if as_stream {
            list.insert(xref_num, E::At(at, 0));
            let wide = list.values().map(|e| match *e {
                E::At(o, _) => o as u64,
                E::InStream(s, _) => s as u64,
                E::Free(_) => 0,
            });
            let max = wide.max().unwrap_or(0);
            let w1 = if max < 1 << 32 { 4 } else { 8 };
            let w2 = 2usize;
            let mut rows = Vec::new();
            let mut index = Vec::new();
            let mut run: Option<(u32, u32)> = None;
            for (&n, e) in &list {
                match run {
                    Some((s, c)) if s + c == n => run = Some((s, c + 1)),
                    Some((s, c)) => {
                        index.push(Object::Int(s as i64));
                        index.push(Object::Int(c as i64));
                        run = Some((n, 1));
                    }
                    None => run = Some((n, 1)),
                }
                let (kind, f2, f3) = match *e {
                    E::At(o, g) => (1u8, o as u64, g as u64),
                    E::InStream(s, i) => (2, s as u64, i as u64),
                    E::Free(g) => (0, 0, g as u64),
                };
                if f3 > 0xFFFF {
                    return Err(Error::Limit("an object stream of more than 65535 objects"));
                }
                rows.push(kind);
                rows.extend_from_slice(&f2.to_be_bytes()[8 - w1..]);
                rows.extend_from_slice(&f3.to_be_bytes()[8 - w2..]);
            }
            if let Some((s, c)) = run {
                index.push(Object::Int(s as i64));
                index.push(Object::Int(c as i64));
            }
            tr.insert("Type", Object::name("XRef"));
            tr.insert("W", Object::Array(alloc::vec![Object::Int(1), Object::Int(w1 as i64), Object::Int(w2 as i64)]));
            tr.insert("Index", Object::Array(index));
            tr.insert("Filter", Object::name("FlateDecode"));
            let z = zlib::compress(&rows, 6);
            stream_obj(out, Ref { num: xref_num, generation: 0 }, &Object::Dict(tr), &z)?;
            out.extend_from_slice(b"\nendobj\n");
        } else {
            out.extend_from_slice(b"xref\n");
            let nums: Vec<u32> = list.keys().copied().collect();
            let mut i = 0;
            // a full table begins with object 0, the head of the free list
            if start.is_none() {
                out.extend_from_slice(b"0 1\n0000000000 65535 f\r\n");
            }
            while i < nums.len() {
                let mut j = i + 1;
                while j < nums.len() && nums[j] == nums[j - 1] + 1 {
                    j += 1;
                }
                let _ = write!(crate::obj::Fmt(out), "{} {}\n", nums[i], j - i);
                for n in &nums[i..j] {
                    let _ = match list[n] {
                        E::At(o, g) => write!(crate::obj::Fmt(out), "{o:010} {g:05} n\r\n"),
                        E::Free(g) => write!(crate::obj::Fmt(out), "0000000000 {g:05} f\r\n"),
                        E::InStream(..) => Ok(()),
                    };
                }
                i = j;
            }
            out.extend_from_slice(b"trailer\n");
            ser::object(out, &Object::Dict(tr))?;
            out.push(b'\n');
        }
        let _ = write!(crate::obj::Fmt(out), "startxref\n{at}\n%%EOF\n");
        Ok(())
    }
}

/// an object from its bytes
fn parse(b: &[u8]) -> Result<Object, Error> {
    crate::read::lex::Lexer::new(b, 0).object(false).map_err(|_| Error::Invalid("an object the writer made"))
}

/// a stream the file keeps unencrypted: cross-reference streams, metadata when EncryptMetadata
/// is false, an Identity crypt filter
fn exempt(c: &crypt::Crypt, d: &Dict) -> bool {
    let identity = match d.get("Filter") {
        Some(Object::Name(n)) => n.0 == b"Crypt",
        Some(Object::Array(a)) => a.first().and_then(Object::as_name) == Some(b"Crypt"),
        _ => false,
    };
    d.is("Type", "XRef") || (!c.encrypt_metadata && d.is("Type", "Metadata")) || identity
}

/// `num gen obj << dict /Length n >> stream ... endstream` (without endobj)
fn stream_obj(out: &mut Vec<u8>, r: Ref, dict: &Object, data: &[u8]) -> Result<(), Error> {
    let _ = write!(crate::obj::Fmt(out), "{} {} obj\n", r.num, r.generation);
    let Object::Dict(d) = dict else { return Err(Error::Invalid("a stream without a dictionary")) };
    let mut d = d.clone();
    d.insert("Length", Object::Int(data.len() as i64));
    ser::object(out, &Object::Dict(d))?;
    out.extend_from_slice(b"\nstream\n");
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    Ok(())
}

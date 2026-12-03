// edit::full -- a document written again in full (Update::save_full): every object the trailer
// reaches (/Root, /Info), as the update has it, in a new file with one cross-reference section.
// What no object reaches any longer, and the older revisions of the incremental updates, are
// left out; the objects keep their numbers (the section lists the runs of numbers there are, so
// a number far up costs nothing between), and the new ones (object streams, /Encrypt, a direct
// /Root) come after every number an object refers to, also of objects deleted or missing.  A file whose newest section is a cross-reference
// stream, or that has object streams, gets object streams (of up to 100 objects) and a
// cross-reference stream again; any other a table.
//
//   let out = up.save_full(&Full::default())?;                              // its encryption
//   let out = up.save_full(&Full { security: Security::None, ..Full::default() })?;  // decrypted
//   let out = up.save_full(&Full { security: Security::Encrypt(&enc), ..Full::default() })?;
//
// Security::Keep keeps /Encrypt, the key and the first /ID string, and copies the streams that
// stay the same objects as they are; Security::None and Security::Encrypt decrypt every string
// and stream (a /Crypt filter of a stream is taken off; bytes AES cannot have made are an error,
// not an empty stream; no bytes at all are an empty stream, as viewers read them) and write them in the clear or with the new key.  Changing or removing the
// encryption of an encrypted file needs the owner password (read::Document::opened_as_owner), as
// viewers ask for it.  A file with signatures (a signed field of the document as it was opened, a
// signature dictionary with /ByteRange anywhere the trailer reaches now, usage rights or a
// certification in /Perms) is not written in full unless Full::break_signatures: the bytes they
// cover are gone, so they no longer verify.  The first /ID string stays (a new file has it from
// the bytes, or from the seed when it is encrypted); the second is a hash of the new bytes.
// AES-256 in a file older than PDF 2.0 adds Adobe's extension level 8 to the catalog, as the
// writer does.  Objects go into object streams only where their strings stay as protected as
// they were (not when a file encrypts strings but not streams), and the catalog of an encrypted
// file stays out of them (ISO 32000-2, 7.5.7).

use super::{exempt, ser, stream_obj, Item, Update, MAX_NUM};
use crate::read::crypt::Crypt;
use crate::read::xref::Entry;
use crate::read::{Dict, Error, Object, Ref};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;
use compress::zlib;
use core::fmt::Write as _;

/// the encryption of a document written in full
#[derive(Clone, Copy, Debug)]
pub enum Security<'e> {
    /// as the document has it (its /Encrypt and key; none when it has none)
    Keep,
    /// not encrypted
    None,
    /// encrypted anew
    Encrypt(&'e crate::Encryption),
}

/// how save_full writes the document
#[derive(Clone, Copy, Debug)]
pub struct Full<'e> {
    pub security: Security<'e>,
    /// write a document with signatures although they will not verify (save_full refuses it
    /// otherwise)
    pub break_signatures: bool,
}

impl Default for Full<'_> {
    fn default() -> Self {
        Full { security: Security::Keep, break_signatures: false }
    }
}

/// objects per object stream
const PER_OBJSTM: usize = 100;

/// what an object number holds, to be written
enum Body {
    Obj(Object),
    Stream(Dict, Data),
}

/// a stream's data
enum Data {
    /// encoded by its filters, not encrypted
    Clear(Vec<u8>),
    /// its bytes in the file (start, end), encrypted with the key of an object (if at all)
    File(usize, usize, Option<Ref>),
}

/// a signature dictionary (crypt.rs leaves its /Contents clear for the same reason)
fn is_sig(d: &Dict) -> bool {
    d.contains("ByteRange") && d.contains("Contents") && (d.is("Type", "Sig") || d.is("Type", "DocTimeStamp") || d.contains("SubFilter"))
}

/// the references in an object, and whether it holds a signature dictionary
fn refs(o: &Object, out: &mut Vec<Ref>, signed: &mut bool) {
    let mut stack: Vec<(&Object, u32)> = vec![(o, 0)];
    while let Some((o, depth)) = stack.pop() {
        if depth > crate::read::lex::MAX_DEPTH {
            continue;
        }
        match o {
            Object::Ref(r) => out.push(*r),
            Object::Array(a) => stack.extend(a.iter().map(|v| (v, depth + 1))),
            Object::Dict(d) => {
                *signed |= is_sig(d);
                stack.extend(d.iter().map(|(_, v)| (v, depth + 1)));
            }
            Object::Stream(s) => stack.extend(s.dict.iter().map(|(_, v)| (v, depth + 1))),
            _ => {}
        }
    }
}

/// the references of what a number holds
fn body_refs(b: &Body, out: &mut Vec<Ref>, signed: &mut bool) {
    match b {
        Body::Obj(o) => refs(o, out, signed),
        Body::Stream(d, _) => {
            for (_, v) in d.iter() {
                refs(v, out, signed);
            }
        }
    }
}

/// the name of a stream's /Crypt filter when its first filter is one (Identity when unnamed);
/// /Filter and /DecodeParms resolved (direct_filters)
fn crypt_filter(d: &Dict) -> Option<Vec<u8>> {
    let first_is_crypt = match d.get("Filter") {
        Some(Object::Name(n)) => n.0 == b"Crypt",
        Some(Object::Array(a)) => a.first().and_then(Object::as_name) == Some(b"Crypt"),
        _ => false,
    };
    if !first_is_crypt {
        return None;
    }
    let parms = match d.get("DecodeParms") {
        Some(Object::Array(a)) => a.first().cloned(),
        Some(o) => Some(o.clone()),
        None => None,
    };
    let name = parms.as_ref().and_then(Object::as_dict).and_then(|p| p.name("Name")).unwrap_or(b"Identity");
    Some(name.to_vec())
}

/// a stream's dictionary without its first filter (the /Crypt one); the other filters keep
/// their parameters
fn strip_crypt(d: &mut Dict) {
    match d.get("Filter").cloned() {
        Some(Object::Array(mut a)) if a.len() > 1 => {
            a.remove(0);
            d.insert("Filter", Object::Array(a));
            match d.get("DecodeParms").cloned() {
                Some(Object::Array(mut p)) => {
                    if !p.is_empty() {
                        p.remove(0);
                    }
                    if p.iter().all(Object::is_null) {
                        d.remove("DecodeParms");
                    } else {
                        d.insert("DecodeParms", Object::Array(p));
                    }
                }
                // one dictionary for a chain of several filters belongs to the first
                Some(_) => {
                    d.remove("DecodeParms");
                }
                None => {}
            }
        }
        _ => {
            d.remove("Filter");
            d.remove("DecodeParms");
        }
    }
}

/// whether the document as it was opened is signed: a field with a signature over byte
/// ranges, or usage rights or a certification in the catalog's /Perms
fn opened_signed(doc: &crate::read::Document) -> bool {
    let perms = doc.catalog().get("Perms").map(|p| doc.resolve(p));
    let has_perms = matches!(&perms, Some(Object::Dict(d)) if d.contains("DocMDP") || d.contains("UR3") || d.contains("UR"));
    has_perms || doc.fields().iter().any(|f| f.signature.as_ref().is_some_and(|s| !s.byte_range.is_empty()))
}

impl Update<'_> {
    /// /Filter and /DecodeParms of a stream as direct objects (references resolved, also those
    /// in their arrays), as the reader takes them
    fn direct_filters(&self, d: &mut Dict) {
        for k in ["Filter", "DecodeParms"] {
            if let Some(o) = d.get(k) {
                let v = match self.resolve(o) {
                    Object::Array(a) => Object::Array(a.iter().map(|e| self.resolve(e)).collect()),
                    v => v,
                };
                d.insert(k, v);
            }
        }
    }

    /// the document written again in full, with the update's changes (see edit::full)
    pub fn save_full(&self, opts: &Full) -> Result<Vec<u8>, Error> {
        let doc = self.doc;
        if self.sig.is_some() {
            return Err(Error::Invalid("a signature is prepared: sign() saves it"));
        }
        let keep = matches!(opts.security, Security::Keep);
        if !keep && doc.is_encrypted() && !doc.opened_as_owner() {
            return Err(Error::Invalid("changing a document's encryption needs its owner password"));
        }
        let fonts = self.font_items()?;
        let mut items: BTreeMap<u32, (u16, &Item)> = self.objs.iter().map(|(&n, (g, it))| (n, (*g, it))).collect();
        for (r, it) in &fonts {
            items.insert(r.num, (r.generation, it));
        }
        let encrypt_ref = doc.encrypt_ref();
        let fetch = |r: Ref| -> Option<Body> {
            if let Some(&(g, it)) = items.get(&r.num) {
                if g != r.generation {
                    return None;
                }
                return match it {
                    Item::Obj(o) => Some(Body::Obj(o.clone())),
                    Item::Stream(d, data) => Some(Body::Stream(d.clone(), Data::Clear(data.clone()))),
                    Item::Raw(d, s, e) => Some(Body::Stream(d.clone(), Data::File(*s, *e, Some(r)))),
                    Item::Free => None,
                };
            }
            match doc.get(r) {
                Object::Null => None,
                Object::Stream(s) => {
                    let mut d = s.dict.clone();
                    d.remove("Length");
                    Some(Body::Stream(d, Data::File(s.start, s.end, s.owner)))
                }
                o => Some(Body::Obj(o)),
            }
        };

        // what the trailer reaches, through its references and through a direct /Root or /Info;
        // the direct ones get numbers once all that is known
        let t = doc.trailer();
        let mut bodies: BTreeMap<u32, (u16, Body)> = BTreeMap::new();
        let mut signed = false;
        let mut stack: Vec<Ref> = Vec::new();
        let mut roots: BTreeMap<&str, Ref> = BTreeMap::new();
        let mut direct: Vec<(&str, Object)> = Vec::new();
        for k in ["Root", "Info"] {
            match t.get(k) {
                Some(Object::Ref(r)) => {
                    stack.push(*r);
                    roots.insert(k, *r);
                }
                Some(o @ Object::Dict(_)) => {
                    refs(o, &mut stack, &mut signed);
                    direct.push((k, o.clone()));
                }
                _ => {}
            }
        }
        // the highest number referred to, also where the object is deleted or missing: new numbers
        // come after it, so no reference that pointed to nothing points to a new object
        let mut referred = 0u32;
        while let Some(r) = stack.pop() {
            if r.num == 0 || r.num > MAX_NUM {
                continue;
            }
            referred = referred.max(r.num);
            if bodies.contains_key(&r.num) || encrypt_ref == Some(r) {
                continue;
            }
            let Some(body) = fetch(r) else { continue };
            body_refs(&body, &mut stack, &mut signed);
            bodies.insert(r.num, (r.generation, body));
        }
        roots.retain(|_, r| bodies.contains_key(&r.num));
        let mut next = bodies.keys().next_back().map_or(1, |&n| n + 1).max(encrypt_ref.map_or(0, |r| r.num + 1)).max(referred + 1);
        let mut take = || -> Result<u32, Error> {
            if next > MAX_NUM {
                return Err(Error::Limit("more objects than a PDF file can number"));
            }
            next += 1;
            Ok(next - 1)
        };
        for (k, o) in direct {
            let n = take()?;
            bodies.insert(n, (0, Body::Obj(o)));
            roots.insert(k, Ref { num: n, generation: 0 });
        }
        let Some(&root) = roots.get("Root") else { return Err(Error::Damaged("the catalog")) };
        if (signed || opened_signed(doc)) && !opts.break_signatures {
            return Err(Error::Invalid("a document with signatures written in full (Full::break_signatures)"));
        }

        // the first /ID string, the handler the objects are written with, its dictionary
        let id0: Option<Vec<u8>> = match t.get("ID") {
            Some(Object::Array(a)) => a.first().and_then(Object::as_bytes).filter(|b| !b.is_empty()).map(<[u8]>::to_vec),
            _ => None,
        };
        let mut made: Option<(Crypt, Dict)> = None;
        let mut id0 = id0;
        let mut aes256 = false;
        let crypt: Option<&Crypt> = match opts.security {
            Security::Keep => doc.crypt(),
            Security::None => None,
            Security::Encrypt(e) => {
                let seed = e.seed().ok_or(Error::Invalid("encryption without the system's random numbers needs Encryption::with_seed"))?;
                let id = id0.get_or_insert_with(|| crate::encrypt::derive(&seed, b"file id")[..16].to_vec());
                made = Some(Crypt::create(e, &seed, id)?);
                aes256 = e.cipher == crate::Cipher::Aes256;
                made.as_ref().map(|m| &m.0)
            }
        };
        // the /Encrypt of the new file: (its reference, its dictionary) or a direct dictionary
        let mut enc_obj: Option<(Ref, Object)> = None;
        let mut enc_direct: Option<Object> = None;
        match opts.security {
            Security::Keep if doc.is_encrypted() => match encrypt_ref {
                Some(r) => enc_obj = Some((r, doc.get(r))),
                None => enc_direct = t.get("Encrypt").cloned(),
            },
            Security::Encrypt(_) => {
                if let Some((_, d)) = &made {
                    enc_obj = Some((Ref { num: take()?, generation: 0 }, Object::Dict(d.clone())));
                }
            }
            _ => {}
        }

        // AES-256 below PDF 2.0: Adobe's extension level 8 in the catalog
        let (mut major, mut minor) = doc.version();
        if aes256 && (major, minor) < (2, 0) {
            if let Some((g, Body::Obj(Object::Dict(cat)))) = bodies.get(&root.num) {
                let mut cat = cat.clone();
                let mut ext = match cat.get("Extensions").map(|e| self.resolve(e)) {
                    Some(Object::Dict(d)) => d,
                    _ => Dict::new(),
                };
                let level = self.dict(&ext.get("ADBE").cloned().unwrap_or_default()).int("ExtensionLevel").unwrap_or(0);
                if level < 8 {
                    let mut adbe = Dict::new();
                    adbe.insert("BaseVersion", Object::name("1.7"));
                    adbe.insert("ExtensionLevel", Object::Int(8));
                    ext.insert("ADBE", Object::Dict(adbe));
                    cat.insert("Extensions", Object::Dict(ext));
                    let g = *g;
                    bodies.insert(root.num, (g, Body::Obj(Object::Dict(cat))));
                }
            }
            if (major, minor) < (1, 7) {
                (major, minor) = (1, 7);
            }
        } else if matches!(opts.security, Security::Encrypt(_)) && (major, minor) < (1, 6) {
            (major, minor) = (1, 6);
        }

        // the streams not copied as they are: their filters direct, a /Crypt filter taken off
        // (its name kept for decrypting); one the update added with a /Crypt filter other than
        // Identity says nothing of where its bytes came from
        let mut cfs: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
        for (&num, (generation, body)) in bodies.iter_mut() {
            let Body::Stream(dict, data) = body else { continue };
            let r = Ref { num, generation: *generation };
            let copied = match data {
                Data::File(_, _, key) => keep && (*key == Some(r) || !doc.is_encrypted()),
                Data::Clear(_) => keep,
            };
            if copied {
                continue;
            }
            self.direct_filters(dict);
            if let Some(cf) = crypt_filter(dict) {
                if matches!(data, Data::Clear(_)) && cf != b"Identity" {
                    return Err(Error::Unsupported("a stream of the update with a /Crypt filter other than Identity"));
                }
                strip_crypt(dict);
                cfs.insert(num, cf);
            }
        }

        // what the roots reach now (the catalog or a stream may have lost a reference above)
        let mut reached: BTreeSet<u32> = BTreeSet::new();
        let mut stack: Vec<u32> = roots.values().map(|r| r.num).collect();
        let mut no_sig = false;
        while let Some(n) = stack.pop() {
            if !reached.insert(n) {
                continue;
            }
            if let Some((_, b)) = bodies.get(&n) {
                let mut found = Vec::new();
                body_refs(b, &mut found, &mut no_sig);
                stack.extend(found.into_iter().map(|r| r.num).filter(|n| bodies.contains_key(n)));
            }
        }
        bodies.retain(|n, _| reached.contains(n));

        let mut out = Vec::new();
        let _ = write!(crate::obj::Fmt(&mut out), "%PDF-{major}.{minor}\n");
        // the binary comment: four bytes above 127
        out.extend_from_slice(b"%\xE2\xE3\xCF\xD3\n");

        // object streams as the file had them, where the strings keep their protection
        let objstm = (doc.xref_start().is_some_and(|s| s.1) || doc.xref_entries().values().any(|e| matches!(e.0, Entry::InStream(..)))) && crypt.is_none_or(|c| c.streams_cover_strings());
        // (offset or (object stream, index), generation) of each object written
        #[derive(Clone, Copy)]
        enum At {
            Off(usize, u16),
            In(u32, u32),
        }
        let mut written: BTreeMap<u32, At> = BTreeMap::new();
        let mut members: Vec<(u32, Object)> = Vec::new();
        let data = doc.data();
        for (&num, (generation, body)) in &bodies {
            let r = Ref { num, generation: *generation };
            match body {
                Body::Obj(o) => {
                    let in_stream = objstm && *generation == 0 && !matches!(o, Object::Dict(d) if is_sig(d)) && !(crypt.is_some() && num == root.num);
                    if in_stream {
                        members.push((num, o.clone()));
                        continue;
                    }
                    written.insert(num, At::Off(out.len(), *generation));
                    let _ = write!(crate::obj::Fmt(&mut out), "{num} {generation} obj\n");
                    let mut o = o.clone();
                    if let Some(c) = crypt {
                        c.seal_strings(r, &mut o);
                    }
                    ser::object(&mut out, &o)?;
                }
                Body::Stream(d, body) => {
                    let dict = d.clone();
                    let bytes: Vec<u8> = match body {
                        Data::File(s, e, key) => {
                            let raw = data.get(*s..*e).ok_or(Error::Damaged("a stream outside the file"))?;
                            if keep && (*key == Some(r) || !doc.is_encrypted()) {
                                // as the file has it: encrypted with this object's key, if at all
                                raw.to_vec()
                            } else {
                                let cf = cfs.get(&num).map(Vec::as_slice);
                                let clear = match (doc.crypt(), key) {
                                    (Some(c), Some(k)) if !(dict.is("Type", "XRef") || (!c.encrypt_metadata && dict.is("Type", "Metadata"))) => {
                                        c.stream_checked(*k, raw, cf, dict.is("Type", "EmbeddedFile")).ok_or(Error::Damaged("an encrypted stream of bytes AES cannot have made"))?
                                    }
                                    _ => raw.to_vec(),
                                };
                                match crypt {
                                    Some(c) if !exempt(c, &dict) => c.seal_stream(r, &clear, dict.is("Type", "EmbeddedFile")),
                                    _ => clear,
                                }
                            }
                        }
                        Data::Clear(v) => match crypt {
                            Some(c) if !exempt(c, &dict) => c.seal_stream(r, v, dict.is("Type", "EmbeddedFile")),
                            _ => v.clone(),
                        },
                    };
                    let mut o = Object::Dict(dict);
                    if let Some(c) = crypt {
                        c.seal_strings(r, &mut o);
                    }
                    written.insert(num, At::Off(out.len(), *generation));
                    stream_obj(&mut out, r, &o, &bytes)?;
                }
            }
            out.extend_from_slice(b"\nendobj\n");
        }
        // the objects of object streams: their strings are not encrypted, the stream is
        for chunk in members.chunks(PER_OBJSTM) {
            let n = take()?;
            let mut head = Vec::new();
            let mut body = Vec::new();
            for (i, (num, o)) in chunk.iter().enumerate() {
                let _ = write!(crate::obj::Fmt(&mut head), "{num} {} ", body.len());
                ser::object(&mut body, o)?;
                body.push(b'\n');
                written.insert(*num, At::In(n, i as u32));
            }
            let first = head.len();
            head.extend_from_slice(&body);
            let r = Ref { num: n, generation: 0 };
            let z = zlib::compress(&head, 6);
            let z = match crypt {
                Some(c) => c.seal_stream(r, &z, false),
                None => z,
            };
            let mut d = Dict::new();
            d.insert("Type", Object::name("ObjStm"));
            d.insert("N", Object::Int(chunk.len() as i64));
            d.insert("First", Object::Int(first as i64));
            d.insert("Filter", Object::name("FlateDecode"));
            written.insert(n, At::Off(out.len(), 0));
            stream_obj(&mut out, r, &Object::Dict(d), &z)?;
            out.extend_from_slice(b"\nendobj\n");
        }
        if let Some((r, d)) = &enc_obj {
            written.insert(r.num, At::Off(out.len(), r.generation));
            let _ = write!(crate::obj::Fmt(&mut out), "{} {} obj\n", r.num, r.generation);
            ser::object(&mut out, d)?;
            out.extend_from_slice(b"\nendobj\n");
        }

        // the trailer
        let mut tr = Dict::new();
        tr.insert("Root", Object::Ref(root));
        if let Some(&i) = roots.get("Info") {
            tr.insert("Info", Object::Ref(i));
        }
        if let Some((r, _)) = &enc_obj {
            tr.insert("Encrypt", Object::Ref(*r));
        } else if let Some(e) = enc_direct {
            tr.insert("Encrypt", e);
        }
        let second = crypto::md5(&out).to_vec();
        let first = id0.unwrap_or_else(|| second.clone());
        tr.insert("ID", Object::Array(vec![Object::String(first), Object::String(second)]));
        let list: BTreeMap<u32, (Entry, u16)> = written
            .iter()
            .map(|(&n, &a)| {
                (n, match a {
                    At::Off(o, g) => (Entry::At(o), g),
                    At::In(s, i) => (Entry::InStream(s, i), 0),
                })
            })
            .collect();
        full_xref(&mut out, tr, list, objstm, &mut take)?;
        Ok(out)
    }
}

/// the one cross-reference section of a file written in full: a stream (when `as_stream`) or a
/// table, object 0 as the head of an empty free list, then the runs of numbers written (the
/// numbers between are free; a number far up costs no more than its own entry)
fn full_xref(out: &mut Vec<u8>, mut tr: Dict, mut list: BTreeMap<u32, (Entry, u16)>, as_stream: bool, take: &mut dyn FnMut() -> Result<u32, Error>) -> Result<(), Error> {
    let xref_num = if as_stream { Some(take()?) } else { None };
    let at = out.len();
    if let Some(n) = xref_num {
        list.insert(n, (Entry::At(at), 0));
    }
    list.insert(0, (Entry::Free, 65535));
    let size = list.keys().next_back().map_or(1, |&n| n + 1);
    tr.insert("Size", Object::Int(size as i64));
    // the runs of consecutive numbers: (first, count)
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &n in list.keys() {
        match runs.last_mut() {
            Some((s, c)) if *s + *c == n => *c += 1,
            _ => runs.push((n, 1)),
        }
    }
    if let Some(n) = xref_num {
        let max = list.values().map(|e| match e.0 {
            Entry::At(o) => o as u64,
            Entry::InStream(s, _) => s as u64,
            Entry::Free => 0,
        }).max().unwrap_or(0);
        let w1 = if max < 1 << 32 { 4 } else { 8 };
        let mut rows = Vec::with_capacity(list.len() * (3 + w1));
        for &(kind_e, g) in list.values() {
            let (kind, f2, f3): (u8, u64, u64) = match kind_e {
                Entry::At(o) => (1, o as u64, g as u64),
                Entry::InStream(s, i) => (2, s as u64, i as u64),
                Entry::Free => (0, 0, g as u64),
            };
            if f3 > 0xFFFF {
                return Err(Error::Limit("an object stream of more than 65535 objects"));
            }
            rows.push(kind);
            rows.extend_from_slice(&f2.to_be_bytes()[8 - w1..]);
            rows.extend_from_slice(&f3.to_be_bytes()[6..]);
        }
        tr.insert("Type", Object::name("XRef"));
        tr.insert("W", Object::Array(vec![Object::Int(1), Object::Int(w1 as i64), Object::Int(2)]));
        tr.insert("Index", Object::Array(runs.iter().flat_map(|&(s, c)| [Object::Int(s as i64), Object::Int(c as i64)]).collect()));
        tr.insert("Filter", Object::name("FlateDecode"));
        let z = zlib::compress(&rows, 6);
        stream_obj(out, Ref { num: n, generation: 0 }, &Object::Dict(tr), &z)?;
        out.extend_from_slice(b"\nendobj\n");
    } else {
        out.extend_from_slice(b"xref\n");
        for &(s, c) in &runs {
            let _ = write!(crate::obj::Fmt(out), "{s} {c}\n");
            for (_, &(e, g)) in list.range(s..s + c) {
                let _ = match e {
                    Entry::At(o) => write!(crate::obj::Fmt(out), "{o:010} {g:05} n\r\n"),
                    _ => write!(crate::obj::Fmt(out), "0000000000 {g:05} f\r\n"),
                };
            }
        }
        out.extend_from_slice(b"trailer\n");
        ser::object(out, &Object::Dict(tr))?;
        out.push(b'\n');
    }
    let _ = write!(crate::obj::Fmt(out), "startxref\n{at}\n%%EOF\n");
    Ok(())
}

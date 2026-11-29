// rcrypt -- the check group of encryption (crypt): files the writer encrypts with AES-256 and
// AES-128 (opened with the user and the owner password, refused without, permissions read
// back, no string or stream in the clear, drawn as the unencrypted file is, the same bytes from
// the same seed), and files written again in full by pdf::edit (Update::save_full: decrypted,
// encrypted, with another password, as they were; the eight encrypted files of tests/read,
// files made here with tables and with object streams, the writer's sample and form, updated
// and repaired files, a signed one), and hostile files through save_full.  And --encrypt and
// --rewrite for tools/pdf_sign_check.py.
//
//   build/win/pdftest.exe --encrypt OUT --what sample|form --cipher aes256|aes128 --user U
//       --owner O [--permissions P] [--meta clear]        the sample document or the writer's
//                                                         form, encrypted (P: the /P bits)
//   build/win/pdftest.exe --rewrite IN --out OUT [--password PW] [--security keep|none|aes256|aes128]
//       [--user U --owner O --permissions P --meta clear] [--break-signatures]
//                                                         IN written again in full

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use pdf::edit::{FieldValue, Full, Security, Update};
use pdf::read::{Document, Error, FontQuery, FontSource, Object, Options, RenderOptions};
use pdf::{Encryption, Info, Origin, Permissions, TextField};

use crate::rcheck::{flate, timed, Mk, FIX};
use crate::sample::SERIF;
use crate::T;

pub const GROUPS: &[(&str, fn(&mut T))] = &[("crypt", crypt)];

struct One(&'static [u8]);

impl FontSource for One {
    fn find(&self, _: &FontQuery) -> Option<(Vec<u8>, u32)> {
        Some((self.0.to_vec(), 0))
    }
}

const SEED: [u8; 32] = [7; 32];

fn with(data: &[u8], pw: &str) -> Result<Document, Error> {
    Document::open_with(data.to_vec(), &Options { password: pw.into(), ..Options::default() })
}

fn has(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// page `p` drawn (DejaVu Serif for the fonts the file does not embed, annotations on)
fn pixels(doc: &Document, p: usize) -> Option<Vec<u8>> {
    let o = RenderOptions { annotations: true, fonts: Some(Rc::new(One(SERIF))), ..RenderOptions::default() };
    doc.render(p, &o).ok().map(|s| s.px)
}

/// a document with a title, a link, text, a field: what encryption hides
fn marked() -> Result<pdf::Document, String> {
    let mut d = pdf::Document::new();
    let page = d.add_page(300.0, 200.0);
    let font = d.add_font(SERIF.to_vec(), 0).map_err(|e| format!("{e:?}"))?;
    d.set_info(Info { title: Some(String::from("Titelmarke")), author: Some(String::from("Autormarke")), ..Info::default() });
    {
        let mut c = d.canvas(page, Origin::TopLeft);
        c.text(font, 14.0, 20.0, 40.0, "Geheimer Text");
        c.link_uri(20.0, 60.0, 100.0, 20.0, "https://example.org/linkmarke");
        c.text_field(20.0, 100.0, 200.0, 24.0, "feld", &TextField { value: "Feldmarke", ..TextField::default() });
    }
    Ok(d)
}

fn crypt(t: &mut T) {
    writer(t);
    passwords(t);
    rewrite(t);
    rewrite_files(t);
    hostile(t);
}

// ---------------------------------------------------------------------- the writer

fn writer(t: &mut T) {
    let Some(plain_doc) = t.ok("writer: the plain document", marked()) else { return };
    let Some(plain) = t.ok("writer: written plain", plain_doc.write().map_err(|e| format!("{e:?}"))) else { return };
    let plain_px = with(&plain, "").ok().and_then(|d| pixels(&d, 0));
    t.check("writer: the plain one has its marks", has(&plain, b"Titelmarke") && has(&plain, b"linkmarke"));
    let perms = Permissions::PRINT | Permissions::FILL_FORMS;
    for (name, enc, rev) in [("aes256", Encryption::aes256("benutzer", "besitzer"), 6u8), ("aes128", Encryption::aes128("benutzer", "besitzer"), 4)] {
        let Some(mut d) = t.ok(&format!("{name}: the document"), marked()) else { continue };
        d.set_encryption(Some(enc.clone().permissions(perms).with_seed(SEED)));
        let Some(bytes) = t.ok(&format!("{name}: written"), d.write().map_err(|e| format!("{e:?}"))) else { continue };
        for mark in [&b"Titelmarke"[..], b"Autormarke", b"linkmarke", b"Feldmarke"] {
            t.check(&format!("{name}: {} not in the clear", String::from_utf8_lossy(mark)), !has(&bytes, mark));
        }
        t.check(&format!("{name}: refused without a password"), matches!(Document::open(bytes.clone()), Err(Error::Password)));
        t.check(&format!("{name}: refused with a wrong one"), matches!(with(&bytes, "falsch"), Err(Error::Password)));
        for (pw, owner) in [("benutzer", false), ("besitzer", true)] {
            let n = format!("{name} as {pw}");
            let Some(doc) = t.ok(&format!("{n}: opens"), with(&bytes, pw).map_err(|e| format!("{e}"))) else { continue };
            t.eq(&format!("{n}: revision"), doc.encryption_revision(), Some(rev));
            t.eq(&format!("{n}: owner"), doc.opened_as_owner(), owner);
            t.eq(&format!("{n}: permissions"), doc.permissions(), Some(perms.p()));
            t.eq(&format!("{n}: Permissions::from_p"), doc.permissions().map(Permissions::from_p), Some(perms));
            t.eq(&format!("{n}: the title"), doc.info().title, Some(String::from("Titelmarke")));
            t.check(&format!("{n}: the metadata"), doc.metadata().is_some_and(|m| has(&m, b"Titelmarke")));
            t.check(&format!("{n}: the text"), doc.text(0).is_ok_and(|s| s.contains("Geheimer Text")));
            t.eq(&format!("{n}: the field"), doc.fields().into_iter().find(|f| f.name == "feld").map(|f| f.value), Some(vec![String::from("Feldmarke")]));
            let link = doc.links(0).ok().and_then(|l| {
                l.into_iter().find_map(|(_, a)| match a {
                    pdf::read::Action::Uri(u) => Some(u),
                    _ => None,
                })
            });
            t.eq(&format!("{n}: the link"), link, Some(String::from("https://example.org/linkmarke")));
            t.check(&format!("{n}: drawn as the plain file"), plain_px.is_some() && pixels(&doc, 0) == plain_px);
        }
        if rev == 6 {
            let doc = with(&bytes, "benutzer").ok();
            let ext = doc.as_ref().map(|d| d.resolve(d.catalog().get("Extensions").unwrap_or(&Object::Null)));
            let level = ext.and_then(|e| e.as_dict().and_then(|e| e.get("ADBE").cloned())).and_then(|a| a.as_dict().and_then(|a| a.int("ExtensionLevel")));
            t.eq(&format!("{name}: Adobe's extension level 8"), level, Some(8));
        }
        // the same seed, the same bytes; another, others
        let mut d2 = marked().unwrap_or_default();
        d2.set_encryption(Some(enc.clone().permissions(perms).with_seed(SEED)));
        t.check(&format!("{name}: the same seed gives the same bytes"), d2.write().ok() == Some(bytes.clone()));
        d2.set_encryption(Some(enc.clone().permissions(perms).with_seed([8; 32])));
        t.check(&format!("{name}: another seed other bytes"), d2.write().is_ok_and(|b| b != bytes));
        // without a seed: the system's random numbers, a file that opens
        d2.set_encryption(Some(enc.clone()));
        let a = t.ok(&format!("{name}: written with random keys"), d2.write().map_err(|e| format!("{e:?}")));
        let b = t.ok(&format!("{name}: written with random keys again"), d2.write().map_err(|e| format!("{e:?}")));
        if let (Some(a), Some(b)) = (a, b) {
            t.check(&format!("{name}: random keys differ"), a != b);
            t.check(&format!("{name}: both open"), with(&a, "benutzer").is_ok() && with(&b, "benutzer").is_ok());
        }
        // metadata in the clear
        d2.set_encryption(Some(enc.clone().encrypt_metadata(false).with_seed(SEED)));
        if let Some(b) = t.ok(&format!("{name}: metadata clear written"), d2.write().map_err(|e| format!("{e:?}"))) {
            t.check(&format!("{name}: the metadata in the clear, the title not"), has(&b, b"Titelmarke") && with(&b, "benutzer").is_ok_and(|d| d.info().title.as_deref() == Some("Titelmarke") && d.metadata().is_some_and(|m| has(&m, b"Titelmarke"))));
            let clear = b.windows(9).filter(|w| *w == b"Titelmark").count();
            t.eq(&format!("{name}: only the metadata in the clear"), clear, 1);
        }
    }
    // the writer's form, encrypted: its fields and its look
    if let Some(mut d) = t.ok("form: the document", crate::rform::writer_form_doc(None)) {
        let plain = d.write().ok().and_then(|b| with(&b, "").ok()).and_then(|d| pixels(&d, 0));
        d.set_encryption(Some(Encryption::aes256("", "chef").with_seed(SEED)));
        if let Some(b) = t.ok("form: encrypted", d.write().map_err(|e| format!("{e:?}"))) {
            if let Some(doc) = t.ok("form: opens without a password", with(&b, "").map_err(|e| format!("{e}"))) {
                t.check("form: encrypted, not as owner", doc.is_encrypted() && !doc.opened_as_owner());
                t.eq("form: a value", doc.fields().into_iter().find(|f| f.name == "person.name").map(|f| f.value), Some(vec![String::from("Jakob")]));
                t.check("form: drawn as the plain one", plain.is_some() && pixels(&doc, 0) == plain);
            }
            t.check("form: the owner", with(&b, "chef").is_ok_and(|d| d.opened_as_owner()));
        }
    }
}

fn passwords(t: &mut T) {
    let doc_with = |t: &mut T, name: &str, e: Encryption| -> Option<Vec<u8>> {
        let mut d = pdf::Document::new();
        d.add_page(100.0, 100.0);
        d.set_encryption(Some(e.with_seed(SEED)));
        t.ok(&format!("passwords: {name} written"), d.write().map_err(|e| format!("{e:?}")))
    };
    // UTF-8 for AES-256, 127 bytes
    if let Some(b) = doc_with(t, "UTF-8", Encryption::aes256("pässwörd€", "")) {
        t.check("passwords: UTF-8 opens", with(&b, "pässwörd€").is_ok());
        t.check("passwords: an empty owner password is the user's: it opens as the owner", with(&b, "pässwörd€").is_ok_and(|d| d.opened_as_owner()));
        t.check("passwords: not the Latin-1 bytes", matches!(with(&b, "pässword€"), Err(Error::Password)));
    }
    let long: String = "x".repeat(130);
    if let Some(b) = doc_with(t, "130 bytes", Encryption::aes256(&long, "o")) {
        t.check("passwords: 130 bytes open", with(&b, &long).is_ok());
        t.check("passwords: the first 127 open too", with(&b, &long[..127]).is_ok());
        t.check("passwords: 126 do not", matches!(with(&b, &long[..126]), Err(Error::Password)));
    }
    // cut at the byte, also inside a character (ISO 32000-2, qpdf): "é" and "è" share their first byte
    let e_acute = format!("{}é", "x".repeat(126));
    if let Some(b) = doc_with(t, "128 bytes", Encryption::aes256(&e_acute, "o")) {
        t.check("passwords: 126 letters and é open", with(&b, &e_acute).is_ok());
        t.check("passwords: cut inside the é: è opens too", with(&b, &format!("{}è", "x".repeat(126))).is_ok());
        t.check("passwords: the 126 letters alone do not", matches!(with(&b, &"x".repeat(126)), Err(Error::Password)));
    }
    // Latin-1 for AES-128, others refused
    if let Some(b) = doc_with(t, "AES-128 Latin-1", Encryption::aes128("grüß", "o")) {
        t.check("passwords: AES-128 Latin-1 opens", with(&b, "grüß").is_ok());
    }
    // one password for both: it opens as the owner, so the encryption may change
    for (name, enc) in [("aes256", Encryption::aes256("geheim", "")), ("aes128", Encryption::aes128("geheim", "geheim"))] {
        if let Some(b) = doc_with(t, &format!("one password, {name}"), enc) {
            let doc = with(&b, "geheim").ok();
            t.check(&format!("passwords: one password, {name}: the owner"), doc.as_ref().is_some_and(Document::opened_as_owner));
            let clear = doc.as_ref().map(|d| full(d, Security::None));
            t.check(&format!("passwords: one password, {name}: decrypted"), clear.is_some_and(|c| c.is_ok_and(|c| with(&c, "").is_ok_and(|d| !d.is_encrypted()))));
        }
    }
    // PDFDocEncoding for AES-128: "€" has a code (0xA0), a no-break space and "Ω" none
    if let Some(b) = doc_with(t, "AES-128 with €", Encryption::aes128("€uro", "o")) {
        t.check("passwords: AES-128 with € opens", with(&b, "€uro").is_ok());
        t.check("passwords: AES-128: € is not Latin-1's 0x80", matches!(with(&b, "\u{80}uro"), Err(Error::Password)));
    }
    let refused = |e: Encryption| -> bool {
        let mut d = pdf::Document::new();
        d.add_page(100.0, 100.0);
        d.set_encryption(Some(e.with_seed(SEED)));
        matches!(d.write(), Err(pdf::Error::Invalid(_)))
    };
    t.check("passwords: AES-128 refuses a no-break space", refused(Encryption::aes128("a\u{A0}b", "o")));
    t.check("passwords: AES-128 refuses Ω", refused(Encryption::aes128("Ωmega", "o")));
    // user and owner passwords the cut makes one
    let (x32, x127) = ("x".repeat(32), "x".repeat(127));
    t.check("passwords: AES-128 refuses passwords that differ after 32 bytes", refused(Encryption::aes128(&format!("{x32}a"), &format!("{x32}b"))));
    t.check("passwords: AES-256 refuses passwords that differ after 127 bytes", refused(Encryption::aes256(&format!("{x127}a"), &format!("{x127}b"))));
    t.check("passwords: AES-128 takes passwords that differ within 32 bytes", !refused(Encryption::aes128(&format!("a{x32}"), &format!("b{x32}"))));
    // no permissions; the empty user password
    if let Some(b) = doc_with(t, "no permissions", Encryption::aes256("", "o").permissions(Permissions::NONE)) {
        let doc = with(&b, "").ok();
        t.eq("passwords: no permissions", doc.as_ref().and_then(Document::permissions), Some(0xFFFF_F0C0));
        t.check("passwords: the empty user password opens without one", Document::open(b.clone()).is_ok());
        t.check("passwords: the owner", with(&b, "o").is_ok_and(|d| d.opened_as_owner()));
    }
    t.eq("passwords: Permissions::ALL", Permissions::ALL.p(), 0xFFFF_FFFC);
}

// ---------------------------------------------------------------------- written in full

/// a file made by hand: a page with text, a field, an unreachable object with a mark
fn hand() -> Mk {
    let mut m = Mk::new();
    m.add(1, "<< /Type /Catalog /Pages 2 0 R /AcroForm 6 0 R >>")
        .add(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
        .add(3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [7 0 R] >>")
        .add(4, flate("", b"BT /F1 12 Tf 10 50 Td (Seiteninhalt) Tj ET 0 0 1 rg 150 10 20 20 re f"))
        .add(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
        .add(6, "<< /Fields [7 0 R] /DR << /Font << /Helv 5 0 R >> >> /DA (/Helv 0 Tf 0 g) >>")
        .add(7, "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (alt) /Rect [10 10 140 30] /P 3 0 R >>")
        .add(9, "<< /Unerreicht (Waisenmarke) >>")
        .add(10, "<< /Title (Infomarke) >>");
    m
}

fn full(doc: &Document, security: Security) -> Result<Vec<u8>, String> {
    Update::new(doc).save_full(&Full { security, ..Full::default() }).map_err(|e| format!("{e}"))
}

fn rewrite(t: &mut T) {
    let m = hand();
    let cases: [(&str, Vec<u8>, bool); 3] = [("table", m.table("/Root 1 0 R /Info 10 0 R"), false), ("xref stream", m.xref_stream("/Root 1 0 R /Info 10 0 R", false), true), ("object streams", m.xref_stream("/Root 1 0 R /Info 10 0 R", true), true)];
    for (name, data, streams) in cases {
        let Some(doc) = t.ok(&format!("{name}: opens"), with(&data, "").map_err(|e| format!("{e}"))) else { continue };
        let px = pixels(&doc, 0);
        let Some(out) = t.ok(&format!("{name}: written in full"), full(&doc, Security::Keep)) else { continue };
        let orphan = |d: &Document| d.get(pdf::read::Ref { num: 9, generation: 0 }).is_null();
        t.check(&format!("{name}: the unreachable object left out"), !has(&out, b"Waisenmarke") && !orphan(&doc) && with(&out, "").is_ok_and(|d| orphan(&d)));
        t.eq(&format!("{name}: one section"), out.windows(9).filter(|w| *w == b"startxref").count(), 1);
        t.eq(&format!("{name}: a cross-reference stream as the file had"), has(&out, b"/Type/XRef") || has(&out, b"/Type /XRef"), streams);
        if let Some(d) = t.ok(&format!("{name}: opens again"), with(&out, "").map_err(|e| format!("{e}"))) {
            t.check(&format!("{name}: not repaired"), !d.was_repaired());
            t.eq(&format!("{name}: the title"), d.info().title, Some(String::from("Infomarke")));
            t.eq(&format!("{name}: the field"), d.fields().into_iter().find(|f| f.name == "name").map(|f| f.value), Some(vec![String::from("alt")]));
            t.check(&format!("{name}: drawn as before"), px.is_some() && pixels(&d, 0) == px);
            if name == "object streams" {
                t.check("object streams: written again", has(&out, b"/Type/ObjStm") || has(&out, b"/Type /ObjStm"));
            }
        }
        // encrypted, then decrypted again
        for (cipher, enc, rev) in [("aes256", Encryption::aes256("neu", "chef").with_seed(SEED), 6u8), ("aes128", Encryption::aes128("neu", "chef").with_seed(SEED), 4)] {
            let n = format!("{name}, {cipher}");
            let Some(e) = t.ok(&format!("{n}: encrypted"), full(&doc, Security::Encrypt(&enc))) else { continue };
            t.check(&format!("{n}: no mark in the clear"), !has(&e, b"Infomarke") && !has(&e, b"(alt)"));
            let Some(d) = t.ok(&format!("{n}: opens with the new password"), with(&e, "neu").map_err(|e| format!("{e}"))) else { continue };
            t.eq(&format!("{n}: revision"), d.encryption_revision(), Some(rev));
            t.check(&format!("{n}: refused without"), matches!(Document::open(e.clone()), Err(Error::Password)));
            t.check(&format!("{n}: drawn as before"), px.is_some() && pixels(&d, 0) == px);
            t.eq(&format!("{n}: the title"), d.info().title, Some(String::from("Infomarke")));
            t.check(&format!("{n}: the same seed, the same bytes"), full(&doc, Security::Encrypt(&enc)).ok() == Some(e.clone()));
            // decrypting needs the owner
            t.check(&format!("{n}: the user may not decrypt"), full(&d, Security::None).is_err_and(|m| m.contains("owner")));
            t.check(&format!("{n}: nor change the password"), full(&d, Security::Encrypt(&enc)).is_err());
            let Some(owner) = t.ok(&format!("{n}: opens as owner"), with(&e, "chef").map_err(|e| format!("{e}"))) else { continue };
            if let Some(clear) = t.ok(&format!("{n}: decrypted"), full(&owner, Security::None)) {
                let d = with(&clear, "").ok();
                t.check(&format!("{n}: decrypted opens without a password"), d.as_ref().is_some_and(|d| !d.is_encrypted()));
                t.check(&format!("{n}: decrypted drawn as before"), px.is_some() && d.as_ref().and_then(|d| pixels(d, 0)) == px);
                t.check(&format!("{n}: decrypted, the marks in the clear"), streams || has(&clear, b"Infomarke"));
            }
            // kept: the same key, the user may
            if let Some(kept) = t.ok(&format!("{n}: kept"), full(&d, Security::Keep)) {
                t.check(&format!("{n}: kept opens with the password"), with(&kept, "neu").is_ok_and(|k| k.encryption_revision() == Some(rev) && pixels(&k, 0) == px));
            }
        }
    }
    // the update's changes, in full; the older revision gone
    let data = m.table("/Root 1 0 R /Info 10 0 R");
    if let Ok(doc) = with(&data, "") {
        let mut up = Update::new(&doc);
        up.set_fonts(Rc::new(One(SERIF)));
        if t.ok("update: filled", up.set_field("name", FieldValue::Text("neu")).map_err(|e| format!("{e}"))).is_some() {
            if let Some(out) = t.ok("update: written in full", up.save_full(&Full::default()).map_err(|e| format!("{e}"))) {
                let d = with(&out, "").ok();
                t.eq("update: the value", d.as_ref().and_then(|d| d.fields().into_iter().find(|f| f.name == "name")).map(|f| f.value), Some(vec![String::from("neu")]));
                t.check("update: the old value gone", !has(&out, b"(alt)"));
                // an incremental update of the file written in full
                if let Some(d) = d {
                    let mut up = Update::new(&d);
                    up.set_fonts(Rc::new(One(SERIF)));
                    let again = up.set_field("name", FieldValue::Text("wieder")).and_then(|_| up.save());
                    t.check("update: updated again incrementally", again.is_ok_and(|b| b.starts_with(&out) && with(&b, "").is_ok_and(|d| d.fields().into_iter().any(|f| f.value == vec![String::from("wieder")]))));
                }
            }
        }
        // a file written incrementally, then in full: one revision
        if let Ok(inc) = up.save() {
            if let Ok(d) = with(&inc, "") {
                let out = full(&d, Security::Keep).unwrap_or_default();
                t.eq("update: two revisions become one", (inc.windows(5).filter(|w| *w == b"%%EOF").count(), out.windows(5).filter(|w| *w == b"%%EOF").count()), (2, 1));
            }
        }
    }
    // an empty stream encrypted (the IV and a padded block) is no damage
    for (name, enc) in [("aes256", Encryption::aes256("", "o")), ("aes128", Encryption::aes128("", "o"))] {
        let mut d = pdf::Document::new();
        d.add_page(100.0, 100.0);
        d.set_compression(0);
        d.set_encryption(Some(enc.with_seed(SEED)));
        let Some(b) = t.ok(&format!("empty stream, {name}: written"), d.write().map_err(|e| format!("{e:?}"))) else { continue };
        let Some(doc) = t.ok(&format!("empty stream, {name}: opens as owner"), with(&b, "o").map_err(|e| format!("{e}"))) else { continue };
        t.check(&format!("empty stream, {name}: the content is empty"), doc.contents(0).is_ok_and(|c| c.trim_ascii().is_empty()));
        let r = full(&doc, Security::None);
        t.check(&format!("empty stream, {name}: decrypted in full"), r.is_ok_and(|o| with(&o, "").is_ok_and(|d| !d.is_encrypted() && d.contents(0).is_ok_and(|c| c.trim_ascii().is_empty()))));
    }
    // a repaired file is whole again
    let mut broken = m.table("/Root 1 0 R");
    let p = broken.windows(9).rposition(|w| w == b"startxref").unwrap_or(0);
    broken.truncate(p);
    broken.extend_from_slice(b"startxref\n9\n%%EOF\n");
    if let Ok(doc) = with(&broken, "") {
        t.check("repaired: it was", doc.was_repaired());
        let out = full(&doc, Security::Keep);
        t.check("repaired: whole again", out.is_ok_and(|o| with(&o, "").is_ok_and(|d| !d.was_repaired() && d.fields().len() == 1)));
    }
    // signatures: refused unless they may break, also when the update took them out
    let mut s = hand();
    s.add(6, "<< /Fields [7 0 R 11 0 R] /SigFlags 3 >>")
        .add(11, "<< /FT /Sig /T (s) /V 12 0 R /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /P 3 0 R >>")
        .add(12, "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /ByteRange [0 10 20 30] /Contents <0102> >>");
    if let Ok(doc) = with(&s.table("/Root 1 0 R"), "") {
        t.check("signed: refused", full(&doc, Security::Keep).is_err_and(|m| m.contains("signature")));
        let out = Update::new(&doc).save_full(&Full { break_signatures: true, ..Full::default() });
        t.check("signed: written when they may break", out.is_ok_and(|o| with(&o, "").is_ok_and(|d| d.fields().len() == 2)));
        let mut up = Update::new(&doc);
        let mut acro = pdf::read::Dict::new();
        acro.insert("Fields", Object::Array(vec![Object::Ref(pdf::read::Ref { num: 7, generation: 0 })]));
        let gone = up.set(pdf::read::Ref { num: 6, generation: 0 }, Object::Dict(acro));
        t.check("signed: the field taken out by the update", gone.is_ok());
        t.check("signed: still refused (the file was signed)", up.save_full(&Full::default()).is_err_and(|e| format!("{e}").contains("signature")));
    }
    // a reference to a /Crypt filter, given indirectly: resolved, taken off, the stream encrypted
    let mut c = hand();
    c.add(4, "<< /Filter 13 0 R /DecodeParms 14 0 R /Length 20 >>\nstream\nBT /F1 12 Tf 10 50 Td (Seiteninhalt) Tj ET\nendstream")
        .add(13, "[/Crypt]")
        .add(14, "[<< /Name /Identity >>]");
    let cdata = c.table("/Root 1 0 R");
    if let Ok(doc) = with(&cdata, "") {
        let enc = Encryption::aes256("u", "o").with_seed(SEED);
        if let Some(out) = t.ok("indirect /Crypt: encrypted", full(&doc, Security::Encrypt(&enc))) {
            t.check("indirect /Crypt: no /Crypt left", !has(&out, b"/Crypt"));
            t.check("indirect /Crypt: the text not in the clear", !has(&out, b"Seiteninhalt"));
            t.check("indirect /Crypt: the text read with the password", with(&out, "u").is_ok_and(|d| d.text(0).is_ok_and(|s| s.contains("Seiteninhalt"))));
        }
    }
    // streams the update adds with an Identity /Crypt filter: taken off; another is refused
    let base = hand().table("/Root 1 0 R");
    if let Ok(doc) = with(&base, "") {
        let page = pdf::read::Ref { num: 3, generation: 0 };
        let add = |name: &[u8]| -> Result<Update<'_>, Error> {
            let mut up = Update::new(&doc);
            let mut d = pdf::read::Dict::new();
            d.insert("Filter", Object::Array(vec![Object::name("Crypt")]));
            let mut p = pdf::read::Dict::new();
            p.insert("Name", Object::Name(pdf::read::Name(name.to_vec())));
            d.insert("DecodeParms", Object::Array(vec![Object::Dict(p)]));
            let s = up.add_stream_raw(d, b"BT /F1 12 Tf 10 50 Td (Neuinhalt) Tj ET".to_vec())?;
            let mut pd = match up.get(page) {
                Object::Dict(d) => d,
                _ => pdf::read::Dict::new(),
            };
            pd.insert("Contents", Object::Ref(s));
            up.set(page, Object::Dict(pd))?;
            Ok(up)
        };
        if let Ok(up) = add(b"Identity") {
            let enc = Encryption::aes128("u", "o").with_seed(SEED);
            let e = up.save_full(&Full { security: Security::Encrypt(&enc), ..Full::default() });
            t.check("added /Crypt Identity: encrypted, no /Crypt, not in the clear", e.as_ref().is_ok_and(|o| !has(o, b"/Crypt") && !has(o, b"Neuinhalt")));
            t.check("added /Crypt Identity: read with the password", e.as_ref().is_ok_and(|o| with(o, "u").is_ok_and(|d| d.text(0).is_ok_and(|s| s.contains("Neuinhalt")))));
            let n = up.save_full(&Full { security: Security::None, ..Full::default() });
            t.check("added /Crypt Identity: decrypted, no /Crypt", n.is_ok_and(|o| !has(&o, b"/Crypt") && with(&o, "").is_ok_and(|d| d.text(0).is_ok_and(|s| s.contains("Neuinhalt")))));
        }
        if let Ok(up) = add(b"StdCF") {
            t.check("added /Crypt StdCF: refused", up.save_full(&Full { security: Security::None, ..Full::default() }).is_err());
        }
    }
    // the catalog of an encrypted file stays out of object streams; what the catalog no longer
    // reaches is gone; a number far up costs no more than its own entry
    let mut big = hand();
    big.add(1, "<< /Type /Catalog /Pages 2 0 R /AcroForm 6 0 R /Extensions 20 0 R /Weit 8000000 0 R >>")
        .add(20, "<< /Alt (Erweiterungsmarke) >>")
        .add(8_000_000, "<< /Fern (Fernmarke) >>");
    for (name, data) in [("table", big.table("/Root 1 0 R")), ("object streams", big.xref_stream("/Root 1 0 R", true))] {
        let Ok(doc) = with(&data, "") else {
            t.check(&format!("far numbers, {name}: opens"), false);
            continue;
        };
        let enc = Encryption::aes256("u", "o").with_seed(SEED);
        let r = timed(t, &format!("far numbers, {name}"), || full(&doc, Security::Encrypt(&enc)));
        let Some(out) = t.ok(&format!("far numbers, {name}: encrypted"), r) else { continue };
        t.check(&format!("far numbers, {name}: small ({} bytes)", out.len()), out.len() < 60_000);
        let d = with(&out, "u").ok();
        t.check(&format!("far numbers, {name}: object 8000000 read"), d.as_ref().is_some_and(|d| d.get(pdf::read::Ref { num: 8_000_000, generation: 0 }).as_dict().is_some()));
        t.check(&format!("far numbers, {name}: the old /Extensions gone"), d.as_ref().is_some_and(|d| d.get(pdf::read::Ref { num: 20, generation: 0 }).is_null()));
        t.check(&format!("far numbers, {name}: the catalog outside object streams"), has(&out, b"\n1 0 obj\n"));
    }
    // a number an object still refers to, deleted by the update: no new object takes it
    let deleted = hand().xref_stream("/Root 1 0 R", true);
    if let Some(doc) = t.ok("deleted: opens", with(&deleted, "").map_err(|e| format!("{e}"))) {
        let mut up = Update::new(&doc);
        up.delete(pdf::read::Ref { num: 7, generation: 0 });
        let enc = Encryption::aes128("u", "o").with_seed(SEED);
        for (name, sec) in [("kept", Security::Keep), ("encrypted", Security::Encrypt(&enc))] {
            let pw = if name == "kept" { "" } else { "u" };
            let r = up.save_full(&Full { security: sec, ..Full::default() }).map_err(|e| format!("{e}"));
            if let Some(out) = t.ok(&format!("deleted, {name}: written"), r) {
                let d = with(&out, pw).ok();
                t.check(&format!("deleted, {name}: the reference to 7 still leads nowhere"), d.as_ref().is_some_and(|d| d.get(pdf::read::Ref { num: 7, generation: 0 }).is_null() && d.page_count() == 1));
            }
        }
    }
    // the writer's sample: every kind of object, in full and encrypted
    let Some(sample) = t.ok("sample: written", crate::sample::build().map_err(|e| format!("{e:?}"))) else { return };
    let Some(doc) = t.ok("sample: opens", with(&sample, "").map_err(|e| format!("{e}"))) else { return };
    let Some(px) = t.ok("sample: drawn", pixels(&doc, 0).ok_or_else(|| String::from("not drawn"))) else { return };
    let enc = Encryption::aes256("u", "o").encrypt_metadata(false).with_seed(SEED);
    let Some(out) = t.ok("sample: encrypted in full", full(&doc, Security::Encrypt(&enc))) else { return };
    let Some(d) = t.ok("sample: opens encrypted", with(&out, "u").map_err(|e| format!("{e}"))) else { return };
    t.check("sample: drawn as before", pixels(&d, 0).as_ref() == Some(&px));
    t.eq("sample: the pages", d.page_count(), doc.page_count());
    t.check("sample: the metadata in the clear", has(&out, b"<x:xmpmeta"));
}

/// the eight encrypted files of tests/read: kept, decrypted, encrypted anew
fn rewrite_files(t: &mut T) {
    for &(name, data, rev, user) in FIX {
        let pw = if user { "user" } else { "" };
        let Some(doc) = t.ok(&format!("{name}: opens"), with(data, pw).map_err(|e| format!("{e}"))) else { continue };
        let text = doc.text(0).ok();
        let check = |t: &mut T, n: &str, d: &Document| {
            t.eq(&format!("{n}: the title"), d.info().title, Some(format!("Verschlüsselt R{rev}")));
            t.eq(&format!("{n}: the text"), d.text(0).ok(), text.clone());
            t.check(&format!("{n}: page 2"), d.text(1).is_ok_and(|s| s.contains("„Anführungszeichen“")));
            t.check(&format!("{n}: the metadata"), d.metadata().is_some_and(|m| has(&m, b"Metadaten")));
            t.eq(&format!("{n}: the outline"), d.outlines().first().map(|o| o.title.clone()), Some(String::from("Kapitel eins")));
        };
        if let Some(kept) = t.ok(&format!("{name}: kept"), full(&doc, Security::Keep)) {
            if let Some(d) = t.ok(&format!("{name}: kept opens"), with(&kept, pw).map_err(|e| format!("{e}"))) {
                t.eq(&format!("{name}: kept, the revision"), d.encryption_revision(), Some(rev));
                check(t, &format!("{name} kept"), &d);
            }
        }
        if user {
            t.check(&format!("{name}: the user may not decrypt"), full(&doc, Security::None).is_err());
        }
        let Some(owner) = t.ok(&format!("{name}: as owner"), with(data, "owner").map_err(|e| format!("{e}"))) else { continue };
        if let Some(clear) = t.ok(&format!("{name}: decrypted"), full(&owner, Security::None)) {
            t.check(&format!("{name}: decrypted, no /Crypt filter left"), !has(&clear, b"/Crypt"));
            if let Some(d) = t.ok(&format!("{name}: decrypted opens"), with(&clear, "").map_err(|e| format!("{e}"))) {
                t.check(&format!("{name}: decrypted, not encrypted"), !d.is_encrypted());
                check(t, &format!("{name} decrypted"), &d);
            }
        }
        let enc = Encryption::aes256("neu", "").with_seed(SEED);
        if let Some(anew) = t.ok(&format!("{name}: encrypted anew"), full(&owner, Security::Encrypt(&enc))) {
            t.check(&format!("{name}: the old password no longer"), with(&anew, pw).is_err() || pw.is_empty());
            if let Some(d) = t.ok(&format!("{name}: anew opens"), with(&anew, "neu").map_err(|e| format!("{e}"))) {
                t.eq(&format!("{name}: anew, revision 6"), d.encryption_revision(), Some(6));
                check(t, &format!("{name} anew"), &d);
            }
        }
    }
}

// ---------------------------------------------------------------------- hostile files

fn hostile(t: &mut T) {
    // a chain of 100 000 objects, each holding the next; one that holds itself
    let mut m = hand();
    m.add(10, "<< /Title (t) /Next 20 0 R >>");
    for i in 0..100_000u32 {
        m.add(20 + i, format!("[{} 0 R]", 21 + i));
    }
    m.add(100_020, "100020 0 R");
    let data = m.table("/Root 1 0 R /Info 10 0 R");
    let r = timed(t, "hostile: a chain of 100 000 objects", || with(&data, "").map_err(|e| format!("{e}")).and_then(|d| full(&d, Security::Keep)));
    t.check("hostile: the chain written", r.is_ok_and(|o| with(&o, "").is_ok()));
    // a trailer whose /Root is a dictionary; one whose pages are object 1 and that has no /Info
    let m = hand();
    let direct = m.table("/Root << /Type /Catalog /Pages 2 0 R >> /Info 10 0 R");
    if let Ok(d) = with(&direct, "") {
        let r = full(&d, Security::Keep);
        t.check("hostile: a direct /Root becomes an object", r.is_ok_and(|o| with(&o, "").is_ok_and(|d| d.page_count() == 1)));
    }
    let mut m1 = Mk::new();
    m1.add(1, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
        .add(3, "<< /Type /Page /Parent 1 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>")
        .add(4, flate("", b"BT /F1 12 Tf 10 50 Td (Seiteninhalt) Tj ET"))
        .add(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    if let Ok(d) = with(&m1.table("/Root << /Type /Catalog /Pages 1 0 R >>"), "") {
        let r = full(&d, Security::Keep);
        t.check("hostile: a direct /Root whose pages are object 1", r.is_ok_and(|o| with(&o, "").is_ok_and(|d| d.page_count() == 1 && d.text(0).is_ok_and(|s| s.contains("Seiteninhalt")))));
    }
    // the encrypted sample cut at every 1499th byte, and mutated files: no panic
    let mut seeds: Vec<Vec<u8>> = FIX.iter().filter(|f| f.2 <= 4).map(|f| f.1.to_vec()).collect();
    seeds.push(hand().xref_stream("/Root 1 0 R", true));
    let mut d = marked().unwrap_or_default();
    d.set_encryption(Some(Encryption::aes128("", "o").with_seed(SEED)));
    if let Ok(b) = d.write() {
        let mut n = 0;
        for cut in (200..b.len()).step_by(1499) {
            if let Ok(doc) = with(&b[..cut], "o") {
                let _ = full(&doc, Security::Keep);
                let _ = full(&doc, Security::None);
            }
            n += 1;
        }
        t.check(&format!("hostile: {n} cut files written without a panic"), n > 3);
        seeds.push(b);
    }
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut rnd = move |n: usize| -> usize {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n.max(1) as u64) as usize
    };
    let tokens: &[&[u8]] = &[b"obj", b"endobj", b"<<", b">>", b"[", b"]", b"(", b")", b"stream\n", b"endstream", b" 0 R", b"xref", b"trailer", b"/Length", b"%%EOF", b"/Encrypt", b"/Crypt", b"999999999"];
    let (mut written, mut total) = (0, 0);
    let t0 = plat::time_us();
    for round in 0..600 {
        let base = &seeds[round % seeds.len()];
        let mut d = base.clone();
        for _ in 0..1 + rnd(5) {
            if d.is_empty() {
                break;
            }
            let at = rnd(d.len());
            match rnd(4) {
                0 => d[at] = rnd(256) as u8,
                1 => d[at] ^= 1 << rnd(8),
                2 => {
                    let tk = tokens[rnd(tokens.len())];
                    d.splice(at..at, tk.iter().copied());
                }
                _ => d.truncate(at),
            }
        }
        total += 1;
        for pw in ["owner", "user", "o", ""] {
            if let Ok(doc) = with(&d, pw) {
                if let Ok(o) = full(&doc, Security::Keep) {
                    written += 1;
                    let _ = with(&o, pw).map(|d| d.page_count());
                }
                let _ = full(&doc, Security::None);
                break;
            }
        }
    }
    let ms = (plat::time_us() - t0) / 1000;
    t.check(&format!("hostile: {total} mutated files without a panic ({written} written, {ms} ms)"), total == 600 && written > 100 && ms < 60_000);
}

// ---------------------------------------------------------------------- --encrypt, --rewrite

/// the encryption of a cipher's name (aes256, aes128) with --user, --owner, --permissions and
/// --meta; another name is an error
fn encryption(cipher: &str) -> Result<Encryption, String> {
    let user = plat::arg_value("--user").unwrap_or_default();
    let owner = plat::arg_value("--owner").unwrap_or_default();
    let mut e = match cipher {
        "aes256" => Encryption::aes256(&user, &owner),
        "aes128" => Encryption::aes128(&user, &owner),
        x => return Err(format!("not a cipher: {x} (aes256, aes128)")),
    };
    if let Some(p) = plat::arg_value("--permissions") {
        let p = p.trim_start_matches("0x");
        let bits = u32::from_str_radix(p, 16).map_err(|_| format!("--permissions {p}: not hex"))?;
        e = e.permissions(Permissions::from_p(bits));
    }
    if plat::arg_value("--meta").as_deref() == Some("clear") {
        e = e.encrypt_metadata(false);
    }
    Ok(e)
}

/// what --rewrite does from --security and --cipher, each checked: keep (also when neither is
/// given), none, or a cipher; --cipher with another --security than its own is an error
fn security_args() -> Result<Option<Option<Encryption>>, String> {
    let sec = plat::arg_value("--security");
    let cipher = plat::arg_value("--cipher");
    if let Some(s) = sec.as_deref() {
        if !matches!(s, "keep" | "none" | "aes256" | "aes128") {
            return Err(format!("not a security mode: {s} (keep, none, aes256, aes128)"));
        }
    }
    if let Some(c) = cipher.as_deref() {
        if !matches!(c, "aes256" | "aes128") {
            return Err(format!("not a cipher: {c} (aes256, aes128)"));
        }
    }
    // Some(None): keep, None: decrypt, Some(Some(e)): encrypt with e
    match (sec.as_deref(), cipher.as_deref()) {
        (None | Some("keep"), None) => Ok(Some(None)),
        (Some("none"), None) => Ok(None),
        (Some(c), None) | (None, Some(c)) => Ok(Some(Some(encryption(c)?))),
        (Some(s), Some(c)) if s == c => Ok(Some(Some(encryption(c)?))),
        (Some(s), Some(c)) => Err(format!("--security {s} and --cipher {c} disagree")),
    }
}

fn out_file(out: &str, r: Result<Vec<u8>, String>) -> i32 {
    match r {
        Ok(b) if plat::write_file(out, &b) => {
            plat::write_stdout(format!("pdftest: {} bytes -> {out}\n", b.len()).as_bytes());
            0
        }
        Ok(_) => {
            plat::write_stdout(format!("pdftest: cannot write {out}\n").as_bytes());
            1
        }
        Err(e) => {
            plat::write_stdout(format!("pdftest: {e}\n").as_bytes());
            1
        }
    }
}

/// --encrypt OUT: the sample document or the writer's form, encrypted
pub fn encrypt_cli(out: &str) -> i32 {
    let r = (|| -> Result<Vec<u8>, String> {
        let e = encryption(&plat::arg_value("--cipher").ok_or("--cipher aes256|aes128 is missing")?)?;
        let mut d = match plat::arg_value("--what").as_deref() {
            Some("form") => crate::rform::writer_form_doc(Some(SERIF))?,
            _ => crate::sample::document().map_err(|e| format!("{e:?}"))?,
        };
        d.set_encryption(Some(e));
        d.write().map_err(|e| format!("{e:?}"))
    })();
    out_file(out, r)
}

/// --rewrite IN --out OUT: IN written again in full
pub fn rewrite_cli(path: &str) -> i32 {
    let Some(out) = plat::arg_value("--out") else {
        plat::write_stdout(b"pdftest: --out is missing\n");
        return 1;
    };
    let r = (|| -> Result<Vec<u8>, String> {
        let data = plat::read_file(path).ok_or(format!("cannot read {path}"))?;
        let doc = with(&data, &plat::arg_value("--password").unwrap_or_default()).map_err(|e| format!("{e}"))?;
        let mode = security_args()?;
        let security = match &mode {
            None => Security::None,
            Some(None) => Security::Keep,
            Some(Some(e)) => Security::Encrypt(e),
        };
        let break_signatures = plat::args().iter().any(|a| a == "--break-signatures");
        Update::new(&doc).save_full(&Full { security, break_signatures }).map_err(|e| format!("{e}"))
    })();
    out_file(&out, r)
}

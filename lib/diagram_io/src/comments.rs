// comments -- (JD20) the comments part of a VSDX package and diagram_core's comments::Comments
// (DF-11, HL-04)
//
//   load(doc, limits)        after reading (vsdx::read): /visio/comments.xml becomes doc.comments
//                            and leaves doc.parts (its relationship from the main part stays in
//                            doc.rels, so it is written in its place again).  When the part is
//                            not understood it stays a part, kept as bytes and written back
//                            unchanged, and editable(doc) says no.
//   with_part(doc)           for writing (vsdx::write): a copy of the document with
//                            doc.comments as a part again (None when there are none: nothing to
//                            add); a new part hangs on the main part (pack.rs: Visio's own kinds)
//   editable(doc)            whether the document's comments can be changed: false while a
//                            comments part the reader did not understand is kept as bytes
//
// The part ([MS-VSDX] 2.3.4.2.x; content type application/vnd.ms-visio.comments+xml, named by the
// main part with …/visio/2010/relationships/comments):
//   Comments (ShowCommentTags) > AuthorList > AuthorEntry (Name, Initials, ResolutionID, ID),
//                                CommentList > CommentEntry (AuthorID, PageID, ShapeID, Date,
//                                EditDate, Done, CommentID, AutoCommentType) with the text
// As Visio 16 writes it (the check of 2026-12-02): ShowCommentTags, xmlns, xmlns:r, xml:space on the
// root; SMTP on an author (kept as an unknown attribute); times in UTC without a zone; the entries
// by CommentID, one such ID per page (two of them: the part is not understood, Visio drops the
// second one).
// Attributes the model does not name stay with their element; elements of the root the model
// does not know stay as their XML after the two lists.  Anything else unknown (an element in a
// list or in an entry) keeps the whole part as bytes.
//
// Everything is untrusted: the part is bounded by the ZIP limits, the XML by the reader's depth
// and attribute limits and `items` entries; nothing recurses.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;

use diagram_core::comments::{Author, Comment, Comments};
use diagram_core::{Document, Part};

use crate::write::escape;
use crate::xml::{Event, Ns, Reader};

/// the content type of the comments part
pub(crate) const CT_COMMENTS: &str = "application/vnd.ms-visio.comments+xml";
/// its relationship type (from the main part)
pub(crate) const REL_COMMENTS: &str = "http://schemas.microsoft.com/visio/2010/relationships/comments";
const NS_MAIN: &str = "http://schemas.microsoft.com/office/visio/2012/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const DECL: &str = "<?xml version='1.0' encoding='utf-8' ?>\r\n";
const PART_NAME: &str = "/visio/comments.xml";

const ROOT_ATTRS: [&str; 1] = ["ShowCommentTags"];
const AUTHOR_ATTRS: [&str; 4] = ["Name", "Initials", "ResolutionID", "ID"];
const COMMENT_ATTRS: [&str; 8] = ["AuthorID", "PageID", "ShapeID", "Date", "EditDate", "Done", "CommentID", "AutoCommentType"];

fn comments_part(doc: &Document) -> Option<usize> {
    doc.parts.iter().position(|p| doc.str(p.content_type) == CT_COMMENTS)
}

/// whether the document's comments can be changed (no comments part is kept as bytes)
pub fn editable(doc: &Document) -> bool {
    comments_part(doc).is_none()
}

/// doc.comments from the comments part of a file just read (see the file's head)
pub(crate) fn load(doc: &mut Document, lim: &crate::vsdx::Limits) {
    let Some(i) = comments_part(doc) else { return };
    let Some(c) = parse(&doc.parts[i].data, lim) else { return };
    doc.parts.remove(i);
    doc.comments = c;
}

// an attribute as the model keeps it
fn at(qname: &str, value: &str) -> (String, String) {
    (String::from(qname), String::from(value))
}

fn uint(v: &str) -> Option<u32> {
    v.trim().parse().ok()
}

fn flag(v: &str) -> Option<bool> {
    match v.trim() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

// where the reader is in the part
#[derive(Copy, Clone, PartialEq)]
enum In {
    Top,
    Root,
    Authors,
    Author,
    List,
    Entry,
}

/// the comments of a comments part; None when it is not understood
pub(crate) fn parse(bytes: &[u8], lim: &crate::vsdx::Limits) -> Option<Comments> {
    let text = crate::xml::text_of(bytes)?;
    let mut r = Reader::new(&text, lim.depth.max(8), lim.attrs.max(64));
    let mut c = Comments::default();
    let mut state = In::Top;
    let mut items = 0usize;
    let max_items = lim.items.max(1);
    // an unknown element of the root being skipped: its start offset and depth below it
    let mut skip: Option<(usize, usize)> = None;
    let mut entry: Option<Comment> = None;
    // the authors' IDs and the comments' (page, ID) seen so far
    let (mut authors, mut keys) = (BTreeSet::new(), BTreeSet::new());
    loop {
        let ev = r.next().ok()?;
        if let Some((start, depth)) = skip.as_mut() {
            match ev {
                // every start has its end (an empty element's follows right away)
                Event::Start(_) => *depth += 1,
                Event::End { end } => {
                    if *depth == 0 {
                        c.extra.push(String::from(r.src().get(*start..end)?));
                        skip = None;
                    } else {
                        *depth -= 1;
                    }
                }
                Event::Text(_) => {}
                Event::Eof => return None,
            }
            continue;
        }
        match ev {
            Event::Start(s) => {
                let visio = matches!(s.ns, Ns::Visio | Ns::None);
                state = match (state, s.local) {
                    (In::Top, "Comments") if visio => {
                        for a in &s.attrs {
                            match a.ns {
                                Ns::Decl if matches!(a.qname, "xmlns" | "xmlns:r") => {}
                                Ns::None if a.local == "ShowCommentTags" => c.show_tags = Some(flag(&a.value)?),
                                Ns::None if ROOT_ATTRS.contains(&a.local) => {}
                                _ => c.attrs.push(at(a.qname, &a.value)),
                            }
                        }
                        In::Root
                    }
                    (In::Root, "AuthorList") if visio => In::Authors,
                    (In::Root, "CommentList") if visio => In::List,
                    (In::Root, _) => {
                        skip = Some((s.at, 0));
                        continue;
                    }
                    (In::Authors, "AuthorEntry") if visio => {
                        items += 1;
                        if items > max_items {
                            return None;
                        }
                        let mut a = Author::default();
                        let mut has_id = false;
                        for x in &s.attrs {
                            if x.ns != Ns::None || !AUTHOR_ATTRS.contains(&x.local) {
                                a.attrs.push(at(x.qname, &x.value));
                                continue;
                            }
                            match x.local {
                                "Name" => a.name = String::from(&*x.value),
                                "Initials" => a.initials = String::from(&*x.value),
                                "ResolutionID" => a.resolution_id = Some(String::from(&*x.value)),
                                _ => {
                                    a.id = uint(&x.value)?;
                                    has_id = true;
                                }
                            }
                        }
                        if !has_id || !authors.insert(a.id) {
                            return None;
                        }
                        c.authors.push(a);
                        In::Author
                    }
                    (In::List, "CommentEntry") if visio => {
                        items += 1;
                        if items > max_items {
                            return None;
                        }
                        let mut e = Comment::default();
                        let (mut has_id, mut has_author, mut has_page) = (false, false, false);
                        for x in &s.attrs {
                            if x.ns != Ns::None || !COMMENT_ATTRS.contains(&x.local) {
                                e.attrs.push(at(x.qname, &x.value));
                                continue;
                            }
                            let v = &*x.value;
                            match x.local {
                                "AuthorID" => {
                                    e.author = uint(v)?;
                                    has_author = true;
                                }
                                "PageID" => {
                                    e.page = uint(v)?;
                                    has_page = true;
                                }
                                "ShapeID" => e.shape = Some(uint(v)?),
                                "Date" => e.date = String::from(v),
                                "EditDate" => e.edit_date = Some(String::from(v)),
                                "Done" => e.done = Some(flag(v)?),
                                "CommentID" => {
                                    e.id = uint(v)?;
                                    has_id = true;
                                }
                                _ => e.auto_type = Some(uint(v)?),
                            }
                        }
                        if !(has_id && has_author && has_page) || !keys.insert(e.key()) {
                            return None;
                        }
                        entry = Some(e);
                        In::Entry
                    }
                    _ => return None,
                };
            }
            Event::End { .. } => state = close(state, &mut c, &mut entry)?,
            Event::Text(t) => match state {
                In::Entry => {
                    let e = entry.as_mut()?;
                    if e.text.len() + t.len() > lim.text_bytes.max(1024) {
                        return None;
                    }
                    e.text.push_str(&t);
                }
                _ if crate::xml::is_blank(&t) => {}
                _ => return None,
            },
            Event::Eof => return if state == In::Top && entry.is_none() { Some(c) } else { None },
        }
    }
}

// the element of `state` ends -> the state around it
fn close(state: In, c: &mut Comments, entry: &mut Option<Comment>) -> Option<In> {
    Some(match state {
        In::Top => return None,
        In::Root => In::Top,
        In::Authors | In::List => In::Root,
        In::Author => In::Authors,
        In::Entry => {
            let mut e = entry.take()?;
            // the text as the model keeps it: lines joined by LF
            if e.text.contains('\r') {
                e.text = e.text.replace("\r\n", "\n").replace('\r', "\n");
            }
            c.list.push(e);
            In::List
        }
    })
}

/// a copy of the document with its comments as a part again; None when it has none or when a
/// comments part is kept as bytes (that one is written as it is)
pub(crate) fn with_part(doc: &Document) -> Option<Document> {
    if doc.comments.is_empty() || !editable(doc) {
        return None;
    }
    let mut d = doc.clone();
    // the name: the one a relationship from the main part names, else /visio/comments.xml
    let name = d
        .rels
        .iter()
        .find(|r| !r.external && d.str(r.kind) == REL_COMMENTS && r.part.is_some())
        .and_then(|r| r.part)
        .map(|p| String::from(d.str(p)))
        .filter(|n| !d.parts.iter().any(|p| d.str(p.name).trim_start_matches('/').eq_ignore_ascii_case(n.trim_start_matches('/'))))
        .unwrap_or_else(|| String::from(PART_NAME));
    let name = if name.starts_with('/') { name } else { format!("/{name}") };
    // before the windows part when there is one (as the data parts)
    let at = d.parts.iter().position(|p| d.str(p.content_type) == crate::vsdx::CT_WINDOWS).unwrap_or(d.parts.len());
    let part = Part { name: d.intern(&name), content_type: d.intern(CT_COMMENTS), rel_type: d.intern(REL_COMMENTS), data: xml(&doc.comments).into_bytes() };
    d.parts.insert(at, part);
    Some(d)
}

fn attr(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str("='");
    escape(out, value, true);
    out.push('\'');
}

fn others(out: &mut String, list: &[(String, String)]) {
    for (k, v) in list {
        attr(out, k, v);
    }
}

/// the comments part's XML
pub(crate) fn xml(c: &Comments) -> String {
    let mut o = String::from(DECL);
    o.push_str("<Comments");
    if let Some(b) = c.show_tags {
        attr(&mut o, "ShowCommentTags", if b { "1" } else { "0" });
    }
    attr(&mut o, "xmlns", NS_MAIN);
    attr(&mut o, "xmlns:r", NS_R);
    others(&mut o, &c.attrs);
    o.push('>');
    o.push_str("<AuthorList>");
    for a in &c.authors {
        o.push_str("<AuthorEntry");
        attr(&mut o, "Name", &a.name);
        if !a.initials.is_empty() {
            attr(&mut o, "Initials", &a.initials);
        }
        if let Some(r) = &a.resolution_id {
            attr(&mut o, "ResolutionID", r);
        }
        attr(&mut o, "ID", &format!("{}", a.id));
        others(&mut o, &a.attrs);
        o.push_str("/>");
    }
    o.push_str("</AuthorList><CommentList>");
    for e in &c.list {
        o.push_str("<CommentEntry");
        attr(&mut o, "AuthorID", &format!("{}", e.author));
        attr(&mut o, "PageID", &format!("{}", e.page));
        if let Some(s) = e.shape {
            attr(&mut o, "ShapeID", &format!("{s}"));
        }
        attr(&mut o, "Date", &e.date);
        if let Some(d) = &e.edit_date {
            attr(&mut o, "EditDate", d);
        }
        if let Some(b) = e.done {
            attr(&mut o, "Done", if b { "1" } else { "0" });
        }
        attr(&mut o, "CommentID", &format!("{}", e.id));
        if let Some(t) = e.auto_type {
            attr(&mut o, "AutoCommentType", &format!("{t}"));
        }
        others(&mut o, &e.attrs);
        o.push('>');
        escape(&mut o, &e.text, false);
        o.push_str("</CommentEntry>");
    }
    o.push_str("</CommentList>");
    for x in &c.extra {
        o.push_str(x);
    }
    o.push_str("</Comments>");
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vsdx::Limits;

    fn lim() -> Limits {
        Limits::VSDX
    }

    #[test]
    fn parse_and_write_again() {
        let src = "<?xml version='1.0' encoding='utf-8' ?>\r\n<Comments xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships' xml:space='preserve' ShowCommentTags='0'><AuthorList><AuthorEntry Name='Anna Berg' Initials='AB' ResolutionID='x' ID='0' Neu='1'/><AuthorEntry Name='C' Initials='C' ID='1'/></AuthorList><CommentList><CommentEntry AuthorID='0' PageID='0' ShapeID='3' Date='2026-12-01T10:00:00' EditDate='2026-12-01T10:05:00' Done='1' CommentID='0' AutoCommentType='0'>Zeile 1&#xA;Zeile &lt;2&gt; &amp; &quot;x&quot;</CommentEntry><CommentEntry AuthorID='1' PageID='4' Date='2026-12-01T11:00:00' CommentID='1'>Seite</CommentEntry></CommentList><Zukunft a='1'><b/></Zukunft></Comments>";
        let c = parse(src.as_bytes(), &lim()).expect("understood");
        assert_eq!(c.authors.len(), 2);
        assert_eq!(c.authors[0].attrs, alloc::vec![(String::from("Neu"), String::from("1"))]);
        assert_eq!(c.show_tags, Some(false));
        assert_eq!(c.attrs, alloc::vec![(String::from("xml:space"), String::from("preserve"))]);
        assert_eq!(c.list[0].text, "Zeile 1\nZeile <2> & \"x\"");
        assert_eq!((c.list[0].shape, c.list[0].done, c.list[0].auto_type), (Some(3), Some(true), Some(0)));
        assert_eq!((c.list[1].page, c.list[1].shape), (4, None));
        assert_eq!(c.extra, alloc::vec![String::from("<Zukunft a='1'><b/></Zukunft>")]);
        let out = xml(&c);
        let again = parse(out.as_bytes(), &lim()).unwrap();
        assert_eq!(again, c);
        assert_eq!(xml(&again), out);
    }

    #[test]
    fn vsdx_round_trip() {
        use crate::vsdx::{self, Measure};
        use diagram_core::comments::{self, Who};
        use diagram_core::{DocKind, Owner, ShapeKind};
        let mut d = vsdx::new_document(DocKind::Drawing, Measure::Metric);
        let page = d.pages().next().unwrap();
        let pid = d.page(page).unwrap().header.id;
        let mut tx = d.transaction("t");
        let sh = tx.add_shape(Owner::Page(page), None, ShapeKind::Shape).unwrap();
        tx.commit();
        let sid = d.shape(sh).unwrap().id();
        let who = Who { name: String::from("Anna Berg"), initials: String::from("AB") };
        let mut tx = d.transaction("t");
        let a = comments::add(&mut tx, pid, Some(sid), &who, "Größer?
Zweite Zeile", "2026-12-01T10:00:00").unwrap();
        comments::add(&mut tx, pid, None, &who, "Seite <ok> & \"gut\"", "2026-12-01T10:01:00").unwrap();
        comments::set_done(&mut tx, a, true).unwrap();
        tx.commit();
        let bytes = vsdx::write(&d, &vsdx::WriteOptions::DEFAULT).expect("write");
        let back = vsdx::read(&bytes, &vsdx::Limits::VSDX).expect("read");
        assert_eq!(back.doc.comments, d.comments);
        assert!(editable(&back.doc));
        assert!(!back.doc.parts.iter().any(|p| back.doc.str(p.content_type) == CT_COMMENTS));
        // the main part names the part, once
        let rels = back.doc.rels.iter().filter(|r| back.doc.str(r.kind) == REL_COMMENTS).count();
        assert_eq!(rels, 1);
        let again = vsdx::write(&back.doc, &vsdx::WriteOptions::DEFAULT).expect("write again");
        assert_eq!(again, bytes);
        // all comments gone: no part, no relationship left dangling in the file
        let mut e = back.doc.clone();
        e.comments = Comments::default();
        let none = vsdx::write(&e, &vsdx::WriteOptions::DEFAULT).expect("write");
        let back2 = vsdx::read(&none, &vsdx::Limits::VSDX).expect("read");
        assert!(back2.doc.comments.is_empty());
        assert!(!back2.doc.rels.iter().any(|r| back2.doc.str(r.kind) == REL_COMMENTS));
    }

    // what Visio 16 writes (the check of 2026-12-02, names made up): an ID per page, page comments
    // without ShapeID, line breaks as they are, Done only as 1, the author's mail address
    #[test]
    fn as_visio_writes_it() {
        let src = "<?xml version='1.0' encoding='utf-8' ?>\r\n<Comments ShowCommentTags='1' xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships' xml:space='preserve'><AuthorList><AuthorEntry Name='Anna Berg' Initials='AB' SMTP='anna@example.org' ID='1'/></AuthorList><CommentList><CommentEntry AuthorID='1' PageID='0' ShapeID='1' Date='2026-12-02T19:51:05' EditDate='2026-12-02T19:51:05' Done='1' CommentID='1' AutoCommentType='0'>A</CommentEntry><CommentEntry AuthorID='1' PageID='4' Date='2026-12-02T19:51:05' EditDate='2026-12-02T19:51:05' CommentID='1' AutoCommentType='0'>Zeile 1\r\nZeile 2</CommentEntry></CommentList></Comments>";
        let c = parse(src.as_bytes(), &lim()).expect("understood");
        assert_eq!(c.get((0, 1)).map(|x| (x.text.as_str(), x.done)), Some(("A", Some(true))));
        assert_eq!(c.get((4, 1)).map(|x| (x.text.as_str(), x.shape)), Some(("Zeile 1\nZeile 2", None)));
        assert_eq!(c.authors[0].attrs, alloc::vec![(String::from("SMTP"), String::from("anna@example.org"))]);
        let out = xml(&c);
        assert_eq!(parse(out.as_bytes(), &lim()).unwrap(), c);
        assert!(out.contains("<Comments ShowCommentTags='1' xmlns='"));
        assert!(out.contains("Done='1' CommentID='1' AutoCommentType='0'>A</CommentEntry>"));
    }

    #[test]
    fn not_understood_stays_bytes() {
        let ns = "xmlns='http://schemas.microsoft.com/office/visio/2012/main'";
        for bad in [
            format!("<Comments {ns}><CommentList><CommentEntry AuthorID='0' PageID='0' Date='d'>x</CommentEntry></CommentList></Comments>"),
            format!("<Comments {ns}><CommentList><CommentEntry AuthorID='0' PageID='0' CommentID='1' Date='d'><b/></CommentEntry></CommentList></Comments>"),
            format!("<Comments {ns}><CommentList><CommentEntry AuthorID='x' PageID='0' CommentID='1'/></CommentList></Comments>"),
            format!("<Comments {ns}><AuthorList><AuthorEntry Name='a'/></AuthorList></Comments>"),
            format!("<Comments {ns}><CommentList><CommentEntry AuthorID='0' PageID='0' CommentID='1'/><CommentEntry AuthorID='0' PageID='0' CommentID='1'/></CommentList></Comments>"),
            format!("<Andere {ns}/>"),
            format!("<Comments {ns}>Text</Comments>"),
            format!("<Comments {ns}><AuthorList>"),
        ] {
            assert!(parse(bad.as_bytes(), &lim()).is_none(), "{bad}");
        }
        // many entries: bounded by `items`
        let mut l = lim();
        l.items = 3;
        let many = format!("<Comments {ns}><CommentList>{}</CommentList></Comments>", (0..5).map(|i| format!("<CommentEntry AuthorID='0' PageID='0' CommentID='{i}'/>")).collect::<String>());
        assert!(parse(many.as_bytes(), &l).is_none());
    }
}

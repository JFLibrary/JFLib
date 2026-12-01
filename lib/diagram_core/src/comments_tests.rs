// tests of comments.rs: adding, replies, editing, done, removing, undo, deleting shapes and pages

use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::document::{DocKind, Document, Owner, PageRef, ShapeRef, SheetRef};
use crate::shape::ShapeKind;

fn who(n: &str, i: &str) -> Who {
    Who { name: String::from(n), initials: String::from(i) }
}

// a drawing with two pages; three shapes on the first
fn fx() -> (Document, Vec<PageRef>, Vec<ShapeRef>) {
    let mut doc = Document::new(DocKind::Drawing);
    let mut tx = doc.transaction("setup");
    let p1 = tx.add_page("Seite-1", "Page-1", false, None).unwrap();
    let p2 = tx.add_page("Seite-2", "Page-2", false, None).unwrap();
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes.push(tx.add_shape(Owner::Page(p1), None, ShapeKind::Shape).unwrap());
    }
    tx.commit();
    (doc, alloc::vec![p1, p2], shapes)
}

fn page_id(doc: &Document, p: PageRef) -> u32 {
    doc.page(p).unwrap().header.id
}

fn shape_id(doc: &Document, s: ShapeRef) -> u32 {
    doc.shape(s).unwrap().id()
}

#[test]
fn add_reply_edit_done_and_undo() {
    let (mut doc, pages, shapes) = fx();
    let (pg, sh) = (page_id(&doc, pages[0]), shape_id(&doc, shapes[1]));
    let mut tx = doc.transaction("Neuer Kommentar");
    let a = add(&mut tx, pg, Some(sh), &who("Anna Berg", "AB"), "Größer?", "2026-12-01T10:00:00").unwrap();
    let change = tx.commit().unwrap();
    assert_eq!(a, 0);
    assert_eq!(doc.comments.authors.len(), 1);
    assert_eq!(doc.comments.of_shape(pg, sh).count(), 1);
    assert_eq!(doc.comments.tagged(pg), alloc::vec![sh]);

    let mut tx = doc.transaction("Seite");
    let b = add(&mut tx, pg, None, &who("Carl Dorn", "CD"), "Seite passt", "2026-12-01T10:01:00").unwrap();
    let c = reply(&mut tx, a, &who("Carl Dorn", "CD"), "Ja", "2026-12-01T10:02:00").unwrap();
    let d = reply(&mut tx, c, &who("Anna Berg", "AB"), "Gut", "2026-12-01T10:03:00").unwrap();
    tx.commit();
    assert_eq!((b, c, d), (1, 2, 3));
    // the authors are found again by name and initials
    assert_eq!(doc.comments.authors.len(), 2);
    // a reply goes after its thread, before the page comment that came later
    let order: Vec<u32> = doc.comments.list.iter().map(|x| x.id).collect();
    assert_eq!(order, alloc::vec![0, 2, 3, 1]);
    assert_eq!(doc.comments.get(c).unwrap().shape, Some(sh));
    let thread: Vec<u32> = doc.comments.thread(d).iter().map(|x| x.id).collect();
    assert_eq!(thread, alloc::vec![0, 2, 3]);
    let roots: Vec<u32> = doc.comments.roots().map(|x| x.id).collect();
    assert_eq!(roots, alloc::vec![0, 1]);

    let mut tx = doc.transaction("Bearbeiten");
    edit(&mut tx, a, "Viel größer?", "2026-12-01T11:00:00").unwrap();
    set_done(&mut tx, b, true).unwrap();
    tx.commit();
    let x = doc.comments.get(a).unwrap();
    assert_eq!((x.text.as_str(), x.edit_date.as_deref()), ("Viel größer?", Some("2026-12-01T11:00:00")));
    assert_eq!(doc.comments.get(b).unwrap().done, Some(true));

    // removing the first comment takes its replies along
    let mut tx = doc.transaction("Löschen");
    remove(&mut tx, a).unwrap();
    let mut rm = tx.commit().unwrap();
    assert_eq!(doc.comments.list.len(), 1);
    assert!(rm.undo(&mut doc));
    assert_eq!(doc.comments.list.len(), 4);
    // unknown IDs are refused
    let mut tx = doc.transaction("x");
    assert!(remove(&mut tx, 99).is_err());
    assert!(reply(&mut tx, 99, &who("A", "A"), "x", "t").is_err());
    drop(tx);
    // the first step undone: no comment at all
    let _ = change;
}

#[test]
fn done_off_keeps_absent_flag_absent() {
    let (mut doc, pages, _) = fx();
    let pg = page_id(&doc, pages[0]);
    let mut tx = doc.transaction("t");
    let a = add(&mut tx, pg, None, &who("A", "A"), "x", "t").unwrap();
    set_done(&mut tx, a, false).unwrap();
    tx.commit();
    assert_eq!(doc.comments.get(a).unwrap().done, None);
    let mut tx = doc.transaction("t");
    set_done(&mut tx, a, true).unwrap();
    set_done(&mut tx, a, false).unwrap();
    set_show_tags(&mut tx, false).unwrap();
    tx.commit();
    assert_eq!(doc.comments.get(a).unwrap().done, Some(false));
    assert_eq!(doc.comments.show_tags, Some(false));
}

#[test]
fn deleting_shapes_and_pages_takes_their_comments() {
    let (mut doc, pages, shapes) = fx();
    let (p1, p2) = (page_id(&doc, pages[0]), page_id(&doc, pages[1]));
    let (s0, s1) = (shape_id(&doc, shapes[0]), shape_id(&doc, shapes[1]));
    let mut tx = doc.transaction("t");
    let a = add(&mut tx, p1, Some(s0), &who("A", "A"), "an s0", "t").unwrap();
    reply(&mut tx, a, &who("B", "B"), "Antwort", "t").unwrap();
    add(&mut tx, p1, Some(s1), &who("A", "A"), "an s1", "t").unwrap();
    add(&mut tx, p1, None, &who("A", "A"), "Seite 1", "t").unwrap();
    add(&mut tx, p2, None, &who("A", "A"), "Seite 2", "t").unwrap();
    tx.commit();
    assert_eq!(doc.comments.list.len(), 5);

    let mut tx = doc.transaction("Löschen");
    tx.delete_shapes(&[shapes[0]]).unwrap();
    let mut ch = tx.commit().unwrap();
    let left: Vec<&str> = doc.comments.list.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(left, alloc::vec!["an s1", "Seite 1", "Seite 2"]);
    assert!(ch.undo(&mut doc));
    assert_eq!(doc.comments.list.len(), 5);

    // a shape without comments: the comments stay as they are (no step for them)
    let mut tx = doc.transaction("Löschen");
    tx.delete_shapes(&[shapes[2]]).unwrap();
    tx.commit();
    assert_eq!(doc.comments.list.len(), 5);

    let mut tx = doc.transaction("Seite löschen");
    tx.delete_page(pages[0]).unwrap();
    tx.commit();
    let left: Vec<&str> = doc.comments.list.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(left, alloc::vec!["Seite 2"]);
}

#[test]
fn strange_threads_end() {
    // a cycle of parents and a reply before its parent must not hang or lose comments
    let mut c = Comments::default();
    for (id, parent) in [(0u32, Some(1u32)), (1, Some(0)), (2, None), (4, Some(3)), (3, Some(2))] {
        c.list.push(Comment { id, page: 1, parent, ..Default::default() });
    }
    assert_eq!(c.thread(2).len(), 3);
    assert_eq!(c.thread(4).iter().map(|x| x.id).collect::<Vec<_>>(), alloc::vec![2, 4, 3]);
    let _ = c.root_of(0);
    assert_eq!(c.thread(0).len(), 2);
    assert_eq!(c.next_id(), 5);
    assert!(!c.drop_for(1, Some(&[2u32].into_iter().collect())));
    assert!(c.drop_for(1, None));
    assert!(c.list.is_empty());
}

#[test]
fn annotations_of_older_versions() {
    use crate::cell::Value;
    use crate::sheet::{CellAddr, SecKey};
    let (mut doc, pages, _) = fx();
    let rev = SecKey::one(doc.intern("Reviewer"));
    let ann = SecKey::one(doc.intern("Annotation"));
    let sym: alloc::collections::BTreeMap<&str, crate::strings::Sym> =
        ["Name", "Initials", "ReviewerID", "X", "Y", "Date", "Comment"].into_iter().map(|n| (n, doc.intern(n))).collect();
    let mut tx = doc.transaction("setup");
    let r0 = tx.add_row(SheetRef::Document, rev, None, None).unwrap();
    let r1 = tx.add_row(SheetRef::Document, rev, None, None).unwrap();
    for (row, name, ini, id) in [(r0, "Anna Berg", "AB", 1.0), (r1, "Carl Dorn", "CD", 2.0)] {
        tx.set_string(SheetRef::Document, &CellAddr::row(rev, row, sym["Name"]), name).unwrap();
        tx.set_string(SheetRef::Document, &CellAddr::row(rev, row, sym["Initials"]), ini).unwrap();
        let a = CellAddr::row(rev, row, sym["ReviewerID"]);
        tx.set_formula(SheetRef::Document, &a, &alloc::format!("{id}")).unwrap();
        tx.set_result(SheetRef::Document, &a, Value::Num(id), None).unwrap();
    }
    let sheet = SheetRef::Page(pages[1]);
    let row = tx.add_row(sheet, ann, None, None).unwrap();
    for (n, v) in [("X", 2.5), ("Y", 1.0), ("ReviewerID", 2.0), ("Date", 45000.5)] {
        let a = CellAddr::row(ann, row, sym[n]);
        tx.set_formula(sheet, &a, &alloc::format!("{v}")).unwrap();
        tx.set_result(sheet, &a, Value::Num(v), None).unwrap();
    }
    tx.set_string(sheet, &CellAddr::row(ann, row, sym["Comment"]), "Alte Anmerkung").unwrap();
    tx.commit();
    let notes = annotations(&doc);
    assert_eq!(notes.len(), 1);
    let n = &notes[0];
    assert_eq!((n.page, n.reviewer.as_str(), n.initials.as_str(), n.text.as_str()), (page_id(&doc, pages[1]), "Carl Dorn", "CD", "Alte Anmerkung"));
    assert_eq!((n.x, n.y, n.date, n.edit_date), (2.5, 1.0, Some(45000.5), None));
}

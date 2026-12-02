// tests of comments.rs: adding, replies on the same target, editing, done, removing one entry,
// undo, deleting and copying shapes and pages with their comments, the old annotations

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::document::{DocKind, Document, Owner, PageRef, ShapeRef, SheetRef};
use crate::formula::Engine;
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
    (doc, vec![p1, p2], shapes)
}

fn page_id(doc: &Document, p: PageRef) -> u32 {
    doc.page(p).unwrap().header.id
}

fn shape_id(doc: &Document, s: ShapeRef) -> u32 {
    doc.shape(s).unwrap().id()
}

fn texts(c: &Comments) -> Vec<&str> {
    c.list.iter().map(|x| x.text.as_str()).collect()
}

#[test]
fn add_reply_edit_done_and_undo() {
    let (mut doc, pages, shapes) = fx();
    let (pg, sh) = (page_id(&doc, pages[0]), shape_id(&doc, shapes[1]));
    let mut tx = doc.transaction("Neuer Kommentar");
    let a = add(&mut tx, pg, Some(sh), &who("Anna Berg", "AB"), "Größer?", "2026-12-01T10:00:00").unwrap();
    tx.commit();
    // as Visio writes its own: IDs from 1, EditDate and AutoCommentType there, Done not, the tags on
    let x = doc.comments.get(a).unwrap();
    assert_eq!((a, x.author, x.edit_date.as_deref(), x.auto_type, x.done), ((pg, 1), 1, Some("2026-12-01T10:00:00"), Some(0), None));
    assert_eq!(doc.comments.show_tags, Some(true));
    assert_eq!(doc.comments.attrs, vec![(String::from("xml:space"), String::from("preserve"))]);

    let mut tx = doc.transaction("Seite");
    let b = add(&mut tx, pg, None, &who("Carl Dorn", "CD"), "Seite passt", "2026-12-01T10:01:00").unwrap();
    let c = add(&mut tx, pg, Some(sh), &who("Carl Dorn", "CD"), "Ja", "2026-12-01T10:02:00").unwrap();
    tx.commit();
    assert_eq!((b, c), ((pg, 2), (pg, 3)));
    // the authors are found again by name and initials
    assert_eq!(doc.comments.authors.len(), 2);
    // a thread is what stands on the same target, by ID
    assert_eq!(doc.comments.thread(pg, Some(sh)).iter().map(|x| x.id).collect::<Vec<_>>(), vec![1, 3]);
    assert_eq!(doc.comments.thread(pg, None).iter().map(|x| x.id).collect::<Vec<_>>(), vec![2]);
    assert_eq!(doc.comments.targets(pg), vec![Some(sh), None]);

    let mut tx = doc.transaction("Bearbeiten");
    edit(&mut tx, a, "Viel größer?", "2026-12-01T11:00:00").unwrap();
    set_done(&mut tx, b, true).unwrap();
    tx.commit();
    let x = doc.comments.get(a).unwrap();
    assert_eq!((x.text.as_str(), x.date.as_str(), x.edit_date.as_deref()), ("Viel größer?", "2026-12-01T10:00:00", Some("2026-12-01T11:00:00")));
    assert_eq!(doc.comments.get(b).unwrap().done, Some(true));
    let mut tx = doc.transaction("Wieder öffnen");
    set_done(&mut tx, b, false).unwrap();
    tx.commit();
    assert_eq!(doc.comments.get(b).unwrap().done, None);

    // one entry goes, its replies stay; an author without comments goes too (a name is personal)
    let mut tx = doc.transaction("Löschen");
    remove(&mut tx, a).unwrap();
    let mut rm = tx.commit().unwrap();
    assert_eq!(texts(&doc.comments), vec!["Seite passt", "Ja"]);
    assert_eq!(doc.comments.authors.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["Carl Dorn"]);
    assert!(rm.undo(&mut doc));
    assert_eq!((doc.comments.list.len(), doc.comments.authors.len()), (3, 2));
    // unknown comments are refused
    let mut tx = doc.transaction("x");
    assert!(remove(&mut tx, (pg, 99)).is_err());
    assert!(edit(&mut tx, (99, 1), "x", "t").is_err());
}

#[test]
fn ids_of_files() {
    // a CommentID names a comment of one page: the same number on two pages is two comments
    let mut c = Comments::default();
    for (page, id, shape) in [(0u32, 5u32, Some(1u32)), (4, 5, None), (0, 2, Some(1)), (0, u32::MAX, None)] {
        c.list.push(Comment { id, page, shape, ..Default::default() });
    }
    assert_eq!(c.get((4, 5)).unwrap().shape, None);
    assert_eq!(c.get((0, 5)).unwrap().shape, Some(1));
    // a thread goes by ID, not by the place in the file
    assert_eq!(c.thread(0, Some(1)).iter().map(|x| x.id).collect::<Vec<_>>(), vec![2, 5]);
    assert_eq!(c.targets(0), vec![Some(1), None]);
    // the largest number taken: the first gap
    assert_eq!(c.next_id(), 1);
    let copies = c.with_authors(|x| x.page == 0);
    assert!(c.insert_copies(9, &copies, Some));
    let ids: Vec<u32> = c.of_page(9).map(|x| x.id).collect();
    assert_eq!(ids, vec![1, 3, 4]);
    assert_eq!(Comments::default().next_id(), 1);
}

#[test]
fn deleting_shapes_and_pages_takes_their_comments() {
    let (mut doc, pages, shapes) = fx();
    let (p1, p2) = (page_id(&doc, pages[0]), page_id(&doc, pages[1]));
    let (s0, s1) = (shape_id(&doc, shapes[0]), shape_id(&doc, shapes[1]));
    let mut tx = doc.transaction("t");
    add(&mut tx, p1, Some(s0), &who("A", "A"), "an s0", "t").unwrap();
    add(&mut tx, p1, Some(s0), &who("B", "B"), "Antwort", "t").unwrap();
    add(&mut tx, p1, Some(s1), &who("A", "A"), "an s1", "t").unwrap();
    add(&mut tx, p1, None, &who("A", "A"), "Seite 1", "t").unwrap();
    add(&mut tx, p2, None, &who("A", "A"), "Seite 2", "t").unwrap();
    tx.commit();

    let mut tx = doc.transaction("Löschen");
    tx.delete_shapes(&[shapes[0]]).unwrap();
    let mut ch = tx.commit().unwrap();
    assert_eq!(texts(&doc.comments), vec!["an s1", "Seite 1", "Seite 2"]);
    assert!(ch.undo(&mut doc));
    assert_eq!(doc.comments.list.len(), 5);

    // a shape without comments: the comments stay as they are
    let mut tx = doc.transaction("Löschen");
    tx.delete_shapes(&[shapes[2]]).unwrap();
    tx.commit();
    assert_eq!(doc.comments.list.len(), 5);

    let mut tx = doc.transaction("Seite löschen");
    tx.delete_page(pages[0]).unwrap();
    tx.commit();
    assert_eq!(texts(&doc.comments), vec!["Seite 2"]);
}

#[test]
fn copies_take_their_comments_along() {
    let (mut doc, pages, shapes) = fx();
    let (p1, s0) = (page_id(&doc, pages[0]), shape_id(&doc, shapes[0]));
    let mut tx = doc.transaction("t");
    add(&mut tx, p1, Some(s0), &who("Anna", "A"), "Frage", "t1").unwrap();
    add(&mut tx, p1, Some(s0), &who("Carl", "C"), "Antwort", "t2").unwrap();
    add(&mut tx, p1, None, &who("Anna", "A"), "Seite", "t3").unwrap();
    tx.commit();
    // a pasted shape: its thread, not the page's comments
    let clip = crate::ops::copy(&doc, &[shapes[0], shapes[1]]);
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Einfügen");
    let new = crate::ops::paste(&mut tx, &mut eng, Owner::Page(pages[1]), &clip, [0.0, 0.0]).unwrap();
    let mut ch = tx.commit().unwrap();
    let (p2, n0) = (page_id(&doc, pages[1]), shape_id(&doc, new[0]));
    let t = doc.comments.thread(p2, Some(n0));
    assert_eq!(t.iter().map(|c| (c.id, c.text.as_str(), c.date.as_str(), c.author)).collect::<Vec<_>>(), vec![(4, "Frage", "t1", 1), (5, "Antwort", "t2", 2)]);
    assert_eq!((doc.comments.of_page(p2).count(), doc.comments.authors.len()), (2, 2));
    assert!(ch.undo(&mut doc));
    assert_eq!(doc.comments.list.len(), 3);
    // cut and paste: the comment comes back with the shape, its author too
    let mut tx = doc.transaction("Ausschneiden");
    tx.delete_shapes(&[shapes[0]]).unwrap();
    tx.commit();
    assert_eq!(doc.comments.authors.len(), 1);
    let mut tx = doc.transaction("Einfügen");
    let new = crate::ops::paste(&mut tx, &mut eng, Owner::Page(pages[0]), &clip, [0.0, 0.0]).unwrap();
    tx.commit();
    let n0 = shape_id(&doc, new[0]);
    let t = doc.comments.thread(p1, Some(n0));
    assert_eq!(t.iter().map(|c| doc.comments.author(c.author).unwrap().name.as_str()).collect::<Vec<_>>(), vec!["Anna", "Carl"]);
    // a duplicated page: all of its comments, on the same shape IDs
    let mut tx = doc.transaction("Duplizieren");
    let copy = tx.duplicate_page(pages[0], "Kopie", "Copy", None).unwrap();
    tx.commit();
    let pc = page_id(&doc, copy);
    assert_eq!(doc.comments.of_page(pc).count(), 3);
    assert_eq!(doc.comments.thread(pc, Some(n0)).len(), 2);
    assert_eq!(doc.comments.thread(pc, None).len(), 1);
}

#[test]
fn annotations_of_older_versions() {
    use crate::cell::Value;
    use crate::sheet::{CellAddr, SecKey};
    let (mut doc, pages, _) = fx();
    let rev = SecKey::one(doc.intern("Reviewer"));
    let ann = SecKey::one(doc.intern("Annotation"));
    let sym: BTreeMap<&str, crate::strings::Sym> =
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

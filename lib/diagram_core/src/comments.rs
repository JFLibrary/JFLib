// comments -- (JD20) the review comments of a document (HL-04, DF-11): on a page or on a shape,
// with their author, time and whether they are done, as Visio keeps them in its comments part
// (diagram_io::comments reads and writes /visio/comments.xml)
//
//   doc.comments: Comments          the authors and the comments in the order of the file
//   Comments::of_page(page)         the comments of a page (its shapes' included), in order
//   Comments::thread(page, shape)   the comments on one target (a shape, or the page itself) by
//                                   their IDs: the first one and its replies
//   Comments::targets(page)         the targets of a page that carry comments, in the order of
//                                   their first comments
//   Comments::get(key), author(id)  a comment (key: page ID, CommentID), an author entry
//   Who { name, initials }          who writes (the app's options Benutzername, Initialen)
//   annotations(doc) -> Vec<Note>   DF-11: the markup comments of Visio 2003-2010 (the page
//                                   sheets' Annotation rows, their reviewers in the document
//                                   sheet's Reviewer rows), read only; they stay in the sheets
//
//   Transactions (one undo step each, like every edit; `now` is the time as the file keeps it,
//   an xs:dateTime in UTC without a zone, e.g. "2026-12-01T10:20:30"):
//   add(tx, page, shape, who, text, now) -> key   a new comment on a page or a shape (on a target
//                                   that has some: a reply); the author entry is found by name
//                                   and initials or added
//   edit(tx, key, text, now)        new text, EditDate = now
//   remove(tx, key)                 this one entry, the others of its thread stay
//   set_done(tx, key, done)         marked done or open again
//   set_show_tags(tx, on)           whether the comment tags show on the shapes
//   Transaction::delete_shapes and delete_page take the comments of what they delete along,
//   ops::copy / paste and duplicate_page copy them, as Visio does
//
// What Visio 16 does (the check of 2026-12-02): a CommentID names one comment of a page (a second
// entry with the same ID is dropped when the file opens); new comments count on over all pages,
// authors and comments from 1; times are UTC; EditDate and AutoCommentType (0) are always there,
// Done only as 1.  The file has nothing that ties a reply to the comment it answers and Visio
// writes the entries by ID, so a thread is what stands on the same target in the order of the IDs.
// Visio makes no comments of the old annotations and drops their rows when it saves.
//
// The file's values stay as they are: IDs, the time stamps as text, attributes the model does not
// know (written back in place).  A comment names its page by the page's ID and its shape by the
// shape's ID on that page, as the file does.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::{Document, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::names;
use crate::sheet::SecKey;

/// a comment's name: the page's ID and the CommentID (unique on a page)
pub type Key = (u32, u32);

/// the comments of a document
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Comments {
    /// the authors (AuthorList), in file order
    pub authors: Vec<Author>,
    /// the comments (CommentList), in file order
    pub list: Vec<Comment>,
    /// whether the comment tags show on the shapes, when the file says so
    pub show_tags: Option<bool>,
    /// the other attributes of the part's root element, as read
    pub attrs: Vec<(String, String)>,
    /// elements of the root the model does not know, as their XML (written back after the lists)
    pub extra: Vec<String>,
}

/// an author of comments
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Author {
    /// ID (comments name their author by it)
    pub id: u32,
    pub name: String,
    pub initials: String,
    /// ResolutionID, when the file has one (an account the author was resolved to)
    pub resolution_id: Option<String>,
    /// the other attributes, as read (Visio 16: SMTP, the author's mail address)
    pub attrs: Vec<(String, String)>,
}

/// a comment
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Comment {
    /// CommentID
    pub id: u32,
    /// the author's ID (Author::id)
    pub author: u32,
    /// the page's ID
    pub page: u32,
    /// the shape's ID on that page; None: a comment on the page
    pub shape: Option<u32>,
    /// when it was written (xs:dateTime as in the file: UTC)
    pub date: String,
    /// when it was last changed
    pub edit_date: Option<String>,
    /// marked done
    pub done: Option<bool>,
    /// AutoCommentType, as read (Visio 16 writes 0)
    pub auto_type: Option<u32>,
    /// the text (lines joined by LF)
    pub text: String,
    /// the other attributes, as read
    pub attrs: Vec<(String, String)>,
}

impl Comment {
    /// its name in the document
    pub fn key(&self) -> Key {
        (self.page, self.id)
    }
}

/// who writes a comment
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Who {
    pub name: String,
    pub initials: String,
}

// the next ID after `ids` (from 1; the first gap when the largest number is taken)
fn next_after(ids: impl Iterator<Item = u32>) -> u32 {
    let taken: BTreeSet<u32> = ids.collect();
    match taken.last() {
        None => 1,
        Some(&m) if m < u32::MAX => m + 1,
        _ => (1..u32::MAX).find(|i| !taken.contains(i)).unwrap_or(1),
    }
}

impl Comments {
    /// no comments and nothing else of the part
    pub fn is_empty(&self) -> bool {
        self.authors.is_empty() && self.list.is_empty() && self.show_tags.is_none() && self.attrs.is_empty() && self.extra.is_empty()
    }

    /// a comment by its key
    pub fn get(&self, key: Key) -> Option<&Comment> {
        self.list.iter().find(|c| c.key() == key)
    }

    /// an author by ID
    pub fn author(&self, id: u32) -> Option<&Author> {
        self.authors.iter().find(|a| a.id == id)
    }

    /// the comments of a page, its shapes' included, in order
    pub fn of_page(&self, page: u32) -> impl Iterator<Item = &Comment> {
        self.list.iter().filter(move |c| c.page == page)
    }

    /// the comments on a shape of a page, or on the page itself (None), by their IDs
    pub fn thread(&self, page: u32, shape: Option<u32>) -> Vec<&Comment> {
        let mut v: Vec<&Comment> = self.of_page(page).filter(|c| c.shape == shape).collect();
        v.sort_by_key(|c| c.id);
        v
    }

    /// the targets of a page that carry comments (None: the page itself), each once, in the order
    /// of their first comments
    pub fn targets(&self, page: u32) -> Vec<Option<u32>> {
        let mut first: BTreeMap<Option<u32>, u32> = BTreeMap::new();
        for c in self.of_page(page) {
            let id = first.entry(c.shape).or_insert(c.id);
            *id = (*id).min(c.id);
        }
        let mut v: Vec<(u32, Option<u32>)> = first.into_iter().map(|(s, id)| (id, s)).collect();
        v.sort_unstable();
        v.into_iter().map(|(_, s)| s).collect()
    }

    /// the next CommentID: after the largest of the document, as Visio counts
    pub fn next_id(&self) -> u32 {
        next_after(self.list.iter().map(|c| c.id))
    }

    // the author entry of `who` -> its ID; added when there is none
    fn author_id(&mut self, who: &Who) -> u32 {
        match self.authors.iter().find(|a| a.name == who.name && a.initials == who.initials) {
            Some(a) => a.id,
            None => self.add_author(Author { name: who.name.clone(), initials: who.initials.clone(), ..Default::default() }),
        }
    }

    fn add_author(&mut self, mut a: Author) -> u32 {
        a.id = next_after(self.authors.iter().map(|x| x.id));
        let id = a.id;
        self.authors.push(a);
        id
    }

    // the first comment of a document: the tags show and spaces count, as in a part Visio makes
    fn begin(&mut self) {
        if self.is_empty() {
            self.show_tags = Some(true);
            self.attrs.push((String::from("xml:space"), String::from("preserve")));
        }
    }

    // the comments without `keep` go, and the authors only they had (a name, a mail address)
    fn retain(&mut self, keep: impl Fn(&Comment) -> bool) -> bool {
        let gone: BTreeSet<u32> = self.list.iter().filter(|c| !keep(c)).map(|c| c.author).collect();
        if gone.is_empty() {
            return false;
        }
        self.list.retain(|c| keep(c));
        let left: BTreeSet<u32> = self.list.iter().map(|c| c.author).collect();
        self.authors.retain(|a| left.contains(&a.id) || !gone.contains(&a.id));
        true
    }

    // the comments of the page go (all, or those of the given shapes); true when one went
    pub(crate) fn drop_for(&mut self, page: u32, shapes: Option<&BTreeSet<u32>>) -> bool {
        self.retain(|c| c.page != page || !shapes.is_none_or(|s| c.shape.is_some_and(|x| s.contains(&x))))
    }

    // the comments on shapes `from` of a page are on its shape `to` now; true when there was one
    pub(crate) fn move_to(&mut self, page: u32, from: &BTreeSet<u32>, to: u32) -> bool {
        let mut any = false;
        for c in self.list.iter_mut().filter(|c| c.page == page && c.shape.is_some_and(|s| from.contains(&s))) {
            c.shape = Some(to);
            any = true;
        }
        any
    }

    // the comments `take` picks, by their IDs, with their authors
    pub(crate) fn with_authors(&self, take: impl Fn(&Comment) -> bool) -> Vec<(Author, Comment)> {
        let mut v: Vec<(Author, Comment)> =
            self.list.iter().filter(|c| take(c)).map(|c| (self.author(c.author).cloned().unwrap_or_default(), c.clone())).collect();
        v.sort_by_key(|x| x.1.id);
        v
    }

    // copies of comments (with_authors) on page `page`, on the target `shape` gives for theirs
    // (None: left out); true when one was added
    pub(crate) fn insert_copies(&mut self, page: u32, copies: &[(Author, Comment)], shape: impl Fn(Option<u32>) -> Option<Option<u32>>) -> bool {
        let mut taken: BTreeSet<u32> = self.list.iter().map(|c| c.id).collect();
        let mut any = false;
        for (a, c) in copies {
            let Some(target) = shape(c.shape) else { continue };
            self.begin();
            let same = |x: &&Author| x.name == a.name && x.initials == a.initials && x.resolution_id == a.resolution_id && x.attrs == a.attrs;
            let author = match self.authors.iter().find(same) {
                Some(x) => x.id,
                None => self.add_author(a.clone()),
            };
            let id = match taken.last() {
                None => 1,
                Some(&m) if m < u32::MAX => m + 1,
                _ => self.next_id(),
            };
            taken.insert(id);
            self.list.push(Comment { id, author, page, shape: target, ..c.clone() });
            any = true;
        }
        any
    }
}

/// an annotation of Visio 2003-2010 (a row of a page sheet's Annotation section)
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Note {
    /// the page's ID
    pub page: u32,
    /// the reviewer's name and initials (the Reviewer row its ReviewerID names; empty when none)
    pub reviewer: String,
    pub initials: String,
    /// when it was written / changed (days since 30 Dec 1899, as Visio's dates)
    pub date: Option<f64>,
    pub edit_date: Option<f64>,
    /// the text
    pub text: String,
    /// where it sits on the page (inches)
    pub x: f64,
    pub y: f64,
}

/// the annotations of the older Visio versions on every page, in page order
pub fn annotations(doc: &Document) -> Vec<Note> {
    // the reviewers: ReviewerID -> (name, initials); a row without the cell counts by its index
    let reviewers: Vec<(f64, String, String)> = doc
        .section_rows(SheetRef::Document, SecKey::one(names::REVIEWER))
        .iter()
        .enumerate()
        .map(|(i, r)| (r.num("ReviewerID").unwrap_or(i as f64), String::from(r.text("Name").unwrap_or("")), String::from(r.text("Initials").unwrap_or(""))))
        .collect();
    let mut out = Vec::new();
    for p in doc.pages() {
        let Some(id) = doc.page(p).map(|x| x.header.id) else { continue };
        for r in doc.section_rows(SheetRef::Page(p), SecKey::one(names::ANNOTATION)) {
            let who = r.num("ReviewerID").and_then(|rid| reviewers.iter().find(|x| x.0 == rid));
            out.push(Note {
                page: id,
                reviewer: who.map(|w| w.1.clone()).unwrap_or_default(),
                initials: who.map(|w| w.2.clone()).unwrap_or_default(),
                date: r.num("Date"),
                edit_date: r.num("EditDate"),
                text: String::from(r.text("Comment").unwrap_or("")),
                x: r.num("X").unwrap_or(0.0),
                y: r.num("Y").unwrap_or(0.0),
            });
        }
    }
    out
}

fn with_comments<T>(tx: &mut Transaction, f: impl FnOnce(&mut Comments) -> Result<T, EditError>) -> Result<T, EditError> {
    let mut c = tx.doc().comments.clone();
    let r = f(&mut c)?;
    if c != tx.doc().comments {
        tx.set_comments(c)?;
    }
    Ok(r)
}

fn find(c: &mut Comments, key: Key) -> Result<&mut Comment, EditError> {
    c.list.iter_mut().find(|x| x.key() == key).ok_or(EditError::Invalid)
}

/// a new comment on page `page` (its ID), on the shape `shape` (its ID on the page) or on the
/// page itself -> its key
pub fn add(tx: &mut Transaction, page: u32, shape: Option<u32>, who: &Who, text: &str, now: &str) -> Result<Key, EditError> {
    with_comments(tx, |c| {
        c.begin();
        let author = c.author_id(who);
        let id = c.next_id();
        c.list.push(Comment {
            id,
            author,
            page,
            shape,
            date: String::from(now),
            edit_date: Some(String::from(now)),
            auto_type: Some(0),
            text: String::from(text),
            ..Default::default()
        });
        Ok((page, id))
    })
}

/// new text for a comment; its EditDate becomes `now`
pub fn edit(tx: &mut Transaction, key: Key, text: &str, now: &str) -> Result<(), EditError> {
    with_comments(tx, |c| {
        let x = find(c, key)?;
        if x.text != text {
            x.text = String::from(text);
            x.edit_date = Some(String::from(now));
        }
        Ok(())
    })
}

/// one comment goes, the others on its target stay
pub fn remove(tx: &mut Transaction, key: Key) -> Result<(), EditError> {
    with_comments(tx, |c| if c.retain(|x| x.key() != key) { Ok(()) } else { Err(EditError::Invalid) })
}

/// a comment marked done, or open again (Visio writes Done only as 1)
pub fn set_done(tx: &mut Transaction, key: Key, done: bool) -> Result<(), EditError> {
    with_comments(tx, |c| {
        find(c, key)?.done = done.then_some(true);
        Ok(())
    })
}

/// whether the comment tags show on the shapes
pub fn set_show_tags(tx: &mut Transaction, on: bool) -> Result<(), EditError> {
    with_comments(tx, |c| {
        c.show_tags = Some(on);
        Ok(())
    })
}

#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;

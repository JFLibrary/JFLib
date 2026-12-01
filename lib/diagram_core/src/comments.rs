// comments -- (JD20) the review comments of a document (HL-04, DF-11): on a page or on a shape,
// with their author, time, replies and whether they are done, as Visio keeps them in its
// comments part (diagram_io::comments reads and writes /visio/comments.xml)
//
//   doc.comments: Comments          the authors and the comments in the order of the file
//   Comments::of_page(page)         the comments of a page (its shapes' included), in order
//   Comments::of_shape(page, shape) the comments of one shape
//   Comments::thread(id)            a comment and its replies, in order
//   Comments::author(id)            an author entry
//   Comments::tagged(page)          the shapes of a page that carry a comment (their tags)
//   Who { name, initials }          who writes (the app's options Benutzername, Initialen)
//   annotations(doc) -> Vec<Note>   DF-11: the markup comments of Visio 2003-2010 (the page
//                                   sheets' Annotation rows, their reviewers in the document
//                                   sheet's Reviewer rows), read only; they stay in the sheets
//
//   Transactions (one undo step each, like every edit; `now` is the time as the file keeps it,
//   an xs:dateTime the app gives, e.g. "2026-12-01T10:20:30"):
//   add(tx, page, shape, who, text, now) -> id    a new comment on a page or a shape; the author
//                                   entry is found by name and initials or added
//   reply(tx, parent, who, text, now) -> id        a reply in the thread of `parent`
//   edit(tx, id, text, now)         new text, EditDate = now
//   remove(tx, id)                  the comment and its replies
//   set_done(tx, id, done)          marked done or open again
//   set_show_tags(tx, on)           whether the comment tags show on the shapes
//   Transaction::delete_shapes and delete_page take the comments of what they delete along
//
// The file's values stay as they are: IDs, the time stamps as text, attributes the model does not
// know (written back in place).  A comment names its page by the page's ID and its shape by the
// shape's ID on that page, as the file does.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::{Document, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::names;
use crate::sheet::SecKey;

/// the comments of a document
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Comments {
    /// the authors (AuthorList), in file order
    pub authors: Vec<Author>,
    /// the comments (CommentList), in file order; a reply follows its thread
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
    /// the other attributes, as read
    pub attrs: Vec<(String, String)>,
}

/// a comment or a reply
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
    /// when it was written (xs:dateTime as in the file)
    pub date: String,
    /// when it was last changed
    pub edit_date: Option<String>,
    /// marked done
    pub done: Option<bool>,
    /// AutoCommentType, as read
    pub auto_type: Option<u32>,
    /// the comment it answers (its thread); None: it starts one
    pub parent: Option<u32>,
    /// the text (lines joined by LF)
    pub text: String,
    /// the other attributes, as read
    pub attrs: Vec<(String, String)>,
}

/// who writes a comment
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Who {
    pub name: String,
    pub initials: String,
}

impl Comments {
    /// no comments and nothing else of the part
    pub fn is_empty(&self) -> bool {
        self.authors.is_empty() && self.list.is_empty() && self.show_tags.is_none() && self.attrs.is_empty() && self.extra.is_empty()
    }

    /// a comment by ID
    pub fn get(&self, id: u32) -> Option<&Comment> {
        self.list.iter().find(|c| c.id == id)
    }

    /// an author by ID
    pub fn author(&self, id: u32) -> Option<&Author> {
        self.authors.iter().find(|a| a.id == id)
    }

    /// the comments of a page, its shapes' included, in order
    pub fn of_page(&self, page: u32) -> impl Iterator<Item = &Comment> {
        self.list.iter().filter(move |c| c.page == page)
    }

    /// the comments of one shape, in order
    pub fn of_shape(&self, page: u32, shape: u32) -> impl Iterator<Item = &Comment> {
        self.list.iter().filter(move |c| c.page == page && c.shape == Some(shape))
    }

    /// the comment at the start of the thread `id` is in
    pub fn root_of(&self, id: u32) -> u32 {
        let mut cur = id;
        let mut seen = BTreeSet::new();
        while let Some(p) = self.get(cur).and_then(|c| c.parent) {
            if !seen.insert(cur) {
                break;
            }
            cur = p;
        }
        cur
    }

    /// a comment and its replies (and theirs), in the order of the list
    pub fn thread(&self, id: u32) -> Vec<&Comment> {
        let root = self.root_of(id);
        let mut ids: BTreeSet<u32> = BTreeSet::new();
        ids.insert(root);
        // replies may come before their parent in a strange file: repeat until nothing is added
        loop {
            let before = ids.len();
            for c in &self.list {
                if let Some(p) = c.parent {
                    if ids.contains(&p) {
                        ids.insert(c.id);
                    }
                }
            }
            if ids.len() == before {
                break;
            }
        }
        self.list.iter().filter(|c| ids.contains(&c.id)).collect()
    }

    /// the threads' first comments (no parent, or a parent that is not there), in order
    pub fn roots(&self) -> impl Iterator<Item = &Comment> {
        self.list.iter().filter(move |c| c.parent.is_none_or(|p| self.get(p).is_none()))
    }

    /// the shapes of a page that carry a comment, each once, in order
    pub fn tagged(&self, page: u32) -> Vec<u32> {
        let mut seen = BTreeSet::new();
        self.of_page(page).filter_map(|c| c.shape).filter(|s| seen.insert(*s)).collect()
    }

    /// the next free comment ID
    pub fn next_id(&self) -> u32 {
        self.list.iter().map(|c| c.id.saturating_add(1)).max().unwrap_or(0)
    }

    // the author entry of `who`, added when there is none
    fn author_id(&mut self, who: &Who) -> u32 {
        if let Some(a) = self.authors.iter().find(|a| a.name == who.name && a.initials == who.initials) {
            return a.id;
        }
        let id = self.authors.iter().map(|a| a.id.saturating_add(1)).max().unwrap_or(0);
        self.authors.push(Author { id, name: who.name.clone(), initials: who.initials.clone(), ..Default::default() });
        id
    }

    // the IDs of `id`'s thread below it (its replies and theirs)
    fn below(&self, id: u32) -> BTreeSet<u32> {
        let mut ids: BTreeSet<u32> = BTreeSet::new();
        ids.insert(id);
        loop {
            let before = ids.len();
            for c in &self.list {
                if c.parent.is_some_and(|p| ids.contains(&p)) {
                    ids.insert(c.id);
                }
            }
            if ids.len() == before {
                return ids;
            }
        }
    }

    // the comments of the page (all, or those of the given shapes) and their replies go;
    // true when one went
    pub(crate) fn drop_for(&mut self, page: u32, shapes: Option<&BTreeSet<u32>>) -> bool {
        let hit: Vec<u32> = self
            .list
            .iter()
            .filter(|c| c.page == page && shapes.is_none_or(|s| c.shape.is_some_and(|x| s.contains(&x))))
            .map(|c| c.id)
            .collect();
        if hit.is_empty() {
            return false;
        }
        let mut gone: BTreeSet<u32> = BTreeSet::new();
        for id in hit {
            gone.extend(self.below(id));
        }
        self.list.retain(|c| !gone.contains(&c.id));
        true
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

/// a new comment on page `page` (its ID), on the shape `shape` (its ID on the page) or on the
/// page itself -> its ID
pub fn add(tx: &mut Transaction, page: u32, shape: Option<u32>, who: &Who, text: &str, now: &str) -> Result<u32, EditError> {
    with_comments(tx, |c| {
        let author = c.author_id(who);
        let id = c.next_id();
        c.list.push(Comment { id, author, page, shape, date: String::from(now), text: String::from(text), ..Default::default() });
        Ok(id)
    })
}

/// a reply to the comment `parent` -> its ID; it goes after the last comment of the thread
pub fn reply(tx: &mut Transaction, parent: u32, who: &Who, text: &str, now: &str) -> Result<u32, EditError> {
    with_comments(tx, |c| {
        let p = c.get(parent).ok_or(EditError::Invalid)?;
        let (page, shape) = (p.page, p.shape);
        let root = c.root_of(parent);
        let members: BTreeSet<u32> = c.below(root);
        let at = c.list.iter().rposition(|x| members.contains(&x.id)).map_or(c.list.len(), |i| i + 1);
        let author = c.author_id(who);
        let id = c.next_id();
        let r = Comment { id, author, page, shape, date: String::from(now), parent: Some(parent), text: String::from(text), ..Default::default() };
        c.list.insert(at, r);
        Ok(id)
    })
}

/// new text for a comment; its EditDate becomes `now`
pub fn edit(tx: &mut Transaction, id: u32, text: &str, now: &str) -> Result<(), EditError> {
    with_comments(tx, |c| {
        let x = c.list.iter_mut().find(|x| x.id == id).ok_or(EditError::Invalid)?;
        if x.text != text {
            x.text = String::from(text);
            x.edit_date = Some(String::from(now));
        }
        Ok(())
    })
}

/// a comment and its replies go
pub fn remove(tx: &mut Transaction, id: u32) -> Result<(), EditError> {
    with_comments(tx, |c| {
        if c.get(id).is_none() {
            return Err(EditError::Invalid);
        }
        let gone = c.below(id);
        c.list.retain(|x| !gone.contains(&x.id));
        Ok(())
    })
}

/// a comment marked done, or open again
pub fn set_done(tx: &mut Transaction, id: u32, done: bool) -> Result<(), EditError> {
    with_comments(tx, |c| {
        let x = c.list.iter_mut().find(|x| x.id == id).ok_or(EditError::Invalid)?;
        x.done = if done { Some(true) } else if x.done.is_some() { Some(false) } else { None };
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

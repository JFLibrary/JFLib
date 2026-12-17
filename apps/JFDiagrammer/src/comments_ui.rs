// comments_ui -- (JD20) review comments (HL-04, AB-10, UI-33, RU-05): Überprüfen › Kommentare ›
// Neuer Kommentar, the pane Kommentare (P_COMMENTS), the comment tags on the shapes, the button
// Kommentare in the register row
//
//   CommentsState               the pane's boxes (new comment, reply, edit), whether the tags show
//   new(app, ui)                COMMENT_NEW: a comment on the selected shape (the first of a
//                               selection, Visio's anchor shape) or on the page shown; the pane
//                               opens with a box for its text
//   pane(app, ui)               P_COMMENTS: the comments of the page shown, a thread per target (a
//                               shape or the page; the file knows no other tie between a comment
//                               and its replies): author, time, what they are on (a click shows
//                               it), text; Antworten, Bearbeiten, Löschen (this entry), Erledigt;
//                               one undo step each
//   tags_on(app)                Tags anzeigen: what the file says (ShowCommentTags), else the app's
//                               own switch
//   overlay(app, ui)            the tags: a speech bubble at the top right of each shape with a
//                               comment (the page's own comments at the page's top left); a click
//                               opens the pane at its thread
//   tag_tip(app, ui)            the QuickInfo over a tag: the newest comment of the shape
//   tab_row_button(app, ui)     UI-33: Kommentare at the right of the register row
//   available(app, id)          whether a comment command can run now
//
// Who writes: Datei › Optionen › Allgemein › Benutzername and Initialen; without a name the
// system's user name (not in headless runs: scripts set the option), without initials the
// name's first letters.  Times are UTC in the file (xs:dateTime without a zone, as Visio 16 writes
// them), shown as local times in the region's format.  A comments part the reader did not understand stays in the
// file as it was; its drawing shows no comments and takes no new ones (diagram_io::comments).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use alloc::collections::BTreeMap;

use diagram_core::comments::{self, Comment, Key, Who};
use diagram_core::{Document, Owner, PageRef};
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::*;
use crate::edit_canvas::key_of;
use crate::icons::JD_COMMENTS;
use crate::panes::P_COMMENTS;
use crate::{edit_doc, Diagrammer};

const ID_PANE: u32 = 0xA800;
const ID_NEW_BOX: u32 = 0xA801;
const ID_NEW_ADD: u32 = 0xA802;
const ID_NEW_CANCEL: u32 = 0xA803;
const ID_NEW: u32 = 0xA804;
const ID_ROW_BUTTON: u32 = 0xA805;
const ID_TAGS: u32 = 0xA806;
// a comment's widgets: ID_LIST + k * 16 + n
const ID_LIST: u32 = 0x7F20_0000;
const TAG_DIP: f32 = 16.0;
// the part of a tag in the canvas' QuickInfos (above the shape keys and link parts)
const TAG_PART: u64 = 0x7C00_0000_0000_0000;

/// the pane's state
pub(crate) struct CommentsState {
    /// Tags anzeigen (RU-05) for a drawing whose file does not say
    tags: bool,
    // a new comment: (page ID, shape ID) and its text
    new_for: Option<(u32, Option<u32>)>,
    new_text: String,
    // the comment answered, the reply's text
    reply_to: Option<Key>,
    reply_text: String,
    // the comment being edited, its text
    editing: Option<Key>,
    edit_text: String,
    // a box that wants the keyboard (its widget id)
    focus: u32,
    // the thread a tag asked for: (page ID, shape ID)
    highlight: Option<(u32, Option<u32>)>,
}

impl Default for CommentsState {
    fn default() -> Self {
        CommentsState { tags: true, new_for: None, new_text: String::new(), reply_to: None, reply_text: String::new(), editing: None, edit_text: String::new(), focus: 0, highlight: None }
    }
}

/// whether a comment command can run now
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    match id {
        COMMENT_NEW => app.opened.as_ref().is_some_and(|o| diagram_io::comments::editable(&o.doc)) && !crate::ask_save::read_only(app) && page_shown(app).is_some(),
        COMMENTS_PANE | COMMENT_TAGS => app.opened.is_some(),
        _ => true,
    }
}

// the page shown: its handle and ID
fn page_shown(app: &Diagrammer) -> Option<(PageRef, u32)> {
    let o = app.opened.as_ref()?;
    let p = o.tabs.get(app.page_index())?.page;
    Some((p, o.doc.page(p)?.header.id))
}

/// who writes: the options, else the system's user (window mode)
fn who(app: &Diagrammer, ui: &Ui) -> Who {
    let mut name = String::from(app.opts.get(&crate::options::USER).trim());
    if name.is_empty() && !ui.headless() {
        name = plat::env("USERNAME").or_else(|| plat::env("USER")).unwrap_or_default();
    }
    if name.is_empty() {
        name = String::from(t("Unbekannter Autor"));
    }
    let mut initials = String::from(app.opts.get(&crate::options::INITIALS).trim());
    if initials.is_empty() {
        initials = name.split_whitespace().filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).take(3).collect();
    }
    Who { name, initials }
}

// the Unix epoch in Visio's days (30 Dec 1899)
const EPOCH: f64 = 25_569.0;

/// the time as the file keeps it (xs:dateTime in UTC, without a zone)
fn now() -> String {
    let secs = plat::unix_time_ns().div_euclid(1_000_000_000);
    let (y, m, d, h, mi, s, _) = diagram_core::field::civil(secs as f64 / 86_400.0 + EPOCH);
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}")
}

/// a time of the file (UTC) as the local one in the region's format; as it is when it cannot be
/// read or names a zone of its own
fn shown_time(s: &str) -> String {
    let b = s.as_bytes();
    let num = |a: usize, n: usize| -> Option<u32> { s.get(a..a + n).and_then(|x| x.parse().ok()) };
    let plain = b.len() >= 19 && b[4] == b'-' && b[7] == b'-' && b[10] == b'T' && b[19..].iter().all(|c| matches!(c, b'.' | b'0'..=b'9' | b'Z'));
    let parts = (num(0, 4), num(5, 2), num(8, 2), num(11, 2), num(14, 2), num(17, 2));
    let (true, (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(sec))) = (plain, parts) else { return String::from(s) };
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 59 {
        return String::from(s);
    }
    let days = diagram_core::field::ole_days(y as i64, mo, d, h, mi, sec);
    let off = crate::cmds_text::zone_offset(((days - EPOCH) * 86_400.0) as i64);
    let (y, mo, d, h, mi, sec, _) = diagram_core::field::civil(days + off / 86_400.0);
    ui::i18n::fmt_date_time(&datetime::Civil::new(y as i32, mo as u8, d as u8, h as u8, mi as u8, sec as u8))
}

/// COMMENT_NEW: a comment on the selected shape or on the page
pub(crate) fn new(app: &mut Diagrammer, ui: &mut Ui) {
    // (the pane's button runs it too: not on a drawing that takes no comments)
    if !available(app, COMMENT_NEW) {
        return;
    }
    if app.text.is_some() {
        crate::edit_text::finish(app, ui);
    }
    let Some((page, pid)) = page_shown(app) else { return };
    let shape = crate::edit_canvas::selected(app).into_iter().find(|s| s.owner == Owner::Page(page));
    let sid = shape.and_then(|s| app.opened.as_ref().and_then(|o| o.doc.shape(s)).map(|x| x.id()));
    let st = &mut app.comments;
    st.new_for = Some((pid, sid));
    st.new_text.clear();
    st.reply_to = None;
    st.editing = None;
    st.focus = ID_NEW_BOX;
    app.panes.show(P_COMMENTS);
    ui.repass();
}

/// COMMENTS_PANE, the register row's button: the pane on or off
pub(crate) fn toggle_pane(app: &mut Diagrammer, ui: &mut Ui) {
    app.panes.toggle(P_COMMENTS);
    ui.repass();
}

/// Tags anzeigen: what the drawing's file says, else the app's switch
pub(crate) fn tags_on(app: &Diagrammer) -> bool {
    app.opened.as_ref().and_then(|o| o.doc.comments.show_tags).unwrap_or(app.comments.tags)
}

/// COMMENT_TAGS: the tags on or off; a drawing with comments keeps it (one undo step)
pub(crate) fn toggle_tags(app: &mut Diagrammer, ui: &mut Ui) {
    let on = !tags_on(app);
    let keep = available(app, COMMENT_NEW);
    app.comments.tags = on;
    if let Some(o) = app.opened.as_mut().filter(|o| o.doc.comments.show_tags.is_some()) {
        if keep {
            let _ = edit_doc::edit(o, t("Tags anzeigen"), true, |tx, _| comments::set_show_tags(tx, on));
            crate::viewer::sync(app);
        } else {
            // a read-only drawing: only what is shown (it is never written)
            o.doc.comments.show_tags = Some(on);
        }
    }
    ui.repass();
}

// what a comment is on, as a label: the shape's text or name, else the page's name
fn target_label(doc: &Document, page: u32, shape: Option<u32>) -> String {
    let Some(p) = doc.page_by_id(page) else { return String::new() };
    match shape.and_then(|id| doc.shape_by_id(Owner::Page(p), id)) {
        Some(s) => crate::edit_canvas::shape_label(doc, s),
        None if shape.is_some() => String::from(t("Gelöschtes Shape")),
        None => {
            let k = doc.pages().position(|x| x == p).unwrap_or(0);
            tf("Seite „{}“", &[&crate::pages::page_name(doc, p, k)])
        }
    }
}

// an action of the pane
enum Act {
    Add,
    Cancel,
    Show(Key),
    Reply(Key),
    ReplySend(Key),
    Edit(Key),
    EditSave(Key),
    Delete(Key),
    Done(Key, bool),
    CloseBox,
}

/// the pane Kommentare
pub(crate) fn pane(app: &mut Diagrammer, ui: &mut Ui) {
    let mut act: Option<Act> = None;
    ui.next_size(-1, -1);
    ui.scroll_begin(ID_PANE, SC_V | BOX_V | pad(10));
    // the commands on top: Neuer Kommentar, Tags anzeigen
    ui.box_begin(0, BOX_V | BOX_XSTART, 4);
    ui.next_icon(JD_COMMENTS);
    if ui.button(ID_NEW, t("Neuer Kommentar")) & EV_ACT != 0 {
        ui.cmd_run(COMMENT_NEW, 0);
    }
    let mut tags = tags_on(app) as i32;
    if ui.checkbox(ID_TAGS, t("Tags anzeigen"), &mut tags) & EV_ACT != 0 {
        ui.cmd_run(COMMENT_TAGS, 0);
    }
    ui.box_end();
    ui.spacer(6);
    let shown = page_shown(app);
    let editable = app.opened.as_ref().is_some_and(|o| diagram_io::comments::editable(&o.doc)) && !crate::ask_save::read_only(app);
    // the box of a new comment
    if let (Some((pid, sid)), Some(o)) = (app.comments.new_for, app.opened.as_ref()) {
        let st = &mut app.comments;
        ui.next_size(-1, 0);
        ui.text(TS_CAPTION | TX_WRAP, &tf("Neuer Kommentar zu {}", &[&target_label(&o.doc, pid, sid)]));
        ui.next_size(-1, 72);
        ui.textbox(ID_NEW_BOX, Some(t("Kommentar eingeben")), &mut st.new_text, TB_MULTI | TB_WRAP | TB_SPELL | 8192);
        if st.focus == ID_NEW_BOX {
            ui.focus(ID_NEW_BOX);
            st.focus = 0;
        }
        ui.box_begin(0, BOX_H, 8);
        ui.next_flags(ST_ACCENT);
        if ui.button(ID_NEW_ADD, t("Hinzufügen")) & EV_ACT != 0 {
            act = Some(Act::Add);
        }
        if ui.button(ID_NEW_CANCEL, t("Abbrechen")) & EV_ACT != 0 {
            act = Some(Act::Cancel);
        }
        ui.box_end();
        ui.spacer(6);
        ui.separator();
    }
    // the threads of the page shown
    let list: Vec<(Comment, usize)> = match (app.opened.as_ref(), shown) {
        (Some(o), Some((_, pid))) => threads(&o.doc.comments, pid),
        _ => Vec::new(),
    };
    // (DF-11) the annotations of Visio 2003-2010 on this page, read only
    let notes: Vec<comments::Note> = match (app.opened.as_ref(), shown) {
        (Some(o), Some((_, pid))) => comments::annotations(&o.doc).into_iter().filter(|n| n.page == pid).collect(),
        _ => Vec::new(),
    };
    if list.is_empty() && notes.is_empty() && app.comments.new_for.is_none() {
        let hint = if editable { t("Wählen Sie ein Shape aus, und klicken Sie auf Neuer Kommentar.") } else { t("Diese Zeichnung kann keine Kommentare aufnehmen.") };
        ui.empty_state(JD_COMMENTS, t("Keine Kommentare auf dieser Seite"), hint);
    }
    if let Some(o) = app.opened.as_ref() {
        let doc = &o.doc;
        let st = &mut app.comments;
        for (k, (c, depth)) in list.iter().enumerate() {
            let id = ID_LIST + k as u32 * 16;
            let hl = st.highlight == Some((c.page, c.shape)) && *depth == 0;
            let flags = BOX_V | if hl { pad(6) | BOX_CARD } else { 0 };
            ui.next_size(-1, 0);
            ui.box_begin(id, flags, 2);
            // a reply: indented
            if *depth > 0 {
                ui.next_size(-1, 0);
                ui.box_begin(0, BOX_H, 0);
                ui.spacer(16);
                ui.next_size(-1, 0);
                ui.box_begin(0, BOX_V, 2);
            }
            let author = doc.comments.author(c.author).map_or_else(|| String::from(t("Unbekannter Autor")), |a| a.name.clone());
            ui.box_begin(0, BOX_H, 8);
            ui.text(TS_BODY_STRONG, &author);
            ui.text(TS_CAPTION | TX_SECONDARY, &shown_time(&c.date));
            ui.box_end();
            if *depth == 0 {
                if ui.link(id + 1, &target_label(doc, c.page, c.shape), TS_CAPTION) & EV_ACT != 0 {
                    act = Some(Act::Show(c.key()));
                }
            }
            if st.editing == Some(c.key()) {
                ui.next_size(-1, 60);
                ui.textbox(id + 2, None, &mut st.edit_text, TB_MULTI | TB_WRAP | TB_SPELL | 8192);
                if st.focus == id + 2 {
                    ui.focus(id + 2);
                    st.focus = 0;
                }
                ui.box_begin(0, BOX_H, 8);
                ui.next_flags(ST_ACCENT);
                if ui.button(id + 3, t("Speichern")) & EV_ACT != 0 {
                    act = Some(Act::EditSave(c.key()));
                }
                if ui.button(id + 4, t("Abbrechen")) & EV_ACT != 0 {
                    act = Some(Act::CloseBox);
                }
                ui.box_end();
            } else {
                let done = c.done == Some(true);
                ui.next_size(-1, 0);
                ui.text(TS_BODY | TX_WRAP | if done { TX_SECONDARY } else { 0 }, &c.text);
                if done {
                    ui.text(TS_CAPTION | TX_SECONDARY, t("Erledigt"));
                }
            }
            if editable && st.editing != Some(c.key()) {
                ui.next_size(-1, 0);
                ui.box_begin(0, BOX_H | BOX_WRAP, 12);
                let buttons: [(&str, Act); 4] = [
                    ("Antworten", Act::Reply(c.key())),
                    ("Bearbeiten", Act::Edit(c.key())),
                    ("Löschen", Act::Delete(c.key())),
                    // (the file marks every entry on its own)
                    (if c.done == Some(true) { "Wieder öffnen" } else { "Erledigt" }, Act::Done(c.key(), c.done != Some(true))),
                ];
                for (j, (label, a)) in buttons.into_iter().enumerate() {
                    if ui.link(id + 5 + j as u32, t(label), TS_CAPTION) & EV_ACT != 0 {
                        act = Some(a);
                    }
                }
                ui.box_end();
            }
            if st.reply_to == Some(c.key()) {
                ui.next_size(-1, 52);
                ui.textbox(id + 10, Some(t("Antworten")), &mut st.reply_text, TB_MULTI | TB_WRAP | TB_SPELL | 8192);
                if st.focus == id + 10 {
                    ui.focus(id + 10);
                    st.focus = 0;
                }
                ui.box_begin(0, BOX_H, 8);
                ui.next_flags(ST_ACCENT);
                if ui.button(id + 11, t("Antworten|Senden")) & EV_ACT != 0 {
                    act = Some(Act::ReplySend(c.key()));
                }
                if ui.button(id + 12, t("Abbrechen")) & EV_ACT != 0 {
                    act = Some(Act::CloseBox);
                }
                ui.box_end();
            }
            if *depth > 0 {
                ui.box_end();
                ui.box_end();
            }
            ui.box_end();
            // the end of a thread: a line
            if list.get(k + 1).is_none_or(|n| n.1 == 0) {
                ui.spacer(4);
                ui.separator();
            }
        }
    }
    if !notes.is_empty() {
        ui.spacer(8);
        ui.text(TS_BODY_STRONG, t("Anmerkungen aus älteren Visio-Versionen"));
        ui.next_size(-1, 0);
        ui.text(TS_CAPTION | TX_WRAP | TX_SECONDARY, t("Sie bleiben in der Zeichnung, wie sie sind, und lassen sich hier nicht ändern."));
        for n in &notes {
            ui.spacer(4);
            ui.box_begin(0, BOX_H, 8);
            let who = if n.reviewer.is_empty() { String::from(t("Unbekannter Autor")) } else { n.reviewer.clone() };
            ui.text(TS_BODY_STRONG, &who);
            if let Some(d) = n.date {
                let (y, mo, da, h, mi, sec, _) = diagram_core::field::civil(d);
                let c = datetime::Civil::new(y as i32, mo as u8, da as u8, h as u8, mi as u8, sec as u8);
                ui.text(TS_CAPTION | TX_SECONDARY, &ui::i18n::fmt_date_time(&c));
            }
            ui.box_end();
            ui.next_size(-1, 0);
            ui.text(TS_BODY | TX_WRAP, &n.text);
        }
    }
    ui.scroll_end();
    if let Some(a) = act {
        run(app, ui, a);
    }
}

// the comments of a page as threads, one per target: the first comment, then its replies (depth 1)
fn threads(c: &comments::Comments, page: u32) -> Vec<(Comment, usize)> {
    let mut of: BTreeMap<Option<u32>, Vec<&Comment>> = BTreeMap::new();
    for x in c.of_page(page) {
        of.entry(x.shape).or_default().push(x);
    }
    let mut all: Vec<Vec<&Comment>> = of.into_values().collect();
    for v in &mut all {
        v.sort_by_key(|x| x.id);
    }
    all.sort_by_key(|v| v[0].id);
    all.into_iter().flat_map(|v| v.into_iter().enumerate().map(|(k, x)| (x.clone(), k.min(1)))).collect()
}

fn run(app: &mut Diagrammer, ui: &mut Ui, a: Act) {
    let w = who(app, ui);
    let now = now();
    let shown = page_shown(app).map_or(0, |x| x.1);
    let st = &mut app.comments;
    let Some(o) = app.opened.as_mut() else { return };
    match a {
        Act::Add => {
            let Some((pid, sid)) = st.new_for else { return };
            let text = st.new_text.trim_end().replace("\r\n", "\n");
            if text.trim().is_empty() {
                return;
            }
            if edit_doc::edit(o, t("Neuer Kommentar"), true, |tx, _| comments::add(tx, pid, sid, &w, &text, &now)).is_ok() {
                st.highlight = Some((pid, sid));
            }
            st.new_for = None;
            st.new_text.clear();
        }
        Act::Cancel => {
            st.new_for = None;
            st.new_text.clear();
        }
        Act::Show(id) => {
            st.highlight = o.doc.comments.get(id).map(|c| (c.page, c.shape));
            show(app, ui, id);
            return;
        }
        Act::Reply(id) => {
            st.reply_to = Some(id);
            st.reply_text.clear();
            st.editing = None;
            st.focus = list_box(&o.doc, shown, id, 10);
        }
        Act::ReplySend(id) => {
            let text = st.reply_text.trim_end().replace("\r\n", "\n");
            if let Some(sid) = o.doc.comments.get(id).map(|c| c.shape).filter(|_| !text.trim().is_empty()) {
                let _ = edit_doc::edit(o, t("Antworten"), true, |tx, _| comments::add(tx, id.0, sid, &w, &text, &now));
            }
            st.reply_to = None;
            st.reply_text.clear();
        }
        Act::Edit(id) => {
            st.editing = Some(id);
            st.edit_text = o.doc.comments.get(id).map(|c| c.text.clone()).unwrap_or_default();
            st.reply_to = None;
            st.focus = list_box(&o.doc, shown, id, 2);
        }
        Act::EditSave(id) => {
            let text = st.edit_text.trim_end().replace("\r\n", "\n");
            let _ = edit_doc::edit(o, t("Kommentar bearbeiten"), true, |tx, _| comments::edit(tx, id, &text, &now));
            st.editing = None;
        }
        Act::Delete(id) => {
            let _ = edit_doc::edit(o, t("Kommentar löschen"), true, |tx, _| comments::remove(tx, id));
            if st.reply_to.is_some_and(|r| o.doc.comments.get(r).is_none()) {
                st.reply_to = None;
            }
        }
        Act::Done(id, done) => {
            let _ = edit_doc::edit(o, if done { t("Als erledigt markieren") } else { t("Wieder öffnen") }, true, |tx, _| comments::set_done(tx, id, done));
        }
        Act::CloseBox => {
            st.reply_to = None;
            st.editing = None;
        }
    }
    crate::viewer::sync(app);
    ui.repass();
}

// the widget id `n` of comment `key`'s widgets (its place in the list of the page shown): 2 its
// edit box, 10 its reply box
fn list_box(doc: &Document, page: u32, key: Key, n: u32) -> u32 {
    let k = threads(&doc.comments, page).iter().position(|(c, _)| c.key() == key).unwrap_or(0);
    ID_LIST + k as u32 * 16 + n
}

// a comment's shape selected and in view (its page shown), or its page
fn show(app: &mut Diagrammer, ui: &mut Ui, id: Key) {
    let Some(o) = app.opened.as_ref() else { return };
    let Some(c) = o.doc.comments.get(id) else { return };
    let Some(p) = o.doc.page_by_id(c.page) else { return };
    let Some(k) = o.tabs.iter().position(|tb| tb.page == p) else { return };
    let s = c.shape.and_then(|sid| o.doc.shape_by_id(Owner::Page(p), sid));
    crate::cmds_text::show_shape(app, ui, k, s);
}

// the tags of the page shown: (the target: page ID, shape ID; the tag's screen rectangle; its
// QuickInfo: the newest comment)
fn tags(app: &Diagrammer) -> Vec<((u32, Option<u32>), [f32; 4], String)> {
    let mut out = Vec::new();
    if !tags_on(app) {
        return out;
    }
    let (Some(o), Some(page)) = (app.opened.as_ref(), app.model.page) else { return out };
    let doc = &o.doc;
    let Some(pid) = doc.page(page).map(|p| p.header.id) else { return out };
    if doc.comments.list.is_empty() {
        return out;
    }
    let vp = app.canvas.vp;
    let size = TAG_DIP * ui_scale(app);
    // the newest comment of each target and how many it has
    let mut of: BTreeMap<Option<u32>, (&Comment, usize)> = BTreeMap::new();
    for c in doc.comments.of_page(pid) {
        let e = of.entry(c.shape).or_insert((c, 0));
        e.1 += 1;
        if c.id > e.0.id {
            e.0 = c;
        }
    }
    let boxes: BTreeMap<u64, [f32; 4]> = app.model.shapes.iter().map(|x| (x.key, x.bbox)).collect();
    for (sid, (c, n)) in of {
        let at = match sid {
            // the page's own comments: at its top left corner
            None => {
                let p = vp.to_screen([0.0, 0.0]);
                [p[0] + 4.0, p[1] + 4.0]
            }
            Some(id) => {
                let Some(b) = doc.shape_by_id(Owner::Page(page), id).and_then(|s| boxes.get(&key_of(s))) else { continue };
                let p = vp.to_screen([b[2], b[1]]);
                [p[0] + 2.0, p[1] - size - 2.0]
            }
        };
        let who = doc.comments.author(c.author).map_or("", |a| a.name.as_str());
        let more = if n > 1 { format!("\n{}", tf("{} Kommentare", &[&format!("{n}")])) } else { String::new() };
        out.push(((pid, sid), [at[0], at[1], size, size], format!("{who}: {}{more}", c.text)));
    }
    out
}

// device pixels per DIP on the canvas' screen
fn ui_scale(app: &Diagrammer) -> f32 {
    (app.canvas.vp.dpi.max(1) as f32 / 96.0).max(0.5)
}

fn inside(r: &[f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
}

/// (edit_canvas.rs, with the other QuickInfos of the canvas) the tag under the pointer
pub(crate) fn tag_tip(app: &Diagrammer, ui: &Ui) -> Option<(u64, String)> {
    let (mx, my) = ui.mouse();
    let (x, y) = (mx as f32 + 0.5, my as f32 + 0.5);
    tags(app).into_iter().find(|(_, r, _)| inside(r, x, y)).map(|(id, _, tip)| (TAG_PART | id.1.map_or(0, |s| s as u64 + 1), tip))
}

/// the tags on the canvas; a click on one opens the pane at its thread
pub(crate) fn overlay(app: &mut Diagrammer, ui: &mut Ui) {
    let list = tags(app);
    if list.is_empty() {
        return;
    }
    let r = app.canvas.vp.rect;
    ui.clip_push(r[0], r[1], r[2], r[3]);
    let accent = ui.color(T_ACCENT) | 0xFF00_0000;
    let line = ui.dp(1).max(1);
    for (_, t, _) in &list {
        let (x, y, s) = (t[0] as i32, t[1] as i32, (t[2] + 0.5) as i32);
        // a white square with a frame in the accent colour, the bubble in it
        ui.draw_color(0xFFFF_FFFF);
        ui.draw_rect(x - line, y - line, s + 2 * line, s + 2 * line);
        ui.draw_color(accent);
        ui.draw_frame(x - line, y - line, s + 2 * line, s + 2 * line, 0, line);
        ui.draw_icon(JD_COMMENTS, x, y, s << 8);
    }
    ui.clip_pop();
    let (mx, my) = ui.mouse();
    let (x, y) = (mx as f32 + 0.5, my as f32 + 0.5);
    let over = list.iter().find(|(_, t, _)| inside(t, x, y)).map(|l| l.0);
    if let Some(id) = over {
        if ui.pressed() & (1 << BTN_LEFT) != 0 {
            app.comments.highlight = Some(id);
            app.panes.show(P_COMMENTS);
            ui.repass();
        }
    }
}

/// UI-33: Kommentare at the right of the register row
pub(crate) fn tab_row_button(app: &mut Diagrammer, ui: &mut Ui) {
    if app.opened.is_none() {
        return;
    }
    ui.next_icon(JD_COMMENTS);
    ui.next_flags(ST_SUBTLE);
    // lower than the register row (30 DIP), centred in it: its hover box stays clear of the
    // row's divider, as Visio's button does
    ui.next_size(0, 24);
    if ui.button(ID_ROW_BUTTON, t("Kommentare")) & EV_ACT != 0 {
        ui.cmd_run(COMMENTS_PANE, 0);
    }
    ui.tooltip(t("Kommentarbereich ein- oder ausblenden"));
    ui.spacer(4);
}

// comments_ui -- (JD20) review comments (HL-04, AB-10, UI-33, RU-05): Überprüfen › Kommentare ›
// Neuer Kommentar, the pane Kommentare (P_COMMENTS), the comment tags on the shapes, the button
// Kommentare in the register row
//
//   CommentsState               the pane's boxes (new comment, reply, edit), whether the tags show
//   new(app, ui)                COMMENT_NEW: a comment on the selected shape (the first of a
//                               selection, Visio's anchor shape) or on the page shown; the pane
//                               opens with a box for its text
//   pane(app, ui)               P_COMMENTS: the comments of the page shown, threads with their
//                               replies: author, time, what they are on (a click shows it),
//                               text; Antworten, Bearbeiten, Löschen, Erledigt; one undo step each
//   overlay(app, ui)            the tags: a speech bubble at the top right of each shape with a
//                               comment (the page's own comments at the page's top left); a click
//                               opens the pane at its thread
//   tag_tip(app, ui)            the QuickInfo over a tag: the newest comment of the shape
//   tab_row_button(app, ui)     UI-33: Kommentare at the right of the register row
//   available(app, id)          whether a comment command can run now
//
// Who writes: Datei › Optionen › Allgemein › Benutzername and Initialen; without a name the
// system's user name (not in headless runs: scripts set the option), without initials the
// name's first letters.  Times are local, as the file keeps them (xs:dateTime without a zone),
// shown in the region's format.  A comments part the reader did not understand stays in the
// file as it was; its drawing shows no comments and takes no new ones (diagram_io::comments).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::comments::{self, Comment, Who};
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
const ID_LIST: u32 = 0xA900;
const TAG_DIP: f32 = 16.0;
// the part of a tag in the canvas' QuickInfos (above the shape keys and link parts)
const TAG_PART: u64 = 0x7C00_0000_0000_0000;

/// the pane's state
pub(crate) struct CommentsState {
    /// Tags anzeigen (RU-05)
    pub tags: bool,
    // a new comment: (page ID, shape ID) and its text
    new_for: Option<(u32, Option<u32>)>,
    new_text: String,
    // the comment answered, the reply's text
    reply_to: Option<u32>,
    reply_text: String,
    // the comment being edited, its text
    editing: Option<u32>,
    edit_text: String,
    // a box that wants the keyboard (its widget id)
    focus: u32,
    // the thread a tag asked for
    highlight: Option<u32>,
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

/// the time as the file keeps it (local, xs:dateTime)
fn now() -> String {
    crate::data_cmds::now_text()
}

/// a time of the file in the region's format (as it is when it cannot be read)
fn shown_time(s: &str) -> String {
    let b = s.as_bytes();
    let num = |a: usize, n: usize| -> Option<i64> { s.get(a..a + n).and_then(|x| x.parse().ok()) };
    if b.len() < 16 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return String::from(s);
    }
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi)) = (num(0, 4), num(5, 2), num(8, 2), num(11, 2), num(14, 2)) else { return String::from(s) };
    let c = datetime::Civil::new(y as i32, mo as u8, d as u8, h as u8, mi as u8, num(17, 2).unwrap_or(0) as u8);
    ui::i18n::fmt_date_time(&c)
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

/// COMMENT_TAGS: the tags on or off
pub(crate) fn toggle_tags(app: &mut Diagrammer, ui: &mut Ui) {
    app.comments.tags = !app.comments.tags;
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
    Show(u32),
    Reply(u32),
    ReplySend(u32),
    Edit(u32),
    EditSave(u32),
    Delete(u32),
    Done(u32, bool),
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
    let mut tags = app.comments.tags as i32;
    if ui.checkbox(ID_TAGS, t("Tags anzeigen"), &mut tags) & EV_ACT != 0 {
        app.comments.tags = tags != 0;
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
            let hl = st.highlight.is_some_and(|h| doc.comments.root_of(c.id) == h) && *depth == 0;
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
                    act = Some(Act::Show(c.id));
                }
            }
            if st.editing == Some(c.id) {
                ui.next_size(-1, 60);
                ui.textbox(id + 2, None, &mut st.edit_text, TB_MULTI | TB_WRAP | TB_SPELL | 8192);
                if st.focus == id + 2 {
                    ui.focus(id + 2);
                    st.focus = 0;
                }
                ui.box_begin(0, BOX_H, 8);
                ui.next_flags(ST_ACCENT);
                if ui.button(id + 3, t("Speichern")) & EV_ACT != 0 {
                    act = Some(Act::EditSave(c.id));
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
            if editable && st.editing != Some(c.id) {
                ui.next_size(-1, 0);
                ui.box_begin(0, BOX_H | BOX_WRAP, 12);
                let buttons: [(&str, Act); 4] = [
                    ("Antworten", Act::Reply(c.id)),
                    ("Bearbeiten", Act::Edit(c.id)),
                    ("Löschen", Act::Delete(c.id)),
                    (if c.done == Some(true) { "Wieder öffnen" } else { "Erledigt" }, Act::Done(c.id, c.done != Some(true))),
                ];
                for (j, (label, a)) in buttons.into_iter().enumerate() {
                    // replies are not marked done on their own
                    if *depth > 0 && j == 3 {
                        continue;
                    }
                    if ui.link(id + 5 + j as u32, t(label), TS_CAPTION) & EV_ACT != 0 {
                        act = Some(a);
                    }
                }
                ui.box_end();
            }
            if st.reply_to == Some(c.id) {
                ui.next_size(-1, 52);
                ui.textbox(id + 10, Some(t("Antworten")), &mut st.reply_text, TB_MULTI | TB_WRAP | TB_SPELL | 8192);
                if st.focus == id + 10 {
                    ui.focus(id + 10);
                    st.focus = 0;
                }
                ui.box_begin(0, BOX_H, 8);
                ui.next_flags(ST_ACCENT);
                if ui.button(id + 11, t("Antworten|Senden")) & EV_ACT != 0 {
                    act = Some(Act::ReplySend(c.id));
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

// the comments of a page as threads: each first comment, then its replies (depth 1)
fn threads(c: &comments::Comments, page: u32) -> Vec<(Comment, usize)> {
    let mut out = Vec::new();
    for r in c.roots().filter(|r| r.page == page) {
        for x in c.thread(r.id) {
            out.push((x.clone(), if x.id == r.id { 0 } else { 1 }));
        }
    }
    out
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
            if let Ok(id) = edit_doc::edit(o, t("Neuer Kommentar"), true, |tx, _| comments::add(tx, pid, sid, &w, &text, &now)) {
                st.highlight = Some(id);
            }
            st.new_for = None;
            st.new_text.clear();
        }
        Act::Cancel => {
            st.new_for = None;
            st.new_text.clear();
        }
        Act::Show(id) => {
            st.highlight = Some(o.doc.comments.root_of(id));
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
            if !text.trim().is_empty() {
                let _ = edit_doc::edit(o, t("Antworten"), true, |tx, _| comments::reply(tx, id, &w, &text, &now));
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

// the widget id `n` of comment `id`'s widgets (its place in the list of the page shown): 2 its
// edit box, 10 its reply box
fn list_box(doc: &Document, page: u32, id: u32, n: u32) -> u32 {
    let k = threads(&doc.comments, page).iter().position(|(c, _)| c.id == id).unwrap_or(0);
    ID_LIST + k as u32 * 16 + n
}

// a comment's shape selected and in view (its page shown), or its page
fn show(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    let Some(o) = app.opened.as_ref() else { return };
    let Some(c) = o.doc.comments.get(id) else { return };
    let Some(p) = o.doc.page_by_id(c.page) else { return };
    let Some(k) = o.tabs.iter().position(|tb| tb.page == p) else { return };
    let s = c.shape.and_then(|sid| o.doc.shape_by_id(Owner::Page(p), sid));
    crate::cmds_text::show_shape(app, ui, k, s);
}

// the tags of the page shown: (comment to show, the tag's screen rectangle, its QuickInfo)
fn tags(app: &Diagrammer) -> Vec<(u32, [f32; 4], String)> {
    let mut out = Vec::new();
    if !app.comments.tags {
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
    let tip = |c: &Comment| -> String {
        let who = doc.comments.author(c.author).map_or("", |a| a.name.as_str());
        let n = doc.comments.list.iter().filter(|x| x.page == c.page && x.shape == c.shape).count();
        let more = if n > 1 { format!("\n{}", tf("{} Kommentare", &[&format!("{n}")])) } else { String::new() };
        format!("{who}: {}{more}", c.text)
    };
    // the page's own comments: at its top left corner
    if let Some(c) = doc.comments.of_page(pid).filter(|c| c.shape.is_none()).last() {
        let at = vp.to_screen([0.0, 0.0]);
        out.push((doc.comments.root_of(c.id), [at[0] + 4.0, at[1] + 4.0, size, size], tip(c)));
    }
    for sid in doc.comments.tagged(pid) {
        let Some(s) = doc.shape_by_id(Owner::Page(page), sid) else { continue };
        let key = key_of(s);
        let Some(se) = app.model.shapes.iter().find(|x| x.key == key) else { continue };
        let tr = vp.to_screen([se.bbox[2], se.bbox[1]]);
        let Some(last) = doc.comments.of_shape(pid, sid).last() else { continue };
        out.push((doc.comments.root_of(last.id), [tr[0] + 2.0, tr[1] - size - 2.0, size, size], tip(last)));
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
    tags(app).into_iter().find(|(_, r, _)| inside(r, x, y)).map(|(id, _, tip)| (TAG_PART | id as u64, tip))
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
    if ui.button(ID_ROW_BUTTON, t("Kommentare")) & EV_ACT != 0 {
        ui.cmd_run(COMMENTS_PANE, 0);
    }
    ui.tooltip(t("Kommentarbereich ein- oder ausblenden"));
}

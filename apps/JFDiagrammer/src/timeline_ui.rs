// timeline_ui -- (JD33) timelines in the app (SH-266; RK-06 and AS-08 in part; UI-36): the register
// Zeitachse, its dialogs, markers set onto a timeline when dropped or moved, the ticks laid out
// anew when the dates change -- on diagram_core::timeline
//
//   TlState                  the dialogs' fields
//   has_register(app)        the page shown has a timeline, or the drawing's template brought the
//                            register (User.JFD_Registers "timeline")
//   owns / available / run   the commands TL_* (commands.rs): Zeitachse konfigurieren, Meilenstein
//                            einfügen, Intervall einfügen, Zeitachse erweitern, Synchronisieren,
//                            Datum und Beschreibung (a marker's dialog)
//   dropped(tx, eng, owner, shape, today) / dropped_many   the last hook of a drop: a timeline
//                            gets this month to six months on and its ticks, then the dialog
//                            Zeitachse konfigurieren opens (as in Visio); a marker dropped onto a
//                            timeline is set onto it with the date of its place
//   moved(tx, eng, owner, shapes, done)   a marker released: onto the timeline near it with the
//                            date of its new place, or loose; a timeline moved: its markers follow
//   data_changed(tx, eng, sheets)   (pane_data.rs) shape data of a timeline changed: its ticks anew
//   dialogs(app, ui)         every pass: the menu entries' states, the dialogs
//
// The target of a command is the selected timeline, else the timeline of the selected marker,
// else the page's first timeline (timeline::target).  Dates are typed as "3.12.2026" (in English
// "12/3/2026"), ISO "2026-12-03" also works, with " 14:30" for a time (timeline::parse_date).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::timeline::{self, Config, Kind, Scale};
use diagram_core::{instance, Document, EditError, MasterRef, Owner, ShapeRef, SheetRef, Transaction};
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::*;
use crate::edit_canvas::{self, key_of};
use crate::stencils::{Origin, Stencils, BUILTIN};
use crate::{edit_doc, Diagrammer};

const ID_CFG: u32 = 0x7EE0_0000;
const ID_MARK: u32 = 0x7EE1_0000;
const ID_EXPAND: u32 = 0x7EE2_0000;
const ID_SYNC: u32 = 0x7EE3_0000;

/// the date pictures the dialogs offer (shown as an example date)
pub(crate) const MASKS: [&str; 11] =
    ["{{d.M.yyyy}}", "{{dd.MM.yyyy}}", "{{d. MMMM yyyy}}", "{{d.M.}}", "{{M/d/yyyy}}", "{{d/M/yyyy}}", "{{yyyy-MM-dd}}", "{{MMM yyyy}}", "{{MMMM yyyy}}", "{{yyyy}}", "{{HH:mm}}"];

// i18n
const SCALES: [&str; 8] = ["Sekunden", "Minuten", "Stunden", "Tage", "Wochen", "Monate", "Quartale", "Jahre"];

/// the dialogs' state
#[derive(Default)]
pub(crate) struct TlState {
    // Zeitachse konfigurieren
    cfg: Shared<i32>,
    cfg_tl: Option<ShapeRef>,
    begin: String,
    end: String,
    scale: i32,
    be_mask: i32,
    tick_mask: i32,
    show_be: i32,
    show_ticks: i32,
    show_dates: i32,
    monday: i32,
    cfg_err: String,
    // Datum und Beschreibung (a marker)
    mark: Shared<i32>,
    mark_m: Option<ShapeRef>,
    mark_iv: bool,
    desc: String,
    m_begin: String,
    m_end: String,
    m_mask: i32,
    mark_err: String,
    // Zeitachse erweitern
    expand: Shared<i32>,
    ex_tl: Option<ShapeRef>,
    ex_begin: String,
    ex_end: String,
    ex_err: String,
    // Synchronisieren
    sync: Shared<i32>,
    sync_m: Option<ShapeRef>,
    sync_list: Vec<ShapeRef>,
    sync_pick: i32,
    /// a timeline dropped this pass: its dialog opens next
    after_drop: Option<ShapeRef>,
    /// a shape to select next pass
    select: Option<ShapeRef>,
}

/// the built-in stencil "timeline"
pub(crate) fn builtin(st: &Stencils) -> Option<&Document> {
    st.loaded.iter().find(|l| matches!(l.origin, Origin::Builtin(k) if BUILTIN.get(k).is_some_and(|b| b.file == "timeline"))).map(|l| &l.doc)
}

fn page_doc(app: &Diagrammer) -> Option<(&Document, Owner)> {
    let page = app.model.page?;
    Some((&app.opened.as_ref()?.doc, Owner::Page(page)))
}

/// whether the register Zeitachse shows
pub(crate) fn has_register(app: &Diagrammer) -> bool {
    page_doc(app).is_some_and(|(doc, owner)| doc.top_shapes(owner).any(|s| timeline::is_timeline(doc, s))) || crate::templates::has_register(app, "timeline")
}

/// whether `id` is one of the register's commands
pub(crate) fn owns(id: u32) -> bool {
    (TL_CONFIGURE..=TL_MARKER).contains(&id)
}

// the selected marker (one that has dates of its own to set)
fn selected_marker(app: &Diagrammer) -> Option<ShapeRef> {
    let (doc, _) = page_doc(app)?;
    edit_canvas::selected(app).into_iter().find(|&s| timeline::kind(doc, s).is_some_and(|k| k.is_marker()))
}

fn target(app: &Diagrammer) -> Option<ShapeRef> {
    let (doc, owner) = page_doc(app)?;
    timeline::target(doc, owner, &edit_canvas::selected(app))
}

/// when a command can run
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    if !owns(id) {
        return true;
    }
    let Some((doc, _)) = page_doc(app) else { return false };
    match id {
        TL_CONFIGURE | TL_MILESTONE | TL_INTERVAL | TL_EXPAND => target(app).is_some(),
        TL_MARKER => selected_marker(app).is_some_and(|m| matches!(timeline::kind(doc, m), Some(Kind::Milestone | Kind::Interval | Kind::SyncMilestone | Kind::SyncInterval))),
        TL_SYNC => selected_marker(app).is_some_and(|m| !timeline::sync_sources(doc, m).is_empty()),
        _ => false,
    }
}

/// every pass after commands::states: the shape menu's timeline entries only for timelines and
/// their markers
pub(crate) fn menu_states(app: &Diagrammer, ui: &mut Ui) {
    let sel = edit_canvas::selected(app);
    let any = page_doc(app).is_some_and(|(doc, _)| sel.iter().any(|&s| timeline::kind(doc, s).is_some()));
    let marker = selected_marker(app).is_some();
    for (id, show) in [(TL_CONFIGURE, any), (TL_EXPAND, any), (TL_MARKER, marker), (TL_SYNC, marker)] {
        if !show {
            ui.cmd_state(id, CF_DISABLED | CF_HIDDEN);
        }
    }
}

// ---------------------------------------------------------------- dates as text

fn date_mask() -> &'static str {
    if crate::stencils::lang() == 1 { "{{M/d/yyyy}}" } else { "{{d.M.yyyy}}" }
}

fn date_text(doc: &Document, x: f64, with_time: bool) -> String {
    let p = if with_time { if crate::stencils::lang() == 1 { "{{M/d/yyyy HH:mm}}" } else { "{{d.M.yyyy HH:mm}}" } } else { date_mask() };
    timeline::format_date(doc, x, p)
}

fn mask_index(m: &str) -> i32 {
    MASKS.iter().position(|&x| x == m).map_or(0, |i| i as i32)
}

fn mask_names(doc: &Document) -> Vec<String> {
    // the example: 3 December 2026, 14:30
    let x = diagram_core::field::ole_days(2026, 12, 3, 14, 30, 0);
    MASKS.iter().map(|m| timeline::format_date(doc, x, m)).collect()
}

// ---------------------------------------------------------------- commands

/// run a command of the register
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    match id {
        TL_CONFIGURE => {
            if let Some(tl) = target(app) {
                open_config(app, tl);
            }
        }
        TL_MILESTONE | TL_INTERVAL => insert(app, ui, id == TL_INTERVAL),
        TL_EXPAND => {
            let Some(tl) = target(app) else { return };
            let Some((doc, _)) = page_doc(app) else { return };
            let Some((b, e)) = timeline::span(doc, tl) else { return };
            let third = (e - b) / 3.0;
            let (eb, ee) = (timeline::round_date(b + third, Scale::Days), timeline::round_date(b + third * 2.0, Scale::Days));
            let (tb, te) = (date_text(doc, eb, false), date_text(doc, ee, false));
            let s = &mut app.tl;
            s.ex_tl = Some(tl);
            s.ex_begin = tb;
            s.ex_end = te;
            s.ex_err.clear();
            s.expand.set(1);
        }
        TL_SYNC => {
            let Some(m) = selected_marker(app) else { return };
            let Some((doc, _)) = page_doc(app) else { return };
            let list = timeline::sync_sources(doc, m);
            let now = timeline::source_of(doc, m);
            let s = &mut app.tl;
            s.sync_pick = now.and_then(|n| list.iter().position(|&x| x == n)).map_or(0, |i| i as i32);
            s.sync_list = list;
            s.sync_m = Some(m);
            s.sync.set(1);
        }
        TL_MARKER => {
            if let Some(m) = selected_marker(app) {
                open_marker(app, m);
            }
        }
        _ => {}
    }
    ui.repass();
}

fn open_config(app: &mut Diagrammer, tl: ShapeRef) {
    let Some((doc, _)) = page_doc(app) else { return };
    let Some(c) = timeline::config(doc, tl) else { return };
    let with_time = c.scale < Scale::Days;
    let (b, e) = (date_text(doc, c.begin, with_time), date_text(doc, c.end, with_time));
    let s = &mut app.tl;
    s.cfg_tl = Some(tl);
    s.begin = b;
    s.end = e;
    s.scale = c.scale.code() as i32;
    s.be_mask = mask_index(&c.be_mask);
    s.tick_mask = mask_index(&c.tick_mask);
    s.show_be = i32::from(c.show_be);
    s.show_ticks = i32::from(c.show_ticks);
    s.show_dates = i32::from(c.show_tick_dates);
    s.monday = i32::from(c.week_start == 1);
    s.cfg_err.clear();
    s.cfg.set(1);
}

fn open_marker(app: &mut Diagrammer, m: ShapeRef) {
    let Some((doc, _)) = page_doc(app) else { return };
    let Some((b, e)) = timeline::dates(doc, m) else { return };
    let iv = timeline::kind(doc, m).is_some_and(|k| k.is_interval());
    let with_time = timeline::timeline_of(doc, m).is_some_and(|tl| timeline::scale(doc, tl) < Scale::Days);
    let mask = diagram_core::structure::user_text(doc, m, timeline::MASK).unwrap_or_default();
    let (tb, te, desc) = (date_text(doc, b, with_time), date_text(doc, e, with_time), timeline::description(doc, m));
    let s = &mut app.tl;
    s.mark_m = Some(m);
    s.mark_iv = iv;
    s.desc = desc;
    s.m_begin = tb;
    s.m_end = te;
    s.m_mask = mask_index(&mask);
    s.mark_err.clear();
    s.mark.set(1);
}

// the master `nu`: the built-in stencil's taken into the drawing, else the drawing's own
fn master_of(tx: &mut Transaction, src: Option<&Document>, nu: &str) -> Result<MasterRef, EditError> {
    if let Some((d, m)) = src.and_then(|d| d.master_by_name_u(nu).map(|m| (d, m))) {
        return instance::import_master(tx, d, m);
    }
    tx.doc().master_by_name_u(nu).ok_or(EditError::Invalid)
}

// Meilenstein einfügen / Intervall einfügen: a diamond milestone or a block interval in the
// middle of the target timeline, selected, its dialog open
fn insert(app: &mut Diagrammer, ui: &mut Ui, interval: bool) {
    let Some(page) = app.model.page else { return };
    let Some(tl) = target(app) else { return };
    let lang = crate::stencils::lang();
    let src = builtin(&app.stencils);
    let Some(o) = app.opened.as_mut() else { return };
    let label = if interval { t("Intervall einfügen") } else { t("Meilenstein einfügen") };
    let r = edit_doc::edit(o, label, true, |tx, eng| {
        let (b, e) = timeline::span(tx.doc(), tl).ok_or(EditError::Invalid)?;
        let sc = timeline::scale(tx.doc(), tl);
        // the middle, a whole day down (1 January .. 1 July: 1 April)
        let mid = if sc >= Scale::Days { diagram_core::formula::math::floor((b + e) * 0.5) } else { timeline::round_date((b + e) * 0.5, sc) };
        let at = timeline::point_at(tx.doc(), tl, mid).ok_or(EditError::Invalid)?;
        let m = master_of(tx, src, if interval { "Block interval" } else { "Diamond milestone" })?;
        let s = instance::place(tx, page, m, at[0], at[1], lang)?;
        let sheets = tree(tx.doc(), s);
        eng.recalc(tx, &sheets)?;
        timeline::attach(tx, eng, s, tl, at)?;
        if interval {
            let half = timeline::round_date((e - b) / 12.0, Scale::Days).max(1.0);
            timeline::set_dates(tx, eng, s, mid - half, mid + half)?;
        } else {
            timeline::set_dates(tx, eng, s, mid, mid)?;
        }
        Ok(s)
    });
    match r {
        Ok(s) => {
            app.se.select(&[key_of(s)]);
            open_marker(app, s);
        }
        Err(e) => ui.announce(&tf("Das Shape lässt sich nicht ablegen: {}", &[&format!("{e:?}")]), LIVE_POLITE),
    }
}

fn tree(doc: &Document, s: ShapeRef) -> Vec<SheetRef> {
    let mut out = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        out.push(SheetRef::Shape(c));
        if let Some(sh) = doc.shape(c) {
            stack.extend(sh.children());
        }
    }
    out
}

// ---------------------------------------------------------------- hooks

/// (stencils_drop.rs) the last hook of a drop: a timeline gets its dates and ticks (its dialog
/// opens next pass), a marker on a timeline is set onto it
pub(crate) fn dropped(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shape: ShapeRef, st: &mut TlState) -> Result<(), EditError> {
    if drop_one(tx, eng, owner, shape)? {
        st.after_drop = Some(shape);
    }
    Ok(())
}

/// (autoconn::place_many) the same for several shapes dropped together (no dialog)
pub(crate) fn dropped_many(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shapes: &[ShapeRef]) -> Result<(), EditError> {
    // the timelines first: markers dropped with them find them set up
    let (tls, rest): (Vec<ShapeRef>, Vec<ShapeRef>) = shapes.iter().partition(|&&s| timeline::is_timeline(tx.doc(), s));
    for s in tls.into_iter().chain(rest) {
        drop_one(tx, eng, owner, s)?;
    }
    Ok(())
}

// -> a new timeline (its dialog may open)
fn drop_one(tx: &mut Transaction, eng: &mut Engine, owner: Owner, s: ShapeRef) -> Result<bool, EditError> {
    match timeline::kind(tx.doc(), s) {
        Some(Kind::Timeline) => {
            let Some(mut c) = timeline::config(tx.doc(), s) else { return Ok(false) };
            let now = tx.doc().fields.now;
            if now.is_finite() {
                (c.begin, c.end) = timeline::default_span(now);
            }
            if c.tick_mask.is_empty() {
                c.tick_mask = String::from(c.scale.default_mask(crate::stencils::lang()));
            }
            timeline::configure(tx, eng, s, &c)?;
            Ok(true)
        }
        Some(k) if k.is_marker() => {
            let pin = timeline::pin_of(tx.doc(), s);
            let h = diagram_core::ops::frame(tx.doc(), s).h.abs();
            if let Some(tl) = timeline::timeline_near(tx.doc(), owner, pin, 4.0 / 25.4 + h * 0.5, &[s]) {
                // a dropped shape lands on the page: only a timeline there takes it
                if tx.doc().shape(tl).and_then(|x| x.parent()).is_none() {
                    timeline::attach(tx, eng, s, tl, pin)?;
                }
            }
            Ok(false)
        }
        _ => Ok(false),
    }
}

/// (edit_canvas.rs, a move) markers released: onto the timeline near them; timelines moved: their
/// markers follow
pub(crate) fn moved(tx: &mut Transaction, eng: &mut Engine, shapes: &[ShapeRef], done: bool) -> Result<(), EditError> {
    if !done {
        return Ok(());
    }
    let moved_tls: Vec<ShapeRef> = shapes.iter().copied().filter(|&s| timeline::is_timeline(tx.doc(), s)).collect();
    for &s in shapes {
        // a marker moved together with its timeline stays where it is on it
        let with_tl = timeline::timeline_of(tx.doc(), s).is_some_and(|tl| moved_tls.contains(&tl));
        if !with_tl && timeline::kind(tx.doc(), s).is_some_and(|k| k.is_marker()) {
            timeline::moved(tx, eng, s)?;
        }
    }
    for tl in moved_tls {
        timeline::follow(tx, eng, tl)?;
    }
    Ok(())
}

/// (pane_data.rs) shape data changed: a timeline's ticks anew, its markers follow
pub(crate) fn data_changed(tx: &mut Transaction, eng: &mut Engine, sheets: &[SheetRef]) -> Result<(), EditError> {
    for &sh in sheets {
        if let SheetRef::Shape(s) = sh {
            if timeline::is_timeline(tx.doc(), s) {
                timeline::relayout_ticks(tx, eng, s)?;
                timeline::follow(tx, eng, s)?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- dialogs

/// every pass: the selection after an insert, the dialog of a dropped timeline, the dialogs
pub(crate) fn dialogs(app: &mut Diagrammer, ui: &mut Ui) {
    if let Some(s) = app.tl.select.take() {
        app.se.select(&[key_of(s)]);
        ui.repass();
    }
    if let Some(tl) = app.tl.after_drop.take() {
        if page_doc(app).is_some_and(|(doc, _)| timeline::is_timeline(doc, tl)) {
            open_config(app, tl);
            ui.repass();
        }
    }
    config_dialog(app, ui);
    marker_dialog(app, ui);
    expand_dialog(app, ui);
    sync_dialog(app, ui);
}

fn row_label(ui: &mut Ui, text: &str) {
    ui.next_size(170, 0);
    ui.text(TS_BODY, text);
}

// Zeitachse konfigurieren: the dates, the scale, the formats, what it shows
fn config_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.tl.cfg.get() == 0 {
        return;
    }
    let names = match page_doc(app) {
        Some((doc, _)) => mask_names(doc),
        None => {
            app.tl.cfg.set(0);
            return;
        }
    };
    let open = app.tl.cfg.clone();
    if !ui.dialog_begin(ID_CFG, t("Zeitachse konfigurieren"), &open) {
        return;
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let scales: Vec<&str> = SCALES.iter().map(|s| t(s)).collect();
    let s = &mut app.tl;
    ui.next_size(420, 0);
    ui.box_begin(ID_CFG + 1, BOX_V, 6);
    for (id, label, field) in [(2, t("Anfang"), &mut s.begin), (3, t("Ende"), &mut s.end)] {
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        row_label(ui, label);
        ui.next_size(220, 0);
        ui.textbox(ID_CFG + id, Some(date_mask_hint()), field, 40);
        ui.box_end();
    }
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row_label(ui, t("Skala"));
    ui.next_size(220, 0);
    ui.combobox(ID_CFG + 4, &mut s.scale, &scales);
    ui.box_end();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row_label(ui, t("Datumsformat Anfang/Ende"));
    ui.next_size(220, 0);
    ui.combobox(ID_CFG + 5, &mut s.be_mask, &names);
    ui.box_end();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row_label(ui, t("Datumsformat Teilstriche"));
    ui.next_size(220, 0);
    ui.combobox(ID_CFG + 6, &mut s.tick_mask, &names);
    ui.box_end();
    ui.checkbox(ID_CFG + 7, t("Anfangs- und Enddatum anzeigen"), &mut s.show_be);
    ui.checkbox(ID_CFG + 8, t("Teilstriche anzeigen"), &mut s.show_ticks);
    ui.checkbox(ID_CFG + 9, t("Datum an Teilstrichen anzeigen"), &mut s.show_dates);
    ui.checkbox(ID_CFG + 10, t("Woche beginnt am Montag"), &mut s.monday);
    if !s.cfg_err.is_empty() {
        ui.next_size(420, 0);
        ui.text(TS_BODY | TX_WRAP, &s.cfg_err);
    }
    ui.box_end();
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_NONE {
        return;
    }
    if r != DLG_PRIMARY {
        app.tl.cfg.set(0);
        ui.repass();
        return;
    }
    let s = &app.tl;
    let (Some(b), Some(e)) = (timeline::parse_date(&s.begin), timeline::parse_date(&s.end)) else {
        app.tl.cfg_err = String::from(t("Anfang und Ende bitte als Datum schreiben, etwa 3.12.2026."));
        ui.repass();
        return;
    };
    if e <= b {
        app.tl.cfg_err = String::from(t("Das Ende muss nach dem Anfang liegen."));
        ui.repass();
        return;
    }
    let cfg = Config {
        begin: b,
        end: e,
        scale: Scale::of_code(f64::from(s.scale)),
        be_mask: String::from(MASKS[s.be_mask.clamp(0, MASKS.len() as i32 - 1) as usize]),
        tick_mask: String::from(MASKS[s.tick_mask.clamp(0, MASKS.len() as i32 - 1) as usize]),
        show_be: s.show_be != 0,
        show_ticks: s.show_ticks != 0,
        show_tick_dates: s.show_dates != 0,
        week_start: if s.monday != 0 { 1 } else { 0 },
    };
    let Some(tl) = s.cfg_tl else { return };
    if let Some(o) = app.opened.as_mut() {
        let _ = edit_doc::edit(o, t("Zeitachse konfigurieren"), true, |tx, eng| timeline::configure(tx, eng, tl, &cfg));
    }
    app.tl.cfg.set(0);
    ui.repass();
}

fn date_mask_hint() -> &'static str {
    if crate::stencils::lang() == 1 { "12/3/2026" } else { "3.12.2026" }
}

// Datum und Beschreibung: a marker's description, its date or dates, their format
fn marker_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.tl.mark.get() == 0 {
        return;
    }
    let names = match page_doc(app) {
        Some((doc, _)) => mask_names(doc),
        None => {
            app.tl.mark.set(0);
            return;
        }
    };
    let open = app.tl.mark.clone();
    let title = if app.tl.mark_iv { t("Intervall konfigurieren") } else { t("Meilenstein konfigurieren") };
    if !ui.dialog_begin(ID_MARK, title, &open) {
        return;
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let s = &mut app.tl;
    ui.next_size(420, 0);
    ui.box_begin(ID_MARK + 1, BOX_V, 6);
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row_label(ui, t("Beschreibung"));
    ui.next_size(220, 0);
    ui.textbox(ID_MARK + 2, None, &mut s.desc, 200);
    ui.box_end();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row_label(ui, if s.mark_iv { t("Anfang") } else { t("Datum") });
    ui.next_size(220, 0);
    ui.textbox(ID_MARK + 3, Some(date_mask_hint()), &mut s.m_begin, 40);
    ui.box_end();
    if s.mark_iv {
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        row_label(ui, t("Ende"));
        ui.next_size(220, 0);
        ui.textbox(ID_MARK + 4, Some(date_mask_hint()), &mut s.m_end, 40);
        ui.box_end();
    }
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row_label(ui, t("Datumsformat"));
    ui.next_size(220, 0);
    ui.combobox(ID_MARK + 5, &mut s.m_mask, &names);
    ui.box_end();
    if !s.mark_err.is_empty() {
        ui.next_size(420, 0);
        ui.text(TS_BODY | TX_WRAP, &s.mark_err);
    }
    ui.box_end();
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_NONE {
        return;
    }
    if r != DLG_PRIMARY {
        app.tl.mark.set(0);
        ui.repass();
        return;
    }
    let s = &app.tl;
    let b = timeline::parse_date(&s.m_begin);
    let e = if s.mark_iv { timeline::parse_date(&s.m_end) } else { b };
    let (Some(b), Some(e)) = (b, e) else {
        app.tl.mark_err = String::from(t("Das Datum bitte so schreiben: 3.12.2026."));
        ui.repass();
        return;
    };
    if s.mark_iv && e <= b {
        app.tl.mark_err = String::from(t("Das Ende muss nach dem Anfang liegen."));
        ui.repass();
        return;
    }
    let (Some(m), desc) = (s.mark_m, s.desc.clone()) else { return };
    let mask = MASKS[s.m_mask.clamp(0, MASKS.len() as i32 - 1) as usize];
    if let Some(o) = app.opened.as_mut() {
        let label = if s.mark_iv { t("Intervall konfigurieren") } else { t("Meilenstein konfigurieren") };
        let _ = edit_doc::edit(o, label, true, |tx, eng| {
            let v = tx.intern(mask);
            tx.set_user(SheetRef::Shape(m), timeline::MASK, diagram_core::Value::Text(v), Some(diagram_core::Unit::Str))?;
            timeline::set_description(tx, eng, m, &desc)?;
            timeline::set_dates(tx, eng, m, b, e)
        });
    }
    app.tl.mark.set(0);
    ui.repass();
}

// Zeitachse erweitern: the part of the timeline the new one shows; it goes below the timeline
fn expand_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.tl.expand.get() == 0 {
        return;
    }
    let open = app.tl.expand.clone();
    if !ui.dialog_begin(ID_EXPAND, t("Zeitachse erweitern"), &open) {
        return;
    }
    let s = &mut app.tl;
    ui.next_size(420, 0);
    ui.box_begin(ID_EXPAND + 1, BOX_V, 6);
    ui.next_size(420, 0);
    ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Die erweiterte Zeitachse zeigt diesen Abschnitt vergrößert unter der Zeitachse."));
    for (id, label, field) in [(2, t("Anfang"), &mut s.ex_begin), (3, t("Ende"), &mut s.ex_end)] {
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        row_label(ui, label);
        ui.next_size(220, 0);
        ui.textbox(ID_EXPAND + id, Some(date_mask_hint()), field, 40);
        ui.box_end();
    }
    if !s.ex_err.is_empty() {
        ui.next_size(420, 0);
        ui.text(TS_BODY | TX_WRAP, &s.ex_err);
    }
    ui.box_end();
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_NONE {
        return;
    }
    if r != DLG_PRIMARY {
        app.tl.expand.set(0);
        ui.repass();
        return;
    }
    let (Some(b), Some(e)) = (timeline::parse_date(&app.tl.ex_begin), timeline::parse_date(&app.tl.ex_end)) else {
        app.tl.ex_err = String::from(t("Anfang und Ende bitte als Datum schreiben, etwa 3.12.2026."));
        ui.repass();
        return;
    };
    if e <= b {
        app.tl.ex_err = String::from(t("Das Ende muss nach dem Anfang liegen."));
        ui.repass();
        return;
    }
    let (Some(tl), Some(page)) = (app.tl.ex_tl, app.model.page) else { return };
    let lang = crate::stencils::lang();
    let src = builtin(&app.stencils);
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Zeitachse erweitern"), true, |tx, eng| {
        let (a, z) = timeline::axis(tx.doc(), tl);
        let h = diagram_core::ops::frame(tx.doc(), tl).h.abs();
        // below, 80 % as long, 30 mm lower
        let (dx, dy) = (z[0] - a[0], z[1] - a[1]);
        let down = h * 0.5 + 30.0 / 25.4;
        let (a2, z2) = ([a[0] + dx * 0.1, a[1] + dy * 0.1 - down], [a[0] + dx * 0.9, a[1] + dy * 0.9 - down]);
        let m = master_of(tx, src, "Expanded timeline")?;
        let ex = instance::place(tx, page, m, (a2[0] + z2[0]) * 0.5, (a2[1] + z2[1]) * 0.5, lang)?;
        timeline::set_ends(tx, eng, ex, a2, z2)?;
        timeline::expand(tx, eng, tl, ex, b, e)?;
        Ok(ex)
    });
    if let Ok(ex) = r {
        app.tl.select = Some(ex);
    }
    app.tl.expand.set(0);
    ui.repass();
}

// Synchronisieren: the marker the selected one follows
fn sync_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.tl.sync.get() == 0 {
        return;
    }
    let entries: Vec<String> = match page_doc(app) {
        Some((doc, _)) => app
            .tl
            .sync_list
            .iter()
            .map(|&s| {
                let (b, e) = timeline::dates(doc, s).unwrap_or((0.0, 0.0));
                let d = if (e - b).abs() < 1e-9 { date_text(doc, b, false) } else { format!("{} – {}", date_text(doc, b, false), date_text(doc, e, false)) };
                format!("{} ({d})", timeline::description(doc, s))
            })
            .collect(),
        None => {
            app.tl.sync.set(0);
            return;
        }
    };
    let open = app.tl.sync.clone();
    if !ui.dialog_begin(ID_SYNC, t("Synchronisieren"), &open) {
        return;
    }
    let names: Vec<&str> = entries.iter().map(String::as_str).collect();
    let s = &mut app.tl;
    ui.next_size(420, 0);
    ui.box_begin(ID_SYNC + 1, BOX_V, 6);
    ui.next_size(420, 0);
    ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Das Datum folgt dem gewählten Meilenstein oder Intervall."));
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row_label(ui, t("Folgt"));
    ui.next_size(240, 0);
    ui.combobox(ID_SYNC + 2, &mut s.sync_pick, &names);
    ui.box_end();
    ui.box_end();
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_NONE {
        return;
    }
    app.tl.sync.set(0);
    ui.repass();
    if r != DLG_PRIMARY {
        return;
    }
    let s = &app.tl;
    let (Some(m), Some(&src)) = (s.sync_m, s.sync_list.get(s.sync_pick.max(0) as usize)) else { return };
    if let Some(o) = app.opened.as_mut() {
        let _ = edit_doc::edit(o, t("Synchronisieren"), true, |tx, eng| timeline::synchronize(tx, eng, m, src));
    }
}

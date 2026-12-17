// orgchart_cmds -- (JD28) the commands of the register Organigramm (RK-04) and of a card's menu,
// on diagram_core::orgchart
//
//   owns(id)                   the register's commands and the menu rows (0x1D00..0x1D1B,
//                              0x1D31..0x1D35, 0x1D20..0x1D2F; Vergleichen and Synchronisieren are P3,
//                              cmds_later.rs; Importieren is the assistant, orgchart_wizard.rs)
//   available(app, id)         when they can run: cards on the page, superiors, selected cards
//   checked(app, id)           the arrangement, the card form, the kind, hidden subordinates, the
//                              photo frame of what the command acts on
//   run(app, ui, id)           each one undo step (edit_doc::edit) with a German label
//   chart(app)                 the page's organization chart, kept per version of the drawing
//   menu_rows(app, ui)         every pass: a card's menu rows (panes.rs SHAPE_MENU): Positionstyp
//                              ändern ▸ the kinds, Untergeordnete anordnen ▸ the arrangements,
//                              Untergeordnete ein-/ausblenden
//   builtin(stencils)          the built-in stencil "orgchart" (its masters stand in for missing
//                              ones of the drawing)
//
// What a command acts on, as in Visio: Layout the selected cards that have subordinates, with none
// of them selected every superior of the page; Kartenform, Höhe, Breite and Bild ein-/ausblenden
// the selected cards, else every card of the page, Mehrere Bilder the same from a folder (a
// picture named like the card's Name, data::photo_for); Nach links/oben, nach rechts/unten one selected card with
// its subordinates (its place among its superior's subordinates); Positionstyp ändern, Bild
// löschen, Untergeordnete ein-/ausblenden the selected cards; Bild einfügen one selected card;
// Neu layouten, Optimal an Seite anpassen, Abstand and Exportieren the page.  Untergeordnete ein-
// /ausblenden lays the tree out again (the gap closes, the cards come back in their places).
// Positionstyp ändern takes the master of the kind from the drawing, else from the built-in
// stencil (orgchart::set_kind: the tree, the data, the card form and the photo stay).
//
// Charts Visio made: its cards (orgchart::visio_kind) count, so the register shows and the layout,
// the order, the sizes, dropping and Exportieren work.  Kartenform, Bild, Positionstyp ändern and
// Untergeordnete ein-/ausblenden write cells only our cards have: they act on our cards alone and
// are grey without any (`own`).

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use diagram_core::formula::Engine;
use diagram_core::orgchart::{self, data, Arrange, Chart, Kind, Opts};
use diagram_core::structure::user_num;
use diagram_core::{instance, EditError, MasterRef, Owner, PageRef, ShapeRef, Transaction};
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::{self, *};
use crate::edit_canvas::{self, key_of};
use crate::stencils::{Loaded, Origin, Stencils, BUILTIN};
use crate::{edit_doc, Diagrammer};

/// a card's menu rows (a Mi::List of panes.rs SHAPE_MENU): row k has the id MENU_ROWS + k
pub(crate) const MENU_ROWS: u32 = 0x1D20;
pub(crate) const MENU_ROWS_MAX: u16 = 16;

/// the kinds in the order of the menus, with their commands
pub(crate) const KINDS: [(Kind, u32); 7] = [
    (Kind::Executive, ORG_KIND_EXECUTIVE),
    (Kind::Manager, ORG_KIND_MANAGER),
    (Kind::Position, ORG_KIND_POSITION),
    (Kind::Assistant, ORG_KIND_ASSISTANT),
    (Kind::Consultant, ORG_KIND_CONSULTANT),
    (Kind::Vacancy, ORG_KIND_VACANCY),
    (Kind::Staff, ORG_KIND_STAFF),
];

// Höhe, Breite: the step on paper (inches; 2.54 mm)
const SIZE_STEP: f64 = 0.1;

// the arrangements in the order of the gallery, with their commands
const ARRANGES: [(Arrange, u32); 6] = [
    (Arrange::Centred, ORG_ARR_CENTRED),
    (Arrange::Left, ORG_ARR_LEFT),
    (Arrange::Right, ORG_ARR_RIGHT),
    (Arrange::VerticalRight, ORG_ARR_VRIGHT),
    (Arrange::VerticalLeft, ORG_ARR_VLEFT),
    (Arrange::BothSides, ORG_ARR_BOTH),
];

/// the page's chart: (drawing serial, its version, page, chart)
#[derive(Default)]
pub(crate) struct ChartCache(RefCell<Option<(u32, u32, PageRef, Rc<Chart>)>>);

/// the organization chart of the page shown (None: no drawing)
pub(crate) fn chart(app: &Diagrammer) -> Option<Rc<Chart>> {
    let (Some(o), Some(page)) = (app.opened.as_ref(), app.model.page) else { return None };
    let mut c = app.org.chart.0.borrow_mut();
    if let Some((serial, rev, p, ch)) = c.as_ref() {
        if *serial == o.serial && *rev == o.ed.rev && *p == page {
            return Some(ch.clone());
        }
    }
    let ch = Rc::new(orgchart::chart(&o.doc, Owner::Page(page)));
    *c = Some((o.serial, o.ed.rev, page, ch.clone()));
    Some(ch)
}

/// the built-in stencil "orgchart"
pub(crate) fn builtin(st: &Stencils) -> Option<&Loaded> {
    st.loaded.iter().find(|l| matches!(l.origin, Origin::Builtin(k) if BUILTIN.get(k).is_some_and(|b| b.file == "orgchart")))
}

/// whether `id` is a command of the register or a menu row
pub(crate) fn owns(id: u32) -> bool {
    (ORG_LAYOUT..=ORG_EXPORT).contains(&id) || (ORG_HEIGHT_MORE..=ORG_PHOTOS).contains(&id) || (MENU_ROWS..MENU_ROWS + MENU_ROWS_MAX as u32).contains(&id) || crate::orgchart_styles::owns(id)
}

fn kind_of(id: u32) -> Option<Kind> {
    KINDS.iter().find(|k| k.1 == id).map(|k| k.0)
}

fn arrange_of(id: u32) -> Option<Arrange> {
    ARRANGES.iter().find(|a| a.1 == id).map(|a| a.0)
}

// the selected cards
fn selected(app: &Diagrammer, ch: &Chart) -> Vec<ShapeRef> {
    edit_canvas::selected(app).into_iter().filter(|s| ch.cards.contains(s)).collect()
}

// the superiors a layout acts on: the selected ones, else every one of the page
fn superiors(app: &Diagrammer, ch: &Chart) -> Vec<ShapeRef> {
    let sel: Vec<ShapeRef> = selected(app, ch).into_iter().filter(|&s| !ch.subs(s).is_empty()).collect();
    if sel.is_empty() { ch.subordinates.keys().copied().collect() } else { sel }
}

// the cards a format acts on: the selected ones, else every one of the page
fn targets(app: &Diagrammer, ch: &Chart) -> Vec<ShapeRef> {
    let sel = selected(app, ch);
    if sel.is_empty() { ch.cards.clone() } else { sel }
}

// the cards of ours among `cards`
fn own(doc: &diagram_core::Document, cards: &[ShapeRef]) -> Vec<ShapeRef> {
    cards.iter().copied().filter(|&s| orgchart::is_own_card(doc, s)).collect()
}

// (JD49) the cards of SH-049 among `cards` (the two card forms are theirs)
fn karten(doc: &diagram_core::Document, cards: &[ShapeRef]) -> Vec<ShapeRef> {
    own(doc, cards).into_iter().filter(|&s| orgchart::same_design(&orgchart::design(doc, s), "")).collect()
}

// a card can change places with a neighbour in direction `dir`
fn neighbour(ch: &Chart, card: ShapeRef, dir: i32) -> bool {
    let Some(&p) = ch.superior.get(&card) else { return false };
    let subs = ch.subs(p);
    subs.iter().position(|&s| s == card).is_some_and(|i| if dir < 0 { i > 0 } else { i + 1 < subs.len() })
}

/// whether a command can run now
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    if !owns(id) {
        return true;
    }
    if crate::orgchart_styles::owns(id) {
        return crate::orgchart_styles::available(app, id);
    }
    let (Some(ch), Some(o), Some(page)) = (chart(app), app.opened.as_ref(), app.model.page) else { return false };
    if ch.cards.is_empty() {
        return false;
    }
    let sel = selected(app, &ch);
    match id {
        ORG_LAYOUT | ORG_ARR_CENTRED..=ORG_ARR_BOTH => !ch.subordinates.is_empty(),
        ORG_SPACE_MORE => orgchart::spacing(&o.doc, page) < 3.0 - 1e-9,
        ORG_SPACE_LESS => orgchart::spacing(&o.doc, page) > 0.5 + 1e-9,
        ORG_MOVE_BACK | ORG_MOVE_ON => matches!(sel.as_slice(), [c] if neighbour(&ch, *c, if id == ORG_MOVE_BACK { -1 } else { 1 })),
        ORG_COLLAPSE => own(&o.doc, &sel).iter().any(|&s| !ch.subs(s).is_empty()),
        ORG_CHANGE_TYPE | ORG_KIND_EXECUTIVE..=ORG_KIND_STAFF => !own(&o.doc, &sel).is_empty(),
        ORG_STYLE_EDGE | ORG_STYLE_BAND => !karten(&o.doc, &targets(app, &ch)).is_empty(),
        ORG_PHOTO_SHOW | ORG_PHOTOS => !own(&o.doc, &targets(app, &ch)).is_empty(),
        ORG_PHOTO_INSERT => matches!(sel.as_slice(), [c] if orgchart::is_own_card(&o.doc, *c)),
        ORG_PHOTO_DELETE => sel.iter().any(|&s| !orgchart::photos(&o.doc, s).is_empty()),
        _ => true,
    }
}

// the card form of a card (User.JFD_OrgStyle; 1 without it)
fn style(doc: &diagram_core::Document, s: ShapeRef) -> i64 {
    user_num(doc, s, orgchart::STYLE).map_or(1, |v| v as i64)
}

fn photo_shown(doc: &diagram_core::Document, s: ShapeRef) -> bool {
    user_num(doc, s, orgchart::PHOTO).is_some_and(|v| v != 0.0)
}

/// whether a command shows as checked
pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    if crate::orgchart_styles::owns(id) {
        return crate::orgchart_styles::checked(app, id);
    }
    let (Some(ch), Some(o)) = (chart(app), app.opened.as_ref()) else { return false };
    let doc = &o.doc;
    let all = |v: &[ShapeRef], f: &dyn Fn(ShapeRef) -> bool| !v.is_empty() && v.iter().all(|&s| f(s));
    if let Some(a) = arrange_of(id) {
        return all(&superiors(app, &ch), &|s| orgchart::arrangement(doc, s) == a);
    }
    if let Some(k) = kind_of(id) {
        return all(&selected(app, &ch), &|s| orgchart::kind(doc, s) == Some(k));
    }
    match id {
        ORG_COLLAPSE => {
            let sups: Vec<ShapeRef> = own(doc, &selected(app, &ch)).into_iter().filter(|&s| !ch.subs(s).is_empty()).collect();
            all(&sups, &|s| orgchart::collapsed(doc, s))
        }
        ORG_STYLE_EDGE => all(&karten(doc, &targets(app, &ch)), &|s| style(doc, s) == 1),
        ORG_STYLE_BAND => all(&karten(doc, &targets(app, &ch)), &|s| style(doc, s) == 2),
        ORG_PHOTO_SHOW => all(&own(doc, &targets(app, &ch)), &|s| photo_shown(doc, s)),
        _ => false,
    }
}

// one undo step on the page shown -> what `f` returned (an error goes to the notice)
fn edit<T>(app: &mut Diagrammer, label: &str, f: impl FnOnce(&mut Transaction, &mut Engine, PageRef) -> Result<T, EditError>) -> Option<T> {
    let page = app.model.page?;
    let o = app.opened.as_mut()?;
    match edit_doc::edit(o, label, true, |tx, eng| f(tx, eng, page)) {
        Ok(v) => Some(v),
        Err(e) => {
            app.error = Some((String::from(t("Das Organigramm lässt sich nicht ändern.")), alloc::format!("{e:?}")));
            None
        }
    }
}

// the trees of `cards` laid out again (a tree of Visio's keeps its places)
fn relayout_roots(tx: &mut Transaction, eng: &mut Engine, page: PageRef, cards: &[ShapeRef]) -> Result<(), EditError> {
    let owner = Owner::Page(page);
    let ch = orgchart::chart(tx.doc(), owner);
    let mut roots: Vec<ShapeRef> = Vec::new();
    for &c in cards {
        let r = ch.root_of(c);
        if !roots.contains(&r) && !orgchart::visio_tree(tx.doc(), &ch, c) {
            roots.push(r);
        }
    }
    if roots.is_empty() {
        return Ok(());
    }
    let opts = Opts::from_page(tx.doc(), page);
    orgchart::relayout(tx, eng, owner, &roots, &opts).map(|_| ())
}

/// a command of the register or a menu row
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    if (MENU_ROWS..MENU_ROWS + MENU_ROWS_MAX as u32).contains(&id) {
        if let Some(Row::Cmd(c)) = rows(app).get((id - MENU_ROWS) as usize).map(|r| r.0) {
            run(app, ui, c);
        }
        return;
    }
    if !commands::usable(app, id) {
        return;
    }
    if crate::orgchart_styles::owns(id) {
        crate::orgchart_styles::run(app, ui, id);
        return;
    }
    let Some(ch) = chart(app) else { return };
    let label = commands::label(id);
    if let Some(a) = arrange_of(id) {
        let sups = superiors(app, &ch);
        edit(app, t("Untergeordnete anordnen"), |tx, eng, page| orgchart::set_arrangement(tx, eng, Owner::Page(page), &sups, a));
        return;
    }
    if let Some(k) = kind_of(id) {
        change_kind(app, ui, &ch, k);
        return;
    }
    let sel = selected(app, &ch);
    let ours = |app: &Diagrammer, v: &[ShapeRef]| app.opened.as_ref().map_or_else(Vec::new, |o| own(&o.doc, v));
    match id {
        // a menu button from a shortcut or the quick access toolbar: its menu
        ORG_LAYOUT | ORG_CHANGE_TYPE => crate::cmds_shell::open_menu(app, ui, id),
        ORG_RELAYOUT => {
            edit(app, label, |tx, eng, page| {
                let opts = Opts::from_page(tx.doc(), page);
                orgchart::relayout(tx, eng, Owner::Page(page), &[], &opts)
            });
        }
        ORG_FIT => {
            edit(app, label, |tx, eng, page| orgchart::fit_to_page(tx, eng, page));
        }
        ORG_SPACE_MORE | ORG_SPACE_LESS => {
            let step = if id == ORG_SPACE_MORE { 0.25 } else { -0.25 };
            edit(app, label, |tx, eng, page| orgchart::set_spacing(tx, eng, page, step));
        }
        ORG_MOVE_BACK | ORG_MOVE_ON => {
            let dir = if id == ORG_MOVE_BACK { -1 } else { 1 };
            if let [card] = sel.as_slice() {
                let card = *card;
                edit(app, label, |tx, eng, page| orgchart::move_in_order(tx, eng, Owner::Page(page), card, dir));
            }
        }
        ORG_COLLAPSE => {
            let hide = !checked(app, id);
            let sups: Vec<ShapeRef> = ours(app, &sel).into_iter().filter(|&s| !ch.subs(s).is_empty()).collect();
            edit(app, label, |tx, eng, page| {
                for &s in &sups {
                    orgchart::collapse(tx, eng, Owner::Page(page), s, hide)?;
                }
                relayout_roots(tx, eng, page, &sups)
            });
        }
        ORG_STYLE_EDGE | ORG_STYLE_BAND => {
            let cards = app.opened.as_ref().map_or_else(Vec::new, |o| karten(&o.doc, &targets(app, &ch)));
            let style = if id == ORG_STYLE_EDGE { 1 } else { 2 };
            edit(app, label, |tx, eng, _| orgchart::set_style(tx, eng, &cards, style));
        }
        ORG_HEIGHT_MORE | ORG_HEIGHT_LESS | ORG_WIDTH_MORE | ORG_WIDTH_LESS => {
            let cards = targets(app, &ch);
            let sign = if matches!(id, ORG_HEIGHT_MORE | ORG_WIDTH_MORE) { 1.0 } else { -1.0 };
            let wide = matches!(id, ORG_WIDTH_MORE | ORG_WIDTH_LESS);
            edit(app, label, |tx, eng, page| {
                let k = diagram_core::pagesetup::scale(tx.doc(), page);
                let step = sign * SIZE_STEP / if k > 1e-9 { k } else { 1.0 };
                let (dw, dh) = if wide { (step, 0.0) } else { (0.0, step) };
                orgchart::resize(tx, eng, page, &cards, dw, dh)
            });
        }
        ORG_PHOTOS => {
            let cards = ours(app, &targets(app, &ch));
            crate::orgchart_ui::photos_open(app, ui, cards);
        }
        ORG_PHOTO_INSERT => {
            if let [card] = sel.as_slice() {
                crate::orgchart_ui::photo_open(app, ui, *card);
            }
        }
        ORG_PHOTO_DELETE => {
            edit(app, label, |tx, eng, _| {
                for &s in &sel {
                    orgchart::remove_photo(tx, eng, s)?;
                }
                Ok(())
            });
        }
        ORG_PHOTO_SHOW => {
            let on = !checked(app, id);
            let cards = targets(app, &ch);
            edit(app, label, |tx, eng, _| orgchart::show_photo(tx, eng, &cards, on));
        }
        ORG_EXPORT => crate::orgchart_ui::export_open(app, ui),
        _ => {}
    }
}

// Positionstyp ändern: the selected cards of another kind replaced by the master of `k` in their own
// style (JD49: the drawing's master of that style, else the style's built-in stencil), selected
fn change_kind(app: &mut Diagrammer, ui: &mut Ui, ch: &Chart, k: Kind) {
    let Some(page) = app.model.page else { return };
    let Some(o) = app.opened.as_ref() else { return };
    let sel = selected(app, ch);
    let cards: Vec<ShapeRef> = own(&o.doc, &sel).into_iter().filter(|&s| orgchart::kind(&o.doc, s) != Some(k)).collect();
    if cards.is_empty() {
        return;
    }
    // the cards by style (an index into orgchart_styles::STYLES; a style the app does not know: Karten)
    let mut groups: Vec<(usize, Vec<ShapeRef>)> = Vec::new();
    for &c in &cards {
        let st = crate::orgchart_styles::of_key(&orgchart::design(&o.doc, c)).unwrap_or(0);
        match groups.iter_mut().find(|g| g.0 == st) {
            Some(g) => g.1.push(c),
            None => groups.push((st, alloc::vec![c])),
        }
    }
    let name = commands::label(KINDS.iter().find(|x| x.0 == k).map_or(0, |x| x.1));
    // per style the drawing's master, else the built-in stencil's (read when needed)
    let mut keys: Vec<Option<u32>> = Vec::new();
    for g in &groups {
        let local = app.opened.as_ref().and_then(|o| data::Masters::of_design(&o.doc, crate::orgchart_styles::STYLES[g.0].key).cards.get(&k).copied());
        keys.push(if local.is_none() { crate::orgchart_styles::load(app, g.0) } else { None });
    }
    let Some(o) = app.opened.as_ref() else { return };
    let mut plan: Vec<(Option<MasterRef>, Option<(&diagram_core::Document, MasterRef)>, &[ShapeRef])> = Vec::new();
    for (g, key) in groups.iter().zip(&keys) {
        let local = data::Masters::of_design(&o.doc, crate::orgchart_styles::STYLES[g.0].key).cards.get(&k).copied();
        let stencil = key.and_then(|key| app.stencils.get(key)).and_then(|l| data::Masters::of(&l.doc).cards.get(&k).map(|&m| (&l.doc, m)));
        if local.is_none() && stencil.is_none() {
            app.error = Some((String::from(t("Der Positionstyp lässt sich nicht ändern.")), tf("Für „{}“ gibt es kein Master-Shape.", &[name])));
            return;
        }
        plan.push((local, stencil, &g.1));
    }
    let lang = crate::stencils::lang();
    let Some(o) = app.opened.as_mut() else { return };
    let owner = Owner::Page(page);
    let r = edit_doc::edit(o, commands::label(ORG_CHANGE_TYPE), true, |tx, eng| {
        let mut new = Vec::new();
        for (local, stencil, cards) in &plan {
            let m = match (local, stencil) {
                (Some(m), _) => *m,
                (None, Some((doc, m))) => instance::import_master(tx, doc, *m)?,
                _ => return Err(EditError::Invalid),
            };
            new.extend(orgchart::set_kind(tx, eng, cards, m, lang)?);
        }
        edit_canvas::follow(tx, eng, owner, &new)?;
        Ok(new)
    });
    match r {
        Ok(new) => {
            let keys: Vec<u64> = sel.iter().filter(|s| !cards.contains(s)).chain(new.iter()).map(|&s| key_of(s)).collect();
            app.se.select(&keys);
            ui.announce(&tf("Positionstyp geändert in „{}“", &[name]), LIVE_POLITE);
        }
        Err(e) => app.error = Some((String::from(t("Der Positionstyp lässt sich nicht ändern.")), alloc::format!("{e:?}"))),
    }
}

// ---------------------------------------------------------------- a card's menu

// a menu row: a submenu's row (its label) or a command
#[derive(Clone, Copy)]
enum Row {
    Parent(&'static str),
    Cmd(u32),
}

// the rows of a card's menu: (row, in the submenu of the row before)
fn rows(app: &Diagrammer) -> Vec<(Row, bool)> {
    let Some(ch) = chart(app) else { return Vec::new() };
    let sel = selected(app, &ch);
    if sel.is_empty() {
        return Vec::new();
    }
    let mut v = alloc::vec![(Row::Parent(commands::label(ORG_CHANGE_TYPE)), false)];
    v.extend(KINDS.iter().map(|k| (Row::Cmd(k.1), true)));
    if sel.iter().any(|&s| !ch.subs(s).is_empty()) {
        v.push((Row::Parent(t("Untergeordnete anordnen")), false));
        v.extend(ARRANGES.iter().map(|a| (Row::Cmd(a.1), true)));
        v.push((Row::Cmd(ORG_COLLAPSE), false));
    }
    v
}

/// every pass: the rows of a card's menu (none for other shapes), their states
pub(crate) fn menu_rows(app: &mut Diagrammer, ui: &mut Ui) {
    let rows = rows(app);
    let texts: Vec<&str> = rows
        .iter()
        .map(|r| match r.0 {
            Row::Parent(l) => l,
            Row::Cmd(c) => commands::label(c),
        })
        .collect();
    ui.menu_list(MENU_ROWS, &texts);
    let flags: Vec<u8> = rows.iter().map(|r| if r.1 { ML_CHILD } else { 0 }).collect();
    ui.menu_list_flags(MENU_ROWS, &flags);
    for (k, r) in rows.iter().enumerate() {
        let f = match r.0 {
            Row::Parent(_) => 0,
            Row::Cmd(c) => (if commands::usable(app, c) { 0 } else { CF_DISABLED }) | if checked(app, c) { CF_CHECKED } else { 0 },
        };
        ui.cmd_state(MENU_ROWS + k as u32, f);
    }
}

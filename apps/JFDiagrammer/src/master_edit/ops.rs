// ops -- (JD50) the stencil side of master editing: Schablone bearbeiten, Speichern unter, the
// question before a changed stencil closes, Reihenfolge der Schablonen, the document stencil
// (MS-05), masters cut, copied and pasted between stencils, a tile's keys (KB-15), shapes dragged
// from the page into a stencil (SL-10)
//
//   Target                       the master a command acts on: of an own stencil, of the drawing
//   target(app)                  the commands' master (MASTER_PROPS ...): the edited one while the
//                                master window is open, else the one the Zeichnungsexplorer chose
//   tile_target(app)             the rows of a tile's menu and its keys: the tile's master (a tile of
//                                the document stencil: the drawing's)
//   toggle_edit / save_as / ask_close / order   the stencil commands
//   toggle_document / refresh_document          Dokumentschablone anzeigen: a copy of the
//                                drawing's masters (no pages), copied again when the drawing
//                                changed (its serial and revision)
//   into_document / delete_document_master      a master into / out of the drawing (one undo step;
//                                a master shapes still use stays, as in Visio)
//   master_from_shapes(src, shapes)   the shapes as a finished master of a copy of the drawing
//                                (cmds_myshapes::make_master, then the README's attributes, new
//                                GUIDs and the rendered icon); every target imports it from there
//   dropped_shapes(app, ui, key, before, quick)   the page's selection dropped onto a stencil
//   tile_command / tile_key      the rows Ausschneiden, Kopieren, Einfügen, Umbenennen and the keys
//                                Del, F2, Ctrl+C / X / V, Ctrl+Left / Right of a tile
//
// Master clipboard: Kopieren keeps a copy of the master's stencil document and the master; Einfügen
// imports it (matched by UniqueID, like dropping it twice).  Without one, Einfügen in a stencil
// makes a master of the shapes the app copied last (Visio: shapes pasted into a stencil).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::{instance, DocKind, Document, MasterRef, ShapeRef};
use diagram_io::stencil as own;
use ui::i18n::{t, tf};
use ui::*;

use crate::stencils::{self, Origin};
use crate::{edit_doc, Diagrammer};

const ID: u32 = 0x7A50_0000;
// the file dialog of Speichern unter (it uses its id .. id + 0x3FFF)
const ID_SAVE: u32 = 0x7A58_0000;

/// the master a command acts on
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Target {
    /// master of the stencil with this key (its own document)
    Stencil(u32, MasterRef),
    /// master of the open drawing (the document stencil, a shape's master)
    Drawing(MasterRef),
    /// the master in the master window (the working copy's master of that slot)
    Window(MasterRef),
}

/// the stencil side's state
pub(crate) struct Ops {
    save_dlg: Shared<i32>,
    save_path: String,
    save_key: u32,
    /// close the stencil once it is saved
    close_after: bool,
    ask: Shared<i32>,
    ask_key: u32,
    order: Shared<i32>,
    order_list: Vec<u32>,
    order_sel: i32,
    /// Kopieren: the master's stencil document and the master
    clip: Option<(Document, MasterRef)>,
    /// the master the Zeichnungsexplorer chose (a tile's menu forgets it)
    pub pick: Option<Target>,
}

impl Default for Ops {
    fn default() -> Ops {
        Ops {
            save_dlg: Shared::new(0),
            save_path: String::new(),
            save_key: 0,
            close_after: false,
            ask: Shared::new(0),
            ask_key: 0,
            order: Shared::new(0),
            order_list: Vec::new(),
            order_sel: 0,
            clip: None,
            pick: None,
        }
    }
}

/// 32 random bytes for a master's GUIDs: the system's generator; in the browser (plat has none
/// there) SplitMix64 over the clock and a counter (GUIDs need to differ, not to be secret)
pub(crate) fn ids() -> [u8; 32] {
    #[cfg(not(target_arch = "wasm32"))]
    {
        plat::random_bytes::<32>()
    }
    #[cfg(target_arch = "wasm32")]
    {
        static COUNT: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
        let n = COUNT.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        let mut x = (plat::unix_time_ns() as u64) ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut out = [0u8; 32];
        for chunk in out.chunks_mut(8) {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            chunk.copy_from_slice(&(z ^ (z >> 31)).to_le_bytes());
        }
        out
    }
}

/// the master a command acts on (see the head of this file)
pub(crate) fn target(app: &Diagrammer) -> Option<Target> {
    if let Some(m) = super::window::edited(app) {
        return Some(Target::Window(m));
    }
    app.more.masters.ops.pick
}

/// the master of the tile whose menu opened last (or that took a key)
pub(crate) fn tile_target(app: &Diagrammer) -> Option<Target> {
    let (key, k) = app.stencils.menu_tile?;
    let l = app.stencils.get(key)?;
    let m = l.entries.get(k)?.master;
    Some(if l.origin == Origin::Document { Target::Drawing(m) } else { Target::Stencil(key, m) })
}

/// whether a target may be changed now (the drawing's masters wait while the master window is open)
pub(crate) fn changeable(app: &Diagrammer, t: Target) -> bool {
    !matches!(t, Target::Drawing(_)) || !super::window::is_open(app)
}

/// the document a target's master lives in
pub(crate) fn doc_of(app: &Diagrammer, t: Target) -> Option<&Document> {
    match t {
        Target::Stencil(key, _) => app.stencils.get(key).map(|l| &l.doc),
        Target::Drawing(_) => match &app.more.masters.win {
            Some(w) => w.parked_doc(),
            None => app.opened.as_ref().map(|o| &o.doc),
        },
        Target::Window(_) => app.opened.as_ref().map(|o| &o.doc),
    }
}

/// the stencil the title's commands act on
fn stencil(app: &Diagrammer) -> Option<u32> {
    crate::stencils_panel::target_stencil(app)
}

// ------------------------------------------------------------------ stencil commands

/// Schablone bearbeiten: the stencil takes masters, or no longer (its changes stay until it is
/// saved or closed); the document stencil is always editable
pub(crate) fn toggle_edit(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(key) = stencil(app) else { return };
    let Some(l) = app.stencils.get_mut(key) else { return };
    if l.origin == Origin::Document {
        return;
    }
    l.editable = !l.editable;
    ui.repass();
}

/// whether the stencil the title's commands act on is editable
pub(crate) fn editing(app: &Diagrammer) -> bool {
    stencil(app).and_then(|k| app.stencils.get(k)).is_some_and(|l| l.editable)
}

/// Schablone speichern unter: the file dialog in Meine Shapes with the stencil's name
pub(crate) fn save_as(app: &mut Diagrammer, ui: &mut Ui, key: u32) {
    let Some(l) = app.stencils.get(key) else { return };
    if l.origin == Origin::Document {
        return;
    }
    let stem = l.title(stencils::lang());
    let dir = stencils::shapes_dir(ui).or_else(|| plat::arg_value("--save-dir"));
    let ops = &mut app.more.masters.ops;
    ops.save_path = match dir {
        Some(d) => format!("{}/{stem}.vssx", d.trim_end_matches(['/', '\\'])),
        None => format!("{stem}.vssx"),
    };
    ops.save_key = key;
    ops.save_dlg.set(1);
    ui.repass();
}

// write stencil `key` to `path` (.vssx; another extension gets .vssx): its file from now on
fn write_to(app: &mut Diagrammer, ui: &mut Ui, key: u32, path: &str) -> bool {
    let low = path.to_ascii_lowercase();
    let path = if low.ends_with(".vssx") || low.ends_with(".vssm") { String::from(path) } else { format!("{path}.vssx") };
    let Some(l) = app.stencils.get_mut(key) else { return false };
    let ok = matches!(diagram_io::vsdx::write(&l.doc, &diagram_io::vsdx::WriteOptions::DEFAULT), Ok(bytes) if plat::write_file(&path, &bytes));
    if ok {
        let name = plat::display_name(&path);
        l.stem = String::from(name.rsplit_once('.').map_or(name.as_str(), |x| x.0));
        l.origin = Origin::File(path.clone());
        l.dirty = false;
        l.editable = true;
        ui.recent_add(&path);
    } else {
        let title = l.title(stencils::lang());
        app.stencils.error = Some(tf("„{}“ lässt sich nicht speichern.", &[&title]));
    }
    ui.repass();
    ok
}

/// a changed own stencil is closed: ask first (Speichern, Nicht speichern, Abbrechen)
pub(crate) fn ask_close(app: &mut Diagrammer, ui: &mut Ui, key: u32) {
    let ops = &mut app.more.masters.ops;
    ops.ask_key = key;
    ops.ask.set(1);
    ui.repass();
}

/// Reihenfolge der Schablonen: the open stencils in a list to order
pub(crate) fn order(app: &mut Diagrammer, ui: &mut Ui) {
    let ops = &mut app.more.masters.ops;
    ops.order_list = app.stencils.open.clone();
    ops.order_sel = 0;
    ops.order.set(1);
    ui.repass();
}

/// every pass: the dialogs of this side
pub(crate) fn dialogs(app: &mut Diagrammer, ui: &mut Ui) {
    // Speichern unter
    let dlg = app.more.masters.ops.save_dlg.clone();
    if dlg.get() != 0 {
        let exts = [t("vssx=Visio-Schablone"), t("=Alle Dateien")];
        let mut path = core::mem::take(&mut app.more.masters.ops.save_path);
        let r = ui.filedlg(ID_SAVE, FD_SAVE, &dlg, &mut path, 4096, &exts);
        app.more.masters.ops.save_path = path.clone();
        if r & EV_ACT != 0 {
            let key = app.more.masters.ops.save_key;
            let ok = write_to(app, ui, key, &path);
            if ok && core::mem::take(&mut app.more.masters.ops.close_after) {
                stencils::close_now(app, ui, key);
            }
        } else if dlg.get() == 0 {
            app.more.masters.ops.close_after = false;
        }
    }
    ask_dialog(app, ui);
    order_dialog(app, ui);
}

fn ask_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.more.masters.ops.ask.clone();
    if !ui.dialog_begin(ID + 0x10, t("Schablone schließen"), &open) {
        return;
    }
    let key = app.more.masters.ops.ask_key;
    let title = app.stencils.get(key).map(|l| l.title(stencils::lang())).unwrap_or_default();
    ui.next_size(380, 0);
    ui.text(TS_BODY | TX_WRAP, &tf("Änderungen an „{}“ speichern?", &[&title]));
    let r = ui.dialog_buttons(Some(t("Speichern")), Some(t("Nicht speichern")), Some(t("Abbrechen")));
    ui.dialog_end();
    match r {
        DLG_PRIMARY => {
            open.set(0);
            // a stencil with a file is written and closed; else Speichern unter first
            let has_file = app.stencils.get(key).is_some_and(|l| matches!(&l.origin, Origin::File(p) | Origin::New(Some(p)) if !p.to_ascii_lowercase().ends_with(".vsx") && !p.to_ascii_lowercase().ends_with(".vss")));
            if has_file || ui.headless() && !matches!(app.stencils.get(key).map(|l| &l.origin), Some(Origin::New(None) | Origin::Builtin(_))) {
                stencils::save(app, ui, key);
                stencils::close_now(app, ui, key);
            } else {
                app.more.masters.ops.close_after = true;
                save_as(app, ui, key);
            }
        }
        DLG_SECONDARY => {
            open.set(0);
            stencils::close_now(app, ui, key);
        }
        DLG_CLOSE => open.set(0),
        _ => {}
    }
    if r != DLG_NONE {
        ui.repass();
    }
}

fn order_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.more.masters.ops.order.clone();
    if !ui.dialog_begin(ID + 0x20, crate::commands::label(crate::commands::STENCIL_ORDER), &open) {
        return;
    }
    let lang = stencils::lang();
    let names: Vec<String> = app.more.masters.ops.order_list.iter().map(|&k| app.stencils.get(k).map(|l| l.title(lang)).unwrap_or_default()).collect();
    let mut sel = app.more.masters.ops.order_sel;
    let n = names.len() as i32;
    ui.box_begin(0, BOX_H, 8);
    ui.next_size(260, 220);
    let (first, end) = ui.list_begin(ID + 0x21, &mut sel, n, 28 | LF_REORDER);
    for row in first..end {
        ui.list_item(row, &names[row as usize]);
    }
    let r = ui.list_end_full(&mut sel);
    let list = &mut app.more.masters.ops.order_list;
    if let Some((from, to)) = r.drop {
        if from < list.len() && to < list.len() {
            let k = list.remove(from);
            list.insert(to, k);
            sel = to as i32;
        }
    }
    ui.box_begin(0, BOX_V, 8);
    let s = sel.max(0) as usize;
    ui.next_size(120, 0);
    if ui.button(ID + 0x28, t("Nach oben")) & EV_ACT != 0 && s > 0 && s < list.len() {
        list.swap(s, s - 1);
        sel -= 1;
    }
    ui.next_size(120, 0);
    if ui.button(ID + 0x29, t("Nach unten")) & EV_ACT != 0 && s + 1 < list.len() {
        list.swap(s, s + 1);
        sel += 1;
    }
    ui.box_end();
    ui.box_end();
    app.more.masters.ops.order_sel = sel;
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        let list = app.more.masters.ops.order_list.clone();
        // the stencils closed meanwhile drop out, the ones opened meanwhile go last
        let mut open_now: Vec<u32> = list.into_iter().filter(|k| app.stencils.open.contains(k)).collect();
        for &k in &app.stencils.open {
            if !open_now.contains(&k) {
                open_now.push(k);
            }
        }
        app.stencils.open = open_now;
    }
    if r != DLG_NONE {
        open.set(0);
        ui.repass();
    }
}

// ------------------------------------------------------------------ the document stencil

/// Dokumentschablone anzeigen: the drawing's masters as a stencil of the panel, or away again
pub(crate) fn toggle_document(app: &mut Diagrammer, ui: &mut Ui) {
    match app.stencils.find(&Origin::Document) {
        Some(key) if app.stencils.is_open(key) => stencils::close_now(app, ui, key),
        _ => {
            let Some(doc) = document_copy(app) else { return };
            let ver = drawing_ver(app);
            let key = app.stencils.add(Origin::Document, doc, "", true);
            if let Some(l) = app.stencils.get_mut(key) {
                l.ver = ver;
            }
            app.stencils.show(key);
            ui.repass();
        }
    }
}

/// whether the document stencil is open
pub(crate) fn document_open(app: &Diagrammer) -> bool {
    app.stencils.find(&Origin::Document).is_some_and(|k| app.stencils.is_open(k))
}

// the drawing (parked while the master window is open): its serial and revision
fn drawing_ver(app: &Diagrammer) -> (u32, u32) {
    match &app.more.masters.win {
        Some(w) => w.parked_ver(),
        None => app.opened.as_ref().map_or((0, 0), |o| (o.serial, o.ed.rev)),
    }
}

// the drawing's masters without its pages (a stencil's previews put instances on a page of
// their own)
fn document_copy(app: &Diagrammer) -> Option<Document> {
    let doc = match &app.more.masters.win {
        Some(w) => w.parked_doc()?,
        None => &app.opened.as_ref()?.doc,
    };
    let mut d = doc.clone();
    let pages: Vec<diagram_core::PageRef> = d.pages().collect();
    let mut tx = d.transaction("");
    for p in pages {
        let _ = tx.delete_page(p);
    }
    tx.commit();
    d.kind = DocKind::Stencil;
    Some(d)
}

/// every pass before the panel: the document stencil follows the drawing
pub(crate) fn refresh_document(app: &mut Diagrammer) {
    let Some(key) = app.stencils.find(&Origin::Document) else { return };
    let ver = drawing_ver(app);
    if app.stencils.get(key).is_some_and(|l| l.ver == ver) {
        return;
    }
    let Some(doc) = document_copy(app) else { return };
    if let Some(l) = app.stencils.get_mut(key) {
        l.doc = doc;
        l.ver = ver;
        l.texts = instance::StencilTexts::of(&l.doc);
        l.rebuild_entries();
    }
}

/// a master of stencil `key` (tile k) into the drawing (the document stencil), before entry
/// `before` of its order
pub(crate) fn into_document(app: &mut Diagrammer, ui: &mut Ui, key: u32, k: usize, before: Option<usize>) {
    let Some(src) = app.stencils.get(key).and_then(|l| Some((l.doc.clone(), l.entries.get(k)?.master))) else { return };
    import_into_drawing(app, ui, &src.0, src.1, before);
}

// master m of `src` into the drawing (one undo step)
fn import_into_drawing(app: &mut Diagrammer, ui: &mut Ui, src: &Document, m: MasterRef, before: Option<usize>) {
    if app.more.masters.win.is_some() {
        return;
    }
    let Some(o) = app.opened.as_mut() else { return };
    let label = t("Master hinzufügen");
    let _ = edit_doc::edit(o, label, true, |tx, _| {
        let new = instance::import_master(tx, src, m)?;
        if let Some(b) = before {
            let _ = instance::move_master(tx, new, b);
        }
        Ok(())
    });
    ui.repass();
}

/// remove tile k of the document stencil from the drawing: refused while shapes use it
pub(crate) fn delete_document_master(app: &mut Diagrammer, ui: &mut Ui, key: u32, k: usize) {
    if app.more.masters.win.is_some() {
        return;
    }
    let Some((m, name)) = app.stencils.get(key).and_then(|l| l.entries.get(k).map(|e| (e.master, String::from(e.texts.name(stencils::lang()))))) else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Master löschen"), true, |tx, _| tx.delete_master(m));
    if r == Err(diagram_core::EditError::InUse) {
        app.stencils.error = Some(tf("Shapes der Zeichnung nutzen „{}“, der Master bleibt.", &[&name]));
    }
    ui.repass();
}

// ------------------------------------------------------------------ masters from shapes

/// the shapes as a finished master (see the head of this file) -> the copy of `src` holding it
pub(crate) fn master_from_shapes(src: &Document, shapes: &[ShapeRef]) -> Option<(Document, MasterRef)> {
    let first = *shapes.first()?;
    let (name, name_u) = crate::cmds_myshapes::name_for(src, first);
    let mut tmp = src.clone();
    let m = crate::cmds_myshapes::make_master(&mut tmp, src, shapes, &name, &name_u).ok()?;
    let mut tx = tmp.transaction("");
    own::finish_master(&mut tx, m, ids()).ok()?;
    tx.commit();
    finish_icon(&mut tmp, m);
    Some((tmp, m))
}

/// the master's icon rendered from it again (when the master asks for that: IconUpdate)
pub(crate) fn finish_icon(doc: &mut Document, m: MasterRef) {
    if !own::MasterProps::of(doc, m, 0).icon_update {
        return;
    }
    if let Ok(ico) = own::master_icon(doc, m) {
        let mut tx = doc.transaction("");
        if own::set_icon(&mut tx, m, &ico).is_ok() {
            tx.commit();
        }
    }
}

// master m of `src` into own stencil `key` before entry `before` (None: the end), into the
// quick part or out of it -> added
fn import_into_stencil(app: &mut Diagrammer, ui: &mut Ui, key: u32, src: &Document, m: MasterRef, before: Option<usize>, quick: Option<bool>) -> bool {
    if app.stencils.get(key).is_some_and(|l| l.origin == Origin::Document) {
        import_into_drawing(app, ui, src, m, before);
        return true;
    }
    let ok = {
    let Some(l) = app.stencils.get_mut(key) else { return false };
    if !l.editable {
        return false;
    }
    let mut tx = l.doc.transaction(t("Master hinzufügen"));
    let n = tx.doc().masters().count();
    let ok = match instance::import_master(&mut tx, src, m) {
        Ok(new) if tx.doc().masters().count() > n => {
            if let Some(b) = before {
                let _ = instance::move_master(&mut tx, new, b);
            }
            if let Some(q) = quick {
                let v = tx.intern(if q { "1" } else { "0" });
                let _ = tx.set_user(diagram_core::SheetRef::Master(new), instance::JFD_QUICK, diagram_core::Value::Text(v), Some(diagram_core::Unit::Str));
            }
            true
        }
        _ => false,
    };
    if ok {
        tx.commit();
        l.rebuild_entries();
        l.dirty = true;
    }
    ok
    };
    stencils::save_favorites(app, ui, key);
    ok
}

/// the page's selection dropped onto stencil `key` (SL-10): a master of it (the page stays as
/// it is, as in Visio)
pub(crate) fn dropped_shapes(app: &mut Diagrammer, ui: &mut Ui, key: u32, before: usize, quick: bool) {
    let shapes = crate::edit_canvas::selected(app);
    let Some(o) = app.opened.as_ref() else { return };
    let Some((tmp, m)) = master_from_shapes(&o.doc, &shapes) else { return };
    if import_into_stencil(app, ui, key, &tmp, m, Some(before), Some(quick)) {
        app.stencils.show(key);
    }
    ui.repass();
}

// ------------------------------------------------------------------ a tile's rows and keys

/// the rows of a tile's menu
pub(crate) const MI_CUT: u32 = 0x7390;
pub(crate) const MI_COPY: u32 = 0x7391;
pub(crate) const MI_PASTE: u32 = 0x7392;
pub(crate) const MI_RENAME: u32 = 0x7393;
/// Master bearbeiten ▸ in a tile's menu
pub(crate) const MI_PROPS: u32 = 0x7394;
pub(crate) const MI_ICON: u32 = 0x7395;
pub(crate) const MI_EDIT: u32 = 0x7396;

/// a row of a tile's menu -> handled
pub(crate) fn tile_command(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    if !matches!(id, MI_CUT | MI_COPY | MI_PASTE | MI_RENAME | MI_PROPS | MI_ICON | MI_EDIT) {
        return false;
    }
    let Some((key, k)) = app.stencils.menu_tile else { return true };
    let t = tile_target(app).filter(|&t| changeable(app, t));
    match id {
        MI_CUT => {
            copy(app, key, k);
            stencils::remove_master(app, ui, key, k);
        }
        MI_COPY => copy(app, key, k),
        MI_PASTE => paste(app, ui, key, Some(k)),
        MI_ICON => {
            if let Some(t) = t {
                super::icon::open_for(app, ui, t);
            }
        }
        MI_EDIT => match t {
            Some(Target::Stencil(key, m)) if !super::window::is_open(app) => super::window::open(app, ui, super::window::Src::Stencil(key, m)),
            Some(Target::Drawing(m)) => super::window::open(app, ui, super::window::Src::Drawing(m)),
            _ => {}
        },
        _ => {
            if let Some(t) = t {
                super::props::open_for(app, ui, t);
            }
        }
    }
    ui.repass();
    true
}

// Kopieren: the master into the master clipboard
fn copy(app: &mut Diagrammer, key: u32, k: usize) {
    let Some(l) = app.stencils.get(key) else { return };
    let Some(e) = l.entries.get(k) else { return };
    app.more.masters.ops.clip = Some((l.doc.clone(), e.master));
}

/// whether Einfügen has something for a stencil (a copied master, copied shapes)
pub(crate) fn can_paste(app: &Diagrammer) -> bool {
    app.more.masters.ops.clip.is_some() || app.clip.is_some()
}

// Einfügen into stencil `key` before entry `before`: the copied master, else a master of the
// shapes copied last
fn paste(app: &mut Diagrammer, ui: &mut Ui, key: u32, before: Option<usize>) {
    if let Some((doc, m)) = app.more.masters.ops.clip.take() {
        import_into_stencil(app, ui, key, &doc, m, before, None);
        app.more.masters.ops.clip = Some((doc, m));
        return;
    }
    let Some(clip) = app.clip.clone() else { return };
    let Some(o) = app.opened.as_ref() else { return };
    // the copied shapes onto a scratch page of a copy of the drawing, then as a master
    let mut tmp = o.doc.clone();
    let mut eng = Engine::new();
    let mut tx = tmp.transaction("");
    let Ok(page) = tx.add_page("Clip", "Clip", false, None) else { return };
    let Ok(made) = diagram_core::ops::paste(&mut tx, &mut eng, diagram_core::Owner::Page(page), &clip, [0.0, 0.0]) else { return };
    tx.commit();
    if let Some((src, m)) = master_from_shapes(&tmp, &made) {
        import_into_stencil(app, ui, key, &src, m, before, None);
    }
}

/// a key on a tile that the panel leaves to the app (KB-15)
pub(crate) fn tile_key(app: &mut Diagrammer, ui: &mut Ui, key: u32, k: usize, code: u32) {
    let editable = app.stencils.get(key).is_some_and(|l| l.editable);
    let (vk, ctrl) = (code & 0xFFFF, code >> 16 == MOD_CTRL);
    app.stencils.menu_tile = Some((key, k));
    app.more.masters.ops.pick = None;
    match (vk, ctrl) {
        (VK_C, true) => copy(app, key, k),
        (VK_X, true) if editable => {
            copy(app, key, k);
            stencils::remove_master(app, ui, key, k);
        }
        (VK_V, true) if editable => paste(app, ui, key, Some(k + 1)),
        (VK_DELETE, false) if editable => stencils::remove_master(app, ui, key, k),
        (VK_F2, false) if editable => {
            if let Some(t) = tile_target(app).filter(|&t| changeable(app, t)) {
                super::props::open_for(app, ui, t);
            }
        }
        (VK_LEFT, true) | (VK_RIGHT, true) if editable => {
            let to = if vk == VK_LEFT { k.saturating_sub(1) } else { k + 2 };
            if to != k {
                stencils::add_master_to(app, ui, key, k, key, Some(to), None);
            }
        }
        _ => {}
    }
    ui.repass();
}

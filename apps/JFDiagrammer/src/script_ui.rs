// script_ui -- (S6 wave 2) jfscript-ide in JFDiagrammer (SCRIPTS.md, "Die IDE in der App"): the
// task pane "Skripte" with the editor over the console and the IDE's panels (Debugger,
// Objektkatalog, Skripte), Entwicklertools › Skripte in the ribbon, the trust bar above the
// canvas, a drawing's scripts edited in the drawing, the runner's ticks with the drawing as host
//
//   Scripts (app.scripts)      the Ide (one per app: the user's scripts and the open drawing's),
//                              which drawing it knows, the rounds of events, the pane's state
//   DocScripts (Opened::script)  per drawing: the ScriptModel, the drawing's script the editor
//                              shows and its editor (an ide::Editor of its own: a drawing's script
//                              never runs in the user's frame of rights)
//   init(app)                  App::init: the Ide (Config below), the user's main.jfs
//   frame(app, ui)             App::frame first: the description in the UI language, the drawing
//                              as a document of the Ide, its keys (only inside the pane where they
//                              would take the app's: F5 ...), the runner's timer
//   after_frame(app, ui)       App::frame last: the editor's text into the drawing, the canvas'
//                              page and selection to the scripts, the app's events passed on
//   command(app, ui, id, arg)  App::command first: the runner's tick (the drawing is the host, one
//                              undo step per run, events and their rounds); before any other
//                              command the editor's text goes into the drawing
//   pane(app, ui) / bars(app, ui)   the task pane; the questions' and the trust bar above the canvas
//   run_cmd(app, ui, id)       the commands SCRIPTS_* (commands.rs HANDLERS)
//
// Ids (free blocks of the app): the Ide ID_IDE .. + ide::IDS, the pane ID .. + 0x1000, the ui
// timer TIMER, the merge keys of undo steps KEY_RUN | n and KEY_EDIT | n.  The commands are
// 0x1D00 .. 0x1D0A (commands.rs).
//
// A drawing's scripts: a new drawing has none; "Neues Skript" (the pane, Entwicklertools ›
// Skripte) adds "skript1.jfs" to the active drawing, Umbenennen and Löschen act on the one the
// editor shows -- each an undo step of the drawing.  What the editor of a drawing's script
// changes goes into the drawing as "Skript bearbeiten" (one undo step while one types; a second
// later or when the editor loses the keyboard, and before any command: Speichern writes it);
// undo and redo give the editor the drawing's text back.  A drawing's set in the runner keeps
// the scripts it was made from until Ausführen makes it anew (and turns it on: the user asked).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use diagram_core::{Document, ShapeRef};
use ide::editor::Editor;
use ide::{Arg, Budget, Config, Ide, Script, SetId, SetState};
use script::{Cx, Fail, Host, Object, Value};
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::*;
use crate::script_events::Glue;
use crate::script_host::{ScriptModel, StencilRef};
use crate::script_store::{self, DocScript};
use crate::viewer::Opened;
use crate::{edit_canvas, panes, Diagrammer};

/// the Ide's widget ids: ID_IDE .. + ide::IDS (Config::id)
pub(crate) const ID_IDE: u32 = 0x7B10_0000;
/// the pane's own widgets
const ID: u32 = 0x7B11_0000;
const ID_CHOICE: u32 = ID + 1;
const ID_SPLIT: u32 = ID + 2;
const ID_DOC_RUN: u32 = ID + 3;
const ID_DOC_STOP: u32 = ID + 4;
const ID_BUTTONS: u32 = ID + 0x10;
/// the editor of a drawing's script: + 0 .. + 0x1F (the code editor, its rename flyout)
const ID_DOC_EDITOR: u32 = ID + 0x100;
/// the flyout Umbenennen
const ID_RENAME: u32 = ID + 0x200;
/// the ui timer the runner ticks with (UIC_TIMER)
pub(crate) const TIMER: u32 = 0x7C53_0001;
/// merge keys of the undo steps of editing a drawing's script (a run's: script_events::Glue)
const KEY_EDIT: u32 = 0x5310_0000;
/// ms after the last change of a drawing's script before it goes into the drawing
const COMMIT_MS: u32 = 1000;
/// the bottom dock's height when the pane comes (DIP)
const PANE_H: i32 = 340;

/// the app's PERMISSIONS: the frame of the user's scripts (jflib-build gives ui::main! the same)
const PERMISSIONS: &str = include_str!("../PERMISSIONS");

/// what the app keeps for the scripts (see the module comment)
pub(crate) struct Scripts {
    pub ide: Option<Ide>,
    /// the drawing (Opened::serial) the Ide has as a document, if it has scripts there
    doc: Option<u32>,
    /// the drawing seen last (a new or opened drawing changes it)
    seen: Option<u32>,
    /// the UI language the description was made in
    lang: Option<u32>,
    /// the scripts' runs (one undo step each) and the rounds of their events
    glue: Glue,
    /// the selection the scripts know (the canvas' changes show against it)
    sel: Vec<ShapeRef>,
    /// the split of editor and console
    split: i32,
    /// Umbenennen: the new name, why it was refused
    rename: Option<(String, Option<String>)>,
}

impl Default for Scripts {
    fn default() -> Scripts {
        Scripts { ide: None, doc: None, seen: None, lang: None, glue: Glue::default(), sel: Vec::new(), split: 190, rename: None }
    }
}

/// a drawing's part of the scripts (Opened::script; see the module comment)
pub(crate) struct DocScripts {
    pub model: ScriptModel,
    /// the drawing's script the editor shows (None: the user's)
    pub shown: Option<String>,
    editor: Option<Editor>,
    /// the editor's revision that is in the drawing
    committed: u64,
    /// ui.now() of the first change not in the drawing yet
    dirty_since: Option<u32>,
    /// the drawing's revision the names were read at, the names
    rev: Option<u32>,
    pub names: Vec<String>,
}

impl DocScripts {
    pub(crate) fn new(doc: &Document, name: &str, path: Option<&str>) -> DocScripts {
        DocScripts { model: ScriptModel::new(doc, name, path), shown: None, editor: None, committed: 0, dirty_since: None, rev: None, names: Vec::new() }
    }
}

// ------------------------------------------------------------------ setting up

/// a test run (--script) reaches no real folder
fn testing() -> bool {
    plat::arg_value("--script").is_some()
}

/// the user's scripts folder: --scripts DIR, else "scripts" in the app's data folder (a test
/// run: in memory)
fn scripts_dir() -> String {
    match plat::arg_value("--scripts") {
        Some(d) => d.replace('\\', "/"),
        None if testing() => String::from("mem://scripts"),
        None => format!("{}/scripts", plat::vfs::app_dir(plat::vfs::APP_DATA).unwrap_or_default().replace('\\', "/").trim_end_matches('/')),
    }
}

/// where jfscript-ide keeps the trust store and the bindings: --ide-config DIR, else config://
/// (a test run: in memory)
fn ide_config_dir() -> String {
    match plat::arg_value("--ide-config") {
        Some(d) => d.replace('\\', "/"),
        None if testing() => String::from("mem://ide"),
        None => String::from("config://"),
    }
}

fn read_text(path: &str) -> Option<String> {
    plat::read_file(path).and_then(|b| String::from_utf8(b).ok())
}

/// the user's script for the editor: --user-script FILE (tests), else main.jfs of the folder,
/// else a first one
fn user_script(dir: &str) -> Script {
    if let Some(p) = plat::arg_value("--user-script") {
        let name = p.replace('\\', "/").rsplit('/').next().unwrap_or("main.jfs").to_string();
        return Script::new(&name, &read_text(&p).unwrap_or_default());
    }
    match read_text(&format!("{dir}/main.jfs")) {
        Some(text) => Script::new("main.jfs", &text),
        None => Script::new("main.jfs", &format!("// {}\nprint(doc.name)\n", t("Eigene Skripte: laufen mit Ausführen, mit den Rechten der App."))),
    }
}

/// App::init (after the language): the Ide
pub(crate) fn init(app: &mut Diagrammer) {
    let dir = scripts_dir();
    ide::trust::set_config_dir(&ide_config_dir());
    let script = user_script(&dir);
    let cfg = Config { id: ID_IDE, timer: TIMER, budget: Budget::default(), manifest: Some(String::from(PERMISSIONS)), user_dir: dir };
    let mut ide = Ide::new(crate::script_api::api(), cfg, script);
    ide.runner.set_global("doc", Arg::Object("document", 0));
    app.scripts.lang = Some(ui::i18n::language());
    app.scripts.ide = Some(ide);
}

// ------------------------------------------------------------------ the drawing as a document

/// the name the Ide and the trust bar show for the drawing: its file's name, else its own
fn doc_name(o: &Opened) -> String {
    match &o.ed.path {
        Some(p) => String::from(plat::display_name(p)),
        None => o.name.clone(),
    }
}

fn to_ide(list: &[DocScript]) -> Vec<Script> {
    list.iter().map(|s| Script::new(&s.name, &s.text)).collect()
}

// a new or another drawing: the old one's set goes, the new one's scripts come (off: the trust
// bar asks, G5.2)
fn sync_document(app: &mut Diagrammer) {
    let serial = app.opened.as_ref().map(|o| o.serial);
    let s = &mut app.scripts;
    if serial == s.seen {
        return;
    }
    let Some(ide) = s.ide.as_mut() else { return };
    if let Some(old) = s.doc.take() {
        ide.close_document(old as u64);
    }
    s.seen = serial;
    s.sel.clear();
    s.glue.reset();
    let Some(o) = app.opened.as_ref() else { return };
    // the user's scripts keep their listeners of the document, but not those of the last
    // drawing's pages and shapes: an object of the new drawing with the same ids would wake them
    stale_listeners(ide, &o.doc);
    let st = script_store::read(&o.doc);
    for p in &st.problems {
        ide.console.note(&script_store::problem_text(p));
    }
    if !st.scripts.is_empty() {
        ide.open_document(o.serial as u64, &doc_name(o), to_ide(&st.scripts));
        s.doc = Some(o.serial);
    }
}

// listeners of the user's set on the ids of this drawing's pages and shapes (they were made for
// another drawing: the user's scripts cannot know this one yet)
pub(crate) fn stale_listeners(ide: &mut Ide, doc: &Document) {
    let user = ide.user;
    let Some(vm) = ide.runner.vm_mut(user) else { return };
    for p in doc.pages() {
        let Some(pid) = crate::script_host::page_id(doc, p) else { continue };
        if let Some(obj) = vm.find_object("page", pid as u64) {
            vm.remove_listeners(obj);
        }
        let owner = diagram_core::Owner::Page(p);
        let Some(tree) = doc.tree(owner) else { continue };
        for slot in tree.iter() {
            let oid = crate::script_host::shape_oid(doc, ShapeRef { owner, slot });
            if let Some(obj) = oid.and_then(|id| vm.find_object("shape", id)) {
                vm.remove_listeners(obj);
            }
        }
    }
}

/// the set of the drawing's scripts in the runner, if it has one
fn doc_set(app: &Diagrammer) -> Option<SetId> {
    let ide = app.scripts.ide.as_ref()?;
    ide.document_set(app.scripts.doc? as u64)
}

// ------------------------------------------------------------------ every frame

// whether the keyboard is in the pane (the Ide's widgets or the pane's own)
fn in_pane(ui: &Ui) -> bool {
    let f = ui.focused();
    (ID_IDE..ID_IDE + ide::IDS).contains(&f) || (ID..ID + 0x1000).contains(&f)
}

fn in_doc_editor(ui: &Ui) -> bool {
    (ID_DOC_EDITOR..ID_DOC_EDITOR + 0x20).contains(&ui.focused())
}

// a key without regard to Num Lock and Caps Lock (they come with the modifiers)
fn chord(ui: &mut Ui, vk: u32, mods: u32) -> bool {
    [0, MOD_NUM, MOD_CAPS, MOD_NUM | MOD_CAPS].iter().any(|l| ui.capture_shortcut(vk, mods | l))
}

// whether the Ide may look at this frame's keys: inside the pane always; outside not the
// debugger's (F5 Ausführen, F9, F10, F11 belong to the app there: Präsentationsmodus,
// Textdialog ...) and not a chord the app's own command table has (Shift+F5 Seite einrichten,
// Ctrl+Shift+1 Verbindungspunkt): the app keeps its keys, a function bound in the window
// "Skripte" to such a chord runs only from inside the pane
fn ide_takes_keys(ui: &Ui) -> bool {
    if in_pane(ui) {
        return true;
    }
    let k = ui.key_first();
    if k == 0 {
        return true;
    }
    let vk = k & 0xFFFF;
    let mods = (k >> 16) & (MOD_SHIFT | MOD_CTRL | MOD_ALT);
    if matches!(vk, VK_F5 | VK_F9 | VK_F10 | VK_F11) {
        return false;
    }
    !ui.desc.cmds.iter().take_while(|c| c.id != 0).any(|c| c.key as u32 == vk && c.mods as u32 & (MOD_SHIFT | MOD_CTRL | MOD_ALT) == mods)
}

/// App::frame, first (see the module comment)
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    if app.scripts.ide.is_none() {
        return;
    }
    // the description's texts are the app's catalogue: anew in another language
    let lang = ui::i18n::language();
    if app.scripts.lang != Some(lang) {
        app.scripts.lang = Some(lang);
        if let Some(ide) = app.scripts.ide.as_mut() {
            ide.runner.set_api(crate::script_api::api());
        }
    }
    sync_document(app);
    // F5 in the editor of a drawing's script: that drawing's scripts (never the user's set)
    if in_doc_editor(ui) && chord(ui, VK_F5, 0) {
        run_doc(app);
        ui.repass();
    }
    // the console runs its lines where the editor's script runs
    let set = match app.opened.as_ref().and_then(|o| o.script.shown.as_ref()) {
        Some(_) => doc_set(app).filter(|&s| app.scripts.ide.as_ref().is_some_and(|i| i.runner.set(s).is_some_and(|x| x.enabled()))),
        None => None,
    };
    let Some(ide) = app.scripts.ide.as_mut() else { return };
    ide.console.set = Some(set.unwrap_or(ide.user));
    if ide_takes_keys(ui) {
        ide.frame_begin(ui);
    } else {
        // the next frame arms the timer; the texts follow the language now
        ide::texts::sync();
    }
}

/// App::frame, last (see the module comment)
pub(crate) fn after_frame(app: &mut Diagrammer, ui: &mut Ui) {
    let now = ui.now();
    let typing = in_doc_editor(ui);
    let page = app.opened.as_ref().and_then(|o| o.tabs.get(app.page_index()).map(|t| t.page));
    let model_page = app.model.page;
    let Diagrammer { opened, scripts, se, model, .. } = app;
    let Some(ide) = scripts.ide.as_mut() else { return };
    let Some(o) = opened.as_mut() else { return };
    commit(o, now, typing, false);
    refresh_names(o);
    // the canvas: the page shown, the selection (the edit layer's keys of that page)
    if let Some(p) = page {
        if o.script.model.active != Some(p) && o.script.model.set_active(&o.doc, p) {
            scripts.sel.clear();
        }
        // (the keys the scripts know: no work while the canvas' selection stays)
        let known: alloc::collections::BTreeSet<u64> = scripts.sel.iter().map(|&s| edit_canvas::key_of(s)).collect();
        if model_page == Some(p) && se.sel != known {
            let cur: Vec<ShapeRef> = se.sel.iter().filter(|k| model.shapes.iter().any(|s| s.key == **k)).map(|&k| edit_canvas::shape_of(p, k)).collect();
            o.script.model.set_selection(&o.doc, &cur);
            scripts.sel = cur;
        }
    }
    // the app's own changes: listeners of deleted shapes go, the events to the scripts
    if scripts.glue.app_events(ide, &mut o.script.model) > 0 {
        ui.timer(TIMER, 0);
    }
}

// the drawing's script names anew when the drawing changed; the editor takes the drawing's text
// when undo, redo or another change made it differ (and nothing typed waits)
fn refresh_names(o: &mut Opened) {
    if o.script.rev == Some(o.ed.rev) {
        return;
    }
    o.script.rev = Some(o.ed.rev);
    let list = script_store::read(&o.doc).scripts;
    o.script.names = list.iter().map(|s| s.name.clone()).collect();
    let ds = &mut o.script;
    let Some(name) = ds.shown.clone() else {
        ds.editor = None;
        return;
    };
    match list.iter().find(|s| s.name == name) {
        Some(s) => {
            if ds.dirty_since.is_none() {
                let same = ds.editor.as_ref().is_some_and(|e| e.text() == s.text);
                if !same {
                    match ds.editor.as_mut() {
                        Some(e) => e.set_text(&s.text),
                        None => ds.editor = Some(Editor::new(&s.name, &s.text)),
                    }
                    ds.committed = ds.editor.as_ref().map_or(0, |e| e.doc.revision());
                }
            }
        }
        // gone (undo of Neues Skript, Löschen): the editor shows the user's script
        None => {
            ds.shown = None;
            ds.editor = None;
            ds.dirty_since = None;
        }
    }
}

// the editor's text into the drawing (see the module comment): `typing` waits COMMIT_MS after the
// first change, `force` not at all
fn commit(o: &mut Opened, now: u32, typing: bool, force: bool) {
    let ds = &mut o.script;
    let (Some(ed), Some(name)) = (ds.editor.as_ref(), ds.shown.clone()) else { return };
    let rev = ed.doc.revision();
    if rev == ds.committed {
        ds.dirty_since = None;
        return;
    }
    let since = *ds.dirty_since.get_or_insert(now);
    if !force && ((typing && now.wrapping_sub(since) < COMMIT_MS) || o.ed.preview.is_some()) {
        return;
    }
    let text = ed.text();
    let mut list = script_store::read(&o.doc).scripts;
    if let Some(s) = list.iter_mut().find(|s| s.name == name) {
        s.text = text;
        let key = KEY_EDIT | (name.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) & 0xFFFF);
        let _ = write(o, &list, t("Skript bearbeiten"), key);
    }
    o.script.committed = rev;
    o.script.dirty_since = None;
}

/// before a command, a save, the window's close: what the editor of a drawing's script holds
/// goes into the drawing
pub(crate) fn flush(app: &mut Diagrammer) {
    if let Some(o) = app.opened.as_mut() {
        commit(o, 0, false, true);
    }
}

/// (edit_doc::save_to) the same for the drawing being saved
pub(crate) fn flush_doc(o: &mut Opened) {
    commit(o, 0, false, true);
}

/// (edit_doc::save_to) the drawing was saved to `path`
pub(crate) fn saved(o: &mut Opened, path: &str) {
    o.script.model.name = o.name.clone();
    o.script.model.saved(path);
}

// the drawing's scripts become `list` as one undo step (key: merges with the step before when it
// has the same key) -> Err: why not
fn write(o: &mut Opened, list: &[DocScript], label: &str, key: u32) -> Result<bool, String> {
    let mut tx = o.doc.transaction(label);
    match script_store::write(&mut tx, list) {
        Ok(changed) => {
            if let Some(c) = tx.commit() {
                crate::edit_doc::record(o, if key != 0 { c.merging(key) } else { c });
            }
            Ok(changed)
        }
        Err(p) => {
            tx.rollback();
            Err(script_store::problem_text(&p))
        }
    }
}

// ------------------------------------------------------------------ the runner's tick

/// a host without a drawing (Datei › Schließen): every access says so
struct NoDrawing;

impl NoDrawing {
    fn no(cx: &mut Cx) -> Fail {
        cx.error(t("keine Zeichnung geöffnet"))
    }
}

impl Host for NoDrawing {
    fn call(&mut self, cx: &mut Cx, _name: &str, _args: &[Value]) -> Result<Value, Fail> {
        Err(Self::no(cx))
    }
    fn get(&mut self, cx: &mut Cx, _obj: Object, _name: &str) -> Result<Value, Fail> {
        Err(Self::no(cx))
    }
    fn set(&mut self, cx: &mut Cx, _obj: Object, _name: &str, _value: Value) -> Result<(), Fail> {
        Err(Self::no(cx))
    }
    fn method(&mut self, cx: &mut Cx, _obj: Object, _name: &str, _args: &[Value]) -> Result<Value, Fail> {
        Err(Self::no(cx))
    }
    fn listen(&mut self, cx: &mut Cx, _obj: Object, _event: &str, _on: bool) -> Result<(), Fail> {
        Err(Self::no(cx))
    }
}

/// App::command, first: the runner's tick -> handled; any other command finds the editor's text
/// in the drawing
pub(crate) fn command(app: &mut Diagrammer, ui: &mut Ui, id: u32, arg: u32) -> bool {
    if app.scripts.ide.is_none() {
        return false;
    }
    if id == UIC_TIMER && arg == TIMER {
        tick(app, ui);
        return true;
    }
    flush(app);
    false
}

fn tick(app: &mut Diagrammer, ui: &mut Ui) {
    // a gesture's live preview is not in the history yet: the scripts wait for its end
    if app.opened.as_ref().is_some_and(|o| o.ed.preview.is_some()) {
        ui.timer(TIMER, ide::FRAME_MS);
        return;
    }
    let lang = crate::stencils::lang();
    let Diagrammer { opened, stencils, scripts, .. } = app;
    let Some(ide) = scripts.ide.as_mut() else { return };
    match opened.as_mut() {
        Some(o) => {
            let refs: Vec<StencilRef> = stencils
                .open
                .iter()
                .filter_map(|k| stencils.loaded.iter().find(|l| l.key == *k))
                .map(|l| StencilRef { key: l.key, name: l.title(lang), doc: &l.doc })
                .collect();
            o.script.model.lang = lang;
            let out = scripts.glue.tick_doc(ide, &mut o.doc, &mut o.ed.eng, &mut o.script.model, &refs, t("Skript"), &mut |ide, host| {
                ide.command(ui, UIC_TIMER, TIMER, host);
            });
            if let Some(c) = out.change {
                crate::edit_doc::record(o, c);
            }
            if out.queued > 0 {
                ui.timer(TIMER, ide::FRAME_MS);
            }
        }
        None => scripts.glue.tick_bare(ide, &mut |ide| {
            ide.command(ui, UIC_TIMER, TIMER, &mut NoDrawing);
        }),
    }
    // the scripts' page and selection onto the canvas
    to_canvas(app, ui);
    ui.repass();
}

// a script changed the page shown or the selection: the canvas follows
fn to_canvas(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(o) = app.opened.as_ref() else { return };
    let m = &o.script.model;
    if let Some(p) = m.active {
        let shown = o.tabs.get(app.page_index()).map(|t| t.page);
        if shown != Some(p) {
            if let Some(k) = o.tabs.iter().position(|t| t.page == p) {
                app.page_tab = k as i32;
                app.canvas.request_fit();
                app.fit_again = true;
                ui.repass();
            }
        }
    }
    if m.selection != app.scripts.sel {
        let keys: alloc::collections::BTreeSet<u64> = m.selection.iter().map(|&s| edit_canvas::key_of(s)).collect();
        app.scripts.sel = m.selection.clone();
        if app.se.sel != keys {
            app.se.sel = keys;
        }
    }
}

// ------------------------------------------------------------------ the commands

/// whether a command of the scripts can run now (commands.rs usable)
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    let shown = app.opened.as_ref().and_then(|o| o.script.shown.as_ref());
    match id {
        SCRIPT_STOP => {
            let Some(ide) = app.scripts.ide.as_ref() else { return false };
            ide.runner.sets().iter().any(|s| matches!(s.state(), SetState::Running | SetState::Waiting | SetState::Paused))
        }
        SCRIPT_NEW => app.opened.is_some(),
        SCRIPT_RENAME | SCRIPT_DELETE => shown.is_some(),
        SCRIPT_SAVE => shown.is_none(),
        SCRIPTS_WINDOW | SCRIPT_RUN | SCRIPT_CONSOLE | SCRIPT_DEBUGGER | SCRIPT_CATALOG => app.scripts.ide.is_some(),
        _ => true,
    }
}

/// the pane is shown (SCRIPTS_WINDOW checked)
pub(crate) fn shown(app: &Diagrammer) -> bool {
    app.panes.visible(panes::P_SCRIPTS)
}

// the pane comes (the bottom dock high enough for the editor over the console)
fn show(app: &mut Diagrammer) {
    if !app.panes.visible(panes::P_SCRIPTS) {
        app.panes.show(panes::P_SCRIPTS);
        if app.panes.size(DOCK_BOTTOM) < PANE_H {
            app.panes.set_size(DOCK_BOTTOM, PANE_H);
        }
    }
    app.panes.activate(panes::P_SCRIPTS);
}

/// the commands SCRIPTS_* (commands.rs HANDLERS)
pub(crate) fn run_cmd(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    match id {
        SCRIPTS_WINDOW => {
            if shown(app) {
                app.panes.hide(panes::P_SCRIPTS);
            } else {
                show(app);
            }
        }
        SCRIPT_RUN => {
            if app.opened.as_ref().is_some_and(|o| o.script.shown.is_some()) {
                run_doc(app);
            } else if let Some(ide) = app.scripts.ide.as_mut() {
                ide.run_user();
            }
        }
        SCRIPT_STOP => stop_all(app),
        SCRIPT_CONSOLE => {
            show(app);
            ui.focus(ID_IDE + ide::ID_CONSOLE + 1);
        }
        // (jfscript-ide has no way yet to choose a panel's tab from outside: the tab strip
        // gets the keyboard, the arrows choose)
        SCRIPT_DEBUGGER | SCRIPT_CATALOG => {
            show(app);
            ui.focus(ID_IDE + ide::ID_PANELS);
        }
        SCRIPT_NEW => new_script(app),
        SCRIPT_RENAME => {
            if let Some(n) = app.opened.as_ref().and_then(|o| o.script.shown.clone()) {
                show(app);
                app.scripts.rename = Some((n, None));
                ui.popup_open(ID_RENAME);
                ui.focus(ID_RENAME + 1);
            }
        }
        SCRIPT_DELETE => delete_script(app),
        SCRIPT_SAVE => save_user(app),
        _ => {}
    }
    ui.repass();
}

// Ausführen of a drawing's script: its set anew from the drawing's scripts as they are now, and
// on (the user asked: as "Einmal ausführen")
fn run_doc(app: &mut Diagrammer) {
    flush(app);
    let Some(o) = app.opened.as_ref() else { return };
    let list = script_store::read(&o.doc).scripts;
    let (serial, name) = (o.serial, doc_name(o));
    let Some(ide) = app.scripts.ide.as_mut() else { return };
    if list.is_empty() {
        return;
    }
    let set = ide.open_document(serial as u64, &name, to_ide(&list));
    ide.runner.enable(set, true);
    ide.console.note(&tf("Die Skripte von „{}“ laufen.", &[&name]));
    app.scripts.doc = Some(serial);
}

// Stopp: every set that runs or waits
fn stop_all(app: &mut Diagrammer) {
    let Some(ide) = app.scripts.ide.as_mut() else { return };
    let sets: Vec<SetId> = ide.runner.sets().iter().filter(|s| matches!(s.state(), SetState::Running | SetState::Waiting | SetState::Paused)).map(|s| s.id()).collect();
    for s in sets {
        if s == ide.user {
            ide.stop_user();
        } else {
            ide.runner.stop(s);
        }
    }
    ide.flush();
}

// the next free name: skript1.jfs, skript2.jfs ...
fn free_name(names: &[String]) -> String {
    let stem = t("skript");
    (1..).map(|n| format!("{stem}{n}.jfs")).find(|n| !names.iter().any(|x| x.eq_ignore_ascii_case(n))).unwrap_or_default()
}

// Neues Skript: a script added to the drawing, shown in the editor
fn new_script(app: &mut Diagrammer) {
    flush(app);
    show(app);
    let Some(o) = app.opened.as_mut() else { return };
    let mut list = script_store::read(&o.doc).scripts;
    let names: Vec<String> = list.iter().map(|s| s.name.clone()).collect();
    let name = free_name(&names);
    let text = format!("// {}\n", tf("{}: ein Skript der Zeichnung; läuft, wenn ihren Skripten vertraut wird, und mit Ausführen.", &[&name]));
    list.push(DocScript { name: name.clone(), text: text.clone() });
    match write(o, &list, t("Skript hinzufügen"), 0) {
        Ok(_) => {
            let ed = Editor::new(&name, &text);
            o.script.committed = ed.doc.revision();
            o.script.editor = Some(ed);
            o.script.shown = Some(name);
            o.script.dirty_since = None;
        }
        Err(m) => note(app, &m),
    }
}

fn delete_script(app: &mut Diagrammer) {
    flush(app);
    let Some(o) = app.opened.as_mut() else { return };
    let Some(name) = o.script.shown.clone() else { return };
    let mut list = script_store::read(&o.doc).scripts;
    let Some(k) = list.iter().position(|s| s.name == name) else { return };
    list.remove(k);
    match write(o, &list, t("Skript löschen"), 0) {
        Ok(_) => {
            // the next one, else the user's
            match list.get(k.min(list.len().saturating_sub(1))) {
                Some(s) => {
                    let ed = Editor::new(&s.name, &s.text);
                    o.script.committed = ed.doc.revision();
                    o.script.editor = Some(ed);
                    o.script.shown = Some(s.name.clone());
                }
                None => {
                    o.script.editor = None;
                    o.script.shown = None;
                }
            }
            o.script.dirty_since = None;
        }
        Err(m) => note(app, &m),
    }
}

// Umbenennen with the flyout's name -> Err: why not
fn rename_script(app: &mut Diagrammer, to: &str) -> Result<(), String> {
    flush(app);
    let Some(o) = app.opened.as_mut() else { return Ok(()) };
    let Some(name) = o.script.shown.clone() else { return Ok(()) };
    let to = to.trim();
    if to == name {
        return Ok(());
    }
    if !script_store::name_ok(to) {
        return Err(String::from(t("Ein Skriptname hat 1 bis 128 Zeichen ohne Schrägstriche und Steuerzeichen.")));
    }
    let mut list = script_store::read(&o.doc).scripts;
    if list.iter().any(|s| s.name != name && s.name.eq_ignore_ascii_case(to)) {
        return Err(tf("Die Zeichnung hat schon ein Skript „{}“.", &[to]));
    }
    let Some(s) = list.iter_mut().find(|s| s.name == name) else { return Ok(()) };
    s.name = String::from(to);
    write(o, &list, t("Skript umbenennen"), 0)?;
    o.script.shown = Some(String::from(to));
    if let Some(e) = o.script.editor.as_mut() {
        e.name = String::from(to);
    }
    Ok(())
}

// Speichern of the user's script: into the scripts folder
fn save_user(app: &mut Diagrammer) {
    let Some(ide) = app.scripts.ide.as_mut() else { return };
    let dir = ide.config().user_dir.clone();
    let path = format!("{}/{}", dir, ide.editor.name);
    plat::mkdir(&dir);
    let ok = plat::write_file(&path, ide.editor.text().as_bytes());
    ide.console.note(&if ok { tf("Gespeichert: {}", &[&path]) } else { tf("Nicht gespeichert: {}", &[&path]) });
}

fn note(app: &mut Diagrammer, msg: &str) {
    if let Some(ide) = app.scripts.ide.as_mut() {
        ide.console.note(msg);
    }
}

// ------------------------------------------------------------------ the pane

/// the questions' bar and the trust bar, above the canvas
pub(crate) fn bars(app: &mut Diagrammer, ui: &mut Ui) {
    if let Some(ide) = app.scripts.ide.as_mut() {
        ide.questions_bar(ui);
        ide.bars(ui);
    }
}

/// the task pane "Skripte": which script the editor shows and what to do with it, the tool bar,
/// the editor over the console, the IDE's panels beside the editor
pub(crate) fn pane(app: &mut Diagrammer, ui: &mut Ui) {
    if app.scripts.ide.is_none() {
        return;
    }
    ui.next_size(-1, -1);
    ui.box_begin(0, BOX_V | pad(4), 4);
    choice_row(app, ui);
    let doc_shown = app.opened.as_ref().is_some_and(|o| o.script.shown.is_some());
    if doc_shown {
        doc_toolbar(app, ui);
    } else if let Some(ide) = app.scripts.ide.as_mut() {
        ide.toolbar(ui);
    }
    let mut split = app.scripts.split;
    ui.next_size(-1, -1);
    ui.split_begin(ID_SPLIT, split, true);
    ui.next_size(-1, -1);
    ui.box_begin(0, BOX_H, 8);
    ui.next_size(-1, -1);
    ui.box_begin(0, BOX_V, 0);
    let api_ide = app.scripts.ide.as_mut();
    match (app.opened.as_mut().and_then(|o| o.script.editor.as_mut().filter(|_| o.script.shown.is_some())), api_ide) {
        (Some(ed), Some(ide)) => {
            ui.next_size(-1, -1);
            ed.view(ui, ID_DOC_EDITOR, ide.runner.api(), 0);
        }
        (None, Some(ide)) => {
            ide.editor_pane(ui);
        }
        _ => {}
    }
    ui.box_end();
    if let Some(ide) = app.scripts.ide.as_mut() {
        ui.next_size(320, -1);
        ui.box_begin(0, BOX_V, 4);
        ide.panels_pane(ui);
        ui.box_end();
    }
    ui.box_end();
    ui.split_next();
    if let Some(ide) = app.scripts.ide.as_mut() {
        ide.console_pane(ui);
    }
    ui.split_end(&mut split);
    app.scripts.split = split;
    ui.box_end();
    rename_flyout(app, ui);
}

// the row over the editor: the script it shows (the user's or one of the drawing's), Neues
// Skript, Umbenennen, Löschen, Speichern
fn choice_row(app: &mut Diagrammer, ui: &mut Ui) {
    let user = app.scripts.ide.as_ref().map_or(String::new(), |i| i.editor.name.clone());
    let (drawing, names, shown) = match app.opened.as_ref() {
        Some(o) => (o.name.clone(), o.script.names.clone(), o.script.shown.clone()),
        None => (String::new(), Vec::new(), None),
    };
    let mut items: Vec<String> = alloc::vec![format!("{}: {}", t("Eigene Skripte"), user)];
    items.extend(names.iter().map(|n| format!("{drawing}: {n}")));
    let list: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
    let mut sel = shown.as_ref().and_then(|s| names.iter().position(|n| n == s)).map_or(0, |k| k as i32 + 1);
    let old = sel;
    ui.box_begin(0, BOX_H | BOX_XCENTER, 6);
    ui.text(TS_BODY, t("Skript:"));
    ui.next_size(280, 0);
    ui.combobox(ID_CHOICE, &mut sel, &list);
    ui.tooltip(t("Das Skript im Editor: Ihre eigenen Skripte oder eines der Zeichnung"));
    if sel != old {
        choose(app, if sel <= 0 { None } else { names.get(sel as usize - 1).cloned() });
        ui.repass();
    }
    for (k, id) in [SCRIPT_NEW, SCRIPT_RENAME, SCRIPT_DELETE, SCRIPT_SAVE].into_iter().enumerate() {
        let icon = def(id).map_or(0, |d| d.icon);
        if icon != 0 {
            ui.next_icon(icon);
        }
        ui.next_flags(ST_NOFOCUS | if crate::commands::usable(app, id) { 0 } else { ST_DISABLED });
        if ui.button(ID_BUTTONS + k as u32, label(id)) & EV_ACT != 0 {
            ui.cmd_run(id, 0);
        }
        ui.tooltip(&tip(ui, id));
    }
    ui.box_end();
}

// the editor shows another script (None: the user's)
fn choose(app: &mut Diagrammer, name: Option<String>) {
    flush(app);
    let Some(o) = app.opened.as_mut() else { return };
    let ds = &mut o.script;
    match name {
        None => {
            ds.shown = None;
            ds.editor = None;
        }
        Some(n) => {
            let list = script_store::read(&o.doc).scripts;
            let Some(s) = list.iter().find(|s| s.name == n) else { return };
            let ed = Editor::new(&s.name, &s.text);
            let ds = &mut o.script;
            ds.committed = ed.doc.revision();
            ds.editor = Some(ed);
            ds.shown = Some(n);
        }
    }
    o.script.dirty_since = None;
}

// the tool bar for a drawing's script: Ausführen (its set anew, on), Stopp, its state
fn doc_toolbar(app: &mut Diagrammer, ui: &mut Ui) {
    let set = doc_set(app);
    let st = set.and_then(|s| app.scripts.ide.as_ref().and_then(|i| i.runner.state(s)));
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_flags(ST_NOFOCUS);
    if ui.accent_button(ID_DOC_RUN, t("Ausführen")) & EV_ACT != 0 {
        run_doc(app);
        ui.repass();
    }
    ui.tooltip(t("Die Skripte der Zeichnung neu laden und ausführen (F5 im Editor)"));
    let running = matches!(st, Some(SetState::Running | SetState::Waiting | SetState::Paused));
    ui.next_flags(ST_NOFOCUS | if running { 0 } else { ST_DISABLED });
    if ui.button(ID_DOC_STOP, t("Stopp")) & EV_ACT != 0 {
        if let (Some(s), Some(ide)) = (set, app.scripts.ide.as_mut()) {
            ide.runner.stop(s);
            ide.flush();
        }
        ui.repass();
    }
    let state = match st {
        Some(s) => Ide::state_text(s),
        None => t("nicht geladen"),
    };
    ui.text(TS_BODY, &tf("Skripte der Zeichnung: {}", &[state]));
    ui.box_end();
}

// Umbenennen: a small flyout with the new name
fn rename_flyout(app: &mut Diagrammer, ui: &mut Ui) {
    if !ui.popup_is_open(ID_RENAME) {
        app.scripts.rename = None;
    }
    let mut done = 0; // 1 Umbenennen, 2 Abbrechen
    if ui.flyout_begin(ID_RENAME, 0) {
        if let Some((text, why)) = app.scripts.rename.as_mut() {
            ui.box_begin(0, BOX_V | pad(8), 6);
            ui.text(TS_BODY_STRONG, t("Neuer Name des Skripts"));
            ui.next_size(240, 0);
            if ui.textbox(ID_RENAME + 1, None, text, 128) & EV_COMMIT != 0 && ui.focused() == ID_RENAME + 1 {
                done = 1;
            }
            if let Some(m) = why.as_ref() {
                ui.next_size(240, 0);
                ui.text(TS_CAPTION | TX_WRAP, m);
            }
            ui.box_begin(0, BOX_H | BOX_END, 8);
            if ui.accent_button(ID_RENAME + 2, t("Umbenennen")) & EV_ACT != 0 {
                done = 1;
            }
            if ui.button(ID_RENAME + 3, t("Abbrechen")) & EV_ACT != 0 {
                done = 2;
            }
            ui.box_end();
            ui.box_end();
        }
    }
    ui.flyout_end();
    match done {
        1 => {
            let to = app.scripts.rename.as_ref().map(|r| r.0.clone()).unwrap_or_default();
            match rename_script(app, &to) {
                Ok(()) => {
                    app.scripts.rename = None;
                    ui.popup_close();
                }
                Err(m) => {
                    if let Some(r) = app.scripts.rename.as_mut() {
                        r.1 = Some(m);
                    }
                }
            }
            ui.repass();
        }
        2 => {
            app.scripts.rename = None;
            ui.popup_close();
        }
        _ => {}
    }
}

// app -- the editor (GC2): a menu bar and a tool bar (lib/ui's plain ones, as Kritzel has them: GameCAD has a dozen
// tools and a few commands, a ribbon like JFDiagrammer's would hold little more), the plan in a render2d view on the
// left (view.rs), a side panel on the right with the selection's properties, the layers and the findings (panel.rs), a
// status bar with the pointer's coordinates in metres, the scale and what the tool wants next.  The tools (select,
// street, lane, path, river, line, area, point, bridge, measure) live in tools.rs.  Every change goes through `edit`:
// a copy of the plan onto the undo stack, the plan changed, the drawing of the changed items made again.
//
//   gamecad [PLAN.citymap] [--open PLAN] [--camera X Y M_PER_PX] [--no-gpu] [--save-dir DIR]
//   (--camera: the view's first camera, for scripts; --no-gpu: the view paints through render2d's CPU path; --save-dir:
//   where a new plan is saved and exported first)

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use ui::i18n::{t, tf};
use ui::*;

use crate::checks::{self, Report};
use crate::draw::{self, Drawing};
use crate::format as file;
use crate::model::*;
use crate::view::View;

pub const VIEW_ID: u32 = 900;
pub const ID_FILEDLG: u32 = 0x0010_0000;
pub const ID_ASK: u32 = 950;
pub const ID_MSG: u32 = 951;
pub const ID_ABOUT: u32 = 952;
pub const ID_TOOL0: u32 = 1000;
pub const ID_KIND: u32 = 1020;
pub const ID_SNAP0: u32 = 1030;
pub const ID_PANEL: u32 = 2000;

pub const CMD_NEW: u32 = 1;
pub const CMD_OPEN: u32 = 2;
pub const CMD_SAVE: u32 = 3;
pub const CMD_SAVE_AS: u32 = 4;
pub const CMD_EXPORT_JFS: u32 = 5;
pub const CMD_EXPORT_PNG: u32 = 6;
pub const CMD_QUIT: u32 = 7;
pub const CMD_UNDO: u32 = 8;
pub const CMD_REDO: u32 = 9;
pub const CMD_DELETE: u32 = 10;
pub const CMD_CHECK: u32 = 11;
pub const CMD_FIT: u32 = 12;
pub const CMD_WORLD: u32 = 13;
pub const CMD_TOWN: u32 = 14;
pub const CMD_MARKET: u32 = 15;
pub const CMD_ZOOM_IN: u32 = 16;
pub const CMD_ZOOM_OUT: u32 = 17;
pub const CMD_GRID: u32 = 18;
pub const CMD_FINISH: u32 = 19;
pub const CMD_BACK: u32 = 20;
pub const CMD_ABOUT: u32 = 21;
pub const CMD_SELECT_ALL: u32 = 22;
pub const CMD_DERIVE: u32 = 23;
/// the tools: CMD_TOOL + the tool's index
pub const CMD_TOOL: u32 = 40;
/// after the file dialog: arg = what it was for
pub const CMD_FILE_DONE: u32 = 60;

/// the tools, in the order of the tool bar
pub const T_SELECT: i32 = 0;
pub const T_STREET: i32 = 1;
pub const T_LANE: i32 = 2;
pub const T_PATH: i32 = 3;
pub const T_RIVER: i32 = 4;
pub const T_LINE: i32 = 5;
pub const T_AREA: i32 = 6;
pub const T_POINT: i32 = 7;
pub const T_BRIDGE: i32 = 8;
pub const T_MEASURE: i32 = 9;
pub const TOOLS: i32 = 10;

// i18n
pub const TOOL_NAMES: [&str; 10] = ["Auswahl", "Straße", "Gasse", "Weg", "Fluss", "Linie", "Fläche", "Punkt", "Brücke", "Messen"];
pub const TOOL_ICONS: [u32; 10] = [IC_POINTER, IC_LINE, IC_CURVE, IC_PENCIL, IC_DROP, IC_INKING_TOOL, IC_SHAPES, IC_PIN, IC_LINK, IC_RULER];

/// what the area tool draws: (kind, sort)
pub const AREA_KINDS: [(Kind, u8); 24] = [
    (Kind::Parcel, 0), (Kind::Parcel, 1), (Kind::Parcel, 2), (Kind::Parcel, 3), (Kind::Parcel, 4), (Kind::Special, 0), (Kind::Special, 1), (Kind::Special, 2),
    (Kind::Special, 3), (Kind::Special, 4), (Kind::Special, 5), (Kind::Special, 10), (Kind::Square, 0), (Kind::Square, 1), (Kind::Block, 0), (Kind::Green, 0),
    (Kind::Green, 1), (Kind::Green, 2), (Kind::Green, 3), (Kind::Green, 4), (Kind::Green, 5), (Kind::Green, 6), (Kind::Water, 0), (Kind::Water, 3),
];
/// what the line tool draws
pub const LINE_KINDS: [(Kind, u8); 7] = [(Kind::Tram, 0), (Kind::Railway, 0), (Kind::Wall, 0), (Kind::Wall, 1), (Kind::Wall, 3), (Kind::Wall, 4), (Kind::Street, 2)];

/// the snaps of the tool bar: end, middle, intersection, perpendicular, grid
pub const SNAP_BITS: [u32; 4] = [render2d::SNAP_END, render2d::SNAP_MID, render2d::SNAP_INT, render2d::SNAP_PER];
// i18n
pub const SNAP_NAMES: [&str; 5] = ["Endpunkt", "Mitte", "Schnitt", "Lot", "Raster"];

static CMDS: [Command; 33] = [
    Command::new(CMD_NEW, "&Neu", IC_PAGE, MOD_CTRL, b'N' as u32, 0),
    Command::new(CMD_OPEN, "Ö&ffnen…", IC_OPEN_FILE, MOD_CTRL, b'O' as u32, 0),
    Command::new(CMD_SAVE, "&Speichern", IC_SAVE, MOD_CTRL, b'S' as u32, 0),
    Command::new(CMD_SAVE_AS, "Speichern &unter…", IC_SAVE_AS, MOD_CTRL | MOD_SHIFT, b'S' as u32, 0),
    Command::new(CMD_EXPORT_JFS, "Als &JFScript-Modul exportieren…", IC_DOWNLOAD, MOD_CTRL, b'E' as u32, 0),
    Command::new(CMD_EXPORT_PNG, "Ansicht als &Bild exportieren…", IC_PHOTO, 0, 0, 0),
    Command::new(CMD_QUIT, "&Beenden", 0, MOD_CTRL, b'Q' as u32, 0),
    Command::new(CMD_UNDO, "&Rückgängig", IC_UNDO, MOD_CTRL, b'Z' as u32, 0),
    Command::new(CMD_REDO, "&Wiederholen", IC_REDO, MOD_CTRL, b'Y' as u32, 0),
    Command::new(CMD_DELETE, "&Löschen", IC_DELETE, 0, VK_DELETE, 0),
    Command::new(CMD_SELECT_ALL, "Alles aus&wählen", IC_SELECT_ALL, MOD_CTRL, b'A' as u32, 0),
    Command::new(CMD_CHECK, "Plan &prüfen", IC_ACCEPT, 0, VK_F5, 0),
    Command::new(CMD_DERIVE, "Ab&leiten", IC_MAGIC_SELECT, MOD_CTRL, b'D' as u32, 0),
    Command::new(CMD_FIT, "&Ganzer Plan", IC_FIT_PAGE, MOD_CTRL, b'0' as u32, 0),
    Command::new(CMD_WORLD, "Die &Welt", IC_GLOBE, 0, 0, 0),
    Command::new(CMD_TOWN, "Die &Stadt", IC_HOME, 0, 0, 0),
    Command::new(CMD_MARKET, "Der &Markt", IC_PIN, 0, 0, 0),
    Command::new(CMD_ZOOM_IN, "Ver&größern", IC_ZOOM_IN, MOD_CTRL, VK_OEM_PLUS, 0),
    Command::new(CMD_ZOOM_OUT, "Ver&kleinern", IC_ZOOM_OUT, MOD_CTRL, VK_OEM_MINUS, 0),
    Command::new(CMD_GRID, "&Raster", IC_GRID, MOD_CTRL, b'G' as u32, 0),
    Command::new(CMD_FINISH, "Linie &beenden", IC_ACCEPT, 0, VK_RETURN, 0),
    Command::new(CMD_BACK, "Letzten Punkt &zurücknehmen", IC_BACKSPACE, 0, VK_BACK, 0),
    Command::new(CMD_ABOUT, "&Info …", IC_INFO, 0, 0, 0),
    Command::new(CMD_TOOL, "&Auswahl", IC_POINTER, 0, b'V' as u32, 0),
    Command::new(CMD_TOOL + 1, "&Straße", IC_LINE, 0, b'S' as u32, 0),
    Command::new(CMD_TOOL + 2, "&Gasse", IC_CURVE, 0, b'G' as u32, 0),
    Command::new(CMD_TOOL + 3, "&Weg", IC_PENCIL, 0, b'W' as u32, 0),
    Command::new(CMD_TOOL + 4, "&Fluss", IC_DROP, 0, b'F' as u32, 0),
    Command::new(CMD_TOOL + 5, "&Linie", IC_INKING_TOOL, 0, b'L' as u32, 0),
    Command::new(CMD_TOOL + 6, "Flä&che", IC_SHAPES, 0, b'A' as u32, 0),
    Command::new(CMD_TOOL + 7, "&Punkt", IC_PIN, 0, b'P' as u32, 0),
    Command::new(CMD_TOOL + 8, "&Brücke", IC_LINK, 0, b'B' as u32, 0),
    Command::new(CMD_TOOL + 9, "&Messen", IC_RULER, 0, b'M' as u32, 0),
];
static M_FILE: [Mi; 9] = [Mi::Cmd(CMD_NEW), Mi::Cmd(CMD_OPEN), Mi::Cmd(CMD_SAVE), Mi::Cmd(CMD_SAVE_AS), Mi::Sep, Mi::Cmd(CMD_EXPORT_JFS), Mi::Cmd(CMD_EXPORT_PNG), Mi::Sep,
                          Mi::Cmd(CMD_QUIT)];
static M_EDIT: [Mi; 8] = [Mi::Cmd(CMD_UNDO), Mi::Cmd(CMD_REDO), Mi::Sep, Mi::Cmd(CMD_SELECT_ALL), Mi::Cmd(CMD_DELETE), Mi::Sep, Mi::Cmd(CMD_DERIVE),
                          Mi::Cmd(CMD_CHECK)];
static M_DRAW: [Mi; 13] = [Mi::Cmd(CMD_TOOL), Mi::Sep, Mi::Cmd(CMD_TOOL + 1), Mi::Cmd(CMD_TOOL + 2), Mi::Cmd(CMD_TOOL + 3), Mi::Cmd(CMD_TOOL + 4), Mi::Cmd(CMD_TOOL + 5),
                           Mi::Cmd(CMD_TOOL + 6), Mi::Cmd(CMD_TOOL + 7), Mi::Cmd(CMD_TOOL + 8), Mi::Cmd(CMD_TOOL + 9), Mi::Sep, Mi::Cmd(CMD_FINISH)];
static M_VIEW: [Mi; 9] = [Mi::Cmd(CMD_FIT), Mi::Cmd(CMD_WORLD), Mi::Cmd(CMD_TOWN), Mi::Cmd(CMD_MARKET), Mi::Sep, Mi::Cmd(CMD_ZOOM_IN), Mi::Cmd(CMD_ZOOM_OUT), Mi::Sep,
                          Mi::Cmd(CMD_GRID)];
static M_HELP: [Mi; 1] = [Mi::Cmd(CMD_ABOUT)];
static MENUBAR: [Mi; 5] = [Mi::Menu("&Datei", &M_FILE), Mi::Menu("&Bearbeiten", &M_EDIT), Mi::Menu("&Zeichnen", &M_DRAW), Mi::Menu("&Ansicht", &M_VIEW),
                           Mi::Menu("&Hilfe", &M_HELP)];

const DESC: AppDesc = AppDesc { title: "GameCAD", flags: AF_RESIZABLE | AF_GPU_3D, w: 1280, h: 800, min_w: 800, min_h: 520, cmds: &CMDS, menubar: &MENUBAR,
                                ..AppDesc::NONE };

static EXT_PLAN: [&str; 1] = ["citymap=GameCAD-Plan"];
static EXT_JFS: [&str; 1] = ["jfs=JFScript-Modul"];
static EXT_PNG: [&str; 1] = ["png=PNG-Bild"];

/// what the file dialog is for
pub const FD_FOR_OPEN: u32 = 1;
pub const FD_FOR_SAVE: u32 = 2;
pub const FD_FOR_JFS: u32 = 3;
pub const FD_FOR_PNG: u32 = 4;

/// what waits for the answer to "save the changes?"
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Then {
    New,
    Open,
    Quit,
}

/// a drag in the view
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    None,
    /// the left button went down here (px), nothing decided yet; the item under it
    Press([f64; 2], u32),
    /// a selection box from here (px)
    Boxing([f64; 2]),
    /// a grip: the item, its point, the plan before
    Grip(u32, usize),
    /// whole items moved: from this point of the drawing
    Move([f64; 2]),
    /// a pan with the middle or right button: the pointer last
    Pan(i32, i32),
}

pub struct Editor {
    pub plan: Plan,
    pub path: Option<String>,
    pub dirty: bool,
    pub undo: Vec<Plan>,
    pub redo: Vec<Plan>,
    pub view: Rc<RefCell<View>>,
    pub ver: u32,
    pub tool: i32,
    pub area_kind: i32,
    pub point_kind: i32,
    pub line_kind: i32,
    /// end, middle, intersection, perpendicular, grid
    pub snaps: [i32; 5],
    pub sel: Vec<u32>,
    /// the line or area being drawn, the measure's points
    pub draft: Vec<[f64; 2]>,
    pub measure: Vec<[f64; 2]>,
    pub measure_done: bool,
    pub drag: Drag,
    /// the last press was the second of a double click
    pub press_double: bool,
    /// the plan before a drag changed it (pushed onto the undo stack when the drag ends)
    pub before: Option<Plan>,
    /// the pointer over the view (px), in the drawing (snapped), the snap's kind
    pub pointer: Option<[f64; 2]>,
    pub at: [f64; 2],
    pub snapped: Option<Option<render2d::SnapKind>>,
    pub report: Option<Report>,
    pub stale: bool,
    pub finding: i32,
    pub panel_tab: i32,
    pub status: String,
    pub fd_open: Shared<i32>,
    pub fd_for: u32,
    pub fd_path: String,
    pub ask: Shared<i32>,
    pub then: Then,
    /// the save dialog was opened by "save the changes?": after saving, go on with `then`
    pub save_then: bool,
    pub msg: Shared<i32>,
    pub msg_text: String,
    pub about: Shared<i32>,
    /// the camera asked for on the command line, applied once the view has its size
    pub first_cam: Option<render2d::Camera>,
    /// where a plan without a file is saved and exported first (--save-dir; else the working folder)
    pub save_dir: Option<String>,
    pub fitted: bool,
    /// the item whose name is being typed and has its undo step already (u32::MAX: the plan's; 0: none)
    pub name_of: u32,
}

impl Editor {
    pub fn new() -> Editor {
        let mut d = Drawing::new().expect("the drawing's styles and layers are valid");
        let plan = Plan::new();
        let _ = d.world(plan.world, true);
        Editor {
            plan,
            path: None,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            view: Rc::new(RefCell::new(View::new(d))),
            ver: 1,
            tool: T_SELECT,
            area_kind: 0,
            point_kind: 0,
            line_kind: 0,
            snaps: [1, 1, 1, 0, 1],
            sel: Vec::new(),
            draft: Vec::new(),
            measure: Vec::new(),
            measure_done: false,
            drag: Drag::None,
            press_double: false,
            before: None,
            pointer: None,
            at: [0.0, 0.0],
            snapped: None,
            report: None,
            stale: false,
            finding: -1,
            panel_tab: 0,
            status: String::new(),
            fd_open: Shared::new(0),
            fd_for: 0,
            fd_path: String::new(),
            ask: Shared::new(0),
            then: Then::New,
            save_then: false,
            msg: Shared::new(0),
            msg_text: String::new(),
            about: Shared::new(0),
            first_cam: None,
            save_dir: None,
            fitted: false,
            name_of: 0,
        }
    }

    // ---------------------------------------------------------------- the plan and its changes

    /// a plan in place of the current one (new, opened): the drawing anew, the history empty
    pub fn set_plan(&mut self, p: Plan, path: Option<String>) {
        self.plan = p;
        self.path = path;
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.sel.clear();
        self.draft.clear();
        self.drag = Drag::None;
        self.rebuild();
        self.fitted = false;
        self.report = None;
        self.finding = -1;
        self.check();
    }

    /// the whole drawing anew (undo, redo, layers)
    pub fn rebuild(&mut self) {
        {
            let v = self.view.borrow_mut();
            let mut d = v.d.borrow_mut();
            let _ = d.world(self.plan.world, true);
            let _ = d.build(&self.plan);
        }
        self.sel.retain(|id| self.plan.get(*id).is_some());
        self.highlight();
        self.ver += 1;
    }

    /// before a change: the plan onto the undo stack
    pub fn push_undo(&mut self) {
        self.undo.push(self.plan.clone());
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
        self.stale = true;
    }

    /// after items changed (or came or went): their drawing anew
    pub fn changed(&mut self, ids: &[u32]) {
        {
            let v = self.view.borrow_mut();
            let mut d = v.d.borrow_mut();
            for &id in ids {
                let _ = d.sync(&self.plan, id);
            }
        }
        self.sel.retain(|id| self.plan.get(*id).is_some());
        self.highlight();
        self.ver += 1;
        self.dirty = true;
        self.stale = true;
    }

    /// a change: undo, the change, the drawing
    pub fn edit(&mut self, ids: &[u32], f: impl FnOnce(&mut Plan)) {
        self.push_undo();
        f(&mut self.plan);
        self.changed(ids);
    }

    /// the selection's highlight (blue); the chosen finding's first thing orange, as on the inspection sheets
    pub fn highlight(&mut self) {
        let first = match self.report.as_ref().and_then(|r| r.findings.get(self.finding.max(0) as usize)) {
            Some(f) if self.finding >= 0 => f.a,
            _ => 0,
        };
        let v = self.view.borrow_mut();
        let mut d = v.d.borrow_mut();
        d.s.clear_highlights(render2d::HL_SELECTED | render2d::HL_HOVER);
        for &id in &self.sel {
            let es = d.entities(id);
            for e in es {
                let _ = d.s.set_highlight(e, render2d::HL_SELECTED);
            }
        }
        if first != 0 {
            for e in d.entities(first) {
                let b = d.s.highlight(e) | render2d::HL_HOVER;
                let _ = d.s.set_highlight(e, b);
            }
        }
    }

    pub fn select(&mut self, ids: Vec<u32>) {
        self.name_of = 0;
        self.sel = ids;
        self.highlight();
        self.ver += 1;
    }

    pub fn undo_step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(p) = from.pop() else { return };
        to.push(core::mem::replace(&mut self.plan, p));
        self.name_of = 0;
        self.dirty = true;
        self.stale = true;
        self.draft.clear();
        self.rebuild();
    }

    /// (GC3) the derived blocks, parcels and bridges made again (one undo step)
    pub fn derive(&mut self) {
        match crate::derive::derive(&self.plan) {
            Some((d, info)) => {
                if d == self.plan {
                    self.status = tf("Abgeleitet: unverändert ({} Blöcke, {} Parzellen, {} Brücken)", &[&format!("{}", info.blocks), &format!("{}", info.parcels),
                                                                                                         &format!("{}", info.bridges)]);
                    self.ver += 1;
                    return;
                }
                self.push_undo();
                self.plan = d;
                self.rebuild();
                self.check();
                self.status = tf("Abgeleitet: {} Blöcke, {} Parzellen, {} Brücken", &[&format!("{}", info.blocks), &format!("{}", info.parcels), &format!("{}", info.bridges)]);
            }
            None => self.message(String::from(t("Der Plan lässt sich nicht ableiten: lib/geom hat das Wegenetz verweigert."))),
        }
    }

    /// a derived parcel or bridge the user changes is no longer derived: the next derivation keeps it as it is
    pub fn lock(&mut self, ids: &[u32]) {
        for &id in ids {
            if let Some(it) = self.plan.get_mut(id) {
                if it.derived && matches!(it.kind, Kind::Parcel | Kind::Bridge) {
                    it.derived = false;
                }
            }
        }
    }

    /// run the checks
    pub fn check(&mut self) {
        let rep = checks::check(&self.plan);
        self.status = tf("Geprüft: {} Befunde", &[&format!("{}", rep.findings.len())]);
        self.report = Some(rep);
        self.stale = false;
        if self.finding >= 0 && self.report.as_ref().is_some_and(|r| self.finding as usize >= r.findings.len()) {
            self.finding = -1;
        }
        self.ver += 1;
    }

    /// jump to a finding: the camera at its place, its two things selected, its ring shown
    pub fn jump(&mut self, k: usize) {
        let Some(f) = self.report.as_ref().and_then(|r| r.findings.get(k)).cloned() else { return };
        self.finding = k as i32;
        {
            let mut v = self.view.borrow_mut();
            let half = (3.0 * f.r).max(40.0);
            v.fit([f.at[0] - half, f.at[1] - half, f.at[0] + half, f.at[1] + half]);
        }
        let ids: Vec<u32> = [f.a, f.b].into_iter().filter(|&i| i != 0).collect();
        self.select(ids);
    }

    // ---------------------------------------------------------------- files

    pub fn title(&self) -> String {
        let name = self.path.as_deref().map(crate::file_name).unwrap_or(t("Unbenannt"));
        format!("{}{} – GameCAD", name, if self.dirty { " *" } else { "" })
    }

    pub fn open_path(&mut self, path: &str) {
        let Some(bytes) = plat::read_file(path) else {
            self.message(tf("„{}“ lässt sich nicht lesen.", &[path]));
            return;
        };
        match file::read(&bytes) {
            Ok(p) => {
                let n = p.items.len();
                self.set_plan(p, Some(String::from(path)));
                ui_recent(path);
                self.status = tf("Geöffnet: {} ({} Objekte, {} Bytes, FNV-1a {})", &[crate::file_name(path), &format!("{n}"), &format!("{}", bytes.len()),
                                                                                         &format!("{:016x}", draw::fnv(&bytes))]);
            }
            Err(e) => self.message(tf("„{}“ ist kein lesbarer Plan. {}", &[crate::file_name(path), &e.text()])),
        }
    }

    pub fn save_to(&mut self, path: &str) -> bool {
        let text = file::write(&self.plan);
        if !plat::write_file(path, text.as_bytes()) {
            self.message(tf("„{}“ lässt sich nicht schreiben.", &[path]));
            return false;
        }
        self.path = Some(String::from(path));
        self.dirty = false;
        ui_recent(path);
        self.status = tf("Gespeichert: {} ({} Bytes, FNV-1a {})", &[crate::file_name(path), &format!("{}", text.len()), &format!("{:016x}", draw::fnv(text.as_bytes()))]);
        self.ver += 1;
        true
    }

    pub fn message(&mut self, s: String) {
        self.msg_text = s;
        self.msg.set(1);
    }

    fn file_dialog(&mut self, purpose: u32) {
        self.fd_for = purpose;
        self.save_then = false;
        let fresh = match &self.save_dir {
            Some(d) => format!("{}/plan", d.trim_end_matches(['/', '\\'])),
            None => String::from("plan"),
        };
        let base = self.path.as_deref().map(|p| String::from(p.trim_end_matches(".citymap"))).unwrap_or(fresh);
        self.fd_path = match purpose {
            FD_FOR_SAVE => format!("{base}.citymap"),
            FD_FOR_JFS => {
                let dir = self.path.as_deref().and_then(|p| p.rfind(['/', '\\']).map(|i| String::from(&p[..i + 1])))
                              .or_else(|| self.save_dir.as_ref().map(|d| format!("{}/", d.trim_end_matches(['/', '\\'])))).unwrap_or_default();
                format!("{dir}citymap.jfs")
            }
            FD_FOR_PNG => format!("{base}.png"),
            _ => self.path.clone().or_else(|| self.save_dir.as_ref().map(|d| format!("{}/", d.trim_end_matches(['/', '\\'])))).unwrap_or_default(),
        };
        self.fd_open.set(1);
    }

    fn file_done(&mut self, ui: &mut Ui, purpose: u32) {
        let path = self.fd_path.clone();
        match purpose {
            FD_FOR_OPEN => self.open_path(&path),
            FD_FOR_SAVE => {
                let p = if path.ends_with(&format!(".{}", file::EXT)) { path } else { format!("{path}.{}", file::EXT) };
                // (saved on the way to a new plan, another one or quitting: on to it)
                if self.save_to(&p) && core::mem::take(&mut self.save_then) {
                    self.go_on(ui);
                }
            }
            FD_FOR_JFS => {
                let rep = checks::check(&self.plan);
                let src = self.path.as_deref().map(crate::file_name).unwrap_or("plan.citymap");
                let text = crate::export::jfs(&self.plan, &rep, src);
                if plat::write_file(&path, text.as_bytes()) {
                    self.status = tf("Exportiert: {} ({} Bytes; {} Befunde im Plan)", &[crate::file_name(&path), &format!("{}", text.len()), &format!("{}", rep.findings.len())]);
                } else {
                    self.message(tf("„{}“ lässt sich nicht schreiben.", &[&path]));
                }
            }
            FD_FOR_PNG => {
                let (cam, size) = {
                    let v = self.view.borrow();
                    (v.cam, v.size)
                };
                let (w, h) = (size.0.max(64) * 2, size.1.max(64) * 2);
                let mut c2 = cam;
                c2.scale = cam.scale / 2.0;
                let title = if self.plan.name.is_empty() { String::from("GameCAD") } else { self.plan.name.clone() };
                match draw::picture(&self.plan, &c2, w, h, &title).ok().and_then(|img| draw::png(&img, w, h)) {
                    Some(b) if plat::write_file(&path, &b) => self.status = tf("Bild exportiert: {} ({} × {})", &[crate::file_name(&path), &format!("{w}"), &format!("{h}")]),
                    _ => self.message(tf("„{}“ lässt sich nicht schreiben.", &[&path])),
                }
            }
            _ => {}
        }
    }

    /// do what waited for the changes' fate
    fn go_on(&mut self, ui: &mut Ui) {
        match self.then {
            Then::New => self.set_plan(Plan::new(), None),
            Then::Open => self.file_dialog(FD_FOR_OPEN),
            Then::Quit => {
                self.dirty = false;
                ui.quit();
            }
        }
    }

    fn maybe(&mut self, ui: &mut Ui, then: Then) {
        self.then = then;
        if self.dirty {
            self.ask.set(1);
        } else {
            self.go_on(ui);
        }
    }

    // ---------------------------------------------------------------- the frame

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.next_size(-1, 44);
        ui.box_begin(0, BOX_H | BOX_XCENTER | PAD_4, 2);
        ui.cmd_button(CMD_NEW, ST_ICON_ONLY | ST_SUBTLE);
        ui.cmd_button(CMD_OPEN, ST_ICON_ONLY | ST_SUBTLE);
        ui.cmd_button(CMD_SAVE, ST_ICON_ONLY | ST_SUBTLE);
        ui.cmd_button(CMD_UNDO, ST_ICON_ONLY | ST_SUBTLE);
        ui.cmd_button(CMD_REDO, ST_ICON_ONLY | ST_SUBTLE);
        ui.separator();
        let before = self.tool;
        for k in 0..TOOLS {
            ui.tool_button(ID_TOOL0 + k as u32, TOOL_ICONS[k as usize], t(TOOL_NAMES[k as usize]), &mut self.tool, k);
            ui.tooltip(&format!("{} ({})", t(TOOL_NAMES[k as usize]), ui.accel_text(CMD_TOOL + k as u32)));
        }
        if self.tool != before {
            self.tool_changed(before);
        }
        // the kind of the area, point and line tools
        let labels: Vec<String> = match self.tool {
            T_AREA => AREA_KINDS.iter().map(|(k, s)| kind_label(*k, *s)).collect(),
            T_POINT => POINT_KIND.iter().map(|s| String::from(t(s.label))).collect(),
            T_LINE => LINE_KINDS.iter().map(|(k, s)| kind_label(*k, *s)).collect(),
            _ => Vec::new(),
        };
        if !labels.is_empty() {
            let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
            let sel = match self.tool {
                T_AREA => &mut self.area_kind,
                T_POINT => &mut self.point_kind,
                _ => &mut self.line_kind,
            };
            ui.next_size(170, 0);
            ui.combobox(ID_KIND, sel, &refs);
        }
        ui.spacer(-1);
        ui.text(TS_CAPTION | TX_SECONDARY, t("Fang:"));
        for k in 0..5 {
            ui.toggle_button(ID_SNAP0 + k as u32, t(SNAP_NAMES[k]), &mut self.snaps[k]);
        }
        ui.separator();
        ui.cmd_button(CMD_DERIVE, ST_SUBTLE);
        ui.cmd_button(CMD_CHECK, ST_SUBTLE);
        ui.box_end();
    }

    fn tool_changed(&mut self, _before: i32) {
        self.draft.clear();
        self.measure.clear();
        self.measure_done = false;
        self.drag = Drag::None;
        self.status = String::from(self.hint());
        self.ver += 1;
    }

    /// what the tool wants next
    pub fn hint(&self) -> &'static str {
        match self.tool {
            T_SELECT => t("Klick wählt (Umschalt: dazu), Ziehen: Rahmen; Griffe ziehen; Entf löscht"),
            T_AREA => t("Klicks setzen die Ecken; Doppelklick oder Eingabe schließt die Fläche, Esc bricht ab"),
            T_POINT => t("Klick setzt den Punkt"),
            T_BRIDGE => t("Klick auf einen Weg, wo er ein Wasser kreuzt"),
            T_MEASURE => t("Klicks messen eine Strecke; Doppelklick beendet, Esc löscht"),
            _ => t("Klicks setzen die Punkte der Mittellinie; Doppelklick oder Eingabe beendet, Rücktaste nimmt den letzten zurück"),
        }
    }

    fn statusbar(&mut self, ui: &mut Ui) {
        ui.statusbar_begin();
        let (cam, over) = {
            let v = self.view.borrow();
            (v.cam, self.pointer.is_some())
        };
        let xy = if over { format!("x {} m   y {} m", fmt_m(self.at[0]), fmt_m(self.at[1])) } else { String::new() };
        ui.next_size(210, 0);
        ui.text(TS_CAPTION, &xy);
        ui.next_size(150, 0);
        ui.text(TS_CAPTION | TX_SECONDARY, &tf("1 px = {} m", &[&fmt_m(cam.scale)]));
        let snap = match self.snapped {
            Some(Some(k)) => snap_name(k),
            Some(None) => t("Raster"),
            None => "",
        };
        ui.next_size(110, 0);
        ui.text(TS_CAPTION | TX_SECONDARY, snap);
        let msg = if self.status.is_empty() { String::from(self.hint()) } else { self.status.clone() };
        ui.next_size(-1, 0);
        ui.text(TS_CAPTION, &msg);
        let n = self.plan.items.len();
        let f = self.report.as_ref().map_or(0, |r| r.findings.len());
        let right = tf("{} Objekte · {} Befunde{}", &[&format!("{n}"), &format!("{f}"), if self.stale { t(" (veraltet)") } else { "" }]);
        ui.text(TS_CAPTION | TX_SECONDARY, &right);
        ui.statusbar_end();
    }

    fn dialogs(&mut self, ui: &mut Ui) {
        let exts: &[&str] = match self.fd_for {
            FD_FOR_JFS => &EXT_JFS,
            FD_FOR_PNG => &EXT_PNG,
            _ => &EXT_PLAN,
        };
        let mode = if self.fd_for == FD_FOR_OPEN { FD_OPEN } else { FD_SAVE };
        let open = self.fd_open.clone();
        if ui.filedlg(ID_FILEDLG, mode, &open, &mut self.fd_path, 2048, exts) & EV_ACT != 0 {
            ui.cmd_run(CMD_FILE_DONE, self.fd_for);
        }
        let ask = self.ask.clone();
        if ui.dialog_begin(ID_ASK, t("Änderungen speichern?"), &ask) {
            ui.text(TS_BODY | TX_WRAP, &tf("Der Plan „{}“ hat ungespeicherte Änderungen.", &[self.path.as_deref().map(crate::file_name).unwrap_or(t("Unbenannt"))]));
            match ui.dialog_buttons(Some(t("Speichern")), Some(t("Nicht speichern")), Some(t("Abbrechen"))) {
                DLG_PRIMARY => {
                    let saved = match self.path.clone() {
                        Some(p) => self.save_to(&p),
                        None => {
                            self.file_dialog(FD_FOR_SAVE);
                            self.save_then = true;
                            false
                        }
                    };
                    if saved {
                        self.go_on(ui);
                    }
                }
                DLG_SECONDARY => {
                    self.dirty = false;
                    self.go_on(ui);
                }
                _ => {}
            }
        }
        ui.dialog_end();
        let msg = self.msg.clone();
        if ui.dialog_begin(ID_MSG, "GameCAD", &msg) {
            ui.next_size(460, 0);
            ui.text(TS_BODY | TX_WRAP, &self.msg_text.clone());
            ui.dialog_buttons(None, None, Some(t("OK")));
        }
        ui.dialog_end();
        let about = self.about.clone();
        if ui.dialog_begin(ID_ABOUT, t("Über GameCAD"), &about) {
            ui.text(TS_BODY, &tf("GameCAD, Version {}", &[crate::APP_VERSION]));
            ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Ein kleines CAD, um die Stadt von Spiel 2 in 2D zu zeichnen und zu planen."));
            ui.text(TS_CAPTION | TX_SECONDARY, &tf("Erstellt mit JFLib {}", &[ui::VERSION]));
            ui.dialog_buttons(None, None, Some(t("Schließen")));
        }
        ui.dialog_end();
    }

    fn cmd_states(&mut self, ui: &mut Ui) {
        ui.cmd_state(CMD_UNDO, if self.undo.is_empty() { CF_DISABLED } else { 0 });
        ui.cmd_state(CMD_REDO, if self.redo.is_empty() { CF_DISABLED } else { 0 });
        ui.cmd_state(CMD_DELETE, if self.sel.is_empty() { CF_DISABLED } else { 0 });
        ui.cmd_state(CMD_GRID, if self.view.borrow().grid { CF_CHECKED } else { 0 });
        ui.cmd_state(CMD_MARKET, if self.plan.of(Kind::Square).any(|s| s.sub == 1) { 0 } else { CF_DISABLED });
        for k in 0..TOOLS {
            ui.cmd_state(CMD_TOOL + k as u32, if self.tool == k { CF_CHECKED } else { 0 });
        }
        let drawing = !self.draft.is_empty() || !self.measure.is_empty();
        ui.cmd_state(CMD_FINISH, if drawing { 0 } else { CF_DISABLED });
        ui.cmd_state(CMD_BACK, if self.draft.is_empty() { CF_DISABLED } else { 0 });
    }
}

/// a kind's and sort's label, translated
pub fn kind_label(k: Kind, s: u8) -> String {
    let i = k.info();
    match i.subs.get(s as usize) {
        Some(x) if k != Kind::Point => format!("{}: {}", t(i.label), t(x.label)),
        Some(x) => String::from(t(x.label)),
        None => String::from(t(i.label)),
    }
}

/// metres with two decimals, a decimal comma in German
pub fn fmt_m(x: f64) -> String {
    let s = file::num(x);
    if i18n::language() == i18n::LANG_DE { s.replace('.', ",") } else { s }
}

fn snap_name(k: render2d::SnapKind) -> &'static str {
    use render2d::SnapKind::*;
    match k {
        Endpoint => t("Endpunkt"),
        Midpoint => t("Mitte"),
        Intersection => t("Schnitt"),
        Perpendicular => t("Lot"),
        _ => t("Fang"),
    }
}

fn ui_recent(path: &str) {
    let _ = plat::recent_add(path);
}

impl App for Editor {
    fn init(&mut self, _ui: &mut Ui) -> bool {
        let args = plat::args();
        let mut f = plat::arg_value("--open");
        if f.is_none() {
            f = args.iter().skip(1).find(|a| a.ends_with(".citymap")).cloned();
        }
        self.save_dir = plat::arg_value("--save-dir");
        if let Some(i) = args.iter().position(|a| a == "--camera") {
            let num = |k: usize| args.get(i + k).and_then(|s| s.parse::<f64>().ok());
            if let (Some(x), Some(y), Some(s)) = (num(1), num(2), num(3)) {
                if s > 0.0 {
                    self.first_cam = Some(render2d::Camera::new([x, y], s));
                }
            }
        }
        if let Some(p) = f {
            self.open_path(&p);
        }
        if self.report.is_none() {
            self.check();
        }
        self.status = String::new();
        true
    }

    fn frame(&mut self, ui: &mut Ui) {
        ui.set_title(&self.title());
        self.cmd_states(ui);
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V, 0);
        ui.next_size(-1, 32);
        ui.box_begin(0, BOX_H | BOX_XCENTER, 0);
        ui.menubar(None);
        ui.box_end();
        self.toolbar(ui);
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_H, 0);
        self.canvas(ui);
        ui.next_size(320, -1);
        ui.box_begin(ID_PANEL, BOX_V | PAD_8, 6);
        crate::panel::panel(self, ui);
        ui.box_end();
        ui.box_end();
        self.statusbar(ui);
        ui.box_end();
        self.dialogs(ui);
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        match id {
            CMD_NEW => self.maybe(ui, Then::New),
            CMD_OPEN => self.maybe(ui, Then::Open),
            CMD_SAVE => match self.path.clone() {
                Some(p) => {
                    self.save_to(&p);
                }
                None => self.file_dialog(FD_FOR_SAVE),
            },
            CMD_SAVE_AS => self.file_dialog(FD_FOR_SAVE),
            CMD_EXPORT_JFS => self.file_dialog(FD_FOR_JFS),
            CMD_EXPORT_PNG => self.file_dialog(FD_FOR_PNG),
            CMD_FILE_DONE => self.file_done(ui, arg),
            CMD_QUIT => self.maybe(ui, Then::Quit),
            UIC_CLOSE => {
                if self.dirty {
                    self.then = Then::Quit;
                    self.ask.set(1);
                    return true;
                }
                return false;
            }
            CMD_UNDO => self.undo_step(true),
            CMD_REDO => self.undo_step(false),
            CMD_DELETE => self.delete_selection(),
            CMD_SELECT_ALL => {
                let all: Vec<u32> = self.plan.items.iter().map(|i| i.id).collect();
                self.select(all);
            }
            CMD_CHECK => {
                self.check();
                self.panel_tab = 2;
            }
            CMD_DERIVE => self.derive(),
            CMD_FIT | CMD_WORLD | CMD_TOWN | CMD_MARKET => {
                let view = match id {
                    CMD_WORLD => "world",
                    CMD_TOWN => "town",
                    CMD_MARKET => "market",
                    _ => "all",
                };
                if let Some((b, _)) = crate::sheet::view_box(&self.plan, view) {
                    self.view.borrow_mut().fit(b);
                    self.ver += 1;
                }
            }
            CMD_ZOOM_IN | CMD_ZOOM_OUT => {
                let mut v = self.view.borrow_mut();
                let (w, h) = (v.size.0 as f64, v.size.1 as f64);
                v.wheel(0.5 * w, 0.5 * h, if id == CMD_ZOOM_IN { 480 } else { -480 });
                self.ver += 1;
            }
            CMD_GRID => {
                let mut v = self.view.borrow_mut();
                v.grid = !v.grid;
                self.ver += 1;
            }
            CMD_FINISH => self.finish(),
            CMD_BACK => {
                self.draft.pop();
                self.ver += 1;
            }
            CMD_ABOUT => self.about.set(1),
            UIC_ESCAPE => self.escape(),
            _ if (CMD_TOOL..CMD_TOOL + TOOLS as u32).contains(&id) => {
                let before = self.tool;
                self.tool = (id - CMD_TOOL) as i32;
                if before != self.tool {
                    self.tool_changed(before);
                }
            }
            UIC_TIMER => return false,
            _ => return false,
        }
        ui.invalidate();
        true
    }
}

pub fn launch() -> i32 {
    // (--no-gpu: no device anywhere, the view paints through render2d's CPU path: the scripts' pictures are the same
    // on every machine)
    if plat::args().iter().any(|a| a == "--no-gpu") {
        plat::setenv("jfgui_GPU", Some("0"));
    }
    ui::launch(&DESC.translated(), Editor::new(), &style::STYLE)
}

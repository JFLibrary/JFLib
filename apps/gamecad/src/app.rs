// app -- the editor (GC2), in JFDiagrammer's look (the NetLab style, a ribbon, a backstage, docked panes; shell.rs,
// ribbon.rs, backstage.rs, icons.rs): the plan in a render2d view (view.rs), the panes Eigenschaften, Ebenen and
// Befunde (panel.rs), a status bar.  The tools (select, street, lane, path, river, line, area, point, bridge, measure)
// live in tools.rs.  Every change goes through `edit`: a copy of the plan onto the undo stack, the plan changed, the
// drawing of the changed items made again.  Every command is in CMDS with its label, icons and shortcut: the ribbon,
// the quick access toolbar and the backstage draw them, the keys run them.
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
pub const CMD_CUT: u32 = 24;
pub const CMD_COPY: u32 = 25;
pub const CMD_PASTE: u32 = 26;
pub const CMD_OLDTOWN: u32 = 27;
pub const CMD_LABELS: u32 = 28;
pub const CMD_PANE_PROPS: u32 = 29;
pub const CMD_PANE_LAYERS: u32 = 30;
pub const CMD_PANE_FINDINGS: u32 = 31;
pub const CMD_NEXT: u32 = 32;
pub const CMD_PREV: u32 = 33;
pub const CMD_SHEET: u32 = 34;
pub const CMD_LOCK: u32 = 35;
pub const CMD_UNLOCK: u32 = 36;
pub const CMD_LAYERS: u32 = 37;
/// the tools: CMD_TOOL + the tool's index
pub const CMD_TOOL: u32 = 40;
/// after the file dialog: arg = what it was for
pub const CMD_FILE_DONE: u32 = 60;
/// the snaps: end, middle, intersection, perpendicular, grid
pub const CMD_SNAP: u32 = 70;
/// the draw tools by kind: their menus (Parzelle, Platz, Grün, Sonderbau, Wasserfläche, Punkt, Mauer) and buttons
pub const CMD_PARCEL: u32 = 80;
pub const CMD_SQUARE: u32 = 81;
pub const CMD_BLOCK: u32 = 82;
pub const CMD_GREEN: u32 = 83;
pub const CMD_SPECIAL: u32 = 84;
pub const CMD_WATER: u32 = 85;
pub const CMD_POINT: u32 = 86;
pub const CMD_WALL: u32 = 87;
pub const CMD_COUNTRY: u32 = 88;
pub const CMD_TRAM: u32 = 89;
pub const CMD_RAILWAY: u32 = 90;
/// a menu row: the area tool with AREA_KINDS[arg], the point tool with POINT_KIND[arg], the line tool with
/// LINE_KINDS[arg], the layer KINDS[arg] shown or hidden, a new plan from draft arg (1, 2)
pub const CMD_AREA_KIND: u32 = 100;
pub const CMD_POINT_KIND: u32 = 101;
pub const CMD_LINE_KIND: u32 = 102;
pub const CMD_LAYER: u32 = 103;
pub const CMD_NEW_FROM: u32 = 104;

/// the tools, in the order of their commands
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

/// what the area tool draws: (kind, sort); the first a parcel to live in
pub const AREA_KINDS: [(Kind, u8); 33] = [
    (Kind::Parcel, 0), (Kind::Parcel, 1), (Kind::Parcel, 2), (Kind::Parcel, 3), (Kind::Parcel, 4),
    (Kind::Special, 0), (Kind::Special, 1), (Kind::Special, 2), (Kind::Special, 3), (Kind::Special, 4), (Kind::Special, 5), (Kind::Special, 6),
    (Kind::Special, 7), (Kind::Special, 8), (Kind::Special, 9), (Kind::Special, 10),
    (Kind::Square, 0), (Kind::Square, 1), (Kind::Square, 2), (Kind::Square, 3), (Kind::Square, 4), (Kind::Block, 0),
    (Kind::Green, 0), (Kind::Green, 1), (Kind::Green, 2), (Kind::Green, 3), (Kind::Green, 4), (Kind::Green, 5), (Kind::Green, 6),
    (Kind::Water, 0), (Kind::Water, 1), (Kind::Water, 2), (Kind::Water, 3),
];
/// what the line tool draws
pub const LINE_KINDS: [(Kind, u8); 8] = [(Kind::Tram, 0), (Kind::Railway, 0), (Kind::Wall, 0), (Kind::Wall, 1), (Kind::Wall, 2), (Kind::Wall, 3), (Kind::Wall, 4),
                                         (Kind::Street, 2)];

/// the snaps: end, middle, intersection, perpendicular (grid: the fifth)
pub const SNAP_BITS: [u32; 4] = [render2d::SNAP_END, render2d::SNAP_MID, render2d::SNAP_INT, render2d::SNAP_PER];

use crate::icons::*;

// (labels without '&': the ribbon's key tips are made from them)
static CMDS: [Command; 69] = [
    Command::new(CMD_NEW, "Neu", GC_NEW, MOD_CTRL, b'N' as u32, 0),
    Command::new(CMD_OPEN, "Öffnen…", GC_OPEN, MOD_CTRL, b'O' as u32, 0),
    Command::new(CMD_SAVE, "Speichern", GC_SAVE, MOD_CTRL, b'S' as u32, 0),
    Command::new(CMD_SAVE_AS, "Speichern unter…", GC_SAVE, MOD_CTRL | MOD_SHIFT, b'S' as u32, 0),
    Command::new(CMD_EXPORT_JFS, "Als JFScript-Modul exportieren…", GC_DATA_EXPORT, MOD_CTRL, b'E' as u32, 0),
    Command::new(CMD_EXPORT_PNG, "Ansicht als Bild exportieren…", GC_PICTURES, 0, 0, 0),
    Command::new(CMD_QUIT, "Beenden", 0, MOD_CTRL, b'Q' as u32, 0),
    Command::new(CMD_UNDO, "Rückgängig", GC_UNDO, MOD_CTRL, b'Z' as u32, 0),
    Command::new(CMD_REDO, "Wiederholen", GC_REDO, MOD_CTRL, b'Y' as u32, 0),
    Command::new(CMD_DELETE, "Löschen", GC_DELETE, 0, VK_DELETE, 0),
    Command::new(CMD_SELECT_ALL, "Alles auswählen", GC_SELECT_ALL, MOD_CTRL, b'A' as u32, 0),
    Command::new(CMD_CUT, "Ausschneiden", GC_CUT, MOD_CTRL, b'X' as u32, 0),
    Command::new(CMD_COPY, "Kopieren", GC_COPY, MOD_CTRL, b'C' as u32, 0),
    Command::new(CMD_PASTE, "Einfügen", GC_PASTE, MOD_CTRL, b'V' as u32, 0),
    Command::new(CMD_CHECK, "Plan prüfen", GC_RULES_CHECK, 0, VK_F5, 0),
    Command::new(CMD_NEXT, "Nächster Befund", GC_FINDING_NEXT, 0, VK_F8, 0),
    Command::new(CMD_PREV, "Vorheriger Befund", GC_FINDING_PREV, MOD_SHIFT, VK_F8, 0),
    Command::new(CMD_SHEET, "Prüfbogen speichern…", GC_SHEET, 0, 0, 0),
    Command::new(CMD_DERIVE, "Ableiten", GC_DERIVE, MOD_CTRL, b'D' as u32, 0),
    Command::new(CMD_LOCK, "Sperren", GC_LOCK, 0, 0, 0),
    Command::new(CMD_UNLOCK, "Freigeben", GC_UNLOCK, 0, 0, 0),
    Command::new(CMD_FIT, "Ganzer Plan", GC_ZOOM, MOD_CTRL, b'0' as u32, 0),
    Command::new(CMD_WORLD, "Die Welt", GC_WORLD, 0, 0, 0),
    Command::new(CMD_TOWN, "Die Stadt", GC_TOWN, 0, 0, 0),
    Command::new(CMD_OLDTOWN, "Die Altstadt", GC_OLDTOWN, 0, 0, 0),
    Command::new(CMD_MARKET, "Der Markt", GC_MARKET, 0, 0, 0),
    Command::new(CMD_ZOOM_IN, "Vergrößern", GC_ZOOM_IN, MOD_CTRL, VK_OEM_PLUS, 0),
    Command::new(CMD_ZOOM_OUT, "Verkleinern", GC_ZOOM_OUT, MOD_CTRL, VK_OEM_MINUS, 0),
    Command::new(CMD_GRID, "Raster", GC_GRID, MOD_CTRL, b'G' as u32, 0),
    Command::new(CMD_LABELS, "Namen", GC_LABELS, 0, 0, 0),
    Command::new(CMD_LAYERS, "Ebenen", GC_LAYER_PROPERTIES, 0, 0, 0),
    Command::new(CMD_PANE_PROPS, "Eigenschaften", GC_SHAPE_DATA, 0, 0, 0),
    Command::new(CMD_PANE_LAYERS, "Ebenen|Bereich", GC_LAYER_PROPERTIES, 0, 0, 0),
    Command::new(CMD_PANE_FINDINGS, "Befunde", GC_ISSUES_WINDOW, 0, 0, 0),
    Command::new(CMD_FINISH, "Linie beenden", GC_FINISH, 0, VK_RETURN, 0),
    Command::new(CMD_BACK, "Punkt zurücknehmen", GC_POINT_BACK, 0, VK_BACK, 0),
    Command::new(CMD_ABOUT, "Info", 0, 0, 0, 0),
    Command::new(CMD_TOOL, "Auswahl", GC_POINTER, 0, b'V' as u32, 0),
    Command::new(CMD_TOOL + 1, "Straße", GC_STREET, 0, b'S' as u32, 0),
    Command::new(CMD_TOOL + 2, "Gasse", GC_LANE, 0, b'G' as u32, 0),
    Command::new(CMD_TOOL + 3, "Weg", GC_PATH, 0, b'W' as u32, 0),
    Command::new(CMD_TOOL + 4, "Fluss", GC_RIVER, 0, b'F' as u32, 0),
    Command::new(CMD_TOOL + 5, "Linie", GC_WALL, 0, b'L' as u32, 0),
    Command::new(CMD_TOOL + 6, "Fläche", GC_PARCEL, 0, b'A' as u32, 0),
    Command::new(CMD_TOOL + 7, "Punkt", GC_POINT, 0, b'P' as u32, 0),
    Command::new(CMD_TOOL + 8, "Brücke", GC_BRIDGE, 0, b'B' as u32, 0),
    Command::new(CMD_TOOL + 9, "Messen", GC_DIMENSION, 0, b'M' as u32, 0),
    Command::new(CMD_SNAP, "Endpunkt", 0, 0, 0, 0),
    Command::new(CMD_SNAP + 1, "Mitte", 0, 0, 0, 0),
    Command::new(CMD_SNAP + 2, "Schnitt", 0, 0, 0, 0),
    Command::new(CMD_SNAP + 3, "Lot", 0, 0, 0, 0),
    Command::new(CMD_SNAP + 4, "Raster|Fang", 0, 0, 0, 0),
    Command::new(CMD_PARCEL, "Parzelle", GC_PARCEL, 0, 0, 0),
    Command::new(CMD_SQUARE, "Platz", GC_SQUARE, 0, 0, 0),
    Command::new(CMD_BLOCK, "Baublock", GC_BLOCK, 0, 0, 0),
    Command::new(CMD_GREEN, "Grün und Land", GC_GREEN, 0, 0, 0),
    Command::new(CMD_SPECIAL, "Sonderbau", GC_SPECIAL, 0, 0, 0),
    Command::new(CMD_WATER, "Wasserfläche", GC_WATER, 0, 0, 0),
    Command::new(CMD_POINT, "Punkt|Art", GC_POINT, 0, 0, 0),
    Command::new(CMD_WALL, "Mauer", GC_WALL, 0, 0, 0),
    Command::new(CMD_COUNTRY, "Landstraße", GC_COUNTRY_ROAD, 0, 0, 0),
    Command::new(CMD_TRAM, "Straßenbahn", GC_TRAM, 0, 0, 0),
    Command::new(CMD_RAILWAY, "Eisenbahn", GC_RAILWAY, 0, 0, 0),
    Command::new(CMD_AREA_KIND, "Fläche|Art", 0, 0, 0, CF_HIDDEN),
    Command::new(CMD_POINT_KIND, "Punkt|Art", 0, 0, 0, CF_HIDDEN),
    Command::new(CMD_LINE_KIND, "Linie|Art", 0, 0, 0, CF_HIDDEN),
    Command::new(CMD_LAYER, "Ebene", 0, 0, 0, CF_HIDDEN),
    Command::new(CMD_NEW_FROM, "Neu aus Entwurf", 0, 0, 0, CF_HIDDEN),
    Command::new(CMD_FILE_DONE, "Datei", 0, 0, 0, CF_HIDDEN),
];

/// the large (32 px) icon of a command, else its small one
pub fn large(id: u32) -> u32 {
    match id {
        CMD_NEW => GC_NEW_L,
        CMD_OPEN => GC_OPEN_L,
        CMD_SAVE => GC_SAVE_L,
        CMD_SAVE_AS => GC_SAVE_AS_L,
        CMD_EXPORT_JFS => GC_DATA_EXPORT_L,
        CMD_EXPORT_PNG => GC_PICTURES_L,
        CMD_PASTE => GC_PASTE_L,
        CMD_CHECK => GC_CHECK_DIAGRAM_L,
        CMD_SHEET => GC_SHEET_L,
        CMD_NEXT => GC_FINDING_NEXT_L,
        CMD_PREV => GC_FINDING_PREV_L,
        CMD_DERIVE => GC_DERIVE_L,
        CMD_LOCK => GC_LOCK_L,
        CMD_UNLOCK => GC_UNLOCK_L,
        CMD_FIT => GC_ZOOM_L,
        CMD_WORLD => GC_WORLD_L,
        CMD_TOWN => GC_TOWN_L,
        CMD_OLDTOWN => GC_OLDTOWN_L,
        CMD_MARKET => GC_MARKET_L,
        CMD_TOOL => GC_POINTER_L,
        x if x == CMD_TOOL + 1 => GC_STREET_L,
        x if x == CMD_TOOL + 2 => GC_LANE_L,
        x if x == CMD_TOOL + 3 => GC_PATH_L,
        x if x == CMD_TOOL + 4 => GC_RIVER_L,
        x if x == CMD_TOOL + 6 => GC_PARCEL_L,
        x if x == CMD_TOOL + 7 => GC_POINT_L,
        x if x == CMD_TOOL + 8 => GC_BRIDGE_L,
        x if x == CMD_TOOL + 9 => GC_DIMENSION_L,
        CMD_PARCEL => GC_PARCEL_L,
        CMD_SQUARE => GC_SQUARE_L,
        CMD_SPECIAL => GC_SPECIAL_L,
        CMD_WATER => GC_WATER_L,
        CMD_POINT => GC_POINT_L,
        _ => icon(id),
    }
}

fn cmd(id: u32) -> Option<&'static Command> {
    CMDS.iter().find(|c| c.id == id && c.id != 0)
}

/// the small icon of a command
pub fn icon(id: u32) -> u32 {
    cmd(id).map_or(0, |c| c.icon)
}

/// a command's label in the current language (a context after '|' left out)
pub fn label(id: u32) -> &'static str {
    let l = t(cmd(id).map_or("", |c| c.label));
    l.split('|').next().unwrap_or(l)
}

/// the QuickInfo of a command: its label and its shortcut
pub fn tip(ui: &Ui, id: u32) -> String {
    let keys = ui.accel_text(id);
    if keys.is_empty() { String::from(label(id)) } else { format!("{} ({})", label(id), keys) }
}

const DESC: AppDesc = AppDesc { title: "GameCAD", flags: AF_RESIZABLE | AF_GPU_3D | AF_CUSTOM_TITLEBAR, w: 1280, h: 800, min_w: 800, min_h: 520, cmds: &CMDS,
                                ..AppDesc::NONE };

static EXT_PLAN: [&str; 1] = ["citymap=GameCAD-Plan"];
static EXT_JFS: [&str; 1] = ["jfs=JFScript-Modul"];
static EXT_PNG: [&str; 1] = ["png=PNG-Bild"];
static EXT_TXT: [&str; 1] = ["txt=Prüfung (Text)"];

/// what the file dialog is for
pub const FD_FOR_OPEN: u32 = 1;
pub const FD_FOR_SAVE: u32 = 2;
pub const FD_FOR_JFS: u32 = 3;
pub const FD_FOR_PNG: u32 = 4;
pub const FD_FOR_SHEET: u32 = 5;

/// what waits for the answer to "save the changes?"
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Then {
    New,
    /// a new plan from a draft built in (1, 2)
    NewFrom(u8),
    Open,
    /// the plan in then_path
    OpenPath,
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
    /// the register shown in the ribbon (ribbon.rs: REG_*), the backstage's page while it is shown
    pub reg: i32,
    pub backstage: Option<usize>,
    /// the docked panes (shell.rs)
    pub panes: DockState,
    pub icons: Option<crate::icons::Icons>,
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
    /// a plan chosen from the recent ones, opened after the question about the changes
    pub then_path: String,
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
            reg: crate::ribbon::REG_START,
            backstage: None,
            panes: crate::shell::initial(),
            icons: None,
            status: String::new(),
            fd_open: Shared::new(0),
            fd_for: 0,
            fd_path: String::new(),
            ask: Shared::new(0),
            then: Then::New,
            save_then: false,
            msg: Shared::new(0),
            msg_text: String::new(),
            then_path: String::new(),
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
            FD_FOR_SHEET => format!("{base}.pruefung.txt"),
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
            FD_FOR_SHEET => {
                // the list beside the plan, the sheets (pruefbogen_N.png, befunde.png) in the same folder
                let dir = path.rfind(['/', '\\']).map(|i| String::from(&path[..i])).unwrap_or_else(|| String::from("."));
                let rep = checks::check(&self.plan);
                let text = checks::listing(&self.plan, &rep);
                if !plat::write_file(&path, text.as_bytes()) {
                    self.message(tf("„{}“ lässt sich nicht schreiben.", &[&path]));
                } else {
                    let n = crate::sheet::write(&self.plan, &rep, &dir);
                    self.status = tf("Prüfbogen gespeichert: {} und {} Bilder ({} Befunde)", &[crate::file_name(&path), &format!("{n}"), &format!("{}", rep.findings.len())]);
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
            Then::NewFrom(k) => {
                let bytes = if k == 2 { crate::DRAFT2 } else { crate::DRAFT };
                match file::read(bytes) {
                    Ok(p) => {
                        self.set_plan(p, None);
                        self.dirty = true;
                        self.status = tf("Neuer Plan aus Entwurf {}: noch nicht gespeichert", &[&format!("{k}")]);
                    }
                    Err(e) => self.message(e.text()),
                }
            }
            Then::Open => self.file_dialog(FD_FOR_OPEN),
            Then::OpenPath => {
                let p = self.then_path.clone();
                self.open_path(&p);
            }
            Then::Quit => {
                self.dirty = false;
                ui.quit();
            }
        }
    }

    /// a plan from the backstage's recent ones (after the question about the changes)
    pub fn open_recent(&mut self, ui: &mut Ui, path: &str) {
        self.then_path = String::from(path);
        self.maybe(ui, Then::OpenPath);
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

    fn tool_changed(&mut self, _before: i32) {
        self.draft.clear();
        self.measure.clear();
        self.measure_done = false;
        self.drag = Drag::None;
        // (the status bar shows the tool's short hint, the long one as its QuickInfo)
        self.status = String::new();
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

    /// what the tool wants next, short (the status bar at 1280 px; hint() is its QuickInfo)
    pub fn hint_short(&self) -> &'static str {
        match self.tool {
            T_SELECT => t("Klick wählt, Ziehen: Rahmen, Entf löscht"),
            T_AREA => t("Klicks: Ecken; Doppelklick schließt"),
            T_POINT => t("Klick setzt den Punkt"),
            T_BRIDGE => t("Klick auf einen Weg über Wasser"),
            T_MEASURE => t("Klicks messen; Doppelklick beendet"),
            _ => t("Klicks: Punkte; Doppelklick beendet"),
        }
    }

    fn dialogs(&mut self, ui: &mut Ui) {
        let exts: &[&str] = match self.fd_for {
            FD_FOR_JFS => &EXT_JFS,
            FD_FOR_PNG => &EXT_PNG,
            FD_FOR_SHEET => &EXT_TXT,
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
    }

    fn cmd_states(&mut self, ui: &mut Ui) {
        let on = |b: bool| if b { CF_CHECKED } else { 0 };
        let off = |b: bool| if b { CF_DISABLED } else { 0 };
        ui.cmd_state(CMD_UNDO, off(self.undo.is_empty()));
        ui.cmd_state(CMD_REDO, off(self.redo.is_empty()));
        ui.cmd_state(CMD_DELETE, off(self.sel.is_empty()));
        ui.cmd_state(CMD_CUT, off(self.sel.is_empty()));
        ui.cmd_state(CMD_COPY, off(self.sel.is_empty()));
        let (grid, labels) = {
            let v = self.view.borrow();
            (v.grid, v.labels)
        };
        ui.cmd_state(CMD_GRID, on(grid));
        ui.cmd_state(CMD_LABELS, on(labels));
        ui.cmd_state(CMD_MARKET, off(!self.plan.of(Kind::Square).any(|s| s.sub == 1)));
        ui.cmd_state(CMD_OLDTOWN, off(crate::sheet::view_box(&self.plan, "oldtown").is_none()));
        for k in 0..TOOLS {
            ui.cmd_state(CMD_TOOL + k as u32, on(self.tool == k));
        }
        let drawing = !self.draft.is_empty() || !self.measure.is_empty();
        ui.cmd_state(CMD_FINISH, off(!drawing));
        ui.cmd_state(CMD_BACK, off(self.draft.is_empty()));
        for k in 0..5 {
            ui.cmd_state(CMD_SNAP + k as u32, on(self.snaps[k] != 0));
        }
        // the draw tools by kind: checked while the tool draws one of theirs
        let area = |k: Kind| self.tool == T_AREA && AREA_KINDS.get(self.area_kind.max(0) as usize).is_some_and(|x| x.0 == k);
        let line = |k: Kind, s: u8| self.tool == T_LINE && LINE_KINDS.get(self.line_kind.max(0) as usize).is_some_and(|x| x.0 == k && (k == Kind::Wall || x.1 == s));
        ui.cmd_state(CMD_PARCEL, on(area(Kind::Parcel)));
        ui.cmd_state(CMD_SQUARE, on(area(Kind::Square)));
        ui.cmd_state(CMD_BLOCK, on(area(Kind::Block)));
        ui.cmd_state(CMD_GREEN, on(area(Kind::Green)));
        ui.cmd_state(CMD_SPECIAL, on(area(Kind::Special)));
        ui.cmd_state(CMD_WATER, on(area(Kind::Water)));
        ui.cmd_state(CMD_POINT, on(self.tool == T_POINT));
        ui.cmd_state(CMD_WALL, on(line(Kind::Wall, 0)));
        ui.cmd_state(CMD_COUNTRY, on(line(Kind::Street, 2)));
        ui.cmd_state(CMD_TRAM, on(line(Kind::Tram, 0)));
        ui.cmd_state(CMD_RAILWAY, on(line(Kind::Railway, 0)));
        // the panes, the findings
        ui.cmd_state(CMD_PANE_PROPS, on(self.panes.visible(crate::shell::PANE_PROPS)));
        ui.cmd_state(CMD_PANE_LAYERS, on(self.panes.visible(crate::shell::PANE_LAYERS)));
        ui.cmd_state(CMD_PANE_FINDINGS, on(self.panes.visible(crate::shell::PANE_FINDINGS)));
        let n = self.report.as_ref().map_or(0, |r| r.findings.len());
        ui.cmd_state(CMD_NEXT, off(n == 0));
        ui.cmd_state(CMD_PREV, off(n == 0));
        // locking: derived parcels or bridges in the selection; freeing: hand-made ones
        let can = |derived: bool| self.sel.iter().any(|id| self.plan.get(*id).is_some_and(|i| matches!(i.kind, Kind::Parcel | Kind::Bridge) && i.derived == derived));
        ui.cmd_state(CMD_LOCK, off(!can(true)));
        ui.cmd_state(CMD_UNLOCK, off(!can(false)));
    }

    /// the area tool with AREA_KINDS[k], the point tool with POINT_KIND[k], the line tool with LINE_KINDS[k]
    fn use_tool(&mut self, tool: i32, kind: Option<i32>) {
        let before = self.tool;
        match tool {
            T_AREA => self.area_kind = kind.unwrap_or(self.area_kind),
            T_POINT => self.point_kind = kind.unwrap_or(self.point_kind),
            T_LINE => self.line_kind = kind.unwrap_or(self.line_kind),
            _ => {}
        }
        self.tool = tool;
        if before != tool || kind.is_some() {
            self.tool_changed(before);
        }
    }

    /// the first area kind of a kind (the menu buttons' own action)
    fn first_area(&self, k: Kind) -> i32 {
        AREA_KINDS.iter().position(|x| x.0 == k).unwrap_or(0) as i32
    }

    /// (Ableiten) the selection's derived parcels and bridges locked (kept as they are), or hand-made ones freed (the
    /// next derivation may make them again)
    fn set_locked(&mut self, lock: bool) {
        let ids: Vec<u32> = self.sel.iter().copied().filter(|id| self.plan.get(*id).is_some_and(|i| matches!(i.kind, Kind::Parcel | Kind::Bridge) && i.derived == lock)).collect();
        if ids.is_empty() {
            return;
        }
        self.edit(&ids, |p| {
            for id in &ids {
                if let Some(it) = p.get_mut(*id) {
                    it.derived = !lock;
                }
            }
        });
        self.status = if lock { tf("{} gesperrt: das Ableiten lässt sie, wie sie sind", &[&format!("{}", ids.len())]) } else { tf("{} freigegeben: das nächste Ableiten macht sie neu", &[&format!("{}", ids.len())]) };
    }

    /// the next (or previous) finding
    fn step_finding(&mut self, ui: &mut Ui, forward: bool) {
        let n = self.report.as_ref().map_or(0, |r| r.findings.len()) as i32;
        if n == 0 {
            return;
        }
        let k = if self.finding < 0 { if forward { 0 } else { n - 1 } } else { (self.finding + if forward { 1 } else { n - 1 }) % n };
        self.jump(k as usize);
        self.panes.show(crate::shell::PANE_FINDINGS);
        self.status = tf("Befund {} von {}", &[&format!("{}", k + 1), &format!("{n}")]);
        ui.repass();
    }

    // ---------------------------------------------------------------- the clipboard: the selected things as a .citymap

    fn copy(&mut self, ui: &mut Ui) -> usize {
        let mut part = Plan::new();
        part.name = String::from("GameCAD");
        for id in &self.sel {
            if let Some(it) = self.plan.get(*id) {
                part.put(it.clone());
            }
        }
        let n = part.items.len();
        if n > 0 {
            let text = file::write(&part);
            ui.clip_set(CLIP_TEXT, text.as_bytes());
            self.status = tf("{} kopiert", &[&format!("{n}")]);
        }
        n
    }

    /// the clipboard's things as new ones, 10 m to the south-east; references among them follow
    fn paste(&mut self, ui: &mut Ui) {
        let Some(bytes) = ui.clip_get(CLIP_TEXT) else { return };
        let Ok(part) = file::read(&bytes) else {
            self.status = String::from(t("In der Zwischenablage ist kein Teil eines Plans"));
            return;
        };
        if part.items.is_empty() {
            return;
        }
        self.push_undo();
        let mut map: Vec<(u32, u32)> = Vec::new();
        let mut fresh = Vec::new();
        for it in &part.items {
            let mut n = it.clone();
            for p in n.pts.iter_mut() {
                *p = [q(p[0] + 10.0), q(p[1] - 10.0)];
            }
            let new = self.plan.add(n);
            map.push((it.id, new));
            fresh.push(new);
        }
        let follow = |id: u32, plan: &Plan| -> u32 {
            match map.iter().find(|m| m.0 == id) {
                Some(m) => m.1,
                None if plan.get(id).is_some() => id,
                None => 0,
            }
        };
        for &id in &fresh {
            let (way, water, line) = match self.plan.get(id) {
                Some(it) => (it.way, it.water, it.line),
                None => continue,
            };
            let (w2, wa2, l2) = (follow(way, &self.plan), follow(water, &self.plan), follow(line, &self.plan));
            if let Some(it) = self.plan.get_mut(id) {
                it.way = if way == 0 { 0 } else { w2 };
                it.water = if water == 0 { 0 } else { wa2 };
                it.line = if line == 0 { 0 } else { l2 };
            }
        }
        self.changed(&fresh);
        self.select(fresh.clone());
        self.status = tf("{} eingefügt", &[&format!("{}", fresh.len())]);
    }
}

/// metres with two decimals, a decimal comma in German
pub fn fmt_m(x: f64) -> String {
    file::shown(x)
}

pub fn snap_name(k: render2d::SnapKind) -> &'static str {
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
    fn init(&mut self, ui: &mut Ui) -> bool {
        self.icons = Some(crate::icons::Icons::install(ui));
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
        if let Some(icons) = &self.icons {
            icons.update(ui); // the theme may have changed (the system, high contrast)
        }
        self.cmd_states(ui);
        crate::shell::frame(self, ui);
        self.dialogs(ui);
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        // (a command from the ribbon or a key while the backstage is shown: back to the plan first)
        if self.backstage.is_some() && !matches!(id, UIC_TIMER | CMD_FILE_DONE) {
            self.backstage = None;
        }
        match id {
            CMD_NEW => self.maybe(ui, Then::New),
            CMD_NEW_FROM => self.maybe(ui, Then::NewFrom(arg as u8)),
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
            CMD_SHEET => self.file_dialog(FD_FOR_SHEET),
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
            CMD_CUT => {
                if self.copy(ui) > 0 {
                    self.delete_selection();
                }
            }
            CMD_COPY => {
                self.copy(ui);
            }
            CMD_PASTE => self.paste(ui),
            CMD_SELECT_ALL => {
                let all: Vec<u32> = self.plan.items.iter().map(|i| i.id).collect();
                self.select(all);
            }
            CMD_CHECK => {
                self.check();
                self.panes.show(crate::shell::PANE_FINDINGS);
                self.panes.activate(crate::shell::PANE_FINDINGS);
            }
            CMD_NEXT => self.step_finding(ui, true),
            CMD_PREV => self.step_finding(ui, false),
            CMD_DERIVE => self.derive(),
            CMD_LOCK => self.set_locked(true),
            CMD_UNLOCK => self.set_locked(false),
            CMD_FIT | CMD_WORLD | CMD_TOWN | CMD_OLDTOWN | CMD_MARKET => {
                let view = match id {
                    CMD_WORLD => "world",
                    CMD_TOWN => "town",
                    CMD_OLDTOWN => "oldtown",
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
            CMD_LABELS => {
                let mut v = self.view.borrow_mut();
                v.labels = !v.labels;
                self.ver += 1;
            }
            CMD_LAYER => {
                if let Some(kind) = KINDS.get(arg as usize).copied() {
                    {
                        let v = self.view.borrow();
                        let mut d = v.d.borrow_mut();
                        if d.hidden.contains(&kind) {
                            d.hidden.retain(|x| *x != kind);
                        } else {
                            d.hidden.push(kind);
                        }
                    }
                    self.rebuild();
                }
            }
            CMD_PANE_PROPS | CMD_PANE_LAYERS | CMD_PANE_FINDINGS => {
                let pane = match id {
                    CMD_PANE_PROPS => crate::shell::PANE_PROPS,
                    CMD_PANE_LAYERS => crate::shell::PANE_LAYERS,
                    _ => crate::shell::PANE_FINDINGS,
                };
                self.panes.toggle(pane);
                ui.repass();
            }
            CMD_FINISH => self.finish(),
            CMD_BACK => {
                self.draft.pop();
                self.ver += 1;
            }
            CMD_ABOUT => {
                self.backstage = Some(crate::backstage::PAGE_INFO);
                ui.repass();
            }
            UIC_ESCAPE => self.escape(),
            _ if (CMD_SNAP..CMD_SNAP + 5).contains(&id) => {
                let k = (id - CMD_SNAP) as usize;
                self.snaps[k] = (self.snaps[k] == 0) as i32;
            }
            CMD_PARCEL | CMD_SQUARE | CMD_BLOCK | CMD_GREEN | CMD_SPECIAL | CMD_WATER => {
                let k = match id {
                    CMD_PARCEL => Kind::Parcel,
                    CMD_SQUARE => Kind::Square,
                    CMD_BLOCK => Kind::Block,
                    CMD_GREEN => Kind::Green,
                    CMD_SPECIAL => Kind::Special,
                    _ => Kind::Water,
                };
                let cur = AREA_KINDS.get(self.area_kind.max(0) as usize).is_some_and(|x| x.0 == k);
                let kind = if cur { self.area_kind } else { self.first_area(k) };
                self.use_tool(T_AREA, Some(kind));
            }
            CMD_POINT => self.use_tool(T_POINT, None),
            CMD_WALL => {
                let cur = LINE_KINDS.get(self.line_kind.max(0) as usize).is_some_and(|x| x.0 == Kind::Wall);
                let kind = if cur { self.line_kind } else { 2 };
                self.use_tool(T_LINE, Some(kind));
            }
            CMD_COUNTRY | CMD_TRAM | CMD_RAILWAY => {
                let want = match id {
                    CMD_COUNTRY => (Kind::Street, 2),
                    CMD_TRAM => (Kind::Tram, 0),
                    _ => (Kind::Railway, 0),
                };
                let k = LINE_KINDS.iter().position(|x| *x == want).unwrap_or(0) as i32;
                self.use_tool(T_LINE, Some(k));
            }
            CMD_AREA_KIND => self.use_tool(T_AREA, Some((arg as i32).min(AREA_KINDS.len() as i32 - 1))),
            CMD_POINT_KIND => self.use_tool(T_POINT, Some((arg as i32).min(POINT_KIND.len() as i32 - 1))),
            CMD_LINE_KIND => self.use_tool(T_LINE, Some((arg as i32).min(LINE_KINDS.len() as i32 - 1))),
            _ if (CMD_TOOL..CMD_TOOL + TOOLS as u32).contains(&id) => self.use_tool((id - CMD_TOOL) as i32, None),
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

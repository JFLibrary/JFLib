// master_edit -- (JD50) editing stencils and masters: Schablone bearbeiten and the stencil's menu
// (RK-08, SL-08), shapes dragged from the page into a stencil (SL-10), the document stencil
// (MS-05), Master-Eigenschaften (MS-09, MS-11), Symbol bearbeiten (RK-09), the master window
// (RK-10, MS-02), the keys of an editable stencil (KB-15); the own stencils in "Meine Shapes"
// live in stencils.rs
//
//   ops.rs      the stencil side: edit mode, Speichern unter, the question before a changed
//               stencil closes, Reihenfolge der Schablonen, the document stencil, masters cut,
//               copied and pasted, a tile's keys, shapes dropped from the page; Target and
//               target(app): the master a command acts on
//   window.rs   the master window: the master as the only page of a working copy, the bar, the
//               question when it closes, the master back into its document with its instances
//   props.rs    Master-Eigenschaften, Neues Master-Shape
//   icon.rs     Symbol bearbeiten, Symbol neu erzeugen
//   styles.rs   (MS-08) Formatvorlage definieren, Formatvorlage…, Format des Masters verwenden
//
// owned_cmds.rs asks this module like its other modules (owns, run, checked, available, frame).
// Its commands are STENCIL_EDIT, STENCIL_NEW_MASTER, STENCIL_ORDER (0x1702 .. 0x1707) and
// 0x2900 .. 0x293F in commands.rs; widget ids 0x7A50_0000 .. 0x7A5F_FFFF.  While the master
// window is open the drawing's file and page commands wait (available).

mod icon;
mod ops;
mod props;
mod styles;
mod window;

use ui::*;

use crate::commands::*;
use crate::Diagrammer;

pub(crate) use ops::{ask_close, can_paste, delete_document_master, dropped_shapes, into_document, master_from_shapes, refresh_document, save_as, tile_command, tile_key, MI_COPY, MI_CUT, MI_EDIT, MI_ICON, MI_PASTE, MI_PROPS, MI_RENAME};

/// whether the rows Master-Eigenschaften / Symbol bearbeiten and Master-Shape bearbeiten of the tile
/// whose menu opens can run
pub(crate) fn tile_rows(app: &Diagrammer) -> (bool, bool) {
    match ops::tile_target(app) {
        Some(t) => (ops::changeable(app, t), !window::is_open(app)),
        None => (false, false),
    }
}
pub(crate) use props::pattern_row;
pub(crate) use window::{bar, is_open};

/// the module's state (owned_cmds::State)
#[derive(Default)]
pub(crate) struct State {
    pub win: Option<window::MasterWin>,
    pub props: props::Props,
    pub icon: icon::IconEd,
    pub ops: ops::Ops,
    pub styles: styles::Styles,
}

/// (JD50) the Zeichnungsexplorer chose master m: the target of the master commands
pub(crate) fn pick(app: &mut Diagrammer, m: diagram_core::MasterRef) {
    app.more.masters.ops.pick = Some(ops::Target::Drawing(m));
    app.stencils.menu_tile = None;
}

/// the command is this module's
pub(crate) fn owns(id: u32) -> bool {
    matches!(id, STENCIL_EDIT | STENCIL_NEW_MASTER | STENCIL_ORDER) || (0x2900..0x2940).contains(&id)
}

/// run a command -> handled
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    match id {
        STENCIL_EDIT => ops::toggle_edit(app, ui),
        STENCIL_NEW_MASTER => props::open_new(app, ui),
        STENCIL_ORDER => ops::order(app, ui),
        STENCIL_SAVE_AS => {
            if let Some(key) = crate::stencils_panel::target_stencil(app) {
                save_as(app, ui, key);
            }
        }
        DOC_STENCIL => ops::toggle_document(app, ui),
        MASTER_PROPS => props::open(app, ui),
        MASTER_ICON => icon::open(app, ui),
        MASTER_ICON_RENDER => icon::render(app, ui),
        MASTER_EDIT => window::open_target(app, ui),
        MASTER_CLOSE => window::close(app, ui, None),
        MASTER_DISCARD => window::close(app, ui, Some(false)),
        MASTER_FIT => window::fit_page(app, ui),
        INSTANCE_MASTER => window::open_shape_master(app, ui),
        STYLE_DEFINE => {
            let s = crate::panes_more::chosen_style(app);
            styles::define(app, ui, s);
        }
        STYLE_APPLY => styles::assign(app, ui),
        USE_MASTER_FORMAT => styles::use_master_format(app, ui),
        _ => return false,
    }
    true
}

/// the toggle is on
pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    match id {
        STENCIL_EDIT => ops::editing(app),
        DOC_STENCIL => ops::document_open(app),
        _ => false,
    }
}

// the drawing's commands that wait while the master window is open
const WAITING: [u32; 18] = [
    NEW, OPEN, CLOSE, SAVE, SAVE_AS, PRINT, EXPORT, NEW_PAGE, PAGE_BLANK, PAGE_BACKGROUND, PAGE_DUPLICATE, PAGE_NEXT, PAGE_PREV, PAGES_ALL, PAGE_INSERT, PAGE_DELETE, PAGE_RENAME, PAGE_REORDER,
];

/// the command can run now (true for other commands, but those that wait for the master window)
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    let open = window::is_open(app);
    if open && WAITING.contains(&id) {
        return false;
    }
    let target = crate::stencils_panel::target_stencil(app).and_then(|k| app.stencils.get(k));
    let document = |l: &crate::stencils::Loaded| l.origin == crate::stencils::Origin::Document;
    match id {
        STENCIL_EDIT | STENCIL_SAVE_AS => target.is_some_and(|l| !document(l)),
        STENCIL_NEW_MASTER => target.is_some_and(|l| l.editable && !(document(l) && open)),
        STENCIL_ORDER => app.stencils.open.len() > 1,
        DOC_STENCIL => app.opened.is_some(),
        MASTER_PROPS | MASTER_ICON | MASTER_ICON_RENDER => match ops::target(app) {
            Some(ops::Target::Drawing(_)) => !open,
            Some(_) => true,
            None => false,
        },
        MASTER_EDIT => !open && matches!(ops::target(app), Some(ops::Target::Drawing(_))),
        MASTER_CLOSE | MASTER_DISCARD | MASTER_FIT => open,
        INSTANCE_MASTER => window::shape_master(app).is_some(),
        STYLE_DEFINE => app.opened.is_some() && !open,
        STYLE_APPLY | USE_MASTER_FORMAT => !app.se.sel.is_empty(),
        _ => true,
    }
}

/// App::command first: while the master window is open, the window's close and Datei › Schließen
/// close the master window (asking when it has changes), and the drawing's waiting commands do
/// nothing (a shortcut too) -> handled
pub(crate) fn command(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    if !window::is_open(app) {
        return false;
    }
    if id == UIC_CLOSE || id == CLOSE {
        window::close(app, ui, None);
        return true;
    }
    WAITING.contains(&id)
}

/// once a pass: the dialogs; Master bearbeiten shows in a shape's menu only for an instance
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    if window::shape_master(app).is_none() {
        ui.cmd_state(INSTANCE_MASTER, CF_DISABLED | CF_HIDDEN);
    }
    ops::dialogs(app, ui);
    window::dialog(app, ui);
    props::dialog(app, ui);
    icon::dialog(app, ui);
    styles::dialogs(app, ui);
}

// panes_more -- (JD22 panes) the task panes Navigation (AB-07), Zeichnungsexplorer (AB-08) and Ebenen
// (AB-09, LY-05); headers and footers of printed sheets (PR-04)
//
//   P_NAV, P_EXPLORER, P_LAYERS   the panes' ids (panes.rs lists them on the right, hidden at
//                                 first; Ansicht › Aufgabenbereiche shows them)
//   pane(app, ui, id)             a pane's content
//   nav.rs                        Navigation: the page's shapes in reading order (diagram_core::
//                                 navorder, Visio's User.visNavOrder), a click selects the shape
//                                 and brings it into view, dragging and the arrows change the
//                                 order (one undo step each); reading_order(app) gives the
//                                 canvas' screen reader records the same order (edit_canvas.rs)
//   explorer.rs                   Zeichnungsexplorer: a tree of the drawing (foreground and
//                                 background pages with their shapes, group members and layers,
//                                 masters, fill and line patterns, line ends, styles, designs); a
//                                 node chosen chooses on the page, its menu runs the commands
//                                 that exist (Seite umbenennen, Seite löschen, Seite einrichten,
//                                 Shape-Name, Löschen, Ebeneneigenschaften)
//   layer_pane.rs                 Ebenen: the page's layers with their switches, colour, Neu,
//                                 Umbenennen, Löschen (asked first, LY-04), Eigenschaften…, Nach
//                                 Ebene auswählen; the rows and the undo step are layers.rs'
//   hf.rs                         Kopf- und Fußzeile (Datei › Drucken): the dialog, the texts of
//                                 a printed sheet for the preview and the job (print_layout.rs);
//                                 the element itself is diagram_io::header_footer
//
// Its commands are ids 0x2300 .. 0x233F in commands.rs; owned_cmds.rs asks this module for them.
// Widget ids 0xCC00 .. 0xCFFF; the rows of the Navigation list, of the explorer's tree and of the
// layer table count from 0x0CC0_0000, 0x0CD0_0000 and 0x0CE0_0000 (any number of rows).

mod explorer;
mod hf;
mod layer_pane;
mod nav;

use ui::Ui;

pub(crate) use hf::{overlay, prepare, SheetInfo};
pub(crate) use explorer::chosen_style;
pub(crate) use nav::{reading_order, refresh_reading_order};

use crate::commands::{EXPLORER_DELETE, HEADER_FOOTER, PANE_EXPLORER, PANE_LAYERS, PANE_NAVIGATION};
use crate::Diagrammer;

/// the panes (dock panel ids)
pub(crate) const P_NAV: u32 = 40;
pub(crate) const P_EXPLORER: u32 = 41;
pub(crate) const P_LAYERS: u32 = 42;

/// the module's state (Diagrammer::more)
#[derive(Default)]
pub(crate) struct State {
    pub(crate) nav: nav::NavState,
    pub(crate) explorer: explorer::ExplorerState,
    pub(crate) layers: layer_pane::LayerPane,
    pub(crate) hf: hf::HfState,
}

/// the command is this module's and works
pub(crate) fn owns(id: u32) -> bool {
    matches!(id, PANE_NAVIGATION | PANE_EXPLORER | PANE_LAYERS | HEADER_FOOTER | EXPLORER_DELETE)
}

/// run one of this module's commands -> handled
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    match id {
        PANE_NAVIGATION => app.panes.toggle(P_NAV),
        PANE_EXPLORER => app.panes.toggle(P_EXPLORER),
        PANE_LAYERS => app.panes.toggle(P_LAYERS),
        HEADER_FOOTER => hf::open(app, ui),
        EXPLORER_DELETE => explorer::delete(app, ui),
        _ => return false,
    }
    ui.repass();
    true
}

/// the toggle is on
pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    match id {
        PANE_NAVIGATION => app.panes.visible(P_NAV),
        PANE_EXPLORER => app.panes.visible(P_EXPLORER),
        PANE_LAYERS => app.panes.visible(P_LAYERS),
        _ => false,
    }
}

/// the command can run now (true for any other command)
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    match id {
        HEADER_FOOTER => app.opened.is_some(),
        EXPLORER_DELETE => explorer::can_delete(app),
        _ => true,
    }
}

/// once a pass: dialogs, overlays
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    hf::dialog(app, ui);
}

/// the flyout of ribbon menu `pid`, when this module draws it -> drawn
pub(crate) fn flyout(_app: &mut Diagrammer, _ui: &mut Ui, _pid: u32) -> bool {
    false
}

/// a pane's content (panes.rs)
pub(crate) fn pane(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    match id {
        P_NAV => nav::pane(app, ui),
        P_EXPLORER => explorer::pane(app, ui),
        P_LAYERS => layer_pane::pane(app, ui),
        _ => {}
    }
}

/// (print_ui.rs) Kopf- und Fußzeile from Datei › Drucken
pub(crate) fn open_header_footer(app: &mut Diagrammer, ui: &mut Ui) {
    hf::open(app, ui);
}

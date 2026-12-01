// panes_more -- (JD22 panes) the task panes Navigation (AB-07), Zeichnungsexplorer (AB-08) and Ebenen
// (AB-09, LY-05); headers and footers of printed sheets (PR-04)
//
// Its commands are ids 0x2300 .. 0x233F in commands.rs; owned_cmds.rs asks this module for them.

use ui::Ui;

use crate::Diagrammer;

/// the module's state (Diagrammer::more)
#[derive(Default)]
pub(crate) struct State {}

/// the command is this module's and works
pub(crate) fn owns(_id: u32) -> bool {
    false
}

/// run one of this module's commands -> handled
pub(crate) fn run(_app: &mut Diagrammer, _ui: &mut Ui, _id: u32) -> bool {
    false
}

/// the toggle is on
pub(crate) fn checked(_app: &Diagrammer, _id: u32) -> bool {
    false
}

/// the command can run now (true for any other command)
pub(crate) fn available(_app: &Diagrammer, _id: u32) -> bool {
    true
}

/// once a pass: dialogs, overlays
pub(crate) fn frame(_app: &mut Diagrammer, _ui: &mut Ui) {}

/// the flyout of ribbon menu `pid`, when this module draws it -> drawn
pub(crate) fn flyout(_app: &mut Diagrammer, _ui: &mut Ui, _pid: u32) -> bool {
    false
}

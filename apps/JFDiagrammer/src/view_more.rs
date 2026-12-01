// view_more -- (JD22 view) Präsentationsmodus (ZF-17, RA-01), the mini toolbar (ZF-11), text zoom (ZF-16),
// the stamp tool (ZF-19), Zeichnung zentrieren (ZF-20), the rulers' origin (ZF-21) and the dialog
// Lineal und Gitternetz (RA-04)
//
// Its commands are ids 0x22C0 .. 0x22FF in commands.rs; owned_cmds.rs asks this module for them.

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

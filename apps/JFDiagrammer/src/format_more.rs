// format_more -- (JD22 format) shadows with their kind, size, angle and blur (FM-04); Format wiederholen,
// F4 (FM-09, KB-18); tab stops of a paragraph (SS-08) and the text ruler while text is edited
// (TX-10)
//
// Its commands are ids 0x2240 .. 0x227F in commands.rs; owned_cmds.rs asks this module for them.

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

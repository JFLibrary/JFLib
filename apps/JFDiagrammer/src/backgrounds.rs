// backgrounds -- (JD22 pages) Entwurf › Hintergründe and Rahmen und Titel as galleries (PG-09, PG-10, RW-07,
// RW-08): own motifs in the NetLab style on a background page as Visio 16 writes it; Hintergrundfarbe
// and the page shadow (PG-08); a page's size dragged at its edge with Ctrl (PG-14); the page's
// view state ViewScale / ViewCenterX / ViewCenterY (PG-13); the page's own shape data (PG-12)
//
// Its commands are ids 0x2200 .. 0x223F in commands.rs; owned_cmds.rs asks this module for them.

use ui::Ui;

use crate::Diagrammer;

/// the hidden stencil of the motifs (stencils/backgrounds, written by stencils/make_pages.py)
pub(crate) const STENCIL: &str = "backgrounds";

/// User.msvShapeCategories of a background shape and of a border with title
/// (stencils/pages_common/background.inc, border.inc); Annahme bis zur Visio-Gegenprobe: Visio
/// erkennt seine Hintergründe und Rahmen an derselben Zelle
#[allow(dead_code)] // (JD22 pages) the galleries use them (phase 2)
pub(crate) const CAT_BACKGROUND: &str = "Background";
#[allow(dead_code)] // (JD22 pages) the galleries use them (phase 2)
pub(crate) const CAT_BORDER: &str = "Border";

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

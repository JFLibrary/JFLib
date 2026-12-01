// owned_cmds -- (JD22) the modules that run commands of their own: which commands are theirs
// (owns), running one (run), whether it is on (checked) and can run now (available), their
// dialogs and overlays once a pass (frame), their ribbon flyouts (flyout)
//
//   backgrounds   (JD22 pages) Entwurf › Hintergründe, Rahmen und Titel, the page's colour and
//                 shadow, a page's size dragged at its edge, the page's view state, the page's
//                 own shape data
//   format_more   (JD22 format) shadows, Format wiederholen (F4), tab stops and the text ruler
//   theme_parts   (JD22 designs) Varianten › Farben, Effekte, Verbinder, Schriftarten, Verzierung
//   view_more     (JD22 view) Präsentationsmodus, the mini toolbar, text zoom, the stamp tool,
//                 Zeichnung zentrieren, the rulers' origin, Lineal und Gitternetz
//   panes_more    (JD22 panes) the task panes Navigation, Zeichnungsexplorer, Ebenen; headers
//                 and footers of printed sheets
//
// commands.rs asks this module next to its HANDLERS table (enabled, usable, checked, run); the
// command ids of JD22 are 0x2200 .. 0x233F (commands.rs).

use ui::Ui;

use crate::{backgrounds, format_more, panes_more, theme_parts, view_more, Diagrammer};

/// the modules' state (Diagrammer::more)
#[derive(Default)]
#[allow(dead_code)] // (JD22) until each module keeps state of its own (panes_more does)
pub(crate) struct State {
    pub bg: backgrounds::State,
    pub fmt: format_more::State,
    pub theme: theme_parts::State,
    pub view: view_more::State,
    pub panes: panes_more::State,
}

/// the command is one of these modules' and works
pub(crate) fn owns(id: u32) -> bool {
    backgrounds::owns(id) || format_more::owns(id) || theme_parts::owns(id) || view_more::owns(id) || panes_more::owns(id)
}

/// run a command of these modules -> handled
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    if backgrounds::owns(id) {
        return backgrounds::run(app, ui, id);
    }
    if format_more::owns(id) {
        return format_more::run(app, ui, id);
    }
    if theme_parts::owns(id) {
        return theme_parts::run(app, ui, id);
    }
    if view_more::owns(id) {
        return view_more::run(app, ui, id);
    }
    if panes_more::owns(id) {
        return panes_more::run(app, ui, id);
    }
    false
}

/// the toggle is on
pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    backgrounds::checked(app, id) || format_more::checked(app, id) || theme_parts::checked(app, id) || view_more::checked(app, id) || panes_more::checked(app, id)
}

/// the command can run now (true for commands that are not these modules')
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    backgrounds::available(app, id) && format_more::available(app, id) && theme_parts::available(app, id) && view_more::available(app, id) && panes_more::available(app, id)
}

/// once a pass, after the window: dialogs, overlays
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    backgrounds::frame(app, ui);
    format_more::frame(app, ui);
    theme_parts::frame(app, ui);
    view_more::frame(app, ui);
    panes_more::frame(app, ui);
}

/// the flyout of a ribbon menu `pid` drawn by one of these modules -> drawn
pub(crate) fn flyout(app: &mut Diagrammer, ui: &mut Ui, pid: u32) -> bool {
    backgrounds::flyout(app, ui, pid) || format_more::flyout(app, ui, pid) || theme_parts::flyout(app, ui, pid) || view_more::flyout(app, ui, pid) || panes_more::flyout(app, ui, pid)
}

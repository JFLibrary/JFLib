// orgchart_ui -- (JD28) the register Organigramm (RK-04, UI-36) and its commands, a card dropped
// on its superior (stencils_drop.rs), a card's typed text back into its shape data
// (edit_text.rs) -- on diagram_core::orgchart
//
//   OrgState                 the register's dialogs
//   dialogs(app, ui)         every pass: the dialogs

use ui::*;

use crate::Diagrammer;

/// the state of the register's dialogs
#[derive(Default)]
pub(crate) struct OrgState {}

/// every pass: the dialogs of the register
pub(crate) fn dialogs(app: &mut Diagrammer, _ui: &mut Ui) {
    let _ = &app.org;
}

// orgchart_wizard -- (JD28) the organization chart assistant (AS-01): an organization chart from
// an Excel or CSV file (diagram_core::orgchart::data, data_source.rs)
//
//   WizardState              the assistant's pages and choices
//   open(app, ui)            Organigramm › Importieren, Datei › Neu: the assistant
//   dialog(app, ui)          every pass: the assistant while it is open

use ui::*;

use crate::Diagrammer;

/// the assistant's state
#[derive(Default)]
pub(crate) struct WizardState {}

/// the assistant opens
pub(crate) fn open(_app: &mut Diagrammer, _ui: &mut Ui) {}

/// every pass: the assistant while it is open
pub(crate) fn dialog(app: &mut Diagrammer, _ui: &mut Ui) {
    let _ = &app.owiz;
}

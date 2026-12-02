// a11y_check -- (JD20) Überprüfen › Barrierefreiheit (RU-03), Optionen › Barrierefreiheit (UI-17)
//
//   A11yState                  the findings of the last check (the drawing and edit revision they
//                              are of), the finding chosen in the pane, the dialogs Alternativtext
//                              and Shape-QuickInfo
//   toggle(app, ui)            A11Y_CHECK: the task pane Barrierefreiheit (P_A11Y, right) on / off
//   frame(app, ui)             every pass: the check again when the drawing changed while the pane
//                              is open or the status bar shows its result (not during a drag); the
//                              option Tastenkombinationen in QuickInfos for commands::tip; the
//                              dialogs
//   pane(app, ui)              the findings grouped as Fehler, Warnungen, Tipps (one list each); a
//                              click on one shows its shape (selected, in view) or its page; below,
//                              why it matters and its quick fix: Alternativtext hinzufügen
//                              (dlg_alt_text.rs), Textfarbe anpassen (black or white, whichever
//                              reads better on what lies under it), Seite umbenennen (pages.rs),
//                              Lesereihenfolge festlegen (visNavOrder 1000, 2000 ... for the page);
//                              each fix is one undo step, and the list follows at once
//   status(app, ui)            with the option Barrierefreiheitsprüfung beim Arbeiten weiter
//                              ausführen: the status bar's "Barrierefreiheit: …" (a click opens
//                              the pane)
//   options_page(app, ui)      Optionen › Barrierefreiheit: the section `accessibility` and the
//                              QuickInfo-Format of Allgemein (the one setting general.screentips,
//                              shown on both pages, stored once)
//   available(app, id)         when the JD20 a11y commands can run
//   shortcut_tips()            the option Tastenkombinationen in QuickInfos anzeigen
//
// The rules are diagram_core::a11y's (after WCAG, not Visio's checker; see there).  Visio 16's
// own path: Überprüfen › Barrierefreiheit › Barrierefreiheit überprüfen opens the pane
// "Barrierefreiheit" with the groups Fehler, Warnungen, Tipps; the wording here is our own.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use diagram_core::a11y::{self, Finding, Rule, Severity};
use diagram_core::{PageRef, ShapeRef};
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::*;
use crate::format_cells::F;
use crate::panes::P_A11Y;
use crate::Diagrammer;

const ID_PANE: u32 = 0xA400;
const ID_LIST: u32 = 0xA410;
const ID_FIX: u32 = 0xA450;
const ID_KEEP: u32 = 0xA460;
const ID_STATUS: u32 = 0xA470;
const ID_OPT: u32 = 0xA600;
const ID_OPT_TIPS: u32 = 0xA610;

static SHORTCUT_TIPS: AtomicBool = AtomicBool::new(true);

/// the option Tastenkombinationen in QuickInfos anzeigen (commands::tip)
pub(crate) fn shortcut_tips() -> bool {
    SHORTCUT_TIPS.load(Ordering::Relaxed)
}

/// a finding's identity across checks: rule, page, shape
type Key = (u8, PageRef, Option<ShapeRef>);

fn key_of(f: &Finding) -> Key {
    let r = match f.rule {
        Rule::MissingAltText => 0,
        Rule::LowContrast(_) => 1,
        Rule::DefaultPageName => 2,
        Rule::ReadingOrderDuplicate { .. } => 3,
        Rule::ReadingOrderIncomplete { .. } => 4,
    };
    (r, f.page, f.shape)
}

/// the state of the check, its pane and dialogs
#[derive(Default)]
pub(crate) struct A11yState {
    /// the findings and the (drawing serial, edit revision) they belong to
    findings: Vec<Finding>,
    for_rev: Option<(u32, u32)>,
    /// the finding chosen in the pane
    chosen: Option<Key>,
    /// Alternativtext (dlg_alt_text.rs), Shape-QuickInfo (dlg_screen_tip.rs)
    pub alt: crate::dlg_alt_text::AltDialog,
    pub tip: crate::dlg_screen_tip::TipDialog,
}

/// whether a JD20 a11y command can run now
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    let sel = app.opened.is_some() && !app.se.sel.is_empty();
    match id {
        ALT_TEXT => sel && app.se.sel.len() == 1,
        SCREEN_TIP => sel,
        A11Y_CHECK => app.opened.is_some(),
        LINK_BACK | LINK_FORWARD => crate::link_nav::available(app, id),
        _ => true,
    }
}

/// Barrierefreiheit überprüfen: the pane on or off (Visio's button stays pressed while it shows)
pub(crate) fn toggle(app: &mut Diagrammer, ui: &mut Ui) {
    if app.panes.visible(P_A11Y) {
        app.panes.hide(P_A11Y);
    } else {
        app.panes.show(P_A11Y);
        app.panes.focus(P_A11Y);
        // a fresh check
        app.a11y.for_rev = None;
    }
    ui.repass();
}

/// every pass: the check when it is due, the option for commands::tip, the dialogs
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    SHORTCUT_TIPS.store(app.opts.get(&crate::options::SHORTCUT_TIPS), Ordering::Relaxed);
    let wanted = app.panes.visible(P_A11Y) || app.opts.get(&crate::options::A11Y_KEEP);
    let now = app.opened.as_ref().map(|o| (o.serial, o.ed.rev));
    if wanted && now != app.a11y.for_rev && !app.se.busy() {
        app.a11y.findings = match app.opened.as_ref() {
            Some(o) => a11y::check(&o.doc, &mut diagram_core::render::ApproxMeasure),
            None => Vec::new(),
        };
        app.a11y.for_rev = now;
        ui.repass();
    }
    crate::dlg_alt_text::dialog(app, ui);
    crate::dlg_screen_tip::dialog(app, ui);
}

// the words of a rule
fn title(r: &Rule) -> &'static str {
    match r {
        Rule::MissingAltText => t("Fehlender Alternativtext"),
        Rule::LowContrast(_) => t("Schwer lesbarer Textkontrast"),
        Rule::DefaultPageName => t("Standardname der Seite"),
        Rule::ReadingOrderDuplicate { .. } => t("Doppelte Lesereihenfolge"),
        Rule::ReadingOrderIncomplete { .. } => t("Unvollständige Lesereihenfolge"),
    }
}

// a ratio as "3,2" in the region's decimal sign
fn ratio(x: f64) -> String {
    let s = format!("{:.1}", x);
    let dec = i18n::locale().decimal();
    s.replace('.', dec.encode_utf8(&mut [0; 4]))
}

fn why(r: &Rule) -> String {
    match r {
        Rule::MissingAltText => String::from(t("Bildschirmleser lesen den Alternativtext vor. Ohne ihn erfährt niemand, was das Shape zeigt.")),
        Rule::LowContrast(c) => tf("Der Text hebt sich mit {} : 1 zu wenig von seinem Hintergrund ab; nötig sind {} : 1.", &[&ratio(c.ratio), &ratio(c.needed)]),
        Rule::DefaultPageName => String::from(t("Bildschirmleser nennen Seiten beim Namen. Ein sprechender Name hilft, sich in der Zeichnung zurechtzufinden.")),
        Rule::ReadingOrderDuplicate { shapes } => tf("{} Shapes haben dieselbe Lesereihenfolge. Bildschirmleser lesen sie dann in beliebiger Folge vor.", &[&format!("{shapes}")]),
        Rule::ReadingOrderIncomplete { shapes } => tf("{} Shapes haben keine Lesereihenfolge, die übrigen schon. Wo sie gelesen werden, bleibt offen.", &[&format!("{shapes}")]),
    }
}

// the quick fix's button
fn fix_label(r: &Rule) -> &'static str {
    match r {
        Rule::MissingAltText => t("Alternativtext hinzufügen..."),
        Rule::LowContrast(_) => t("Textfarbe anpassen"),
        Rule::DefaultPageName => t("Seite umbenennen..."),
        _ => t("Lesereihenfolge festlegen"),
    }
}

// what a finding names: the shape and its page, or the page
fn object(app: &Diagrammer, f: &Finding) -> String {
    let Some(o) = app.opened.as_ref() else { return String::new() };
    let k = o.tabs.iter().position(|t| t.page == f.page);
    let page = k.map_or_else(String::new, |k| o.tabs[k].name.clone());
    match (f.shape, f.rule) {
        (Some(s), Rule::MissingAltText | Rule::LowContrast(_)) => format!("{} ({page})", crate::edit_canvas::shape_label(&o.doc, s)),
        _ => page,
    }
}

// page tab of a finding, the shape selected and in view
fn show(app: &mut Diagrammer, ui: &mut Ui, f: &Finding) {
    let Some(k) = app.opened.as_ref().and_then(|o| o.tabs.iter().position(|t| t.page == f.page)) else { return };
    let shape = match f.rule {
        Rule::MissingAltText | Rule::LowContrast(_) => f.shape,
        _ => None,
    };
    crate::cmds_text::show_shape(app, ui, k, shape);
}

// the quick fix of a finding (each one undo step)
fn fix(app: &mut Diagrammer, ui: &mut Ui, f: &Finding) {
    show(app, ui, f);
    match f.rule {
        Rule::MissingAltText => {
            if let Some(s) = f.shape {
                crate::dlg_alt_text::open_for(app, ui, s);
            }
        }
        Rule::LowContrast(c) => {
            let Some(s) = f.shape else { return };
            let black = a11y::contrast(0x000000, c.back) >= a11y::contrast(0xFFFFFF, c.back);
            let formula = if black { "THEMEGUARD(RGB(0,0,0))" } else { "THEMEGUARD(RGB(255,255,255))" };
            crate::format_cells::set_on(app, ui, t("Textfarbe anpassen"), &[s], &[(F::Char("Color"), String::from(formula))]);
        }
        Rule::DefaultPageName => {
            if crate::commands::usable(app, PAGE_RENAME) {
                crate::pages::open_rename(app, ui);
            }
        }
        Rule::ReadingOrderDuplicate { .. } | Rule::ReadingOrderIncomplete { .. } => {
            let page = f.page;
            if let Some(o) = app.opened.as_mut() {
                let _ = crate::edit_doc::edit(o, t("Lesereihenfolge festlegen"), true, |tx, _| diagram_core::navorder::number(tx, diagram_core::Owner::Page(page)));
            }
        }
    }
    ui.repass();
}

/// the task pane Barrierefreiheit
pub(crate) fn pane(app: &mut Diagrammer, ui: &mut Ui) {
    ui.next_size(-1, -1);
    ui.box_begin(ID_PANE, BOX_V | pad(10), 6);
    ui.next_size(-1, 0);
    ui.text(TS_BODY_STRONG, t("Prüfergebnisse"));
    let findings = app.a11y.findings.clone();
    if app.opened.is_none() || findings.is_empty() {
        ui.next_size(-1, 0);
        ui.empty_state(crate::icons::JD_ACCESSIBILITY_L, t("Keine Probleme gefunden"), t("Die Prüfung findet nichts, was Bildschirmlesern oder dem Lesen im Weg steht."));
    }
    let mut picked: Option<Finding> = None;
    let groups = [(Severity::Error, t("Fehler")), (Severity::Warning, t("Warnungen")), (Severity::Tip, t("Tipps"))];
    for (g, (sev, name)) in groups.iter().enumerate() {
        let list: Vec<&Finding> = findings.iter().filter(|f| f.severity == *sev).collect();
        if list.is_empty() {
            continue;
        }
        ui.next_size(-1, 0);
        ui.text(TS_BODY_STRONG, &format!("{name} ({})", list.len()));
        let labels: Vec<String> = list.iter().map(|f| format!("{}: {}", title(&f.rule), object(app, f))).collect();
        let cur = app.a11y.chosen.and_then(|c| list.iter().position(|f| key_of(f) == c)).map_or(-1, |k| k as i32);
        let mut sel = cur;
        ui.next_size(-1, (list.len().min(6) as i32) * 28 + 4);
        let (a, b) = ui.list_begin(ID_LIST + 0x10 * g as u32, &mut sel, list.len() as i32, 28);
        for i in a..b {
            ui.list_item(i, &labels[i as usize]);
            // (the pane is narrow: the whole line as its QuickInfo)
            ui.tooltip(&labels[i as usize]);
        }
        ui.list_end(&mut sel);
        if sel != cur && sel >= 0 {
            if let Some(f) = list.get(sel as usize) {
                picked = Some(**f);
            }
        }
    }
    if let Some(f) = picked {
        app.a11y.chosen = Some(key_of(&f));
        show(app, ui, &f);
    }
    // the chosen finding: why, the fix
    let chosen = app.a11y.chosen.and_then(|c| findings.iter().find(|f| key_of(f) == c).copied());
    if let Some(f) = chosen {
        ui.spacer(6);
        ui.next_size(-1, 0);
        ui.text(TS_BODY_STRONG, t("Zusätzliche Informationen"));
        ui.next_size(-1, 0);
        ui.text(TS_CAPTION | TX_SECONDARY, t("Warum korrigieren?"));
        ui.next_size(-1, 0);
        ui.text(TS_BODY | TX_WRAP, &why(&f.rule));
        ui.next_size(-1, 0);
        if ui.button(ID_FIX, fix_label(&f.rule)) & EV_ACT != 0 {
            fix(app, ui, &f);
        }
    }
    ui.spacer(-1);
    let mut keep = app.opts.get(&crate::options::A11Y_KEEP) as i32;
    ui.next_size(-1, 0);
    if ui.checkbox(ID_KEEP, t("Beim Arbeiten weiter prüfen"), &mut keep) & EV_ACT != 0 {
        app.opts.set(&crate::options::A11Y_KEEP, keep != 0);
        app.opts.save();
        ui.repass();
    }
    ui.tooltip(t("Barrierefreiheitsprüfung beim Arbeiten weiter ausführen"));
    ui.box_end();
}

/// the status bar's result of the check (with the option Barrierefreiheitsprüfung beim Arbeiten
/// weiter ausführen)
pub(crate) fn status(app: &mut Diagrammer, ui: &mut Ui) {
    if !app.opts.get(&crate::options::A11Y_KEEP) || app.opened.is_none() {
        return;
    }
    let text = if app.a11y.findings.is_empty() { t("Barrierefreiheit: Keine Probleme") } else { t("Barrierefreiheit: Untersuchen") };
    ui.next_flags(ST_SUBTLE);
    if ui.label_button(ID_STATUS, text, TS_CAPTION, 0) & EV_ACT != 0 && !app.panes.visible(P_A11Y) {
        toggle(app, ui);
    }
    ui.tooltip(label(A11Y_CHECK));
}

/// Optionen › Barrierefreiheit: QuickInfo-Format (general.screentips, as on Allgemein), then the
/// section's own settings
pub(crate) fn options_page(app: &mut Diagrammer, ui: &mut Ui) {
    ui.next_size(560, 0);
    ui.box_begin(0, BOX_V, 12);
    ui.text(TS_BODY_STRONG, t("Anzeige"));
    ui.box_begin(0, BOX_V | BOX_CARD | pad(16), 12);
    ui.box_begin(0, BOX_H | BOX_XCENTER, 12);
    ui.next_size(-1, 0);
    ui.text(TS_BODY, t("QuickInfo-Format"));
    let names = [t("Mit Beschreibung"), t("Ohne Beschreibung"), t("Keine QuickInfos")];
    let mut v = app.opts.get(&crate::options::TIPS) as i32;
    let before = v;
    ui.next_size(200, 0);
    ui.combobox(ID_OPT_TIPS, &mut v, &names);
    ui.box_end();
    ui.box_end();
    ui.box_end();
    if v != before && v >= 0 {
        app.opts.set(&crate::options::TIPS, v as usize);
        app.opts.save();
        ui.repass();
    }
    ui.spacer(12);
    ui.next_size(560, 0);
    if ui.settings_section(ID_OPT, &mut app.opts, "accessibility") {
        app.opts.save();
    }
}

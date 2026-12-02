// colors -- (JD22 designs) own colour sets: the dialog Neue Designfarben erstellen (Entwurf ›
// Varianten › Farben ›, as Visio's: the six accent colours and the three general ones Dunkel,
// Hell, Hintergrund, a name, a preview, Übernehmen), editing and deleting a set, and where the
// sets are kept
//
//   load(app)              once: the sets of the settings into app.more.theme.sets
//   open_new(app, ui)      the dialog with the colours of the page shown and a new name
//   open_edit(app, ui, s)  the dialog for an own set
//   dialog(app, ui)        the dialog (every pass): Übernehmen keeps the set in the settings and
//                          applies it to every page (one undo step); a set edited keeps its GUID
//   delete(app, guid)      forget a set (drawings that use it keep their copy: the theme part)
//
// The settings' section [themes]: count, name<k>, guid<k>, colors<k> (nine RRGGBB: dark,
// light, accent 1 .. 6, background).  A run without a window keeps them in memory only (the
// settings of a script run are not written).  A new set's GUID is made from its name and the
// sets there are (diagram_core::design::parts::ColorSet::guid_for).

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply;
use diagram_core::design::parts::{self, ColorSet};
use diagram_core::formula::same_guid;
use diagram_core::render::ThemeInfo;
use ui::i18n::{t, tf};
use ui::*;

use crate::design_gallery;
use crate::Diagrammer;

const SEC: &str = "themes";
const ID_DLG: u32 = 0xC810;
const ID_ROW: u32 = 0xC811; // .. 0xC819: the elements
const ID_SWATCH: u32 = 0xC821; // .. 0xC829
const ID_PICK: u32 = 0xC830;
const ID_NAME: u32 = 0xC831;
const ID_PREVIEW: u32 = 0xC832;

// the elements in the dialog's order and their place in ColorSet::colors
// i18n
const ROWS: [(&str, usize); 9] =
    [("Akzent 1", 2), ("Akzent 2", 3), ("Akzent 3", 4), ("Akzent 4", 5), ("Akzent 5", 6), ("Akzent 6", 7), ("Dunkel", 0), ("Hell", 1), ("Hintergrund", 8)];

/// the dialog's state
pub(crate) struct Dialog {
    pub open: Shared<i32>,
    /// the set edited (None: a new one)
    editing: Option<String>,
    name: String,
    colors: [u32; 9],
    /// the element whose colour the picker shows (an index into ROWS)
    sel: i32,
}

impl Default for Dialog {
    fn default() -> Dialog {
        Dialog { open: Shared::new(0), editing: None, name: String::new(), colors: [0; 9], sel: 0 }
    }
}

fn hex6(c: u32) -> String {
    format!("{:06X}", c & 0xFF_FFFF)
}

/// the sets of the settings, once
pub(crate) fn load(app: &mut Diagrammer) {
    if app.more.theme.sets_loaded {
        return;
    }
    app.more.theme.sets_loaded = true;
    let ini = app.opts.ini();
    let n: u32 = ini.get(SEC, "count").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut sets = Vec::new();
    for k in 1..=n.min(64) {
        let (Some(name), Some(guid), Some(cols)) = (ini.get(SEC, &format!("name{k}")), ini.get(SEC, &format!("guid{k}")), ini.get(SEC, &format!("colors{k}"))) else { continue };
        let v: Vec<u32> = cols.split(',').filter_map(|c| u32::from_str_radix(c.trim(), 16).ok()).collect();
        let Ok(colors) = <[u32; 9]>::try_from(v) else { continue };
        sets.push(ColorSet { name: String::from(name), guid: String::from(guid), colors });
    }
    app.more.theme.sets = sets;
}

fn store(app: &mut Diagrammer) {
    let list = app.more.theme.sets.clone();
    let ini = app.opts.ini_mut();
    let old: u32 = ini.get(SEC, "count").and_then(|v| v.parse().ok()).unwrap_or(0);
    for k in 1..=old {
        for key in ["name", "guid", "colors"] {
            ini.remove(SEC, &format!("{key}{k}"));
        }
    }
    ini.set(SEC, "count", &format!("{}", list.len()));
    for (k, s) in list.iter().enumerate() {
        ini.set(SEC, &format!("name{}", k + 1), &s.name);
        ini.set(SEC, &format!("guid{}", k + 1), &s.guid);
        let cols: Vec<String> = s.colors.iter().map(|c| hex6(*c)).collect();
        ini.set(SEC, &format!("colors{}", k + 1), &cols.join(","));
    }
    app.opts.save();
}

// the colours of the page shown: its own set's, else its colour scheme's
fn page_colors(app: &Diagrammer) -> Option<[u32; 9]> {
    let o = app.opened.as_ref()?;
    let page = design_gallery::page_shown(app)?;
    if let Some(g) = parts::page_color_guid(&o.doc, page) {
        if let Some(s) = parts::file_color_sets(&o.doc).into_iter().find(|s| same_guid(Some(&s.guid), Some(&g))) {
            return Some(s.colors);
        }
    }
    let info = ThemeInfo::parse(&o.doc.themes.get(apply::page_part(&o.doc, page)?)?.data)?;
    let c = |i: usize| info.color(i);
    Some([c(0), c(1), c(4), c(5), c(6), c(7), c(8), c(9), info.background.unwrap_or_else(|| c(1))])
}

/// the dialog for a new set: the page's colours, the name "Benutzerdefiniert n"
pub(crate) fn open_new(app: &mut Diagrammer, ui: &mut Ui) {
    load(app);
    let n = app.more.theme.sets.len() + 1;
    let name = (n..n + 100).map(|k| tf("Benutzerdefiniert {}", &[&format!("{k}")])).find(|nm| !app.more.theme.sets.iter().any(|s| &s.name == nm)).unwrap_or_default();
    let colors = page_colors(app).unwrap_or([0x1D2228, 0xFFFFFF, 0x1F5FA8, 0xC9792B, 0x3D8C84, 0xB0453F, 0x7A5C99, 0x7F8C3A, 0xFFFFFF]);
    let d = &mut app.more.theme.dlg;
    d.editing = None;
    d.name = name;
    d.sel = 0;
    d.colors = colors;
    app.more.theme.dlg.open.set(1);
    ui.repass();
}

/// the dialog for an own set
pub(crate) fn open_edit(app: &mut Diagrammer, ui: &mut Ui, s: &ColorSet) {
    let d = &mut app.more.theme.dlg;
    d.editing = Some(s.guid.clone());
    d.name = s.name.clone();
    d.colors = s.colors;
    d.sel = 0;
    d.open.set(1);
    ui.repass();
}

/// forget an own set
pub(crate) fn delete(app: &mut Diagrammer, guid: &str) {
    load(app);
    app.more.theme.sets.retain(|s| !same_guid(Some(&s.guid), Some(guid)));
    store(app);
}

// a GUID no set of the settings has
fn new_guid(app: &Diagrammer, name: &str) -> String {
    let taken: Vec<&str> = app.more.theme.sets.iter().map(|s| s.guid.as_str()).collect();
    let all = taken.join(",");
    (0u32..)
        .map(|k| ColorSet::guid_for(&["JFDiagrammer colour set", name, &all, &format!("{k}")]))
        .find(|g| !taken.iter().any(|x| same_guid(Some(x), Some(g))))
        .unwrap_or_default()
}

// the preview: the small drawing of the design gallery with the page's design in these colours
fn preview(app: &mut Diagrammer, ui: &Ui, set: &ColorSet) -> Option<Rc<gfx::Surface>> {
    let o = app.opened.as_ref()?;
    let page = design_gallery::page_shown(app)?;
    let base = o.doc.themes.get(apply::page_part(&o.doc, page)?)?.data.clone();
    let id = apply::Ids::of_part(&base)?.ids[0];
    let part = parts::color_set_part(&base, set)?;
    let var = design_gallery::current(app).map_or(0, |(_, v)| v);
    super::drawing(app, id, &part, var, ui.dp(160), ui.dp(120))
}

/// the dialog (every pass)
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.more.theme.dlg.open.clone();
    let title = if app.more.theme.dlg.editing.is_some() { t("Designfarben bearbeiten") } else { t("Neue Designfarben erstellen") };
    if !ui.dialog_begin(ID_DLG, title, &open) {
        return;
    }
    let mut d_name = core::mem::take(&mut app.more.theme.dlg.name);
    let mut colors = app.more.theme.dlg.colors;
    let mut sel = app.more.theme.dlg.sel;
    ui.box_begin(0, BOX_H, 16);
    // the elements: a radio each with its colour
    ui.box_begin(0, BOX_V, 4);
    ui.text(TS_CAPTION | TX_SECONDARY, t("Designfarben"));
    for (k, (label, slot)) in ROWS.iter().enumerate() {
        ui.box_begin(0, BOX_H, 8);
        ui.next_size(120, 0);
        ui.radio(ID_ROW + k as u32, t(label), &mut sel, k as i32);
        let ev = ui.swatch(ID_SWATCH + k as u32, 0xFF00_0000 | colors[*slot], sel == k as i32);
        if ev & EV_ACT != 0 {
            sel = k as i32;
        }
        ui.tooltip(t(label));
        ui.box_end();
    }
    ui.box_end();
    // the colour of the element chosen, the preview
    ui.box_begin(0, BOX_V, 8);
    let slot = ROWS[(sel.clamp(0, 8)) as usize].1;
    let mut argb = 0xFF00_0000 | colors[slot];
    ui.color_picker_ex(ID_PICK, &mut argb, CP_FIELDS);
    colors[slot] = argb & 0xFF_FFFF;
    ui.text(TS_CAPTION | TX_SECONDARY, t("Vorschau"));
    let probe = ColorSet { name: d_name.clone(), guid: String::from("{00000000-0000-4000-8000-000000000000}"), colors };
    if let Some(sf) = preview(app, ui, &probe) {
        ui.next_size(160, 120);
        // a version for each set of colours (the picture changes with them)
        let ver = colors.iter().fold(0x811C_9DC5u32, |h, c| (h ^ c).wrapping_mul(0x0100_0193));
        ui.image(ID_PREVIEW, &sf, ver);
    }
    ui.box_end();
    ui.box_end();
    ui.spacer(8);
    ui.text(TS_BODY, t("Name"));
    ui.next_size(320, 0);
    ui.textbox(ID_NAME, Some(t("Name")), &mut d_name, 64);
    let ok = !d_name.trim().is_empty();
    let r = ui.dialog_buttons(Some(t("Übernehmen")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    let d = &mut app.more.theme.dlg;
    d.name = d_name;
    d.colors = colors;
    d.sel = sel;
    if r == DLG_PRIMARY && ok {
        take(app, ui);
    }
    if r != DLG_NONE {
        app.more.theme.dlg.open.set(0);
    }
}

// Übernehmen: the set into the settings (new or replacing the one edited), then on every page
fn take(app: &mut Diagrammer, ui: &mut Ui) {
    load(app);
    let name = String::from(app.more.theme.dlg.name.trim());
    let colors = app.more.theme.dlg.colors;
    let guid = match app.more.theme.dlg.editing.clone() {
        Some(g) => g,
        None => new_guid(app, &name),
    };
    let set = ColorSet { name, guid, colors };
    match app.more.theme.sets.iter().position(|s| same_guid(Some(&s.guid), Some(&set.guid))) {
        Some(i) => app.more.theme.sets[i] = set.clone(),
        None => app.more.theme.sets.push(set.clone()),
    }
    store(app);
    super::apply_set(app, ui, &set);
}

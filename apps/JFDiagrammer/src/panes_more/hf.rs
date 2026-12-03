// hf -- (JD22 panes, PR-04) Kopf- und Fußzeile: the dialog and the texts on a printed sheet
//
//   open(app, ui) / dialog(app, ui)   HEADER_FOOTER (Datei › Drucken › Kopf- und Fußzeile, as in
//                              Visio): Kopfzeile and Fußzeile, each left, centre and right with
//                              a menu of the fields (Seitenzahl &p, Gesamtzahl gedruckter Seiten
//                              &P, Seitenname &n, Dateiname &f, Dateierweiterung &e, Datum kurz &d
//                              and lang &D, Uhrzeit &t) and its distance from the paper's edge;
//                              Formatierung: font, size, bold, italic, underlined, struck out,
//                              colour.  OK writes the drawing's HeaderFooter element as one undo
//                              step (diagram_io::header_footer, unknown parts kept)
//   prepare(app) -> Option<Prepared>   what a job's sheets need (None: no header and no footer)
//   prepared.sheet(&info, paper, margins) -> Drawing   the texts of one sheet as a display list
//                              in paper inches (print_layout.rs draws it over the page: pixels
//                              for the preview and Windows, vector PDF on Linux)
//
// Where the texts go (Annahmen; Visio documents the codes, not the layout): the header's
// baseline the font's ascent below `HeaderMargin` from the paper's top edge, the footer's the
// descent above `FooterMargin` from the bottom edge; left text from the print setup's left
// margin, right text to its right margin, centre text in the paper's middle; one line each (a
// line break counts as a space).  &p counts the printed sheets of the job (tiles too, every copy
// from 1), &P is their number; &n is the name of the sheet's page; &f the file's name without
// its extension, &e the extension with its dot (a drawing not saved yet: its name, no
// extension); &d, &D, &t the time of printing in the language's pictures.  The font's size: a
// LOGFONT height in 96ths of an inch (header_footer.rs).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::field::{self, Shown};
use diagram_core::geometry::{Path, Seg, Sub, Xform};
use diagram_core::render::{Cap, Drawing, Face, Item, ItemKind, Join, Role, Stroke, TextItem, TextRun};
use diagram_core::{Owner, PageRef, ShapeRef, Unit};
use diagram_io::header_footer::{self as hfio, Fields, HeaderFooter};
use diagram_view::Metrics;
use ui::i18n::{t, tf};
use ui::*;

use crate::{edit_doc, tc, Diagrammer};

const ID: u32 = 0xCF00;

/// the fields menu: the entries, their codes
// i18n
const FIELDS: [&str; 8] = ["Seitenzahl", "Gesamtzahl gedruckter Seiten", "Seitenname", "Dateiname", "Dateierweiterung", "Datum (kurz)", "Datum (lang)", "Uhrzeit"];
const CODES: [&str; 8] = ["&p", "&P", "&n", "&f", "&e", "&d", "&D", "&t"];

/// left, centre, right
// i18n
const PLACES: [&str; 3] = ["Links|Kopf- und Fußzeile", "Mitte|Kopf- und Fußzeile", "Rechts|Kopf- und Fußzeile"];

/// the colours on offer: Visio's colour table 0 .. 7 (layers.rs names them)
const RGB: [u32; 8] = [0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF];

/// the long date and the time of a language column (de en es it fr), FORMAT pictures
const LONG_DATE: [&str; 5] = ["dddd, d. MMMM yyyy", "dddd, MMMM d, yyyy", "dddd, d' de 'MMMM' de 'yyyy", "dddd d MMMM yyyy", "dddd d MMMM yyyy"];
const TIME: [&str; 5] = ["HH:mm", "h:mm tt", "H:mm", "HH:mm", "HH:mm"];

/// the dialog's state
pub(crate) struct HfState {
    dlg: Shared<i32>,
    /// the values being edited
    edit: HeaderFooter,
    /// the margins as shown (mm, or inches on a page in US units)
    margins: [f64; 2],
    metric: bool,
    /// the font's size in points
    size: f64,
}

impl Default for HfState {
    fn default() -> HfState {
        HfState { dlg: Shared::new(0), edit: HeaderFooter::default(), margins: [6.35, 6.35], metric: true, size: 10.0 }
    }
}

/// Kopf- und Fußzeile: the dialog with the drawing's values
pub(crate) fn open(app: &mut Diagrammer, ui: &mut Ui) {
    let metric = crate::edit_canvas::metric(app);
    let Some(o) = app.opened.as_ref() else { return };
    let unit = Some(String::from(if metric { "MM" } else { "IN" }));
    let hf = hfio::read(&o.doc).unwrap_or_else(|| HeaderFooter { header_unit: unit.clone(), footer_unit: unit, ..HeaderFooter::default() });
    let st = &mut app.more.panes.hf;
    let shown = |v: f64| if metric { round2(v * 25.4) } else { round2(v) };
    st.margins = [shown(hf.header_margin), shown(hf.footer_margin)];
    st.metric = metric;
    st.size = whole(hf.font.points());
    st.edit = hf;
    st.dlg.set(1);
    ui.repass();
}

// a font size in whole points as Visio's font dialog shows it (-13: 10 pt)
fn whole(v: f64) -> f64 {
    (v + 0.5) as i64 as f64
}

fn round2(v: f64) -> f64 {
    (v * 100.0 + 0.5) as i64 as f64 / 100.0
}

// a row of texts: the place's label, the text box, the fields menu
fn text_row(ui: &mut Ui, k: usize, text: &mut String) {
    let base = ID + 0x10 + k as u32 * 4;
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(80, 0);
    ui.text(TS_BODY, tc(PLACES[k % 3]));
    ui.next_size(260, 0);
    ui.textbox(base, None, text, 256);
    let which = if k < 3 { tf("Kopfzeile {}", &[tc(PLACES[k % 3])]) } else { tf("Fußzeile {}", &[tc(PLACES[k % 3])]) };
    ui.next_flags(ST_SUBTLE | ST_ICON_ONLY | ST_COMPACT);
    ui.next_icon(IC_FORWARD);
    if ui.button(base + 1, &tf("Feld einfügen: {}", &[&which])) & EV_ACT != 0 {
        ui.popup_open(base + 2);
    }
    ui.tooltip(t("Feld einfügen"));
    if ui.flyout_begin(base + 2, 0) {
        for (j, (label, code)) in FIELDS.iter().zip(CODES).enumerate() {
            if ui.menu_item(ID + 0x60 + k as u32 * 16 + j as u32, t(label)) & EV_ACT != 0 {
                text.push_str(code);
                ui.repass();
            }
        }
    }
    ui.flyout_end();
    ui.box_end();
}

/// every pass: the dialog while it is open
pub(crate) fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let dlg = app.more.panes.hf.dlg.clone();
    if !ui.dialog_begin(ID, t("Kopf- und Fußzeile"), &dlg) {
        return;
    }
    let fonts = crate::format_menus::font_list(app);
    let st = &mut app.more.panes.hf;
    let unit = if st.metric { "mm" } else { "in" };
    let range = if st.metric { RangeF::new(0.0, 100.0, 0.5, 2, RG_FREE) } else { RangeF::new(0.0, 4.0, 0.05, 2, RG_FREE) };
    ui.next_size(440, 0);
    ui.box_begin(ID + 1, BOX_V, 6);
    for (half, title) in [(0usize, t("Kopfzeile")), (1, t("Fußzeile"))] {
        ui.text(TS_BODY_STRONG, title);
        for p in 0..3 {
            let text = if half == 0 { &mut st.edit.header[p] } else { &mut st.edit.footer[p] };
            text_row(ui, half * 3 + p, text);
        }
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        ui.next_size(80, 0);
        ui.text(TS_BODY, t("Rand"));
        ui.next_size(100, 0);
        ui.number_box_f(ID + 0x30 + half as u32, &mut st.margins[half], &range);
        ui.text(TS_BODY, unit);
        ui.box_end();
        ui.spacer(4);
    }
    ui.text(TS_BODY_STRONG, t("Formatierung"));
    // the font: the face, the size in points
    let f = &mut st.edit.font;
    let mut list: Vec<&str> = fonts.iter().map(|s| s.as_str()).collect();
    if !list.iter().any(|x| x.eq_ignore_ascii_case(&f.face)) {
        list.insert(0, f.face.as_str());
    }
    let mut pick = list.iter().position(|x| x.eq_ignore_ascii_case(&f.face)).map_or(0, |k| k as i32);
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(80, 0);
    ui.text(TS_BODY, t("Schriftart"));
    ui.next_size(200, 0);
    let face_ev = ui.combobox(ID + 0x40, &mut pick, &list);
    let new_face = (face_ev & EV_ACT != 0).then(|| list.get(pick as usize).map(|s| String::from(*s))).flatten();
    ui.next_size(70, 0);
    ui.number_box_f(ID + 0x41, &mut st.size, &RangeF::new(4.0, 96.0, 1.0, 0, 0));
    ui.text(TS_BODY, "pt");
    ui.box_end();
    if let Some(face) = new_face {
        f.face = face;
    }
    ui.box_begin(0, BOX_H | BOX_XCENTER, 12);
    let mut b = f.bold() as i32;
    if ui.checkbox(ID + 0x42, t("Fett"), &mut b) & EV_ACT != 0 {
        f.weight = if b != 0 { 700 } else { 400 };
    }
    let mut i = f.italic as i32;
    ui.checkbox(ID + 0x43, t("Kursiv"), &mut i);
    f.italic = i != 0;
    let mut u = f.underline as i32;
    ui.checkbox(ID + 0x44, t("Unterstrichen"), &mut u);
    f.underline = u != 0;
    let mut s = f.strike as i32;
    ui.checkbox(ID + 0x45, t("Durchgestrichen"), &mut s);
    f.strike = s != 0;
    ui.box_end();
    // the colour: Visio's eight, or the file's own as it is
    let mut names: Vec<String> = crate::layers::COLORS.iter().map(|c| String::from(t(c))).collect();
    let own = !RGB.contains(&(st.edit.color & 0xFF_FFFF));
    if own {
        names.push(format!("#{:06X}", st.edit.color & 0xFF_FFFF));
    }
    let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    let mut c = RGB.iter().position(|&x| x == st.edit.color & 0xFF_FFFF).map_or(RGB.len() as i32, |k| k as i32);
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(80, 0);
    ui.text(TS_BODY, t("Farbe"));
    ui.next_size(200, 0);
    if ui.combobox(ID + 0x46, &mut c, &refs) & EV_ACT != 0 {
        if let Some(&rgb) = RGB.get(c as usize) {
            st.edit.color = rgb;
        }
    }
    ui.box_end();
    ui.box_end();
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        apply(app, ui);
    }
    if r != DLG_NONE {
        app.more.panes.hf.dlg.set(0);
        ui.repass();
    }
}

// OK: the element written, one undo step
fn apply(app: &mut Diagrammer, ui: &mut Ui) {
    let st = &app.more.panes.hf;
    let mut hf = st.edit.clone();
    let inch = |v: f64| if st.metric { v / 25.4 } else { v };
    // the margins as they were when not changed (no rounding written back)
    let same = |old: f64, shown: f64| (round2(if st.metric { old * 25.4 } else { old }) - shown).abs() < 1e-9;
    if !same(hf.header_margin, st.margins[0]) {
        hf.header_margin = inch(st.margins[0]).max(0.0);
    }
    if !same(hf.footer_margin, st.margins[1]) {
        hf.footer_margin = inch(st.margins[1]).max(0.0);
    }
    if (whole(hf.font.points()) - st.size).abs() > 1e-9 {
        hf.font.set_points(st.size);
    }
    let Some(o) = app.opened.as_mut() else { return };
    let _ = edit_doc::edit(o, t("Kopf- und Fußzeile"), true, |tx, _| hfio::write(tx, Some(&hf)));
    ui.repass();
}

// ------------------------------------------------------------------ the printed sheets

/// a printed sheet: its number in the job (from 1), the job's number of sheets, its page
pub(crate) struct SheetInfo<'a> {
    pub sheet: usize,
    pub sheets: usize,
    pub page: PageRef,
    pub page_name: &'a str,
}

/// what the sheets of a job need for their headers and footers
pub(crate) struct Prepared {
    hf: HeaderFooter,
    base: Fields,
    metrics: Metrics,
}

/// the drawing's headers and footers for a job (None: it has none, or they are empty)
pub(crate) fn prepare(app: &Diagrammer) -> Option<Prepared> {
    let o = app.opened.as_ref()?;
    let hf = hfio::read(&o.doc).filter(|h| !h.is_empty())?;
    let (file, extension) = match o.ed.path.as_deref() {
        Some(p) => {
            let name = p.rsplit(['/', '\\']).next().unwrap_or(p);
            match name.rfind('.') {
                Some(k) if k > 0 => (String::from(&name[..k]), String::from(&name[k..])),
                _ => (String::from(name), String::new()),
            }
        }
        None => (o.name.clone(), String::new()),
    };
    let env = &o.doc.fields;
    let now = if env.now.is_finite() { env.now } else { crate::cmds_text::local_now().0 };
    let col = crate::cmds_text::lang_col();
    let pic = |p: &str| field::format(&Shown::Num(now, Some(Unit::Date)), &format!("{{{{{p}}}}}"), env);
    let base = Fields {
        file,
        extension,
        date_short: pic(crate::cmds_text::date_picture(col)),
        date_long: pic(LONG_DATE[col.min(4)]),
        time: pic(TIME[col.min(4)]),
        ..Fields::default()
    };
    Some(Prepared { hf, base, metrics: Metrics::new(&app.fonts) })
}

impl Prepared {
    /// the texts a sheet's header and footer show (left, centre, right; the header's first),
    /// the empty ones left out
    pub(crate) fn texts(&self, info: &SheetInfo) -> Vec<String> {
        let f = self.fields(info);
        self.hf.header.iter().chain(self.hf.footer.iter()).map(|raw| line(raw, &f)).filter(|s| !s.trim().is_empty()).collect()
    }

    // the fields of a sheet
    fn fields(&self, info: &SheetInfo) -> Fields {
        let mut f = self.base.clone();
        f.page = format!("{}", info.sheet);
        f.pages = format!("{}", info.sheets);
        f.page_name = String::from(info.page_name);
        f
    }

    /// the header and the footer of a sheet of `paper` inches (y up) as a display list; the
    /// print setup's `margins` (left, top, right, bottom; inches) bound the left and right texts
    pub(crate) fn sheet(&self, info: &SheetInfo, paper: (f64, f64), margins: [f64; 4]) -> Drawing {
        let f = self.fields(info);
        let font = &self.hf.font;
        let face = Face { family: &font.face, bold: font.bold(), italic: font.italic };
        let size = font.points() / 72.0;
        let color = 0xFF00_0000 | (self.hf.color & 0xFF_FFFF);
        let shape = ShapeRef { owner: Owner::Page(info.page), slot: u32::MAX };
        let (pw, ph) = paper;
        let mut items = Vec::new();
        for (k, raw) in self.hf.header.iter().chain(self.hf.footer.iter()).enumerate() {
            let text = line(raw, &f);
            if text.trim().is_empty() {
                continue;
            }
            let (w, asc, desc) = self.metrics.line(&text, &face, size);
            let x = match k % 3 {
                0 => margins[0],
                1 => (pw - w) * 0.5,
                _ => pw - margins[2] - w,
            };
            let y = if k < 3 { ph - self.hf.header_margin - asc } else { self.hf.footer_margin + desc };
            let run = TextRun { at: [0.0, 0.0], text, family: font.face.clone(), bold: face.bold, italic: face.italic, size, color, scale_x: 1.0, spacing: 0.0, width: w };
            let ti = TextItem { xform: Xform::translate(x, y), runs: alloc::vec![run] };
            items.push(Item { shape, top: shape, bbox: [x, y - desc, x + w, y + asc], role: Role::Text, kind: ItemKind::Text(alloc::boxed::Box::new(ti)) });
            // underlined, struck out: a line under the baseline, through the middle
            let lines = [(font.underline, -0.12 * size), (font.strike, 0.3 * size)];
            for (on, dy) in lines {
                if on {
                    let path = Path { subs: alloc::vec![Sub { start: [x, y + dy], segs: alloc::vec![Seg::Line([x + w, y + dy])], closed: false }] };
                    let stroke = Stroke { color, width: (size * 0.06).max(0.005), dash: Vec::new(), cap: Cap::Butt, join: Join::Miter };
                    items.push(Item { shape, top: shape, bbox: [x, y + dy - 0.01, x + w, y + dy + 0.01], role: Role::Text, kind: ItemKind::Stroke { path, stroke } });
                }
            }
        }
        let mut d = Drawing::default();
        d.width = pw;
        d.height = ph;
        d.scale = 1.0;
        d.color = 0xFF_FFFF;
        d.items = items;
        d.fonts.insert(font.face.clone());
        d
    }
}

// a text with its fields, one line
fn line(raw: &str, f: &Fields) -> String {
    hfio::expand(raw, f).chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect()
}

/// (print_layout.rs, print_ui.rs) the header and footer of one sheet as its display list (None:
/// the drawing has none)
pub(crate) fn overlay(prep: Option<&Prepared>, info: &SheetInfo, paper: (f64, f64), margins: [f64; 4]) -> Option<Drawing> {
    prep.map(|p| p.sheet(info, paper, margins)).filter(|d| !d.items.is_empty())
}

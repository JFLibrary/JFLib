// panel -- the panes of the editor (docked by shell.rs): the selection's properties (its name, its sort and what its kind has: widths,
// pavements, surface, dead ends, tracks, a river's widths, a parcel's use, floors, construction, roof and front, a
// wall's height, a point's direction and line, a bridge's width), the layers (a kind each, shown or hidden; the grid)
// and the findings of the checks (a click on one jumps to its place).  Every change of a value is a step of the undo
// history (Editor::edit).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::{t, tf};
use ui::*;

use crate::app::*;
use crate::checks;
use crate::model::*;

const ID_CHECKBTN: u32 = ID_PANEL + 20;
/// the findings' list (its rows take the ids after it)
const ID_LIST: u32 = 0x0030_0000;
const ID_PLAN_NAME: u32 = ID_PANEL + 8;
const ID_LAYER0: u32 = ID_PANEL + 40;
const ID_GRID: u32 = ID_PANEL + 60;
const ID_DEL: u32 = ID_PANEL + 61;
/// the width of the panel's fields (DIP): the panel's 320 less its padding and the scroll bar
const FIELD_W: i32 = 282;
/// the fields of one item: their ids after a base made of the item's id (the boxes keep no text of another item)
const FIELD_BASE: u32 = 0x0100_0000;

const R_WIDTH: RangeF = RangeF::new(0.5, 200.0, 0.5, 2, 0);
const R_SIDE: RangeF = RangeF::new(0.0, 20.0, 0.25, 2, 0);
const R_RIVER: RangeF = RangeF::new(0.5, 500.0, 1.0, 2, 0);
const R_HEIGHT: RangeF = RangeF::new(0.1, 40.0, 0.1, 2, 0);
const R_ANGLE: RangeF = RangeF::new(-360.0, 360.0, 15.0, 2, 0);
const R_FLOORS: Range = Range::new(1, MAX_FLOORS as i32, 1, 0);
const R_SHARE: Range = Range::new(0, 100, 5, 0);
const R_TRACKS: Range = Range::new(1, 8, 1, 0);
const R_RADIUS: RangeF = RangeF::new(0.0, 50.0, 0.5, 2, 0);
const R_PWIDTH: RangeF = RangeF::new(0.0, 200.0, 0.5, 2, 0);
const R_SEED: Range = Range::new(0, i32::MAX, 1, 0);

fn caption(ui: &mut Ui, s: &str) {
    ui.text(TS_CAPTION | TX_SECONDARY, s);
}

/// a number in metres: Some(new value) when the user changed it
fn metres(ui: &mut Ui, id: u32, label: &str, v: f64, r: &RangeF) -> Option<f64> {
    caption(ui, label);
    let mut x = v;
    ui.next_size(FIELD_W, 0);
    let ev = ui.number_box_f(id, &mut x, r);
    if ev & (EV_ACT | EV_COMMIT) != 0 && cents(x) != cents(v) { Some(q(x)) } else { None }
}

fn whole(ui: &mut Ui, id: u32, label: &str, v: i32, r: &Range) -> Option<i32> {
    caption(ui, label);
    let mut x = v;
    ui.next_size(FIELD_W, 0);
    let ev = ui.number_box(id, &mut x, r);
    if ev & (EV_ACT | EV_COMMIT) != 0 && x != v { Some(x) } else { None }
}

fn choice(ui: &mut Ui, id: u32, label: &str, v: u8, subs: &[Sub]) -> Option<u8> {
    caption(ui, label);
    let names: Vec<&str> = subs.iter().map(|s| t(s.label)).collect();
    let mut x = v as i32;
    ui.next_size(FIELD_W, 0);
    if ui.combobox(id, &mut x, &names) & EV_ACT != 0 && x != v as i32 && x >= 0 { Some(x as u8) } else { None }
}

pub fn props(e: &mut Editor, ui: &mut Ui) {
    ui.next_size(-1, -1);
    ui.scroll_begin(ID_PANEL + 5, SC_V);
    ui.box_begin(0, BOX_V | PAD_4, 6);
    match e.sel.len() {
        0 => plan_props(e, ui),
        1 => item_props(e, ui, e.sel[0]),
        n => {
            ui.text(TS_BODY_STRONG, &tf("{} Objekte gewählt", &[&format!("{n}")]));
            for id in e.sel.iter().take(12) {
                if let Some(it) = e.plan.get(*id) {
                    ui.text(TS_CAPTION | TX_SECONDARY, &checks::label(it));
                }
            }
            if n > 12 {
                caption(ui, "…");
            }
            if ui.button(ID_DEL, t("Löschen")) & EV_ACT != 0 {
                ui.cmd_run(CMD_DELETE, 0);
            }
        }
    }
    ui.box_end();
    ui.scroll_end();
}

fn plan_props(e: &mut Editor, ui: &mut Ui) {
    ui.text(TS_BODY_STRONG, t("Plan"));
    caption(ui, t("Name des Plans"));
    let mut name = e.plan.name.clone();
    ui.next_size(FIELD_W, 0);
    if ui.textbox(ID_PLAN_NAME, Some(t("Name")), &mut name, MAX_NAME as u32) & EV_ACT != 0 && name != e.plan.name {
        if e.name_of != u32::MAX {
            e.push_undo();
            e.name_of = u32::MAX;
        }
        e.plan.name = name.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
        e.ver += 1;
    }
    let w = e.plan.world;
    caption(ui, &tf("Welt: {} m × {} m", &[&fmt_m(w[2] - w[0]), &fmt_m(w[3] - w[1])]));
    ui.separator();
    for k in KINDS {
        let n = e.plan.count(k);
        if n > 0 {
            ui.text(TS_CAPTION, &format!("{}: {}", t(k.info().plural), n));
        }
    }
    if e.plan.items.is_empty() {
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Ein leerer Plan: ein Werkzeug wählen und in die Ansicht klicken."));
    }
}

fn item_props(e: &mut Editor, ui: &mut Ui, id: u32) {
    let Some(it) = e.plan.get(id).cloned() else { return };
    let base = FIELD_BASE + ((id & 0xFFFF) << 6);
    ui.next_size(FIELD_W, 0);
    ui.text(TS_BODY_STRONG | TX_WRAP, &checks::label(&it));
    caption(ui, &crate::tools::describe(&it));
    // the name: one undo step per selection and field (not one per character)
    caption(ui, t("Name"));
    let mut name = it.name.clone();
    ui.next_size(FIELD_W, 0);
    if ui.textbox(base, Some(t("ohne Namen")), &mut name, MAX_NAME as u32) & EV_ACT != 0 && name != it.name {
        let clean: String = name.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
        if e.name_of != id {
            e.push_undo();
            e.name_of = id;
        }
        if let Some(i) = e.plan.get_mut(id) {
            i.name = clean;
        }
        e.lock(&[id]);
        e.changed(&[id]);
    }
    let info = it.kind.info();
    let mut change: Option<Item> = None;
    let mut set = |f: &mut dyn FnMut(&mut Item)| {
        let mut n = change.take().unwrap_or_else(|| it.clone());
        f(&mut n);
        change = Some(n);
    };
    if !info.subs.is_empty() {
        let label = match it.kind {
            Kind::Street => t("Klasse"),
            Kind::Parcel => t("Nutzung"),
            _ => t("Art"),
        };
        if let Some(s) = choice(ui, base + 1, label, it.sub, info.subs) {
            set(&mut |i| i.sub = s);
        }
    }
    match it.kind {
        Kind::Street | Kind::Lane | Kind::Path | Kind::Railway | Kind::Bridge => {
            let label = if it.kind == Kind::Street { t("Breite der Fahrbahn (m)") } else { t("Breite (m)") };
            if let Some(w) = metres(ui, base + 2, label, it.width, &R_WIDTH) {
                set(&mut |i| i.width = w);
            }
        }
        _ => {}
    }
    if it.kind == Kind::Street {
        if let Some(w) = metres(ui, base + 3, t("Gehweg je Seite (m)"), it.sidewalk, &R_SIDE) {
            set(&mut |i| i.sidewalk = w);
        }
    }
    if matches!(it.kind, Kind::Street | Kind::Lane | Kind::Path | Kind::Square) {
        if let Some(s) = choice(ui, base + 4, t("Belag"), it.surface, &SURFACES) {
            set(&mut |i| i.surface = s);
        }
    }
    if it.kind.is_way() {
        if let Some(w) = metres(ui, base + 13, t("Eckradius an Kreuzungen (m)"), it.radius, &R_RADIUS) {
            set(&mut |i| i.radius = w);
        }
        let mut a = (it.open & OPEN_START != 0) as i32;
        let mut b = (it.open & OPEN_END != 0) as i32;
        if ui.checkbox(base + 5, t("Sackgasse am Anfang"), &mut a) & EV_ACT != 0 {
            set(&mut |i| i.open ^= OPEN_START);
        }
        if ui.checkbox(base + 6, t("Sackgasse am Ende"), &mut b) & EV_ACT != 0 {
            set(&mut |i| i.open ^= OPEN_END);
        }
    }
    match it.kind {
        Kind::Railway => {
            if let Some(n) = whole(ui, base + 7, t("Gleise"), it.tracks as i32, &R_TRACKS) {
                set(&mut |i| i.tracks = n as u8);
            }
        }
        Kind::River => {
            caption(ui, t("Breite an jedem Punkt (m), in Fließrichtung"));
            for k in 0..it.pts.len().min(40) {
                let mut x = it.width_at(k);
                ui.next_size(FIELD_W, 0);
                let ev = ui.number_box_f(base + 8 + k as u32, &mut x, &R_RIVER);
                if ev & (EV_ACT | EV_COMMIT) != 0 && cents(x) != cents(it.width_at(k)) {
                    let x = q(x);
                    set(&mut |i| {
                        if let Some(w) = i.widths.get_mut(k) {
                            *w = x;
                        }
                    });
                }
            }
        }
        Kind::Parcel => {
            if let Some(n) = whole(ui, base + 50, t("Geschosse von"), it.floors[0] as i32, &R_FLOORS) {
                set(&mut |i| {
                    i.floors[0] = n as u8;
                    i.floors[1] = i.floors[1].max(n as u8);
                });
            }
            if let Some(n) = whole(ui, base + 51, t("Geschosse bis"), it.floors[1] as i32, &R_FLOORS) {
                set(&mut |i| {
                    i.floors[1] = n as u8;
                    i.floors[0] = i.floors[0].min(n as u8);
                });
            }
            caption(ui, t("Bauweise (Anteile in %)"));
            for (k, b) in BUILDS.iter().enumerate() {
                if let Some(n) = whole(ui, base + 52 + k as u32, t(b.label), it.build[k] as i32, &R_SHARE) {
                    set(&mut |i| set_share(&mut i.build, k, n as u8));
                }
            }
            caption(ui, t("Die anderen Anteile folgen, so dass es 100 % bleiben."));
            if let Some(r) = choice(ui, base + 56, t("Dach"), it.roof, &ROOFS) {
                set(&mut |i| i.roof = r);
            }
            let mut fronts: Vec<String> = alloc::vec![String::from(t("Vorderseite: automatisch"))];
            for k in 0..it.pts.len() {
                fronts.push(tf("Vorderseite: Kante {}", &[&format!("{k}")]));
            }
            let refs: Vec<&str> = fronts.iter().map(|s| s.as_str()).collect();
            let mut f = it.front.map_or(0, |x| x as i32 + 1);
            caption(ui, t("Vorderseite"));
            ui.next_size(FIELD_W, 0);
            if ui.combobox(base + 57, &mut f, &refs) & EV_ACT != 0 {
                set(&mut |i| i.front = if f <= 0 { None } else { Some((f - 1) as u32) });
            }
            if let Some(rep) = &e.report {
                if let Some((edge, way, len)) = rep.fronts.get(&id) {
                    let w = e.plan.get(*way).map(checks::label).unwrap_or_default();
                    ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, &tf("Kante {} an {} ({} m)", &[&format!("{edge}"), &w, &fmt_m(*len)]));
                }
            }
        }
        Kind::Wall => {
            if let Some(w) = metres(ui, base + 2, t("Höhe (m)"), it.width, &R_HEIGHT) {
                set(&mut |i| i.width = w);
            }
            let mut c = it.closed as i32;
            if ui.checkbox(base + 9, t("Geschlossen"), &mut c) & EV_ACT != 0 {
                set(&mut |i| i.closed = !i.closed);
            }
        }
        Kind::Point => {
            if let Some(a) = metres(ui, base + 10, t("Richtung (Grad, von Norden im Uhrzeigersinn)"), it.angle, &R_ANGLE) {
                set(&mut |i| i.angle = a);
            }
            if it.sub == POINT_MARKER {
                // (S17) what a marker is, and whether its name is free
                ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Eine Markierung ist ein Punkt mit Namen und Richtung, den das Spiel selbst deutet: es findet sie an ihrem Namen."));
                let name = it.name.trim();
                if name.is_empty() {
                    ui.text(TS_CAPTION | TX_WRAP, t("Die Markierung braucht einen Namen."));
                } else if let Some(o) = e.plan.of(Kind::Point).find(|o| o.sub == POINT_MARKER && o.id != id && o.name.trim() == name) {
                    ui.text(TS_CAPTION | TX_WRAP, &tf("Den Namen trägt schon {}.", &[&checks::label(o)]));
                }
            }
            if it.sub == POINT_STOP {
                let lines: Vec<(u32, String)> = e.plan.of(Kind::Tram).map(|l| (l.id, checks::label(l))).collect();
                let mut names: Vec<&str> = alloc::vec![t("Linie: die nächste")];
                names.extend(lines.iter().map(|l| l.1.as_str()));
                let mut sel = lines.iter().position(|l| l.0 == it.line).map_or(0, |k| k as i32 + 1);
                caption(ui, t("Linie"));
                ui.next_size(FIELD_W, 0);
                if ui.combobox(base + 11, &mut sel, &names) & EV_ACT != 0 {
                    let l = if sel <= 0 { 0 } else { lines[(sel - 1) as usize].0 };
                    set(&mut |i| i.line = l);
                }
            }
        }
        Kind::Bridge => {
            let way = e.plan.get(it.way).map(checks::label).unwrap_or_else(|| String::from(t("aus der Lage")));
            let water = e.plan.get(it.water).map(checks::label).unwrap_or_else(|| String::from(t("aus der Lage")));
            ui.text(TS_CAPTION | TX_WRAP, &tf("Weg: {}", &[&way]));
            ui.text(TS_CAPTION | TX_WRAP, &tf("Wasser: {}", &[&water]));
        }
        Kind::Block | Kind::Special => {
            let mut dv = it.derived as i32;
            if ui.checkbox(base + 12, t("Abgeleitet (GC3 darf es neu machen)"), &mut dv) & EV_ACT != 0 {
                set(&mut |i| i.derived = !i.derived);
            }
            if it.kind == Kind::Block {
                caption(ui, t("Parzellen des Blocks (0: die Vorgabe nach seinen Wegen)"));
                if let Some(w) = metres(ui, base + 14, t("schmalste Front (m)"), it.pwidths[0], &R_PWIDTH) {
                    set(&mut |i| i.pwidths[0] = w);
                }
                if let Some(w) = metres(ui, base + 15, t("breiteste Front (m)"), it.pwidths[1], &R_PWIDTH) {
                    set(&mut |i| i.pwidths[1] = w);
                }
                if let Some(w) = metres(ui, base + 16, t("Tiefe (m)"), it.pdepth, &R_PWIDTH) {
                    set(&mut |i| i.pdepth = w);
                }
                if let Some(n) = whole(ui, base + 17, t("Samen der Breiten"), it.seed as i32, &R_SEED) {
                    set(&mut |i| i.seed = n.max(0) as u32);
                }
                if ui.button(base + 18, t("Neu ableiten")) & EV_ACT != 0 {
                    ui.cmd_run(CMD_DERIVE, 0);
                }
            }
        }
        _ => {}
    }
    if matches!(it.kind, Kind::Parcel | Kind::Bridge) {
        let mut dv = it.derived as i32;
        if ui.checkbox(base + 12, t("Abgeleitet (GC3 darf es neu machen)"), &mut dv) & EV_ACT != 0 {
            set(&mut |i| i.derived = !i.derived);
        }
    }
    if let Some(mut n) = change {
        // a derived parcel or bridge the user changes is locked (unless the change is the flag itself)
        if it.derived && n.derived && matches!(n.kind, Kind::Parcel | Kind::Bridge) {
            n.derived = false;
        }
        n.quantize();
        e.edit(&[id], |p| {
            if let Some(i) = p.get_mut(id) {
                *i = n;
            }
        });
    }
    ui.separator();
    if ui.button(ID_DEL, t("Löschen")) & EV_ACT != 0 {
        ui.cmd_run(CMD_DELETE, 0);
    }
}

/// one share of a parcel's construction set: the others follow in their proportions so that they make 100 %
pub fn set_share(b: &mut [u8; 4], k: usize, n: u8) {
    let n = n.min(100);
    let rest: u32 = b.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, &x)| x as u32).sum();
    let left = 100 - n as u32;
    let mut out = [0u8; 4];
    out[k] = n;
    if rest == 0 {
        // nothing else yet: the rest is plaster (or timber, if plaster was set)
        out[if k == 1 { 0 } else { 1 }] += left as u8;
    } else {
        let mut given = 0u32;
        for j in 0..4 {
            if j != k {
                let v = b[j] as u32 * left / rest;
                out[j] = v as u8;
                given += v;
            }
        }
        // what rounding left over goes to the largest other share (the first of equals)
        let big = (0..4).filter(|&j| j != k).max_by_key(|&j| (b[j], 4 - j)).unwrap_or(0);
        out[big] += (left - given) as u8;
    }
    *b = out;
}

pub fn layers(e: &mut Editor, ui: &mut Ui) {
    caption(ui, t("Ebenen: was die Ansicht zeigt"));
    let mut changed = false;
    for (k, kind) in KINDS.iter().enumerate() {
        let hidden = e.view.borrow().d.borrow().hidden.contains(kind);
        let mut v = (!hidden) as i32;
        let label = format!("{} ({})", t(kind.info().plural), e.plan.count(*kind));
        if ui.checkbox(ID_LAYER0 + k as u32, &label, &mut v) & EV_ACT != 0 {
            let vw = e.view.borrow();
            let mut d = vw.d.borrow_mut();
            if v != 0 {
                d.hidden.retain(|x| x != kind);
            } else {
                d.hidden.push(*kind);
            }
            changed = true;
        }
    }
    ui.separator();
    let mut g = e.view.borrow().grid as i32;
    if ui.checkbox(ID_GRID, t("Raster (10 m und 100 m)"), &mut g) & EV_ACT != 0 {
        e.view.borrow_mut().grid = g != 0;
        e.ver += 1;
    }
    let mut n = e.view.borrow().labels as i32;
    if ui.checkbox(ID_GRID + 2, t("Namen"), &mut n) & EV_ACT != 0 {
        e.view.borrow_mut().labels = n != 0;
        e.ver += 1;
    }
    if changed {
        e.rebuild();
    }
}

pub fn findings(e: &mut Editor, ui: &mut Ui) {
    ui.box_begin(0, BOX_H | BOX_XCENTER, 6);
    if ui.button(ID_CHECKBTN, t("Prüfen")) & EV_ACT != 0 {
        ui.cmd_run(CMD_CHECK, 0);
    }
    let n = e.report.as_ref().map_or(0, |r| r.findings.len());
    let head = if e.stale { tf("{} Befunde (veraltet: F5 prüft neu)", &[&format!("{n}")]) } else { tf("{} Befunde", &[&format!("{n}")]) };
    ui.text(TS_BODY, &head);
    ui.box_end();
    if n == 0 {
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Der Plan erfüllt alle Prüfregeln."));
        return;
    }
    // a row each: its number and rule, below it the text (two lines)
    let rows: Vec<(String, String)> = e.report.as_ref().map_or(Vec::new(), |r| r.findings.iter().enumerate().map(|(k, f)| (format!("{}. {}", k + 1, f.rule.title()), f.text.clone())).collect());
    let mut sel = e.finding;
    let before = sel;
    ui.next_size(-1, -1);
    let (a, b) = ui.list_begin(ID_LIST, &mut sel, rows.len() as i32, 66);
    for i in a..b {
        let (head, text) = &rows[i as usize];
        ui.list_item_begin(i);
        ui.box_begin(0, BOX_V | PAD_4, 2);
        ui.text(TS_BODY_STRONG, head);
        ui.next_size(FIELD_W - 16, 34);
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, text);
        ui.box_end();
        ui.list_item_end();
    }
    let _ = ui.list_end(&mut sel);
    if sel != before && sel >= 0 {
        e.jump(sel as usize);
        ui.repass();
    }
}

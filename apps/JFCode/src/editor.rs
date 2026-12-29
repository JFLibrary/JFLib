// editor -- the editor groups: tabs, the path line, the text (or picture, bytes, preview, settings, welcome page), the
// debugger's tool bar over it

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::{t, tf};
use ui::*;

use crate::app::*;
use crate::assist::Assist;
use crate::commands as c;
use crate::debug::St;
use crate::docs::Kind;
use crate::icons::{self, *};
use crate::{paint, settings, util};

const ID_GSPLIT: u32 = 0x0010_0000;
const ID_GROUP: u32 = 0x0011_0000; // + g * 0x1000: tabs + i, close + 0x400 + i, tools + 0x800
const ID_DBG: u32 = 0x0014_0000;
const ID_WELCOME: u32 = 0x0015_0000;
const ID_VIEW: u32 = 0x0400_0000; // pictures, bytes, previews: + uid * 16 + g
const TAB_H: i32 = 34;

impl Code {
    pub fn groups_view(&mut self, ui: &mut Ui) {
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V | BOX_CLIP, 0);
        let area = ui.box_rect();
        if self.split {
            let all = ui.px2dip(area[2]);
            ui.next_size(-1, -1);
            let w = self.split_w.min((all - 120).max(120));
            ui.split_begin(ID_GSPLIT, w, false);
            self.group(ui, 0);
            ui.split_next();
            self.group(ui, 1);
            let mut w = w;
            if ui.split_end(&mut w) {
                self.split_w = w;
            }
        } else {
            self.group(ui, 0);
        }
        if self.dbg.on() {
            self.debug_bar(ui, area);
        }
        ui.box_end();
    }

    fn group(&mut self, ui: &mut Ui, g: usize) {
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V | BOX_CLIP, 0);
        let r = ui.box_rect();
        // a press anywhere makes it the active group
        let (mx, my) = ui.mouse();
        if self.split && ui.pressed() != 0 && ui.popup_count() == 0 && ui.modal_active() == 0 && mx >= r[0] && mx < r[0] + r[2] && my >= r[1] && my < r[1] + r[3] && self.g != g {
            self.g = g;
            ui.repass();
        }
        self.tabs(ui, g);
        match self.groups[g].tab() {
            Some(Tab::Doc(u)) => self.doc_view(ui, g, u),
            Some(Tab::Preview(u)) => self.preview(ui, g, u),
            Some(Tab::Settings) => {
                ui.next_size(-1, -1);
                // (both groups may show it)
                ui.scroll_begin(ID_VIEW + 1 + g as u32 * 0x10, SC_V | pad(20));
                ui.heading(1, TS_SUBTITLE, t("Einstellungen"));
                ui.spacer(8);
                ui.id_scope(g as u32, |ui| ui.settings_page(wid("settings"), &mut self.set));
                ui.scroll_end();
            }
            Some(Tab::Keys) => self.keys_page(ui, g),
            Some(Tab::Welcome) | None => self.welcome(ui, g),
        }
        ui.box_end();
    }

    // ---- tabs

    fn tab_name(&self, x: Tab) -> (u32, String, bool) {
        match x {
            Tab::Doc(u) => self.doc(u).map_or((0, String::new(), false), |d| (icons::file_icon(d.lang), d.name.clone(), d.dirty())),
            Tab::Preview(u) => (JC_PREVIEW, tf("Vorschau: {}", &[self.doc(u).map_or("", |d| d.name.as_str())]), false),
            Tab::Settings => (IC_SETTINGS, String::from(t("Einstellungen")), false),
            Tab::Welcome => (JC_APP, String::from(t("Willkommen")), false),
            Tab::Keys => (IC_INFO, String::from(t("Tastenkürzel")), false),
        }
    }

    fn tabs(&mut self, ui: &mut Ui, g: usize) {
        let base = ID_GROUP + g as u32 * 0x1000;
        let h = ui.dp(TAB_H);
        ui.next_size(-1, TAB_H);
        ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_CLIP, 0);
        let bar = ui.box_rect();
        let (bg, line, hair) = (ui.color(T_BG), ui.color(T_LAYER_STROKE), ui.hair());
        paint::fill(ui, bar, bg);
        paint::fill(ui, [bar[0], bar[1] + bar[3] - hair, bar[2], hair], line);
        let tabs = self.groups[g].tabs.clone();
        let names: Vec<(u32, String, bool)> = tabs.iter().map(|x| self.tab_name(*x)).collect();
        // two files of one name show their folders
        let hints: Vec<String> = tabs
            .iter()
            .enumerate()
            .map(|(i, x)| match x {
                Tab::Doc(u) if names.iter().enumerate().any(|(k, n)| k != i && n.1 == names[i].1 && matches!(tabs[k], Tab::Doc(_))) => {
                    self.doc(*u).map_or(String::new(), |d| String::from(util::file_name(util::parent(&d.path))))
                }
                _ => String::new(),
            })
            .collect();
        let ws: Vec<i32> = names.iter().zip(&hints).map(|(n, x)| (paint::width(ui, TS_BODY, &n.1) + if x.is_empty() { 0 } else { paint::width(ui, TS_CAPTION, x) + ui.dp(6) } + ui.dp(10 + 16 + 6 + 8 + 20 + 6)).min(ui.dp(260))).collect();
        let tools = ui.dp(if matches!(self.groups[g].tab(), Some(Tab::Doc(_) | Tab::Preview(_))) { 92 } else { 8 });
        let room = (bar[2] - tools).max(1);
        let total: i32 = ws.iter().sum();
        let act = self.groups[g].active;
        // a strip that is too long scrolls: the wheel, a finger, and to the tab that was chosen
        ui.next_rect_px(bar[0], bar[1], room, bar[3]);
        ui.scroll_begin(base + 0x900, SC_H | SC_NOBAR);
        let mut x = ui.place(total, h)[0];
        let narrow = core::mem::replace(&mut self.groups[g].room, room) != room;
        if (core::mem::take(&mut self.groups[g].show) || narrow) && act < ws.len() && bar[2] > 0 {
            let a: i32 = ws[..act].iter().sum();
            let sc = bar[0] - x;
            let to = sc.min(a).max(a + ws[act] - room).max(0);
            if to != sc {
                ui.scroll_to(base + 0x900, ui.px2dip(to), -1);
            }
        }
        let mut shut = None;
        for (i, (icon, name, dirty)) in names.iter().enumerate() {
            let r = [x, bar[1], ws[i], h];
            x += ws[i];
            if r[0] + r[2] < bar[0] || r[0] > bar[0] + room {
                continue;
            }
            let id = base + i as u32;
            let ev = ui.hit_rect(id, r[0], r[1], r[2], r[3], 0);
            let state = ui.last_state();
            let sel = i == act;
            let hot = sel && g == self.g;
            if sel {
                let f = ui.color(T_LAYER) | 0xFF00_0000;
                paint::fill(ui, r, f);
                paint::fill(ui, [r[0], r[1], hair, r[3]], line);
                paint::fill(ui, [r[0] + r[2] - hair, r[1], hair, r[3]], line);
                let (c, t) = if hot { (ui.color(T_ACCENT), ui.dp(2)) } else { (line, hair) };
                paint::fill(ui, [r[0], r[1], r[2], t], c);
            } else if ev & (EV_HOVER | EV_HELD) != 0 {
                let c = ui.color(T_SUBTLE_HOVER);
                paint::fill(ui, [r[0], r[1], r[2], r[3] - hair], c);
            }
            if ev & EV_ACT != 0 && (!sel || g != self.g) {
                self.show_tab(g, tabs[i]);
                ui.repass();
            }
            if ev & EV_RCLICK != 0 {
                self.menu_tab = (g, i);
                ui.menu_popup(self.menus[1]);
            }
            // the middle button closes
            let (mx, my) = ui.mouse();
            if ui.pressed() & (1 << BTN_MIDDLE) != 0 && mx >= r[0] && mx < r[0] + r[2] && my >= r[1] && my < r[1] + r[3] {
                shut = Some(tabs[i]);
            }
            ui.last_set(r, state | if sel { SS_SELECTED as u32 } else { 0 });
            ui.sem(K_TAB, id, Some(name), i as i32);
            let fg = ui.color(if sel { T_TEXT } else { T_TEXT2 });
            let p = ui.dp(16);
            let mut tx = r[0] + ui.dp(10);
            paint::icon(ui, *icon, [tx, r[1], p, r[3]], 16, fg);
            tx += p + ui.dp(6);
            let end = r[0] + r[2] - ui.dp(28);
            tx += paint::text(ui, TS_BODY, tx, r, name, fg, (end - tx).max(1));
            if !hints[i].is_empty() && end - tx > ui.dp(16) {
                let c = ui.color(T_TEXT3);
                paint::text(ui, TS_CAPTION, tx + ui.dp(6), r, &hints[i], c, end - tx - ui.dp(6));
            }
            // the cross, or the dot of a changed file until the pointer is there
            let k = ui.dp(20);
            let cr = [r[0] + r[2] - ui.dp(25), r[1] + (r[3] - k) / 2, k, k];
            let cid = base + 0x400 + i as u32;
            let cev = ui.hit_rect(cid, cr[0], cr[1], cr[2], cr[3], 0);
            if cev & EV_HOVER != 0 {
                let c = ui.color(T_SUBTLE_HOVER);
                ui.cmd_rrect(cr[0], cr[1], cr[2], cr[3], ui.dp(3), 0, c, 0, 0);
            }
            if *dirty && cev & EV_HOVER == 0 {
                let q = ui.dp(8);
                ui.cmd_rrect(cr[0] + (k - q) / 2, cr[1] + (k - q) / 2, q, q, q / 2, 0, fg, 0, 0);
            } else if sel || (ev | cev) & EV_HOVER != 0 {
                paint::icon(ui, IC_CANCEL, cr, 10, fg);
            }
            if cev & EV_ACT != 0 {
                shut = Some(tabs[i]);
            }
            ui.last_set(cr, 0);
            ui.sem(K_BUTTON, cid, Some(&tf("{} schließen", &[name])), 0);
            if let Tab::Doc(u) = tabs[i]
                && let Some(d) = self.doc(u)
                && !d.path.is_empty()
            {
                let p = String::from(self.ws.shown(&d.path));
                ui.last_set(r, 0);
                ui.tooltip_part(&p, id as u64);
            }
        }
        ui.scroll_end();
        // the tools at the end
        ui.next_rect_px(bar[0] + room, bar[1], tools, bar[3]);
        ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_END, 2);
        if let Some(Tab::Doc(u) | Tab::Preview(u)) = self.groups[g].tab()
            && let Some((lang, dbg)) = self.doc(u).map(|d| (d.lang, d.lang.debug && !d.scratch))
        {
            if dbg && paint::tool(ui, base + 0x800, JC_RUN, &format!("{} ({})", t("Ohne Debuggen ausführen"), ui.accel_text(c::RUN)), !self.dbg.on()) {
                self.g = g;
                ui.cmd_run(c::RUN, 0);
            }
            if matches!(lang.id, "markdown" | "html") && paint::tool(ui, base + 0x801, JC_PREVIEW, &format!("{} ({})", t("Vorschau"), ui.accel_text(c::PREVIEW)), true) {
                self.g = g;
                ui.cmd_run(c::PREVIEW, 0);
            }
            if paint::tool(ui, base + 0x802, JC_SPLIT, &format!("{} ({})", t("Editor teilen"), ui.accel_text(c::SPLIT)), true) {
                self.g = g;
                ui.cmd_run(c::SPLIT, 0);
            }
        }
        ui.box_end();
        ui.box_end();
        if let Some(x) = shut {
            self.close(g, alloc::vec![x], false);
            ui.repass();
        }
    }

    // ---- a document

    // the path and the symbol at the caret
    fn crumbs(&mut self, ui: &mut Ui, g: usize, uid: u32) {
        let Some(d) = self.doc(uid) else { return };
        let line = d.code.selection().caret.line;
        let mut parts: Vec<String> = if d.path.is_empty() { alloc::vec![d.name.clone()] } else { self.ws.shown(&d.path).split('/').filter(|s| !s.is_empty()).map(String::from).collect() };
        if parts.len() > 6 {
            let n = parts.len();
            parts.drain(..n - 6);
        }
        // the symbols that hold the caret, from the nearest one outwards; one ends with the first fold of its head
        let mut syms: Vec<String> = Vec::new();
        let mut depth = u16::MAX;
        for i in (0..d.outline.partition_point(|s| s.line <= line)).rev().take(2000) {
            let s = &d.outline[i];
            if s.depth >= depth {
                continue;
            }
            let next = d.outline.get(i + 1).map_or(usize::MAX, |n| n.line).min(s.line + 13);
            let end = (s.line..next).find_map(|l| d.code.fold_at(l)).map_or(s.line, |f| f.0 + 1);
            if line <= end {
                syms.insert(0, s.name.clone());
                depth = s.depth;
            }
            if s.depth == 0 {
                break;
            }
        }
        let icon = icons::file_icon(d.lang);
        ui.next_size(-1, 24);
        ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_CLIP, 0);
        let r = ui.box_rect();
        let (bg, line, hair) = (ui.color(T_LAYER) | 0xFF00_0000, ui.color(T_DIVIDER), ui.hair());
        paint::fill(ui, r, bg);
        paint::fill(ui, [r[0], r[1] + r[3] - hair, r[2], hair], line);
        let (c1, c2) = (ui.color(T_TEXT2), ui.color(T_TEXT3));
        let mut x = r[0] + ui.dp(12);
        let last = parts.len() - 1;
        for (i, p) in parts.iter().enumerate() {
            if i == last {
                let w = ui.dp(14);
                paint::icon(ui, icon, [x, r[1], w, r[3]], 14, c1);
                x += w + ui.dp(5);
            }
            x += paint::text(ui, TS_CAPTION, x, r, p, c1, 0);
            if i != last {
                let w = ui.dp(16);
                paint::icon(ui, IC_CHEV_RIGHT_SMALL, [x, r[1], w, r[3]], 10, c2);
                x += w;
            }
        }
        let shown = parts.join(" › ");
        ui.last_set(r, 0);
        ui.sem(K_TEXT, ID_GROUP + g as u32 * 0x1000 + 0x900, Some(&shown), 0);
        let mut any = false;
        for s in &syms {
            let w = ui.dp(16);
            paint::icon(ui, IC_CHEV_RIGHT_SMALL, [x, r[1], w, r[3]], 10, c2);
            x += w;
            let s = util::cut(s, 48);
            let tw = paint::width(ui, TS_CAPTION, &s);
            let id = ID_GROUP + g as u32 * 0x1000 + 0x901;
            if !any {
                let ev = ui.hit_rect(id, x, r[1], (r[0] + r[2] - x).max(1), r[3], 0);
                if ev & EV_ACT != 0 {
                    ui.cmd_run(c::GOTO_SYMBOL, 0);
                }
                any = true;
            }
            paint::text(ui, TS_CAPTION, x, r, &s, c1, 0);
            x += tw;
        }
        ui.box_end();
    }

    fn doc_view(&mut self, ui: &mut Ui, g: usize, uid: u32) {
        self.crumbs(ui, g, uid);
        let folds = self.set.get(&settings::FOLDS);
        let id = eid(uid, g);
        let vid = ID_VIEW + uid * 16 + g as u32;
        if self.wants(id) {
            ui.focus(id);
        }
        let Some(i) = self.docs.iter().position(|d| d.uid == uid) else { return };
        let d = &mut self.docs[i];
        ui.next_size(-1, -1);
        match &mut d.kind {
            Kind::Image(sf, st) => {
                let s = format!("{} × {} – {} %", sf.w, sf.h, st.zoom_pct());
                ui.box_begin(0, BOX_V, 0);
                ui.next_size(-1, -1);
                ui.image_view(vid, st, ViewImage::Bitmap(sf, 1), 0);
                ui.box_begin(0, BOX_H | pad(6), 0);
                ui.text(TS_CAPTION | TX_SECONDARY, &s);
                ui.box_end();
                ui.box_end();
                return;
            }
            Kind::Hex(data, st) => {
                ui.hex_view(vid, st, data, &[]);
                return;
            }
            Kind::Text => {}
        }
        let hl = (d.lang.hl)();
        let mut flags = CE_NO_FRAME | CE_MARKS;
        if d.scratch {
            flags |= CE_READONLY;
        } else if d.lang.debug || !d.bps.is_empty() {
            flags |= CE_BREAKPOINTS;
        }
        if folds {
            flags |= CE_FOLDS;
        }
        let path = d.path.clone();
        let ev = {
            let mut a = Assist { lang: d.lang, uid, path: &path, servers: &mut self.servers, dbg: &mut self.dbg };
            ui.code_editor_with(id, &mut d.code, &hl, Some(&mut a), flags)
        };
        if ev & EV_ACT != 0 {
            d.build.clear();
            self.status.clear();
        }
        let now = ui.now();
        if d.refresh_soon(now) {
            // (the editor drew the old findings and folds in this pass)
            ui.repass();
        }
        if ev & EV_FOCUS != 0 && self.g != g && ui.pressed() != 0 {
            self.g = g;
        }
        for e in ui.code_events(id) {
            self.g = g;
            match e {
                CodeEv::Definition(p) => self.definition(ui, uid, p),
                CodeEv::Rename(p) => self.rename_box(ui, uid, p),
                CodeEv::Format => self.format(uid, false),
                CodeEv::Breakpoint(l) => {
                    if let Some(d) = self.doc_mut(uid) {
                        d.toggle_bp(l);
                    }
                    self.bps_changed(uid);
                }
                _ => {}
            }
            ui.repass();
        }
    }

    // ---- previews

    fn preview(&mut self, ui: &mut Ui, g: usize, uid: u32) {
        let Some(d) = self.docs.iter().find(|d| d.uid == uid) else { return };
        let html = d.lang.id == "html";
        let dir = String::from(util::parent(&d.path));
        let rev = (d.code.revision(), d.code.line_count());
        let p = self.previews.entry(uid).or_insert_with(|| Preview { st: MdViewState::new(), text: String::new(), rev: None });
        if p.rev != Some(rev) {
            p.rev = Some(rev);
            p.text = d.code.text();
        }
        let id = ID_VIEW + uid * 16 + 8 + g as u32;
        ui.next_size(-1, -1);
        let ev = if html { ui.html_view(id, &mut p.st, &p.text, 0) } else { ui.markdown_view(id, &mut p.st, &p.text, 0) };
        // pictures beside the file; nothing is fetched from the network
        for a in p.st.image_requests() {
            let b = if a.contains("://") { None } else { plat::read_file(&util::clean(&util::join(&dir, &a))) };
            p.st.set_image(&a, b.as_deref());
        }
        if let Some(l) = ev.link {
            if l.starts_with("http://") || l.starts_with("https://") || l.starts_with("mailto:") {
                ui.open_url(&l);
            } else if !l.starts_with('#') {
                let f = util::clean(&util::join(&dir, l.split('#').next().unwrap_or(&l)));
                if plat::file_exists(&f) == 1 {
                    self.g = if self.split { 1 - g } else { g };
                    self.goto(ui, &f, 0, 0, true);
                }
            }
        }
    }

    // ---- the debugger's tool bar

    fn debug_bar(&mut self, ui: &mut Ui, area: [i32; 4]) {
        let run = self.dbg.v.st == St::Running;
        let w = ui.dp(6 * 30 + 12);
        // at the right, where it covers the least text
        let x = area[0] + (area[2] - w - ui.dp(28)).max(0);
        ui.next_rect_px(x, area[1] + ui.dp(TAB_H + 30), w, ui.dp(34));
        ui.box_begin(ID_DBG, BOX_H | BOX_XCENTER | BOX_CARD | BOX_BLOCK | pad(4), 4);
        ui.focus_group_begin(0);
        let paused = self.dbg.v.st == St::Paused;
        let tools = [
            if run { (c::PAUSE, JC_PAUSE, t("Anhalten"), true) } else { (c::DEBUG, JC_CONTINUE, t("Weiter"), paused) },
            (c::OVER, JC_OVER, t("Prozedurschritt"), paused),
            (c::INTO, JC_INTO, t("Einzelschritt"), paused),
            (c::OUT, JC_OUT, t("Rücksprung"), paused),
            (c::RESTART, JC_RESTART, t("Neu starten"), true),
            (c::STOP, JC_STOP, t("Debuggen beenden"), true),
        ];
        for (i, (id, icon, tip, on)) in tools.into_iter().enumerate() {
            let k = ui.accel_text(id);
            if paint::tool(ui, ID_DBG + 1 + i as u32, icon, &if k.is_empty() { String::from(tip) } else { format!("{tip} ({k})") }, on) {
                ui.cmd_run(id, 0);
            }
        }
        ui.focus_group_end();
        ui.box_end();
    }

    // ---- pages

    fn welcome(&mut self, ui: &mut Ui, g: usize) {
        let base = ID_WELCOME + g as u32 * 0x100;
        ui.next_size(-1, -1);
        ui.scroll_begin(ID_VIEW + 2 + g as u32, SC_V | pad(36));
        ui.box_begin(0, BOX_H | BOX_XCENTER, 14);
        ui.icon(JC_APP, 44);
        ui.box_begin(0, BOX_V, 0);
        ui.heading(1, TS_TITLE, "JFCode");
        ui.text(TS_BODY | TX_SECONDARY, t("Code-Editor mit Debugger für JFScript, Rust, Rattle und mehr"));
        ui.box_end();
        ui.box_end();
        ui.spacer(24);
        ui.box_begin(0, BOX_H | BOX_XSTART, 56);
        ui.box_begin(0, BOX_V | BOX_XSTART, 6);
        ui.heading(2, TS_BODY_STRONG, t("Start"));
        for (i, (cmd, icon, label)) in
            [(c::NEW, IC_ADD, t("Neue Datei")), (c::OPEN, IC_OPEN_FILE, t("Datei öffnen…")), (c::OPEN_FOLDER, IC_FOLDER_OPEN, t("Ordner öffnen…")), (c::PALETTE, IC_SEARCH, t("Befehl suchen…"))].into_iter().enumerate()
        {
            ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
            ui.next_icon(icon);
            ui.next_flags(ST_SUBTLE);
            if ui.button(base + i as u32, label) & EV_ACT != 0 {
                ui.cmd_run(cmd, 0);
            }
            let k = ui.accel_text(cmd);
            ui.text(TS_CAPTION | TX_TERTIARY, &k);
            ui.box_end();
        }
        ui.box_end();
        ui.box_begin(0, BOX_V | BOX_XSTART, 6);
        ui.heading(2, TS_BODY_STRONG, t("Zuletzt geöffnet"));
        if self.recent.is_empty() {
            ui.text(TS_BODY | TX_SECONDARY, t("Noch nichts geöffnet"));
        }
        for (i, r) in self.recent.iter().take(6).enumerate() {
            ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
            ui.next_icon(IC_FOLDER);
            ui.next_flags(ST_SUBTLE);
            if ui.button(base + 0x20 + i as u32, util::file_name(r)) & EV_ACT != 0 {
                ui.cmd_run(c::RECENT + i as u32, 0);
            }
            ui.text(TS_CAPTION | TX_TERTIARY, &util::cut(util::parent(r), 50));
            ui.box_end();
        }
        ui.box_end();
        ui.box_end();
        ui.spacer(24);
        ui.heading(2, TS_BODY_STRONG, t("Sprachen"));
        ui.spacer(4);
        ui.box_begin(0, BOX_H | BOX_WRAP | BOX_XCENTER, 14);
        for l in crate::lang::LANGS.iter().skip(1) {
            ui.box_begin(0, BOX_H | BOX_XCENTER, 5);
            ui.icon(icons::file_icon(l), 18);
            ui.text(TS_CAPTION | TX_SECONDARY, l.name);
            ui.box_end();
        }
        ui.box_end();
        ui.scroll_end();
    }

    fn keys_page(&mut self, ui: &mut Ui, g: usize) {
        ui.next_size(-1, -1);
        ui.scroll_begin(ID_VIEW + 5 + g as u32 * 0x10, SC_V | pad(24));
        ui.heading(1, TS_SUBTITLE, t("Tastenkürzel"));
        ui.spacer(8);
        ui.gridbox_begin(ID_WELCOME + 0x800 + g as u32, &[340, -1], 0, 4);
        for x in c::CMDS.iter().filter(|x| x.key != 0) {
            let l = i18n::t(x.label).replace('&', "");
            ui.text(TS_BODY, &l);
            let k = ui.accel_text(x.id);
            ui.text(TS_BODY | TX_SECONDARY, &k);
        }
        for (l, vk, m) in [
            (t("Vorschläge zeigen"), VK_SPACE, MOD_CTRL),
            (t("Nächste Fundstelle"), VK_F3, 0),
            (t("Nächster Fehler im Editor"), VK_F8, 0),
            (t("Bereich zuklappen"), VK_OEM_4, MOD_CTRL | MOD_SHIFT),
            (t("Bereich aufklappen"), VK_OEM_6, MOD_CTRL | MOD_SHIFT),
        ] {
            ui.text(TS_BODY, l);
            let k = ui.key_text(vk, m);
            ui.text(TS_BODY | TX_SECONDARY, &k);
        }
        ui.gridbox_end();
        ui.scroll_end();
    }
}

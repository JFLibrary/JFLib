// side -- the side bar: the explorer, the search over all files, git, Ausführen und Debuggen, the outline

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::{t, tf};
use ui::*;

use crate::app::*;
use crate::commands as c;
use crate::debug::St;
use crate::icons::{self, *};
use crate::lang::Lang;
use crate::tree::{self, Row};
use crate::ws;
use crate::{paint, util};

pub const ID_TREE: u32 = 0x0002_0000; // rows + 1 + i
const ID_FOUND: u32 = 0x0004_0000;
const ID_GITLIST: u32 = 0x0006_0000;
const ID_VARS: u32 = 0x0007_0000;
const ID_SYMS: u32 = 0x0008_0000;
pub const ID_SEARCH: u32 = 400; // the box and what stands around it
const ID_TOOLS: u32 = 420;
const ID_GITBOX: u32 = 440;
const ID_DEBUG: u32 = 460;
const ID_STACK: u32 = 0x0009_0000;
const ID_BPS: u32 = 0x0009_1000;
const ROW: i32 = 22;

impl Code {
    pub fn side_bar(&mut self, ui: &mut Ui) {
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V | BOX_CLIP, 0);
        let r = ui.box_rect();
        let bg = ui.color(T_LAYER) | 0xFF00_0000;
        paint::fill(ui, r, bg);
        match self.side {
            Side::Files => self.files(ui),
            Side::Search => self.search_view(ui),
            Side::Git => self.git_view(ui),
            Side::Debug => self.debug_view(ui),
            Side::Outline => self.outline_view(ui),
        }
        ui.box_end();
    }

    // the head of a view: its name, tools at the end (id, icon, tip, command)
    fn head(&mut self, ui: &mut Ui, title: &str, tools: &[(u32, u32, &str)]) {
        ui.next_size(-1, 34);
        ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_CLIP, 2);
        ui.spacer(10);
        ui.next_size(-1, 0);
        ui.heading(1, TS_BODY_STRONG | TX_ELLIPSIS, title);
        for (i, (cmd, icon, tip)) in tools.iter().enumerate() {
            if paint::tool(ui, ID_TOOLS + i as u32, *icon, tip, true) {
                ui.cmd_run(*cmd, 0);
            }
        }
        ui.spacer(4);
        ui.box_end();
    }

    // ---- the explorer

    fn files(&mut self, ui: &mut Ui) {
        if !self.ws.is_open() {
            self.head(ui, t("Explorer"), &[]);
            ui.box_begin(0, BOX_V | pad(12), 10);
            ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, t("Es ist noch kein Ordner geöffnet."));
            if ui.accent_button(ID_TOOLS + 9, t("Ordner öffnen")) & EV_ACT != 0 {
                ui.cmd_run(c::OPEN_FOLDER, 0);
            }
            ui.box_end();
            return;
        }
        let name = String::from(self.ws.name());
        self.head(
            ui,
            &name,
            &[(c::X_NEW_FILE, IC_ADD, t("Neue Datei")), (c::X_NEW_DIR, IC_NEW_FOLDER, t("Neuer Ordner")), (c::X_REFRESH, IC_REFRESH, t("Aktualisieren")), (c::X_COLLAPSE, JC_COLLAPSE, t("Alle Ordner zuklappen"))],
        );
        if core::mem::take(&mut self.reveal_tree) {
            let p = self.active_path();
            if !p.is_empty() {
                self.ws.reveal(&p);
            }
        }
        if self.wants(ID_TREE) {
            ui.focus(ID_TREE + 1);
        }
        self.ws.rows();
        let mut st = core::mem::take(&mut self.ws.tree);
        let root = if self.git.top.is_empty() { self.ws.root.clone() } else { self.git.top.clone() };
        // the changed files by their path, and every folder above one
        let mut marks: BTreeMap<&str, char> = BTreeMap::new();
        for c in &self.git.changes {
            marks.insert(&c.path, c.mark);
            let mut d = util::parent(&c.path);
            while !d.is_empty() && marks.insert(d, '•').is_none() {
                d = util::parent(d);
            }
        }
        let rows = self.ws.rows();
        let v: Vec<Row> = rows
            .iter()
            .map(|r| {
                let m = marks.get(util::rel(&root, &r.path)).copied();
                Row {
                    key: r.key,
                    depth: r.depth,
                    kids: r.dir,
                    icon: if !r.dir { icons::file_icon(Lang::of_path(&r.path)) } else if st.expanded.contains(&r.key) { IC_FOLDER_OPEN } else { IC_FOLDER },
                    label: &r.name,
                    more: "",
                    right: match m {
                        None => "",
                        Some('M') => "M",
                        Some('A') => "A",
                        Some('D') => "D",
                        Some('R') => "R",
                        Some('U') => "U",
                        Some('•') => "•",
                        Some(_) => "!",
                    },
                    tint: match m {
                        None => 0,
                        Some('U' | 'A') => T_OK,
                        Some('D') => T_CRIT,
                        Some(_) => T_WARN,
                    },
                }
            })
            .collect();
        let ev = tree::view(ui, ID_TREE, &mut st, &v, ROW);
        self.ws.tree = st;
        if ev.focused {
            if ui.key(VK_F2) {
                ui.cmd_run(c::X_RENAME, 0);
            }
            if ui.key(VK_DELETE) {
                ui.cmd_run(c::X_DELETE, 0);
            }
        }
        if ev.menu {
            ui.menu_popup(self.menus[0]);
        }
        if ev.toggled.is_some() {
            self.ws.touch();
            ui.repass();
        }
        // a click opens a file or a folder; Enter and a double click give the editor the keyboard
        if let Some((k, keep)) = ev.activated.map(|k| (k, 0)).or(ev.click.map(|k| (k, 1))) {
            match self.ws.row(k).map(|r| r.dir) {
                Some(false) => ui.cmd_run(c::OPEN_ROW, keep),
                Some(true) => ui.cmd_run(c::X_OPEN, 0),
                None => {}
            }
        }
    }

    // ---- the search

    fn search_view(&mut self, ui: &mut Ui) {
        self.head(ui, t("Suche"), &[]);
        ui.box_begin(0, BOX_V | pad(10), 6);
        let mut go = false;
        ui.next_size(-1, 0);
        let ev = ui.textbox_icon(ID_SEARCH, IC_SEARCH, Some(t("In allen Dateien suchen")), &mut self.search.query, 1024);
        if self.wants(ID_SEARCH) {
            ui.focus(ID_SEARCH);
            let q = self.search.query.clone();
            ui.textbox_select(ID_SEARCH, &q, 0, q.len());
        }
        if ev & EV_COMMIT != 0 && self.search.query != self.search.ran {
            go = true;
        }
        let mut rep = self.search.show_replace as i32;
        if self.search.show_replace {
            ui.box_begin(0, BOX_H | BOX_XCENTER, 6);
            ui.next_size(-1, 0);
            ui.textbox(ID_SEARCH + 1, Some(t("Ersetzen durch")), &mut self.search.replace, 1024);
            ui.next_flags(if self.search.hits > 0 && !self.search.running { 0 } else { ST_DISABLED });
            if ui.button(ID_SEARCH + 2, t("Alle ersetzen")) & EV_ACT != 0 {
                let (f, n) = self.search.replace_all(&mut self.docs);
                self.status = tf("{} Stellen in {} Dateien ersetzt", &[&format!("{n}"), &format!("{f}")]);
                ui.repass();
            }
            ui.box_end();
        }
        ui.next_size(-1, 0);
        if ui.textbox(ID_SEARCH + 3, Some(t("Nur in: src, *.rs")), &mut self.search.include, 256) & EV_COMMIT != 0 && !self.search.ran.is_empty() && !self.search.running {
            go = true;
        }
        ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_WRAP, 6);
        ui.next_flags(ST_COMPACT);
        go |= ui.toggle_button(ID_SEARCH + 4, "Aa", &mut self.search.case) & EV_ACT != 0;
        ui.tooltip(t("Groß- und Kleinschreibung"));
        ui.next_flags(ST_COMPACT);
        go |= ui.toggle_button(ID_SEARCH + 5, "ab|", &mut self.search.word) & EV_ACT != 0;
        ui.tooltip(t("Nur ganze Wörter"));
        ui.next_flags(ST_COMPACT);
        if ui.toggle_button(ID_SEARCH + 6, t("Ersetzen"), &mut rep) & EV_ACT != 0 {
            self.search.show_replace = rep != 0;
        }
        ui.box_end();
        let s = self.search.status();
        if !s.is_empty() {
            ui.box_begin(0, BOX_H | BOX_XCENTER, 6);
            ui.next_size(-1, 0);
            ui.text(TS_CAPTION | TX_SECONDARY | TX_ELLIPSIS, &s);
            if self.search.running && paint::tool(ui, ID_SEARCH + 7, IC_CANCEL, t("Suche abbrechen"), true) {
                self.search.stop();
            }
            ui.box_end();
        }
        ui.box_end();
        // (without a folder: the open files)
        if go {
            let files = if self.ws.files.is_empty() { self.docs.iter().filter(|d| !d.path.is_empty()).map(|d| d.path.clone()).collect() } else { self.ws.files.clone() };
            self.search.start(&files, &self.root());
            ui.repass();
        }
        // the results: a file, its matches below it; the key of a match is file * 2^20 + match
        let mut st = core::mem::take(&mut self.search.tree);
        let mut keys: Vec<(u64, usize, usize)> = Vec::new();
        let mut label: Vec<(String, String, String)> = Vec::new();
        for (i, f) in self.search.found.iter().enumerate() {
            let k = ws::key(&f.path);
            keys.push((k, i, usize::MAX));
            let r = self.ws.shown(&f.path);
            label.push((String::from(util::file_name(r)), format!("  {}", util::parent(r)), format!("{}", f.hits.len())));
            if st.expanded.contains(&k) {
                for (j, h) in f.hits.iter().enumerate() {
                    keys.push((((i as u64) << 24 | j as u64) << 1, i, j));
                    label.push((h.text.clone(), String::new(), format!("{}", h.line + 1)));
                }
            }
        }
        let rows: Vec<Row> = keys
            .iter()
            .zip(&label)
            .map(|(k, l)| Row {
                key: k.0,
                depth: (k.2 != usize::MAX) as u16,
                kids: k.2 == usize::MAX,
                icon: if k.2 == usize::MAX { icons::file_icon(Lang::of_path(&self.search.found[k.1].path)) } else { 0 },
                label: &l.0,
                more: &l.1,
                right: &l.2,
                tint: 0,
            })
            .collect();
        let ev = tree::view(ui, ID_FOUND, &mut st, &rows, ROW);
        if let Some(k) = ev.click.filter(|k| k & 1 == 1) {
            // a click on a file's row opens or closes it
            if !st.expanded.remove(&k) {
                st.expanded.insert(k);
            }
            ui.repass();
        }
        let cur = st.cur;
        self.search.tree = st;
        if (ev.moved || ev.click.is_some() || ev.activated.is_some())
            && let Some(&(_, i, j)) = cur.and_then(|c| keys.iter().find(|k| k.0 == c))
            && j != usize::MAX
        {
            let (p, l, a, b) = {
                let f = &self.search.found[i];
                (f.path.clone(), f.hits[j].line, f.hits[j].a, f.hits[j].b)
            };
            self.goto(ui, &p, l, a, true);
            if let Some(d) = self.docs.iter_mut().find(|d| d.path == p) {
                let (x, y) = (d.code.clamp(TextPos { line: l, byte: a }), d.code.clamp(TextPos { line: l, byte: b }));
                d.code.set_selection(TextSel::new(x, y));
            }
            if ev.activated.is_none() {
                // the arrows go on through the results
                self.want = None;
                ui.focus(ID_FOUND + 1);
            }
        }
    }

    // ---- git

    fn git_view(&mut self, ui: &mut Ui) {
        self.head(ui, t("Quellcodeverwaltung"), &[(c::X_REFRESH, IC_REFRESH, t("Aktualisieren"))]);
        if !self.ws.is_open() || self.git.missing || !self.git.repo {
            ui.box_begin(0, BOX_V | pad(12), 10);
            let s = if self.git.missing {
                t("Das Programm git ist nicht installiert.")
            } else if !self.ws.is_open() {
                t("Es ist noch kein Ordner geöffnet.")
            } else if self.git.busy() {
                t("Wird gelesen …")
            } else {
                t("Der Ordner gehört zu keinem Git-Repository.")
            };
            ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, s);
            if self.ws.is_open() && !self.git.missing && !self.git.busy() && ui.button(ID_GITBOX + 9, t("Repository anlegen")) & EV_ACT != 0 {
                self.git.init();
            }
            ui.box_end();
            return;
        }
        ui.box_begin(0, BOX_V | pad(10), 8);
        ui.next_size(-1, 64);
        ui.textbox(ID_GITBOX, Some(t("Nachricht des Commits")), &mut self.git.message, 8192 | TB_MULTI | TB_WRAP);
        let staged = self.git.changes.iter().filter(|c| c.staged).count();
        let ok = !self.git.message.trim().is_empty() && self.git.changes.iter().any(|c| c.staged || c.mark != 'U') && !self.git.busy();
        ui.next_size(-1, 0);
        ui.next_flags(if ok { 0 } else { ST_DISABLED });
        let l = if staged > 0 { tf("Commit ({} bereitgestellt)", &[&format!("{staged}")]) } else { String::from(t("Commit aller Änderungen")) };
        if ui.accent_button(ID_GITBOX + 1, &l) & EV_ACT != 0 {
            self.git.commit();
        }
        ui.box_end();
        ui.next_size(-1, -1);
        ui.scroll_begin(ID_GITLIST, SC_V);
        let changes = self.git.changes.clone();
        for (part, title) in [(true, t("Bereitgestellt")), (false, t("Änderungen"))] {
            let n = changes.iter().filter(|c| c.staged == part).count();
            if n == 0 {
                continue;
            }
            paint::section(ui, &format!("{title}  {n}"));
            for (i, ch) in changes.iter().enumerate().filter(|x| x.1.staged == part) {
                let id = ID_GITLIST + 8 + i as u32 * 8;
                let r = ui.place(0, ui.dp(24));
                let ev = ui.behave(id, HB_FOCUS);
                let state = ui.last_state();
                paint::row(ui, r, false, ev);
                let (c1, c2) = (ui.color(T_TEXT), ui.color(T_TEXT2));
                let p = ui.dp(16);
                let mut x = r[0] + ui.dp(12);
                paint::icon(ui, icons::file_icon(Lang::of_path(&ch.path)), [x, r[1], p, r[3]], 16, c2);
                x += p + ui.dp(6);
                let (mx, my) = ui.mouse();
                let over = mx >= r[0] && mx < r[0] + r[2] && my >= r[1] && my < r[1] + r[3];
                let end = r[0] + r[2] - ui.dp(if over { 82 } else { 26 });
                x += paint::text(ui, TS_BODY, x, r, util::file_name(&ch.path), c1, (end - x).max(1)) + ui.dp(6);
                if end - x > ui.dp(20) {
                    paint::text(ui, TS_CAPTION, x, r, util::parent(&ch.path), c2, end - x);
                }
                let m = ui.color(match ch.mark {
                    'D' => T_CRIT,
                    'U' | 'A' => T_OK,
                    _ => T_WARN,
                });
                paint::text(ui, TS_BODY_STRONG, r[0] + r[2] - ui.dp(20), r, &format!("{}", ch.mark), m, 0);
                ui.last_set(r, state);
                ui.focus_ring_draw(ev);
                ui.sem(K_LISTITEM, id, Some(&ch.path), i as i32);
                if over {
                    // the tools of the row
                    let k = ui.dp(22);
                    let mut bx = r[0] + r[2] - ui.dp(24) - k;
                    let l: &[(u32, u32, &str)] = if ch.staged { &[(1, IC_REMOVE, t("Nicht mehr bereitstellen"))] } else { &[(2, IC_ADD, t("Bereitstellen")), (3, IC_UNDO, t("Verwerfen"))] };
                    for (what, icon, tip) in l {
                        if *what == 3 && ch.mark == 'U' {
                            continue;
                        }
                        let b = [bx, r[1] + (r[3] - k) / 2, k, k];
                        let bev = ui.hit_rect(id + what, b[0], b[1], b[2], b[3], 0);
                        if bev & EV_HOVER != 0 {
                            let h = ui.color(T_SUBTLE_HOVER);
                            ui.cmd_rrect(b[0], b[1], b[2], b[3], ui.dp(3), 0, h, 0, 0);
                        }
                        paint::icon(ui, *icon, b, 14, c1);
                        ui.last_set(b, 0);
                        ui.sem(K_BUTTON, id + what, Some(tip), 0);
                        ui.tooltip(tip);
                        if bev & EV_ACT != 0 {
                            match what {
                                1 => self.git.unstage(&ch.path),
                                2 => self.git.stage(&ch.path),
                                _ => {
                                    self.ask = Some(Ask::Discard(ch.path.clone()));
                                    self.ask_open.set(1);
                                }
                            }
                        }
                        bx -= k;
                    }
                }
                if ev & EV_ACT != 0 {
                    self.git.diff(ch);
                }
            }
        }
        if changes.is_empty() {
            ui.box_begin(0, BOX_V | pad(12), 0);
            ui.text(TS_BODY | TX_SECONDARY, t("Keine Änderungen"));
            ui.box_end();
        }
        ui.scroll_end();
    }

    // ---- Ausführen und Debuggen

    fn debug_view(&mut self, ui: &mut Ui) {
        self.head(ui, t("Ausführen und Debuggen"), &[]);
        let now = Some(self.active().map_or((None, "", String::new()), |d| (Some(d.uid), d.lang.id, d.path.clone())));
        if !self.dbg.on() && self.config_for != now {
            self.config_for = now;
            self.refresh_configs();
        }
        ui.box_begin(0, BOX_H | BOX_XCENTER | pad(8), 6);
        let names: Vec<String> = self.configs.iter().map(|c| c.name.clone()).collect();
        let l: Vec<&str> = if names.is_empty() { alloc::vec![t("Nichts zu starten")] } else { names.iter().map(|n| n.as_str()).collect() };
        ui.next_size(-1, 0);
        if ui.combobox(ID_DEBUG, &mut self.config, &l) & EV_ACT != 0 {
            self.chosen = names.get(self.config.max(0) as usize).cloned();
        }
        let on = !self.dbg.on() && !names.is_empty();
        if paint::tool(ui, ID_DEBUG + 1, JC_CONTINUE, &format!("{} ({})", t("Debuggen starten"), ui.accel_text(c::DEBUG)), on) {
            ui.cmd_run(c::DEBUG, 0);
        }
        if paint::tool(ui, ID_DEBUG + 2, JC_RUN, &format!("{} ({})", t("Ohne Debuggen ausführen"), ui.accel_text(c::RUN)), on) {
            ui.cmd_run(c::RUN, 0);
        }
        ui.box_end();
        self.variables(ui);
        self.watch_box(ui);
        self.stack(ui);
        self.breakpoints(ui);
    }

    // the tree of the scopes, the watches first: keys are the ids on the way down, mixed
    fn variables(&mut self, ui: &mut Ui) {
        paint::section(ui, t("Variablen"));
        struct R {
            key: u64,
            depth: u16,
            kids: u64,
            label: String,
            value: String,
        }
        let v = &self.dbg.v;
        let mut st = v.tree.clone();
        let mut rows: Vec<R> = Vec::new();
        const ROWS_MAX: usize = 5000;
        // names, not ids: what was open stays open over a step
        fn add(v: &crate::debug::View, st: &TreeState, rows: &mut Vec<R>, kids: u64, up: u64, depth: u16, need: &mut Vec<u64>) {
            let Some(l) = v.vars.get(&kids) else {
                need.push(kids);
                return;
            };
            for (i, x) in l.iter().enumerate() {
                // (a list of 100,000: the rows are made in every pass)
                if rows.len() >= ROWS_MAX {
                    if rows.len() == ROWS_MAX {
                        rows.push(R { key: ws::key(&format!("{up}/…")), depth, kids: 0, label: String::from("…"), value: format!("  {}", tf("{} weitere", &[&format!("{}", l.len() - i)])) });
                    }
                    return;
                }
                let key = ws::key(&format!("{up}/{}", x.name));
                let val = x.value.lines().next().unwrap_or("");
                rows.push(R { key, depth, kids: x.kids, label: x.name.clone(), value: format!(" = {}", util::cut(val, 160)) });
                if x.kids != 0 && st.expanded.contains(&key) && depth < 24 {
                    add(v, st, rows, x.kids, key, depth + 1, need);
                }
            }
        }
        let mut need = Vec::new();
        for (i, s) in v.scopes.iter().enumerate() {
            let key = ws::key(&format!("scope/{}", s.name));
            // the first scope and the arguments open by themselves, once
            if (i == 0 || s.name == t("Lokal")) && !st.marks.contains_key(&key) {
                st.marks.insert(key, 1);
                st.expanded.insert(key);
            }
            rows.push(R { key, depth: 0, kids: s.kids, label: s.name.clone(), value: String::new() });
            if st.expanded.contains(&key) {
                add(v, &st, &mut rows, s.kids, key, 1, &mut need);
            }
        }
        let tr: Vec<Row> = rows
            .iter()
            .map(|r| Row { key: r.key, depth: r.depth, kids: r.kids != 0, icon: 0, label: &r.label, more: &r.value, right: "", tint: if r.depth > 0 { T_ACCENT_TEXT } else { 0 } })
            .collect();
        ui.next_size(-1, -3);
        ui.box_begin(0, BOX_V | BOX_CLIP, 0);
        if tr.is_empty() {
            ui.box_begin(0, BOX_V | pad(12), 0);
            let s = if self.dbg.v.st == St::Running { t("Das Programm läuft") } else { t("Variablen stehen hier, wenn das Programm anhält") };
            ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, s);
            ui.box_end();
        } else {
            tree::view(ui, ID_VARS, &mut st, &tr, ROW);
        }
        ui.box_end();
        self.dbg.v.tree = st;
        for k in need {
            self.dbg.expand(k);
            ui.repass();
        }
    }

    fn watch_box(&mut self, ui: &mut Ui) {
        paint::section(ui, t("Überwachen"));
        let mut gone = None;
        for (i, (e, v)) in self.dbg.v.watches.iter().enumerate() {
            let r = ui.place(0, ui.dp(ROW));
            let id = ID_DEBUG + 0x40 + i as u32 * 2;
            let ev = ui.behave(id, 0);
            paint::row(ui, r, false, ev);
            let (c1, c2) = (ui.color(T_TEXT), ui.color(if v.ty == "!" { T_TEXT3 } else { T_ACCENT_TEXT }));
            let x = r[0] + ui.dp(12);
            let end = r[0] + r[2] - ui.dp(28);
            let w = paint::text(ui, TS_BODY, x, r, e, c1, (end - x).max(1)) + ui.dp(8);
            let val = v.value.lines().next().unwrap_or("");
            if end - x - w > 10 {
                paint::text(ui, TS_BODY, x + w, r, val, c2, end - x - w);
            }
            let k = ui.dp(20);
            let b = [r[0] + r[2] - ui.dp(24), r[1] + (r[3] - k) / 2, k, k];
            if ui.hit_rect(id + 1, b[0], b[1], b[2], b[3], 0) & EV_ACT != 0 {
                gone = Some(i);
            }
            paint::icon(ui, IC_CANCEL, b, 10, c1);
            ui.last_set(r, 0);
            ui.sem(K_LISTITEM, id, Some(&format!("{e} = {val}")), i as i32);
        }
        if let Some(i) = gone {
            self.dbg.v.watches.remove(i);
            ui.repass();
        }
        ui.box_begin(0, BOX_H | pad(6), 0);
        ui.next_size(-1, 0);
        let ev = ui.textbox(ID_DEBUG + 3, Some(t("Ausdruck hinzufügen")), &mut self.watch_new, 512);
        ui.box_end();
        if ev & EV_COMMIT != 0 && !self.watch_new.trim().is_empty() {
            let e = String::from(self.watch_new.trim());
            self.watch_new.clear();
            self.dbg.v.watches.push((e, crate::debug::Var { value: String::from(t("nicht verfügbar")), ty: String::from("!"), ..Default::default() }));
            self.dbg.watch();
            ui.repass();
        }
    }

    fn stack(&mut self, ui: &mut Ui) {
        paint::section(ui, t("Aufrufliste"));
        ui.next_size(-1, -2);
        ui.scroll_begin(ID_STACK, SC_V);
        let mut pick = None;
        for (i, f) in self.dbg.v.frames.iter().enumerate() {
            let r = ui.place(0, ui.dp(ROW));
            let id = ID_STACK + 8 + i as u32;
            let ev = ui.behave(id, HB_FOCUS);
            paint::row(ui, r, i == self.dbg.v.frame, ev);
            let known = !f.path.is_empty();
            let (c1, c2) = (ui.color(if known { T_TEXT } else { T_TEXT3 }), ui.color(T_TEXT2));
            let at = if known { format!("{}:{}", util::file_name(&f.path), f.line) } else { String::new() };
            let w = paint::width(ui, TS_CAPTION, &at);
            let end = r[0] + r[2] - ui.dp(12) - w;
            let x = r[0] + ui.dp(12);
            paint::text(ui, TS_BODY, x, r, &f.name, c1, (end - x - ui.dp(8)).max(1));
            paint::text(ui, TS_CAPTION, end, r, &at, c2, 0);
            ui.last_set(r, if i == self.dbg.v.frame { SS_SELECTED as u32 } else { 0 });
            ui.focus_ring_draw(ev);
            ui.sem(K_LISTITEM, id, Some(&format!("{} {}", f.name, at)), i as i32);
            if ev & EV_ACT != 0 {
                pick = Some(i);
            }
        }
        ui.scroll_end();
        if let Some(i) = pick {
            self.dbg.select(i);
            // (News::At shows the place, the execution line stays that of the innermost call)
            ui.cmd_run(c::V_DEBUG, 0);
            self.arm(ui);
            ui.repass();
        }
    }

    fn breakpoints(&mut self, ui: &mut Ui) {
        paint::section(ui, t("Haltepunkte"));
        ui.next_size(-1, -2);
        ui.scroll_begin(ID_BPS, SC_V);
        let mut act: Option<(u32, usize, u8)> = None;
        let mut n = 0;
        for d in &mut self.docs {
            d.sync_bps();
            for b in &d.bps {
                let r = ui.place(0, ui.dp(ROW));
                let id = ID_BPS + 8 + n * 4;
                n += 1;
                let ev = ui.behave(id, 0);
                paint::row(ui, r, false, ev);
                let k = ui.dp(20);
                let dot = [r[0] + ui.dp(8), r[1] + (r[3] - k) / 2, k, k];
                let dev = ui.hit_rect(id + 1, dot[0], dot[1], dot[2], dot[3], 0);
                let red = ui.color(if b.1 { T_CRIT } else { T_TEXT3 });
                let q = ui.dp(10);
                ui.cmd_rrect(dot[0] + (k - q) / 2, dot[1] + (k - q) / 2, q, q, q / 2, if b.1 { 0 } else { ui.dp(1).max(1) }, if b.1 { red } else { 0 }, red, red);
                let c1 = ui.color(T_TEXT);
                let c2 = ui.color(T_TEXT2);
                let x = dot[0] + k + ui.dp(4);
                let end = r[0] + r[2] - ui.dp(28);
                let w = paint::text(ui, TS_BODY, x, r, &d.place(b.0), c1, (end - x).max(1)) + ui.dp(8);
                let more = if b.2.is_empty() { d.code.line(b.0.min(d.code.line_count() - 1)).trim() } else { b.2.as_str() };
                if end - x - w > 10 {
                    paint::text(ui, TS_CAPTION, x + w, r, more, c2, end - x - w);
                }
                let cr = [r[0] + r[2] - ui.dp(24), r[1] + (r[3] - k) / 2, k, k];
                let cev = ui.hit_rect(id + 2, cr[0], cr[1], cr[2], cr[3], 0);
                paint::icon(ui, IC_CANCEL, cr, 10, c1);
                ui.last_set(r, 0);
                ui.sem(K_LISTITEM, id, Some(&d.place(b.0)), b.0 as i32);
                if dev & EV_ACT != 0 {
                    act = Some((d.uid, b.0, 1));
                } else if cev & EV_ACT != 0 {
                    act = Some((d.uid, b.0, 2));
                } else if ev & EV_ACT != 0 {
                    act = Some((d.uid, b.0, 0));
                }
            }
        }
        ui.scroll_end();
        if let Some((u, l, what)) = act {
            if what == 0 {
                self.goto_doc(ui, u, l, 0, true);
            } else {
                if let Some(d) = self.doc_mut(u) {
                    if what == 1 {
                        for b in d.bps.iter_mut().filter(|b| b.0 == l) {
                            b.1 = !b.1;
                        }
                    } else {
                        d.bps.retain(|b| b.0 != l);
                    }
                    d.show_bps();
                }
                self.bps_changed(u);
            }
            ui.repass();
        }
    }

    // ---- the outline

    fn outline_view(&mut self, ui: &mut Ui) {
        self.head(ui, t("Gliederung"), &[]);
        let Some(d) = self.active().filter(|d| !d.outline.is_empty()) else {
            ui.box_begin(0, BOX_V | pad(12), 0);
            ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, t("Die aktive Datei hat keine Symbole."));
            ui.box_end();
            return;
        };
        let (uid, line) = (d.uid, d.code.selection().caret.line);
        let syms = d.outline.clone();
        let here = syms.iter().rposition(|s| s.line <= line);
        let mut sel = here.map_or(-1, |i| i as i32);
        ui.next_size(-1, -1);
        let (a, b) = ui.list_begin(ID_SYMS, &mut sel, syms.len() as i32, 24);
        let mut go = None;
        for i in a..b {
            let s = &syms[i as usize];
            let pre = "    ".repeat(s.depth as usize);
            let kind = match s.kind {
                "h" => "",
                k => k,
            };
            let l = if kind.is_empty() { format!("{pre}{}", s.name) } else { format!("{pre}{kind} {}", s.name) };
            if ui.list_item(i, &l) & EV_ACT != 0 {
                go = Some(i as usize);
            }
        }
        let e = ui.list_end_full(&mut sel);
        if e.ev & EV_ACT != 0 && sel >= 0 {
            go = Some(sel as usize);
        }
        if let Some(i) = go {
            let l = syms[i].line;
            self.goto_doc(ui, uid, l, 0, true);
        }
    }
}

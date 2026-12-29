// shell -- the window in VSCode's arrangement, in the NetLab look: the title bar with the menus and the command field,
// the activity bar, the side bar, the editor groups over the panel, the status bar; the dialogs on top

use alloc::format;
use alloc::string::String;

use ui::i18n::{t, tf};
use ui::*;

use crate::app::*;
use crate::commands as c;
use crate::debug::St;
use crate::icons::*;
use crate::{paint, util};

const ID_BAR: u32 = 100; // the activity bar: + side
const ID_SPLIT: u32 = 140; // side bar | editors
const ID_VSPLIT: u32 = 141; // editors / panel
const ID_FIELD: u32 = 150;
const ID_TB: u32 = 151;
const ID_STATUS: u32 = 160;
const BAR_W: i32 = 48;

impl Code {
    pub fn window(&mut self, ui: &mut Ui) {
        let title = self.title();
        if ui.title() != title {
            ui.set_title(&title);
        }
        self.states(ui);
        // the keys the library or an editor would take first
        // (a terminal hands the ones back that are not its program's: term.rs app_key)
        if ui.modal_active() == 0 && ui.popup_count() == 0 && ui.focused() != crate::panel::ID_TERM {
            for (vk, m, id) in [(VK_F10, 0, c::OVER), (VK_F11, 0, c::INTO), (VK_F11, MOD_SHIFT, c::OUT), (VK_F9, 0, c::BREAKPOINT), (VK_F9, MOD_SHIFT, c::BP_CONDITION)] {
                if ui.capture_shortcut(vk, m) && ui.cmd_flags(id) & CF_DISABLED == 0 {
                    ui.cmd_run(id, 0);
                }
            }
        }
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V, 0);
        self.titlebar(ui);
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_H, 0);
        self.activity(ui);
        if self.side_on {
            ui.next_size(-1, -1);
            ui.split_begin(ID_SPLIT, self.side_w, false);
            self.side_bar(ui);
            ui.split_next();
            self.center(ui);
            let mut w = self.side_w;
            if ui.split_end(&mut w) {
                self.side_w = w;
            }
        } else {
            self.center(ui);
        }
        ui.box_end();
        self.statusbar(ui);
        ui.box_end();
        self.dialogs(ui);
        self.palette_view(ui);
        ui.toast_host();
        let modal = ui.modal_active() != 0 || [&self.ask_open, &self.name_open, &self.about].iter().any(|o| o.get() != 0);
        if self.hold && !modal && self.want.is_some() {
            ui.repass();
        }
        self.hold = modal;
    }

    fn title(&self) -> String {
        let f = self.active().map_or(String::new(), |d| format!("{}{} – ", if d.dirty() { "● " } else { "" }, d.name));
        format!("{f}{}JFCode", self.ws.title())
    }

    // what is available, what is checked
    fn states(&mut self, ui: &mut Ui) {
        let on = |b: bool| if b { 0 } else { CF_DISABLED };
        let check = |b: bool| CF_CHECKABLE | if b { CF_CHECKED } else { 0 };
        let doc = self.active();
        let text = doc.is_some_and(|d| d.is_text());
        let st = self.dbg.v.st;
        let list = [
            (c::SAVE, on(doc.is_some_and(|d| d.dirty() || d.path.is_empty()))),
            (c::SAVE_AS, on(text)),
            (c::REVERT, on(doc.is_some_and(|d| !d.path.is_empty() && d.is_text()))),
            (c::CLOSE_TAB, on(self.groups[self.g].tab().is_some())),
            (c::CLOSE_FOLDER, on(self.ws.is_open())),
            (c::UNDO, on(doc.is_some_and(|d| d.code.can_undo()))),
            (c::REDO, on(doc.is_some_and(|d| d.code.can_redo()))),
            (c::FIND, on(text)),
            (c::REPLACE, on(text)),
            (c::FORMAT, on(text)),
            (c::COMMENT, on(doc.is_some_and(|d| !d.lang.comment().is_empty()))),
            (c::PREVIEW, on(doc.is_some_and(|d| matches!(d.lang.id, "markdown" | "html")))),
            (c::SIDE, check(self.side_on)),
            (c::PANEL, check(self.pan_on)),
            (c::OTHER_GROUP, on(self.split)),
            (c::DEBUG, on(matches!(st, St::Off | St::Paused))),
            (c::RUN, on(st == St::Off)),
            (c::STOP, on(st != St::Off)),
            (c::RESTART, on(st != St::Off)),
            (c::PAUSE, on(st == St::Running)),
            (c::OVER, on(st == St::Paused)),
            (c::OUT, on(st == St::Paused)),
            (c::INTO, on(matches!(st, St::Off | St::Paused))),
            (c::BREAKPOINT, on(text)),
            (c::BP_CONDITION, on(text)),
            (c::TASK_STOP, on(self.runner.running())),
        ];
        for (id, f) in list {
            ui.cmd_state(id, f);
        }
        ui.menu_list(c::RECENT, &self.recent);
    }

    fn titlebar(&mut self, ui: &mut Ui) {
        ui.titlebar_begin_opt(None, JC_APP);
        ui.menubar(None);
        ui.spacer(-1);
        // the command field: opens the quick pick
        let label = if self.ws.is_open() { String::from(self.ws.name()) } else { String::from(t("Suchen")) };
        ui.next_size(300, 24);
        ui.next_icon(IC_SEARCH);
        ui.next_flags(ST_NOFOCUS | ST_COMPACT);
        if ui.button(ID_FIELD, &label) & EV_ACT != 0 {
            ui.cmd_run(c::QUICK_OPEN, 0);
        }
        ui.tooltip(&format!("{} ({})", t("Gehe zu Datei…"), ui.accel_text(c::QUICK_OPEN)));
        ui.spacer(-1);
        for (i, (id, icon, tip)) in [(c::SIDE, JC_SIDE, t("Seitenleiste")), (c::PANEL, JC_PANEL, t("Unteres Panel")), (c::SPLIT, JC_SPLIT, t("Editor teilen"))].into_iter().enumerate() {
            if paint::tool(ui, ID_TB + i as u32, icon, &format!("{tip} ({})", ui.accel_text(id)), true) {
                ui.cmd_run(id, 0);
            }
        }
        ui.spacer(6);
        ui.titlebar_end();
    }

    fn activity(&mut self, ui: &mut Ui) {
        ui.next_size(BAR_W, -1);
        ui.box_begin(0, BOX_V | BOX_BLOCK, 0);
        let r = ui.box_rect();
        let bg = ui.color(T_BG_ALT);
        paint::fill(ui, r, bg);
        let line = ui.color(T_LAYER_STROKE);
        let h = ui.hair();
        paint::fill(ui, [r[0] + r[2] - h, r[1], h, r[3]], line);
        ui.focus_group_begin(0);
        let errors = 0;
        let _ = errors;
        let changes = self.git.changes.len();
        for (k, (side, icon, cmd, tip)) in [
            (Side::Files, JC_FILES, c::V_FILES, t("Explorer")),
            (Side::Search, JC_SEARCH, c::V_SEARCH, t("Suche")),
            (Side::Git, JC_GIT, c::V_GIT, t("Quellcodeverwaltung")),
            (Side::Debug, JC_DEBUG, c::V_DEBUG, t("Ausführen und Debuggen")),
            (Side::Outline, JC_OUTLINE, c::V_OUTLINE, t("Gliederung")),
        ]
        .into_iter()
        .enumerate()
        {
            let on = self.side_on && self.side == side;
            let n = if side == Side::Git { changes } else { 0 };
            let dot = side == Side::Debug && self.dbg.on();
            if self.act_button(ui, ID_BAR + k as u32, icon, tip, cmd, on, n, dot) {
                if on { self.side_on = false } else { ui.cmd_run(cmd, 0) }
                ui.repass();
            }
        }
        ui.spacer(-1);
        if self.act_button(ui, ID_BAR + 10, IC_SETTINGS, t("Einstellungen"), c::SETTINGS, false, 0, false) {
            ui.cmd_run(c::SETTINGS, 0);
        }
        ui.focus_group_end();
        ui.box_end();
    }

    #[allow(clippy::too_many_arguments)]
    fn act_button(&mut self, ui: &mut Ui, id: u32, icon: u32, tip: &str, cmd: u32, on: bool, n: usize, dot: bool) -> bool {
        let r = ui.place(ui.dp(BAR_W), ui.dp(46));
        let ev = ui.behave(id, HB_FOCUS);
        let st = ui.last_state();
        let col = ui.color(if on || ev & EV_HOVER != 0 { T_TEXT } else { T_TEXT3 });
        paint::icon(ui, icon, r, 24, col);
        let a = ui.color(T_ACCENT);
        if on {
            let w = ui.dp(2);
            paint::fill(ui, [r[0], r[1], w, r[3]], a);
        }
        if n > 0 || dot {
            let s = if n > 99 { String::from("99+") } else { format!("{n}") };
            let w = if dot { ui.dp(9) } else { paint::width(ui, TS_CAPTION, &s) + ui.dp(8) };
            let h = if dot { ui.dp(9) } else { ui.dp(15) };
            let b = [r[0] + r[2] - w - ui.dp(5), r[1] + ui.dp(25), w, h];
            ui.cmd_rrect(b[0], b[1], b[2], b[3], h / 2, 0, if dot { ui.color(T_OK) } else { a }, 0, 0);
            if !dot {
                let c = ui.color(T_ON_ACCENT);
                paint::text(ui, TS_CAPTION, b[0] + ui.dp(4), b, &s, c, 0);
            }
        }
        ui.last_set(r, st | if on { SS_SELECTED as u32 } else { 0 });
        ui.focus_ring_draw(ev);
        ui.sem(K_BUTTON, id, Some(tip), n as i32);
        let key = ui.accel_text(cmd);
        ui.tooltip(&if key.is_empty() { String::from(tip) } else { format!("{tip} ({key})") });
        ev & EV_ACT != 0
    }

    fn center(&mut self, ui: &mut Ui) {
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V | BOX_CLIP, 0);
        if !self.pan_on {
            self.groups_view(ui);
        } else if self.pan_max {
            self.panel(ui);
        } else {
            let all = ui.px2dip(ui.box_rect()[3]);
            let top = if all > 0 { (all - self.pan_h - 6).max(80) } else { 400 };
            ui.next_size(-1, -1);
            ui.split_begin(ID_VSPLIT, top, true);
            self.groups_view(ui);
            ui.split_next();
            self.panel(ui);
            let mut p = top;
            if ui.split_end(&mut p) {
                self.pan_h = (all - p - 6).max(80);
            }
        }
        ui.box_end();
    }

    // a flat text button of the status bar
    fn stat(&mut self, ui: &mut Ui, k: u32, icon: u32, s: &str, tip: &str) -> bool {
        let (p, g) = (ui.dp(6), if icon != 0 { ui.dp(14 + 4) } else { 0 });
        let w = paint::width(ui, TS_CAPTION, s) + 2 * p + g;
        let r = ui.place(w, ui.dp(22));
        let id = ID_STATUS + k;
        let ev = ui.behave(id, HB_FOCUS);
        paint::row(ui, r, false, ev);
        let (c1, c2) = (ui.color(T_TEXT), ui.color(T_TEXT2));
        if icon != 0 {
            paint::icon(ui, icon, [r[0] + p, r[1], ui.dp(14), r[3]], 14, c2);
        }
        paint::text(ui, TS_CAPTION, r[0] + p + g, r, s, c1, 0);
        ui.last_set(r, 0);
        ui.focus_ring_draw(ev);
        ui.sem(K_BUTTON, id, Some(s), 0);
        if !tip.is_empty() {
            ui.tooltip(tip);
        }
        ev & EV_ACT != 0
    }

    fn statusbar(&mut self, ui: &mut Ui) {
        ui.statusbar_begin();
        let bar = ui.box_rect();
        // the program runs or stands: the accent's line along the top
        if self.dbg.on() {
            let col = ui.color(if self.dbg.v.st == St::Paused { T_WARN } else { T_OK });
            let h = ui.dp(2);
            paint::fill(ui, [bar[0] - ui.dp(20), bar[1], bar[2] + ui.dp(40), h], col);
        }
        if !self.git.branch.is_empty() {
            let mut s = self.git.branch.clone();
            if !self.git.changes.is_empty() {
                s.push('*');
            }
            if self.git.ahead + self.git.behind > 0 {
                s.push_str(&format!("  {}↓ {}↑", self.git.behind, self.git.ahead));
            }
            if self.stat(ui, 0, JC_GIT, &s, t("Quellcodeverwaltung")) {
                ui.cmd_run(c::V_GIT, 0);
            }
        }
        let (mut e, mut w) = (0, 0);
        for d in &self.docs {
            let n = d.code.diagnostic_counts();
            e += n[0];
            w += n[1];
        }
        if self.stat(ui, 1, IC_CANCEL_CIRCLE, &format!("{e}"), t("Fehler und Warnungen")) | self.stat(ui, 2, IC_WARNING, &format!("{w}"), t("Fehler und Warnungen")) {
            ui.cmd_run(c::P_PROBLEMS, 0);
        }
        if self.runner.running() {
            ui.spinner(ID_STATUS + 40, 14);
            let n = self.runner.task.as_ref().map_or(String::new(), |t| t.name.clone());
            if self.stat(ui, 3, 0, &n, t("Ausgabe zeigen")) {
                (self.pan, self.pan_on) = (Pan::Output, true);
            }
        }
        if self.dbg.on() {
            let s = match self.dbg.v.st {
                St::Paused => tf("Angehalten: {}", &[&self.dbg.v.reason]),
                St::Starting => String::from(t("Startet …")),
                _ => String::from(t("Läuft")),
            };
            if self.stat(ui, 4, JC_DEBUG, &s, t("Debugkonsole")) {
                (self.pan, self.pan_on) = (Pan::Console, true);
            }
        }
        let msg = self.status.clone();
        ui.next_size(-1, 0);
        ui.text(TS_CAPTION | TX_SECONDARY | TX_ELLIPSIS, &msg);
        let Some(d) = self.active() else {
            ui.statusbar_end();
            return;
        };
        let (uid, lang, crlf, tabs, wide, bom, foreign, is_text, conflict, gone) = (d.uid, d.lang, d.crlf, d.code.use_tabs, d.code.tab_width, d.bom, d.foreign, d.is_text(), d.conflict, d.gone);
        let sel = d.code.selection();
        let chars = if sel.is_empty() { 0 } else { d.code.selected_text().chars().count() };
        let (line, col) = (sel.caret.line + 1, d.code.line(sel.caret.line)[..sel.caret.byte].chars().count() + 1);
        if gone {
            ui.text(TS_CAPTION, t("Datei gelöscht"));
        } else if conflict && self.stat(ui, 5, IC_WARNING, t("Auf dem Datenträger geändert"), t("Neu laden und die eigenen Änderungen verwerfen")) {
            ui.cmd_run(c::REVERT, 0);
        }
        if let Some(cl) = self.servers.clients.iter().find(|s| s.lang == lang.id) {
            let s = match (&cl.failed, cl.progress.as_str()) {
                (Some(_), _) => format!("{} ✕", cl.name),
                (None, "") => String::from(cl.name),
                (None, p) => format!("{}: {}", cl.name, p),
            };
            let tip = cl.failed.clone().unwrap_or_else(|| tf("Sprachserver für {}", &[lang.name]));
            self.stat(ui, 6, 0, &util::cut(&s, 50), &tip);
        }
        if is_text {
            let s = if chars > 0 { tf("Z {}, S {} ({} ausgewählt)", &[&format!("{line}"), &format!("{col}"), &format!("{chars}")]) } else { tf("Z {}, S {}", &[&format!("{line}"), &format!("{col}")]) };
            if self.stat(ui, 7, 0, &s, t("Gehe zu Zeile…")) {
                ui.cmd_run(c::GOTO_LINE, 0);
            }
            let s = if tabs { tf("Tabs: {}", &[&format!("{wide}")]) } else { tf("Leerzeichen: {}", &[&format!("{wide}")]) };
            if self.stat(ui, 8, 0, &s, t("Einrückung: Tabs oder Leerzeichen"))
                && let Some(d) = self.doc_mut(uid)
            {
                d.code.use_tabs = !d.code.use_tabs;
            }
            self.stat(ui, 9, 0, if foreign { "Windows-1252" } else if bom { "UTF-8 BOM" } else { "UTF-8" }, t("Zeichenkodierung; gespeichert wird UTF-8"));
            if self.stat(ui, 10, 0, if crlf { "CRLF" } else { "LF" }, t("Zeilenenden umschalten"))
                && let Some(d) = self.doc_mut(uid)
            {
                d.crlf = !d.crlf;
            }
            if self.stat(ui, 11, file_icon(lang), lang.name, t("Sprache ändern…")) {
                ui.cmd_run(c::LANGUAGE, 0);
            }
        }
        ui.statusbar_end();
    }

    fn palette_view(&mut self, ui: &mut Ui) {
        let mut p = core::mem::take(&mut self.pal);
        let w = p.view(ui, |k, m| self.items(k, m));
        self.pal = p;
        if let Some(w) = w {
            self.picked_item(ui, w);
            ui.repass();
        }
    }

    fn dialogs(&mut self, ui: &mut Ui) {
        // a question
        let open = self.ask_open.clone();
        let (title, text, a, b) = match &self.ask {
            Some(Ask::Close(_, tabs)) => {
                let l: alloc::vec::Vec<String> = tabs.iter().filter_map(|x| self.doc(x.doc()?).filter(|d| d.dirty()).map(|d| d.name.clone())).collect();
                (t("Änderungen speichern?"), tf("{} hat Änderungen, die nicht gespeichert sind.", &[&l.join(", ")]), t("Speichern"), Some(t("Nicht speichern")))
            }
            Some(Ask::Quit | Ask::Folder(_)) => {
                let n = self.docs.iter().filter(|d| d.dirty()).count();
                (t("Änderungen speichern?"), tf("{} Dateien haben Änderungen, die nicht gespeichert sind.", &[&format!("{n}")]), t("Alle speichern"), Some(t("Nicht speichern")))
            }
            Some(Ask::Discard(p)) => (t("Änderungen verwerfen?"), tf("Die Änderungen an {} gehen verloren.", &[p]), t("Verwerfen"), None),
            Some(Ask::Delete(p)) => (t("In den Papierkorb legen?"), String::from(self.ws.shown(p)), t("In den Papierkorb"), None),
            Some(Ask::Revert(_)) => (t("Neu laden?"), String::from(t("Die eigenen Änderungen an dieser Datei gehen verloren.")), t("Neu laden"), None),
            None => ("", String::new(), "", None),
        };
        if ui.dialog_begin(ID_ASK, title, &open) {
            ui.text(TS_BODY | TX_WRAP, &text);
            match ui.dialog_buttons(Some(a), b, Some(t("Abbrechen"))) {
                DLG_PRIMARY => ui.cmd_run(c::ANSWER, 1),
                DLG_SECONDARY => ui.cmd_run(c::ANSWER, 2),
                _ => {}
            }
        }
        ui.dialog_end();
        // a name
        let open = self.name_open.clone();
        let (title, hint, ok) = match &self.name_for {
            Some(NameFor::File(d)) => (t("Neue Datei"), tf("in {}", &[self.ws.shown(d)]), t("Anlegen")),
            Some(NameFor::Dir(d)) => (t("Neuer Ordner"), tf("in {}", &[self.ws.shown(d)]), t("Anlegen")),
            Some(NameFor::Path(_) | NameFor::Symbol(..)) => (t("Umbenennen"), String::from(t("Neuer Name")), t("Umbenennen")),
            Some(NameFor::Condition(_, l)) => (t("Bedingter Haltepunkt"), tf("Zeile {}: anhalten, wenn dieser Ausdruck wahr ist", &[&format!("{}", l + 1)]), "OK"),
            None => ("", String::new(), ""),
        };
        if ui.dialog_begin(ID_NAME, title, &open) {
            ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, &hint);
            ui.next_size(380, 0);
            self.name_n += 1;
            if self.name_n == 1 {
                ui.focus(ID_NAME + 1);
            }
            // Enter in the box is the first button (the box would keep the key for itself)
            if ui.focused() == ID_NAME + 1 && ui.capture_shortcut(VK_RETURN, 0) {
                ui.cmd_run(c::NAME_DONE, 0);
            }
            ui.textbox(ID_NAME + 1, None, &mut self.name, 1024);
            if self.name_n == 2 {
                // the name without its extension chosen
                let n = self.name.clone();
                let e = if matches!(self.name_for, Some(NameFor::Path(_))) { n.rfind('.').filter(|i| *i > 0).unwrap_or(n.len()) } else { n.len() };
                ui.textbox_select(ID_NAME + 1, &n, 0, e);
            }
            if !self.name_err.is_empty() {
                ui.next_size(380, 0);
                ui.text(TS_CAPTION | TX_WRAP, &self.name_err);
            }
            if ui.dialog_buttons(Some(ok), None, Some(t("Abbrechen"))) == DLG_PRIMARY {
                // stays open until the name fits
                open.set(1);
                ui.cmd_run(c::NAME_DONE, 0);
            }
        }
        ui.dialog_end();
        let about = self.about.clone();
        if ui.dialog_begin(ID_ABOUT, t("Über JFCode"), &about) {
            ui.box_begin(0, BOX_H | BOX_XCENTER, 14);
            ui.icon(JC_APP, 48);
            ui.box_begin(0, BOX_V, 4);
            ui.text(TS_SUBTITLE, "JFCode");
            ui.text(TS_BODY, &tf("Version {}, JFLib {}", &[crate::APP_VERSION, plat::VERSION]));
            ui.text(TS_CAPTION | TX_SECONDARY, t("Ein Code-Editor mit Debugger, gebaut mit JFLib"));
            ui.box_end();
            ui.box_end();
            ui.dialog_buttons(None, None, Some(t("Schließen")));
        }
        ui.dialog_end();
        let open = self.fd_open.clone();
        // (no filter: every file is shown, and a name without an extension stays as it is)
        if ui.filedlg(ID_FILEDLG, self.fd_flags, &open, &mut self.fd_path, 4096, &[]) & EV_ACT != 0 {
            ui.cmd_run(c::FILE_DONE, 0);
        }
    }
}

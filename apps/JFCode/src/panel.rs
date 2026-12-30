// panel -- the part below the editors: Probleme, Ausgabe, Debugkonsole, Terminal

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::t;
use ui::*;

use crate::app::*;
use crate::commands as c;
use crate::icons::{self, *};
use crate::lang::Lang;
use crate::{paint, settings, util};

const ID_PAN: u32 = 500;
pub const ID_OUT: u32 = 0x000A_0000;
pub const ID_CONSOLE: u32 = 0x000A_0010;
pub const ID_TERM: u32 = 0x000A_0020;
const ID_PROBLEMS: u32 = 0x000B_0000;

struct Row {
    path: String,
    uid: u32,
    diag: Diag,
}

impl Code {
    pub fn panel(&mut self, ui: &mut Ui) {
        ui.next_size(-1, -1);
        ui.box_begin(0, BOX_V | BOX_CLIP, 0);
        let r = ui.box_rect();
        let (bg, line, hair) = (ui.color(T_LAYER) | 0xFF00_0000, ui.color(T_LAYER_STROKE), ui.hair());
        paint::fill(ui, r, bg);
        paint::fill(ui, [r[0], r[1], r[2], hair], line);
        let list = self.problems();
        ui.next_size(-1, 32);
        ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_CLIP, 2);
        ui.spacer(6);
        ui.focus_group_begin(0);
        let np = if list.is_empty() { String::from(t("Probleme")) } else { format!("{} ({})", t("Probleme"), list.len()) };
        for (i, (p, name)) in [(Pan::Problems, np.as_str()), (Pan::Output, t("Ausgabe")), (Pan::Console, t("Debugkonsole")), (Pan::Terminal, t("Terminal"))].into_iter().enumerate() {
            let w = paint::width(ui, TS_BODY, name) + ui.dp(20);
            let b = ui.place(w, ui.dp(31));
            let id = ID_PAN + i as u32;
            let ev = ui.behave(id, HB_FOCUS);
            let on = self.pan == p;
            let c = ui.color(if on || ev & EV_HOVER != 0 { T_TEXT } else { T_TEXT2 });
            paint::text(ui, TS_BODY, b[0] + ui.dp(10), b, name, c, 0);
            if on {
                let (a, h) = (ui.color(T_ACCENT), ui.dp(2));
                paint::fill(ui, [b[0] + ui.dp(8), b[1] + b[3] - h, b[2] - ui.dp(16), h], a);
            }
            ui.last_set(b, if on { SS_SELECTED as u32 } else { 0 });
            ui.focus_ring_draw(ev);
            ui.sem(K_TAB, id, Some(name), i as i32);
            if ev & EV_ACT != 0 && !on {
                self.pan = p;
                if p == Pan::Terminal && self.terms.is_empty() {
                    ui.cmd_run(c::NEW_TERMINAL, 0);
                }
                ui.repass();
            }
        }
        ui.focus_group_end();
        ui.spacer(-1);
        match self.pan {
            Pan::Terminal => {
                if self.terms.len() > 1 {
                    let names: Vec<String> = self.terms.iter().map(|t| t.name()).collect();
                    let l: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
                    let mut s = self.term as i32;
                    ui.next_size(110, 0);
                    ui.next_flags(ST_COMPACT);
                    if ui.combobox(ID_PAN + 10, &mut s, &l) & EV_ACT != 0 {
                        self.term = s.max(0) as usize;
                    }
                }
                if paint::tool(ui, ID_PAN + 11, IC_ADD, &format!("{} ({})", t("Neues Terminal"), ui.accel_text(c::NEW_TERMINAL)), true) {
                    ui.cmd_run(c::NEW_TERMINAL, 0);
                }
                if paint::tool(ui, ID_PAN + 12, IC_DELETE, t("Terminal beenden"), !self.terms.is_empty()) {
                    self.end_terminal(self.term);
                    ui.repass();
                }
            }
            Pan::Output => {
                if paint::tool(ui, ID_PAN + 13, JC_TASKS, t("Aufgabe ausführen…"), true) {
                    ui.cmd_run(c::TASK, 0);
                }
                if paint::tool(ui, ID_PAN + 14, JC_STOP, t("Aufgabe abbrechen"), self.runner.running()) {
                    ui.cmd_run(c::TASK_STOP, 0);
                }
                if paint::tool(ui, ID_PAN + 15, IC_CLEAR, t("Ausgabe leeren"), true) {
                    self.out.clear();
                }
            }
            Pan::Console => {
                if paint::tool(ui, ID_PAN + 16, IC_CLEAR, t("Konsole leeren"), true) {
                    self.dbg.v.console.clear();
                }
            }
            Pan::Problems => {}
        }
        if paint::tool(ui, ID_PAN + 17, if self.pan_max { IC_CHEV_DOWN } else { IC_CHEV_UP }, if self.pan_max { t("Panel verkleinern") } else { t("Panel vergrößern") }, true) {
            self.pan_max = !self.pan_max;
            ui.repass();
        }
        if paint::tool(ui, ID_PAN + 18, IC_CANCEL, t("Panel schließen"), true) {
            self.pan_on = false;
            ui.repass();
        }
        ui.spacer(4);
        ui.box_end();
        match self.pan {
            Pan::Problems => self.problems_view(ui, &list),
            Pan::Output => {
                ui.next_size(-1, -1);
                ui.terminal(ID_OUT, &mut self.out, TF_NO_INPUT | TF_NO_FRAME);
            }
            Pan::Console => {
                if self.wants(ID_CONSOLE + 1) {
                    ui.focus(ID_CONSOLE + 1);
                }
                ui.next_size(-1, -1);
                for e in ui.terminal(ID_CONSOLE, &mut self.dbg.v.console, TF_NO_FRAME) {
                    if let TermEv::Submit(l) = e {
                        self.dbg.eval(&l);
                        ui.repass();
                    }
                }
            }
            Pan::Terminal => self.terminal(ui),
        }
        ui.box_end();
    }

    fn terminal(&mut self, ui: &mut Ui) {
        self.term = self.term.min(self.terms.len().saturating_sub(1));
        if !self.terms.is_empty() && self.wants(ID_TERM) {
            ui.focus(ID_TERM);
        }
        let Some(tm) = self.terms.get_mut(self.term) else {
            ui.box_begin(0, BOX_V | BOX_XSTART | pad(12), 8);
            ui.text(TS_BODY | TX_SECONDARY, t("Kein Terminal geöffnet"));
            if ui.button(ID_PAN + 20, t("Neues Terminal")) & EV_ACT != 0 {
                ui.cmd_run(c::NEW_TERMINAL, 0);
            }
            ui.box_end();
            return;
        };
        tm.st.size_pt = self.set.get(&settings::FONT) as f32;
        ui.next_size(-1, -1);
        let evs = ui.vt(ID_TERM, &mut tm.st, TF_NO_FRAME);
        for e in &evs {
            if let VtEv::Resize(cols, rows) = e {
                tm.laid(*cols, *rows);
            }
        }
        tm.flush();
        for e in evs {
            match e {
                VtEv::Open { link, text, at } => {
                    self.open_place(ui, link.as_deref(), &text, at);
                    ui.repass();
                }
                VtEv::Menu => {
                    ui.menu_popup(self.menus[2]);
                }
                _ => {}
            }
        }
    }

    // ---- problems

    /// the findings of the open files and those of the last task in files that are not open
    fn problems(&self) -> Vec<Row> {
        let mut v = Vec::new();
        for d in self.docs.iter().filter(|d| d.is_text()) {
            for x in d.code.diagnostics().into_iter().take(2000) {
                v.push(Row { path: if d.path.is_empty() { d.name.clone() } else { d.path.clone() }, uid: d.uid, diag: x });
            }
        }
        for p in &self.runner.problems {
            if !self.docs.iter().any(|d| d.path == p.path) {
                v.push(Row { path: p.path.clone(), uid: 0, diag: p.diag.clone() });
            }
        }
        v.sort_by(|a, b| (&a.path, a.diag.line, a.diag.severity).cmp(&(&b.path, b.diag.line, b.diag.severity)));
        v
    }

    fn problems_view(&mut self, ui: &mut Ui, list: &[Row]) {
        if list.is_empty() {
            ui.box_begin(0, BOX_V | pad(12), 0);
            ui.text(TS_BODY | TX_SECONDARY, t("Keine Probleme gefunden"));
            ui.box_end();
            return;
        }
        ui.next_size(-1, -1);
        ui.scroll_begin(ID_PROBLEMS, SC_V);
        let mut go = None;
        let mut last = "";
        for (i, p) in list.iter().enumerate().take(2000) {
            if p.path != last {
                last = &p.path;
                let r = ui.place(0, ui.dp(24));
                let (c1, c2) = (ui.color(T_TEXT), ui.color(T_TEXT2));
                let rel = self.ws.shown(&p.path);
                let k = ui.dp(16);
                let mut x = r[0] + ui.dp(12);
                paint::icon(ui, icons::file_icon(Lang::of_path(&p.path)), [x, r[1], k, r[3]], 16, c2);
                x += k + ui.dp(6);
                x += paint::text(ui, TS_BODY_STRONG, x, r, util::file_name(rel), c1, 0) + ui.dp(8);
                paint::text(ui, TS_CAPTION, x, r, util::parent(rel), c2, 0);
                ui.last_set(r, 0);
                ui.sem(K_TEXT, 0, Some(rel), 0);
            }
            let r = ui.place(0, ui.dp(22));
            let id = ID_PROBLEMS + 8 + i as u32;
            let ev = ui.behave(id, HB_FOCUS);
            paint::row(ui, r, false, ev);
            let (icon, tok) = match p.diag.severity {
                DIAG_ERROR => (IC_CANCEL_CIRCLE, T_CRIT),
                DIAG_WARNING => (IC_WARNING, T_WARN),
                _ => (IC_INFO, T_INFO),
            };
            let (c, c1, c2) = (ui.color(tok), ui.color(T_TEXT), ui.color(T_TEXT2));
            let k = ui.dp(16);
            let mut x = r[0] + ui.dp(30);
            paint::icon(ui, icon, [x, r[1], k, r[3]], 14, c);
            x += k + ui.dp(8);
            let at = format!("[{}, {}]", p.diag.line, p.diag.col);
            let w = paint::width(ui, TS_CAPTION, &at);
            let end = r[0] + r[2] - w - ui.dp(20);
            let msg = p.diag.msg.lines().next().unwrap_or("");
            x += paint::text(ui, TS_BODY, x, r, msg, c1, (end - x).max(1)) + ui.dp(8);
            paint::text(ui, TS_CAPTION, x.min(end), r, &at, c2, 0);
            ui.last_set(r, 0);
            ui.focus_ring_draw(ev);
            ui.sem(K_LISTITEM, id, Some(msg), p.diag.line as i32);
            if ev & EV_ACT != 0 {
                go = Some(i);
            }
        }
        ui.scroll_end();
        if let Some(p) = go.and_then(|i| list.get(i)) {
            let l = p.diag.line.saturating_sub(1);
            if p.uid != 0 {
                self.goto_doc(ui, p.uid, l, 0, true);
            } else {
                self.goto(ui, &p.path, l, 0, true);
            }
            if let Some(d) = self.docs.iter_mut().find(|d| d.path == p.path || d.uid == p.uid) {
                let b = d.code.line(l.min(d.code.line_count() - 1)).char_indices().nth(p.diag.col.saturating_sub(1)).map_or(usize::MAX, |x| x.0);
                let at = d.code.clamp(TextPos { line: l, byte: b });
                d.code.set_selection(TextSel::at(at));
            }
        }
    }
}

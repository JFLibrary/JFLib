// tree -- the trees of the side bar (files, results, variables): lib/ui's TreeState, drawn without a table's lines,
// with the guides of the open levels, a second colour for a value and a colour per row
//
// The view takes the keyboard as one stop: Up, Down, PgUp, PgDn, Home, End, Right opens or goes in, Left closes or goes
// out, Enter activates, the menu key asks for the menu of the chosen row.  Only the rows in view are built.

use ui::*;

use crate::paint;

pub struct Row<'a> {
    pub key: u64,
    pub depth: u16,
    pub kids: bool,
    pub icon: u32,
    pub label: &'a str,
    /// after the label in another colour ("" none): a folder, a value
    pub more: &'a str,
    /// at the right end ("" none)
    pub right: &'a str,
    /// the colour (T_*) of the label and the right text; 0: T_TEXT
    pub tint: u32,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Ev {
    /// a click chose the row (not the arrows)
    pub click: Option<u64>,
    /// Enter or a double click
    pub activated: Option<u64>,
    /// the chosen row changed, by whatever
    pub moved: bool,
    /// a node opened or closed
    pub toggled: Option<u64>,
    pub menu: bool,
    pub focused: bool,
}

/// id: the view; id + 1: the keyboard's stop; rows id + 0x10 + i (their chevrons | 0x0400_0000)
pub fn view(ui: &mut Ui, id: u32, st: &mut TreeState, rows: &[Row], row_h: i32) -> Ev {
    let mut out = Ev::default();
    let rh = ui.dp(row_h).max(1);
    let n = rows.len() as i32;
    ui.next_size(-1, -1);
    ui.box_begin(0, BOX_V | BOX_CLIP, 0);
    let area = ui.box_rect();
    let fev = ui.hit_rect(id + 1, area[0], area[1], area[2], area[3], HB_FOCUS | HB_OWNKEYS);
    out.focused = fev & EV_FOCUS != 0;
    let mut cur = st.cur.and_then(|k| rows.iter().position(|r| r.key == k)).map_or(-1, |p| p as i32);
    if out.focused && n > 0 {
        let page = (area[3] / rh - 1).max(1);
        let mut new = cur;
        for (vk, to) in [(VK_UP, (cur - 1).max(0)), (VK_DOWN, (cur + 1).min(n - 1)), (VK_PRIOR, (cur - page).max(0)), (VK_NEXT, (cur + page).min(n - 1)), (VK_HOME, 0), (VK_END, n - 1)] {
            if ui.mods() == 0 && ui.key(vk) {
                new = to;
            }
        }
        if cur >= 0 {
            let r = &rows[cur as usize];
            let open = st.expanded.contains(&r.key);
            if ui.mods() == 0 && ui.key(VK_RIGHT) && r.kids {
                if open {
                    // (an empty folder has no first child)
                    if rows.get(cur as usize + 1).is_some_and(|x| x.depth > r.depth) {
                        new = cur + 1;
                    }
                } else {
                    st.expanded.insert(r.key);
                    out.toggled = Some(r.key);
                }
            }
            if ui.mods() == 0 && ui.key(VK_LEFT) {
                if open && r.kids {
                    st.expanded.remove(&r.key);
                    out.toggled = Some(r.key);
                } else if let Some(p) = rows[..cur as usize].iter().rposition(|x| x.depth < r.depth) {
                    new = p as i32;
                }
            }
            if ui.key(VK_RETURN) {
                out.activated = Some(r.key);
            }
            if ui.key(VK_SPACE) && r.kids {
                toggle(st, r.key);
                out.toggled = Some(r.key);
            }
            out.menu |= ui.key(VK_APPS);
        }
        if new != cur && new >= 0 {
            cur = new;
            st.cur = Some(rows[new as usize].key);
            out.moved = true;
            // (the scroll functions count DIP)
            let (_, y) = ui.scroll_pos(id);
            let (a, b, h) = (new * row_h, (new + 1) * row_h, ui.px2dip(area[3]));
            if a < y {
                ui.scroll_to(id, 0, a);
            } else if b > y + h {
                ui.scroll_to(id, 0, b - h);
            }
        }
        if out.moved || out.toggled.is_some() {
            ui.repass();
        }
    }
    ui.next_size(-1, -1);
    ui.scroll_begin(id, SC_V);
    let sy = ui.scroll_pos(id).1;
    let sy = ui.dp(sy);
    let first = (sy / rh - 1).clamp(0, n);
    let end = ((sy + area[3]) / rh + 2).clamp(first, n);
    if first > 0 {
        ui.place(0, first * rh);
    }
    let (ind, tw) = (ui.dp(12), ui.dp(16));
    let over = {
        let (x, y) = ui.mouse();
        x >= area[0] && x < area[0] + area[2] && y >= area[1] && y < area[1] + area[3]
    };
    for i in first..end {
        let row = &rows[i as usize];
        let r = ui.place(0, rh);
        let rid = id + 0x10 + i as u32;
        let ev = ui.behave(rid, 0);
        let state = ui.last_state();
        if ev & (EV_ACT | EV_RCLICK) != 0 {
            ui.focus_quiet(id + 1);
            if cur != i {
                cur = i;
                st.cur = Some(row.key);
                out.moved = true;
            }
            out.menu |= ev & EV_RCLICK != 0;
            ui.repass();
        }
        let sel = cur == i;
        if sel && !out.focused {
            // chosen, but the keyboard is elsewhere
            let c = ui.color(T_SUBTLE_PRESSED);
            paint::fill(ui, r, c);
        } else {
            paint::row(ui, r, sel, ev);
        }
        if sel && out.focused {
            let c = ui.color(T_ACCENT);
            let w = ui.dp(2);
            paint::fill(ui, [r[0], r[1], w, r[3]], c);
        }
        let mut x = r[0] + ui.dp(8);
        if over {
            // the guides of the levels while the pointer is in the view
            let c = ui.color(T_DIVIDER);
            let h = ui.hair();
            for d in 0..row.depth as i32 {
                paint::fill(ui, [x + d * ind + tw / 2, r[1], h, r[3]], c);
            }
        }
        x += ind * row.depth as i32;
        let open = st.expanded.contains(&row.key);
        let mut hit = false;
        if row.kids {
            let c = ui.color(T_TEXT2);
            paint::icon(ui, if open { IC_CHEV_DOWN_SMALL } else { IC_CHEV_RIGHT_SMALL }, [x, r[1], tw, r[3]], 12, c);
            let tev = ui.hit_rect(rid | 0x0400_0000, x, r[1], tw, r[3], 0);
            hit = tev & EV_ACT != 0;
            ui.last_set([x, r[1], tw, r[3]], 0);
            ui.sem(K_BUTTON, rid | 0x0400_0000, Some(i18n::t(if open { "Zuklappen" } else { "Aufklappen" })), open as i32);
        }
        if hit || (ev & EV_DOUBLE != 0 && row.kids) {
            toggle(st, row.key);
            out.toggled = Some(row.key);
            ui.repass();
        } else if ev & EV_DOUBLE != 0 {
            out.activated = Some(row.key);
        } else if ev & EV_ACT != 0 {
            out.click = Some(row.key);
        }
        x += tw + ui.dp(2);
        let c = ui.color(if row.tint != 0 { row.tint } else { T_TEXT });
        let c2 = ui.color(T_TEXT2);
        if row.icon != 0 {
            let p = ui.dp(16);
            paint::icon(ui, row.icon, [x, r[1], p, r[3]], 16, c2);
            x += p + ui.dp(6);
        }
        let mut stop = r[0] + r[2] - ui.dp(12);
        if !row.right.is_empty() {
            let w = paint::width(ui, TS_CAPTION, row.right);
            paint::text(ui, TS_CAPTION, stop - w, r, row.right, if row.tint != 0 { c } else { c2 }, 0);
            stop -= w + ui.dp(8);
        }
        x += paint::text(ui, TS_BODY, x, r, row.label, c, (stop - x).max(1));
        if !row.more.is_empty() && stop - x > ui.dp(16) {
            paint::text(ui, TS_BODY, x, r, row.more, c2, stop - x);
        }
        ui.last_set(r, state | if sel { SS_SELECTED as u32 } else { 0 } | if open && row.kids { SS_OPEN as u32 } else { 0 });
        ui.sem(K_TREEITEM, rid, Some(row.label), i);
    }
    if n > end {
        ui.place(0, (n - end) * rh);
    }
    ui.scroll_end();
    ui.last_set(area, if out.focused { SS_FOCUSED as u32 } else { 0 });
    ui.sem(K_TREE, id + 1, None, cur).max = n;
    ui.box_end();
    out
}

fn toggle(st: &mut TreeState, k: u64) {
    if !st.expanded.remove(&k) {
        st.expanded.insert(k);
    }
}

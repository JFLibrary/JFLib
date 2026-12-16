// tab_ruler -- (JFDiagrammer JD22, TX-10) a text ruler with tab stops over a text being edited:
// a selector of the kind a click sets at its left, then the text block's width with ticks,
// numbers and the tab stops of the paragraph.  Opt-in: no other widget uses it.
//
//   ui.tab_ruler(id, &mut TabRulerState, &TabRulerSpec) -> TabRulerEv   in the next layout slot
//                                   (place it with next_rect_px or next_size: as wide as the
//                                   selector plus the block, about 20 DIP high)
//   TabRulerSpec { px_per_unit, length, zero, shown_per_unit, tabs, kind, snap, max }
//   TabRulerEv::None | Kind(k) | Add { pos, kind } | Move { index, pos, done } | Remove { index }
//              | Zero { pos, done }
//
// Units are the caller's (JFDiagrammer: paper inches); position 0 is the block's edge, where the
// strip starts right of the selector (a square as high as the ruler).  Gestures (as Word's and
// Visio's text rulers): a click on the selector steps the kind (left, centre, right, decimal); a
// click on the strip adds a stop of that kind (snapped, at most `max`); dragging a stop moves it,
// dragging it off the ruler (above or below) removes it; Ctrl + drag from the block's edge moves
// the zero of the numbers (`zero`: the numbers show (pos - zero) * shown_per_unit).  The kinds are
// drawn as Office draws them: └ left, ┴ centre, ┘ right, ┴ with a dot decimal, ┴ with a comma (4,
// set elsewhere).  The ruler has a semantic record (K_BOX "Textlineal") so scripts find it.

use alloc::format;
use alloc::string::String;

use crate::consts::*;
use crate::Ui;

/// what a text ruler shows
#[derive(Clone, Copy, Debug)]
pub struct TabRulerSpec<'a> {
    /// pixels per unit along the ruler
    pub px_per_unit: f32,
    /// the text block's width (units): the lighter part of the strip
    pub length: f32,
    /// where the numbers count from (units from the block's edge)
    pub zero: f32,
    /// what a unit shows as (25.4: millimetres for inches)
    pub shown_per_unit: f64,
    /// the stops: (position in units from the block's edge, kind: 0 left, 1 centre, 2 right,
    /// 3 decimal, 4 comma)
    pub tabs: &'a [(f32, u8)],
    /// the kind a click sets (the selector shows it)
    pub kind: u8,
    /// positions snap to multiples of this (units; 0: no snapping)
    pub snap: f32,
    /// the most stops (a click past it adds none)
    pub max: usize,
}

/// what the user did with a text ruler
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum TabRulerEv {
    #[default]
    None,
    /// the selector was clicked: the next kind
    Kind(u8),
    /// a click on the strip: a new stop
    Add { pos: f32, kind: u8 },
    /// a stop dragged along (done: released)
    Move { index: usize, pos: f32, done: bool },
    /// a stop dragged off the ruler and released
    Remove { index: usize },
    /// Ctrl + drag from the block's edge: the numbers' zero (done: released)
    Zero { pos: f32, done: bool },
}

/// what a text ruler keeps between passes (the caller holds it)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TabRulerState {
    drag: Option<Grab>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    Selector,
    Strip,
    Tab { index: usize, off: bool },
    Zero,
}

/// the kinds the selector steps through
const KINDS: u8 = 4;

// a step of 1, 2 or 5 times a power of ten of at least `min`
fn nice(min: f64) -> f64 {
    if !(min > 0.0) || !min.is_finite() {
        return 1.0;
    }
    let mut p = 1.0f64;
    while p > min {
        p /= 10.0;
    }
    while p * 10.0 <= min {
        p *= 10.0;
    }
    for k in [1.0, 2.0, 5.0, 10.0] {
        if p * k >= min {
            return p * k;
        }
    }
    p * 10.0
}

fn floorf(x: f64) -> f64 {
    let x = x.clamp(-1.0e15, 1.0e15);
    let t = x as i64 as f64;
    if t > x { t - 1.0 } else { t }
}

fn label(v: f64, step: f64) -> String {
    let dec = if step >= 1.0 { 0 } else if step >= 0.1 { 1 } else { 2 };
    let v = if v.abs() < step * 1e-6 { 0.0 } else { v };
    let s = format!("{:.*}", dec, v);
    if s == "-0" { String::from("0") } else { s }
}

/// the name of a kind (the selector's tooltip)
pub fn tab_kind_name(kind: u8) -> &'static str {
    crate::i18n::tr(match kind {
        1 => "Tabstopp zentriert",
        2 => "Tabstopp rechts",
        3 => "Tabstopp dezimal",
        4 => "Tabstopp Komma",
        _ => "Tabstopp links",
    })
}

impl Ui {
    /// ui_tab_ruler(id, state, spec) -> what the user did (see the file header)
    #[cfg_attr(jfgui_dev, track_caller)]
    pub fn tab_ruler(&mut self, id: u32, st: &mut TabRulerState, spec: &TabRulerSpec) -> TabRulerEv {
        let _src = self.src_scope();
        let flags = self.take_flags();
        let r = self.place(self.dp(200), self.dp(20));
        if r[2] <= 0 || r[3] <= 0 {
            st.drag = None;
            return TabRulerEv::None;
        }
        let _ = self.behave(id, HB_GRAB_H | HB_GRAB_V | if flags & ST_DISABLED != 0 { HB_DISABLED } else { 0 });
        let k = if spec.px_per_unit.is_finite() && spec.px_per_unit > 0.0 { spec.px_per_unit } else { 1.0 };
        let sel = r[3].min(r[2]);
        let x0 = (r[0] + sel) as f32;
        let at = |pos: f32| x0 + pos * k;
        let (mx, my) = (self.wp.ctx.mx, self.wp.ctx.my);
        let held = self.wp.ctx.mbtn & (1 << BTN_LEFT) != 0;
        let mine = self.wp.ctx.active == id;
        let snap = |v: f32| if spec.snap > 0.0 { floorf((v / spec.snap) as f64 + 0.5) as f32 * spec.snap } else { v };
        let pos_at = |x: i32| snap((x as f32 - x0) / k).clamp(0.0, spec.length.max(0.0));
        let near = self.dp(5) as f32;
        let mut ev = TabRulerEv::None;
        if mine && held {
            if st.drag.is_none() {
                // what the press took
                let ctrl = self.mods() & MOD_CTRL != 0;
                let edge = (mx as f32 - x0).abs() <= self.dp(6) as f32;
                let tab = spec.tabs.iter().enumerate().map(|(i, t)| (i, (at(t.0) - mx as f32).abs())).filter(|t| t.1 <= near).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(core::cmp::Ordering::Equal)).map(|t| t.0);
                st.drag = Some(if (mx as f32) < x0 {
                    Grab::Selector
                } else if ctrl && edge {
                    Grab::Zero
                } else if let Some(index) = tab {
                    Grab::Tab { index, off: false }
                } else {
                    Grab::Strip
                });
            }
            match st.drag {
                Some(Grab::Tab { index, .. }) => {
                    let off = my < r[1] - self.dp(10) || my > r[1] + r[3] + self.dp(10);
                    st.drag = Some(Grab::Tab { index, off });
                    if !off {
                        ev = TabRulerEv::Move { index, pos: pos_at(mx), done: false };
                    }
                }
                Some(Grab::Zero) => ev = TabRulerEv::Zero { pos: snap((mx as f32 - x0) / k), done: false },
                _ => {}
            }
        } else if let Some(g) = st.drag.take() {
            // released
            let inside = mx >= r[0] && mx < r[0] + r[2] && my >= r[1] && my < r[1] + r[3];
            ev = match g {
                Grab::Selector if inside && (mx as f32) < x0 => TabRulerEv::Kind((spec.kind % KINDS + 1) % KINDS),
                Grab::Tab { index, off: true } => TabRulerEv::Remove { index },
                Grab::Tab { index, off: false } => TabRulerEv::Move { index, pos: pos_at(mx), done: true },
                Grab::Zero => TabRulerEv::Zero { pos: snap((mx as f32 - x0) / k), done: true },
                Grab::Strip if inside && (mx as f32) >= x0 && spec.tabs.len() < spec.max => TabRulerEv::Add { pos: pos_at(mx), kind: spec.kind },
                _ => TabRulerEv::None,
            };
            self.repass();
        }
        // drawing
        let bg = self.color(T_LAYER) | 0xFF00_0000;
        let paper = self.color(T_CARD) | 0xFF00_0000;
        let line = self.color(T_DIVIDER) | 0xFF00_0000;
        let ink = self.color(T_TEXT2) | 0xFF00_0000;
        let strong = self.color(T_TEXT) | 0xFF00_0000;
        let hair = self.hair().max(1);
        self.cmd_rrect(r[0], r[1], r[2], r[3], 0, 0, bg, 0, 0);
        self.clip_push(r[0], r[1], r[2], r[3]);
        // the block
        let (b0, b1) = (x0 as i32, (at(spec.length.max(0.0)) as i32).min(r[0] + r[2]));
        if b1 > b0 {
            self.cmd_rrect(b0, r[1] + hair, b1 - b0, r[3] - 2 * hair, 0, 0, paper, 0, 0);
        }
        self.draw_color(line);
        self.draw_rect(r[0], r[1] + r[3] - hair, r[2], hair);
        self.draw_rect(r[0] + sel - hair, r[1], hair, r[3]);
        // ticks and numbers in the shown units from the zero
        let per = if spec.shown_per_unit.is_finite() && spec.shown_per_unit > 0.0 { spec.shown_per_unit } else { 1.0 };
        let px_per_shown = k as f64 / per;
        let step = nice(self.dp(40) as f64 / px_per_shown);
        let sub = [10, 5, 2].into_iter().find(|&n| step * px_per_shown / n as f64 >= self.dp(5) as f64).unwrap_or(1);
        let minor = step / sub as f64;
        let lo = ((r[0] + sel) as f64 - x0 as f64) / k as f64 - spec.zero as f64;
        let hi = ((r[0] + r[2]) as f64 - x0 as f64) / k as f64 - spec.zero as f64;
        let (n0, n1) = (floorf(lo * per / minor) as i64 - 1, floorf(hi * per / minor) as i64 + 1);
        self.ts_font(TS_CAPTION);
        let (font, size) = self.text.get_font();
        let asc = self.text.ascent();
        for n in n0..=n1.min(n0 + 4000) {
            let shown = n as f64 * minor;
            let x = x0 as f64 + (shown / per + spec.zero as f64) * k as f64;
            if x < (r[0] + sel) as f64 {
                continue;
            }
            let major = n.rem_euclid(sub as i64) == 0;
            let len = if major { r[3] / 3 } else { r[3] / 6 };
            self.draw_color(ink);
            self.draw_rect(x as i32, r[1] + r[3] - hair - len, hair, len);
            if major && n != 0 {
                let s = label(shown, step);
                let tw = self.text.width(&s);
                self.cmd_text(x as i32 - tw / 2, r[1] + asc, s.as_bytes(), font, size, ink, 0);
            }
        }
        // the zero
        let zx = at(spec.zero) as i32;
        self.draw_color(strong);
        self.draw_rect(zx, r[1] + r[3] / 2, hair, r[3] / 2);
        // the stops
        for (i, &(pos, kind)) in spec.tabs.iter().enumerate() {
            let off = matches!(st.drag, Some(Grab::Tab { index, off: true }) if index == i);
            let pos = match ev {
                TabRulerEv::Move { index, pos, done: false } if index == i => pos,
                _ => pos,
            };
            if !off {
                self.tab_glyph(at(pos) as i32, r[1] + r[3] - self.dp(3), kind, strong);
            }
        }
        self.clip_pop();
        // the selector
        self.cmd_rrect(r[0], r[1], sel - hair, r[3], 0, 0, bg, 0, 0);
        let cx = r[0] + sel / 2 - self.dp(2);
        self.tab_glyph(cx, r[1] + r[3] / 2 + self.dp(4), spec.kind, strong);
        self.sem(K_BOX, id, Some(crate::i18n::tr("Textlineal")), 0);
        if (mx as f32) < x0 && mx >= r[0] && my >= r[1] && my < r[1] + r[3] {
            self.tooltip(tab_kind_name(spec.kind));
        }
        ev
    }

    // the mark of a stop: its foot at (x, y)
    fn tab_glyph(&mut self, x: i32, y: i32, kind: u8, c: u32) {
        let t = self.dp(2).max(1);
        let (h, w) = (self.dp(6), self.dp(5));
        self.draw_color(c);
        // the stem
        self.draw_rect(x, y - h, t, h);
        match kind {
            1 | 3 | 4 => self.draw_rect(x - w + t / 2, y - t, 2 * w, t),
            2 => self.draw_rect(x - w + t, y - t, w, t),
            _ => self.draw_rect(x, y - t, w, t),
        }
        match kind {
            3 => self.draw_rect(x + self.dp(3), y - self.dp(5), t, t),
            4 => self.draw_rect(x + self.dp(3), y - self.dp(5), t, self.dp(3)),
            _ => {}
        }
    }
}

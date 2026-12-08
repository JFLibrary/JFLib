// minibar -- (JD22) a mini toolbar: a small bar of formatting commands floating over the content
// (Office's and Visio's Minisymbolleiste: at a right click above the context menu, at a text
// selection), drawn on the tooltip layer so that it stays usable while a context menu is open
//
//   ui.minibar_begin(id, at, MB_*) -> MB_SHOWN | MB_HOVER | MB_FAR
//        the bar with its bottom left corner at `at` (window px; it stays inside the window and
//        hangs below `at` when there is no room above it); its content -- a vertical box, the app
//        puts rows of BOX_H boxes with its buttons into it -- follows until minibar_end, which is
//        called in any case.  MB_SHOWN: drawn (the content follows), MB_HOVER: the pointer is
//        over the bar, MB_FAR: the pointer is more than 200 DIP away from it (with MB_FADE the
//        bar is not drawn then: the app lets it go)
//   ui.minibar_end()
//   MB_FADE    translucent while the pointer is away (Office's look on a text selection):
//              opaque within 8 DIP of the bar, 25 % from 120 DIP on
//   MB_BELOW   hang below `at` (a text selection's bar under the line) instead of above it
// Where an open context menu lies (one that opened upwards for want of room; menu_popup and
// context_menu, not the app's own flyouts) the bar goes to the other side of `at`, else beside the
// menu; where it would cover the menu anyway it is not drawn (MB_SHOWN missing) until it closes.
// Once it stands it stays there as long as it is drawn for the same `at` and covers no menu: a
// button that closes the menu does not make the bar jump away from under the pointer.
//
// The bar blocks the pointer under its widgets; its layer lies above the popups' (and above the
// catcher that closes them on a press elsewhere), so a click on the bar reaches its widget while
// a context menu is open -- the app closes the menu (popup_close) when a button acted.  A popup a
// widget of the bar opens (a combo box's list) lies on the popup layer, under the bar: keep such
// widgets in the bar's last row.  A tooltip of the bar's widgets lies above the bar (the pass end
// raises it, popup.rs tip_raise).  The bar's size comes from the previous pass (its box' slot);
// the first pass places it with no size and draws it, the next one where it belongs.  Record:
// K_BOX "Minisymbolleiste".  One bar at a time per window.

use alloc::vec::Vec;

use crate::consts::*;
use crate::cmd::Cmd;
use crate::{Sp, Ui};

/// minibar_begin: translucent while the pointer is away
pub const MB_FADE: u32 = 1;
/// minibar_begin: below the point instead of above it
pub const MB_BELOW: u32 = 2;
/// minibar_begin's answer: drawn, its content follows
pub const MB_SHOWN: u32 = 1;
/// minibar_begin's answer: the pointer is over the bar
pub const MB_HOVER: u32 = 2;
/// minibar_begin's answer: the pointer is far away
pub const MB_FAR: u32 = 4;

// the pointer's distances (DIP): opaque within NEAR, faintest from FAINT on, gone beyond FAR
const NEAR: i32 = 8;
const FAINT: i32 = 120;
const FAR: i32 = 200;
// the faintest alpha (of 255)
const ALPHA_MIN: u32 = 64;
const GAP: i32 = 6;
// passes without the bar after which it is placed anew
const STAY: u32 = 2;

/// the bar being built (per window)
#[derive(Default)]
pub(crate) struct W {
    run: Vec<Run>,
    /// where the bar stood last
    stood: Option<Stood>,
}

#[derive(Clone, Copy)]
struct Stood {
    /// the bar's id, its `at` and MB_BELOW
    what: (u32, [i32; 2], u32),
    /// its size and its place
    size: (i32, i32),
    place: (i32, i32),
    /// the pass (Ui::frame)
    pass: u32,
}

#[derive(Clone, Copy)]
struct Run {
    shown: bool,
    layer: u32,
    clip: [i32; 4],
    from: usize,
    alpha: u32,
}

impl Ui {
    /// (JD22) minibar_begin(id, at, MB_*) -> MB_SHOWN | MB_HOVER | MB_FAR: a mini toolbar with
    /// its corner at `at` (see the file header); always paired with minibar_end
    #[cfg_attr(jfgui_dev, track_caller)]
    pub fn minibar_begin(&mut self, id: u32, at: [i32; 2], flags: u32) -> u32 {
        let _src = self.src_scope();
        let _ = self.take_flags();
        let boxid = id ^ 0x2B00_0000;
        let (w, h) = {
            let s = self.slot(boxid);
            (s.measw, s.meash)
        };
        // the first pass does not know the size yet: placed as if two rows high (not over what
        // lies below the point), the next pass where it belongs
        let first = w <= 0 || h <= 0;
        let h = if first { self.dp(60) } else { h };
        if first {
            self.repass();
        }
        // the place: above (or below) the point, inside the window
        let (ww, wh) = (self.wp.rt.fb.w, self.wp.rt.fb.h);
        let gap = self.dp(GAP);
        let place = |below: bool| {
            let x = at[0].min(ww - w).max(0);
            let y = if below { at[1] + gap } else { at[1] - gap - h };
            (x, y.min(wh - h).max(0))
        };
        let below = flags & MB_BELOW != 0 || at[1] - gap - h < 0;
        let (mut x, mut y) = place(below);
        // an open popup (the context menu, flipped upwards for want of room) is not covered: the
        // other side of the point, else beside the popup; with no free place the bar waits
        let hits = |x: i32, y: i32, rs: &[[i32; 4]]| rs.iter().any(|r| x < r[0] + r[2] && r[0] < x + w && y < r[1] + r[3] && r[1] < y + h);
        let open = self.popup_rects_open();
        let mut covered = false;
        // the place of the passes before, as long as it is drawn on and nothing lies there
        let what = (id, at, flags & MB_BELOW);
        let pass = self.frame;
        let stood = self.wp.mbar.stood.filter(|s| s.what == what && s.size == (w, h) && pass.wrapping_sub(s.pass) <= STAY);
        let stood = stood.map(|s| s.place).filter(|&(sx, sy)| sx + w <= ww && sy + h <= wh && !hits(sx, sy, &open));
        if let Some(p) = stood {
            (x, y) = p;
        } else if !first && hits(x, y, &open) {
            let mut spots = alloc::vec![place(!below)];
            for r in &open {
                let yy = y.min(wh - h).max(0);
                spots.push((r[0] - gap - w, yy));
                spots.push((r[0] + r[2] + gap, yy));
            }
            match spots.into_iter().find(|&(sx, sy)| sx >= 0 && sx + w <= ww && !hits(sx, sy, &open)) {
                Some(p) => (x, y) = p,
                None => covered = true,
            }
        }
        // the pointer's distance to the bar
        let (mx, my) = (self.wp.ctx.mx, self.wp.ctx.my);
        let dx = if mx < x { x - mx } else if mx >= x + w { mx - (x + w) + 1 } else { 0 };
        let dy = if my < y { y - my } else if my >= y + h { my - (y + h) + 1 } else { 0 };
        let d = self.px2dip(dx.max(dy));
        let over = w > 0 && dx == 0 && dy == 0 && mx != -1;
        let far = w > 0 && d > FAR;
        let mut ev = if over { MB_HOVER } else { 0 } | if far { MB_FAR } else { 0 };
        let alpha = if flags & MB_FADE == 0 || d <= NEAR || w == 0 {
            255
        } else if d >= FAINT {
            ALPHA_MIN
        } else {
            255 - (255 - ALPHA_MIN) * (d - NEAR) as u32 / (FAINT - NEAR) as u32
        };
        let shown = !(far && flags & MB_FADE != 0) && !covered;
        self.wp.mbar.stood = (shown && !first).then_some(Stood { what, size: (w, h), place: (x, y), pass });
        let layer = self.layer_set(L_TIP);
        let clip = self.wp.ctx.uiclip;
        let from = self.wp.cmd.layers[L_TIP as usize].len();
        self.wp.mbar.run.push(Run { shown, layer, clip, from, alpha });
        if !shown {
            self.layer_set(layer);
            return ev;
        }
        ev |= MB_SHOWN;
        self.wp.ctx.uiclip = [0, 0, ww, wh];
        // the surface (a flyout's frame) and the hit box under the content
        if w > 0 && h > 0 {
            let st = self.style;
            let mut sp = Sp::default();
            sp.place([x, y, w, h]);
            st.flyout_frame(self, &sp);
            self.wp.ctx.last_rect = [x, y, w, h];
            self.hit(boxid ^ 1, HB_BLOCK);
        }
        self.next_rect_px(x, y, 0, 0);
        self.box_begin(boxid, BOX_V | pad(4), 2);
        self.wp.ctx.last_rect = [x, y, w.max(1), h.max(1)];
        self.sem(K_BOX, id, Some(crate::i18n::tr("Minisymbolleiste")), 0);
        ev
    }

    /// (JD22) minibar_end: close the content of minibar_begin (also when it drew nothing)
    #[cfg_attr(jfgui_dev, track_caller)]
    pub fn minibar_end(&mut self) {
        let _src = self.src_scope();
        let Some(r) = self.wp.mbar.run.pop() else { return };
        if !r.shown {
            return;
        }
        self.box_end();
        // translucent: the alpha of what the bar drew, scaled
        if r.alpha < 255 {
            self.cmd_fade(L_TIP as usize, r.from, r.alpha);
        }
        self.wp.ctx.uiclip = r.clip;
        self.layer_set(r.layer);
    }

    // the alpha of the commands of `layer` from index `from` on times a / 255 (images and the
    // app's own drawings stay as they are)
    fn cmd_fade(&mut self, layer: usize, from: usize, a: u32) {
        let scale = |c: &mut u32| {
            let al = (*c >> 24) * a / 255;
            *c = (*c & 0x00FF_FFFF) | al << 24;
        };
        for c in self.wp.cmd.layers[layer].iter_mut().skip(from) {
            match c {
                Cmd::Rect { c, .. } | Cmd::Text { c, .. } | Cmd::Icon { c, .. } | Cmd::Circle { c, .. } | Cmd::Line { c, .. } | Cmd::Shadow { c, .. } => scale(c),
                Cmd::RRect { fill, stroke, stroke2, .. } => {
                    scale(fill);
                    scale(stroke);
                    scale(stroke2);
                }
                Cmd::PanelFx { fill, stroke, .. } => {
                    scale(fill);
                    scale(stroke);
                }
                _ => {}
            }
        }
    }
}

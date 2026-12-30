// icons -- JFCode's own icons at private code points, drawn through ui::icon_hook: line symbols for the activity bar
// and the debugger in the look of the NetLab style, and the file icons (the letters of the language in its colour)
//
//   Icons::install(ui) / update(ui)     the hook; the theme's colours for it (every frame)
//   file_icon(lang)                     the code point of a language's icon
//
// The art is ui::Symbol's (lib/ui/symbol.rs) on a 24 x 24 grid: stroked layers in the ink, #4 the accent, #6 #7 #8
// green, ochre, red.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::Cell;

use ui::*;

use crate::lang::{Lang, LANGS};

pub const JC_FILES: u32 = 0x10_E000;
pub const JC_SEARCH: u32 = 0x10_E001;
pub const JC_GIT: u32 = 0x10_E002;
pub const JC_DEBUG: u32 = 0x10_E003;
pub const JC_OUTLINE: u32 = 0x10_E004;
pub const JC_TASKS: u32 = 0x10_E005;
pub const JC_CONTINUE: u32 = 0x10_E006;
pub const JC_OVER: u32 = 0x10_E007;
pub const JC_INTO: u32 = 0x10_E008;
pub const JC_OUT: u32 = 0x10_E009;
pub const JC_RESTART: u32 = 0x10_E00A;
pub const JC_STOP: u32 = 0x10_E00B;
pub const JC_PAUSE: u32 = 0x10_E00C;
pub const JC_RUN: u32 = 0x10_E00D;
pub const JC_BREAK: u32 = 0x10_E00E;
pub const JC_TERMINAL: u32 = 0x10_E00F;
pub const JC_SPLIT: u32 = 0x10_E010;
pub const JC_PREVIEW: u32 = 0x10_E011;
pub const JC_APP: u32 = 0x10_E012;
pub const JC_COLLAPSE: u32 = 0x10_E013;
pub const JC_PANEL: u32 = 0x10_E014;
pub const JC_SIDE: u32 = 0x10_E015;
/// the languages' icons from here
const JC_LANG0: u32 = 0x10_E100;

const DOT: &str = "FM12 17.2A1.9 1.9 0 1 0 12 21A1.9 1.9 0 1 0 12 17.2Z";

static ARTS: &[(u32, &str)] = &[
    (JC_FILES, "S1.6M8.5 3H15.5L20 7.5V17H8.5Z|S1.6M15.2 3.2V7.8H19.8|S1.6M8.5 7H4V21H15.5V17"),
    (JC_SEARCH, "S1.7M10 4A6 6 0 1 0 10 16A6 6 0 1 0 10 4|S1.9M14.4 14.4L20 20"),
    (JC_GIT, "S1.6M7 3.4A2.1 2.1 0 1 0 7 7.6A2.1 2.1 0 1 0 7 3.4|S1.6M7 16.4A2.1 2.1 0 1 0 7 20.6A2.1 2.1 0 1 0 7 16.4|S1.6M17 5.9A2.1 2.1 0 1 0 17 10.1A2.1 2.1 0 1 0 17 5.9|S1.6M7 7.6V16.4|S1.6M17 10.1C17 13.6 11 12.6 7.4 16.2"),
    (JC_DEBUG, "S1.6M9 10V3.5L21 11L13.5 15.7|S1.6M7.5 12.5C9.6 12.5 10.7 14 10.7 16.5C10.7 19 9.6 20.8 7.5 20.8C5.4 20.8 4.3 19 4.3 16.5C4.3 14 5.4 12.5 7.5 12.5Z|S1.4M4.3 16.6H1.6|S1.4M10.7 16.6H13.4|S1.4M4.8 13.9L2.8 12.4|S1.4M10.2 13.9L12.2 12.4|S1.4M4.9 19.2L2.9 20.7|S1.4M10.1 19.2L12.1 20.7|S1.4M7.5 15V20.6"),
    (JC_OUTLINE, "S1.6M4 5H14|S1.6M8 10H20|S1.6M8 15H17|S1.6M4 20H12|S1.4M4 5V15H6"),
    (JC_TASKS, "S1.6M4 6L6 8L9.5 4.2|S1.6M4 13L6 15L9.5 11.2|S1.6M12.5 6.5H20|S1.6M12.5 13.5H20|S1.6M12.5 19.5H20|S1.6M4.5 19.5H8"),
    (JC_CONTINUE, "#4FM9 5L20 12L9 19Z|#4FM4.4 5H6.8V19H4.4Z"),
    (JC_OVER, "S1.8#4M4 12.5A8 8 0 0 1 18.8 9.5|S1.8#4M19.8 4V10H13.8|#0FM12 15.2A2.1 2.1 0 1 0 12 19.4A2.1 2.1 0 1 0 12 15.2Z"),
    (JC_INTO, "S1.8#4M12 3V13.4|S1.8#4M7.6 9.2L12 13.6L16.4 9.2|#0FM12 17A2.1 2.1 0 1 0 12 21.2A2.1 2.1 0 1 0 12 17Z"),
    (JC_OUT, "S1.8#4M12 14V3.4|S1.8#4M7.6 7.8L12 3.4L16.4 7.8|#0FM12 17A2.1 2.1 0 1 0 12 21.2A2.1 2.1 0 1 0 12 17Z"),
    (JC_RESTART, "S1.8#6M19 8.2A8 8 0 1 0 20 12.5|S1.8#6M19.6 3.4V8.6H14.4"),
    (JC_STOP, "#8FM6 6H18V18H6Z"),
    (JC_PAUSE, "#4FM6.5 5H10V19H6.5Z|#4FM14 5H17.5V19H14Z"),
    (JC_RUN, "#6FM7 4.5L19 12L7 19.5Z"),
    (JC_BREAK, "#8FM12 5.5A6.5 6.5 0 1 0 12 18.5A6.5 6.5 0 1 0 12 5.5Z"),
    (JC_TERMINAL, "S1.6M3 5H21V19H3Z|S1.6M6.5 9L9.8 12L6.5 15|S1.6M12 15.2H17"),
    (JC_SPLIT, "S1.6M4 5H20V19H4Z|S1.6M12 5V19"),
    (JC_PREVIEW, "S1.6M4 4H14V20H4Z|S1.6M7 8H11|S1.6M7 11.5H11|S1.6M17 8.5A4 4 0 1 0 17 16.5A4 4 0 1 0 17 8.5|S1.8M19.9 15.4L22 17.6"),
    (JC_APP, "#4FM3 5.5A2.5 2.5 0 0 1 5.5 3H18.5A2.5 2.5 0 0 1 21 5.5V18.5A2.5 2.5 0 0 1 18.5 21H5.5A2.5 2.5 0 0 1 3 18.5Z|#2S1.9M9.6 8L5.9 12L9.6 16|#2S1.9M14.4 8L18.1 12L14.4 16"),
    (JC_COLLAPSE, "S1.6M8 4H20V16|S1.6M4 8H16V20H4Z|S1.6M7 14H13"),
    (JC_PANEL, "S1.6M4 5H20V19H4Z|S1.6M4 14H20"),
    (JC_SIDE, "S1.6M4 5H20V19H4Z|S1.6M9.5 5V19"),
];

#[derive(Clone, Copy, Default)]
struct Theme {
    accent: u32,
    disabled: u32,
    ok: u32,
    warn: u32,
    crit: u32,
    dark: bool,
    contrast: bool,
}

pub struct Icons {
    theme: Rc<Cell<Theme>>,
}

/// a colour of the light theme in the dark one: lighter
fn lit(c: u32, dark: bool) -> u32 {
    if dark { theme::color_mix(c | 0xFF00_0000, 0xFFFF_FFFF, 105) } else { c | 0xFF00_0000 }
}

impl Icons {
    pub fn install(ui: &mut Ui) -> Icons {
        let _ = DOT;
        let syms: Vec<(u32, Symbol)> = ARTS.iter().map(|&(cp, art)| (cp, Symbol::parse(art, [24.0, 24.0]))).collect();
        let theme = Rc::new(Cell::new(Theme::default()));
        let seen = theme.clone();
        ui.icon_hook(Some(Rc::new(move |g: &mut Gfx, cp: u32, x: i32, y: i32, size: i32, argb: u32| {
            let th = seen.get();
            if (JC_LANG0..JC_LANG0 + LANGS.len() as u32).contains(&cp) {
                letters(g, &LANGS[(cp - JC_LANG0) as usize], x, y, size, argb, th);
                return true;
            }
            let Ok(i) = syms.binary_search_by_key(&cp, |s| s.0) else { return false };
            let em = size as f32 / 256.0;
            let same = th.contrast || argb == th.disabled;
            let mut p = SymPalette { c: [argb; SYM_ROLES] };
            if !same {
                p.c[SYM_TINT as usize] = th.accent;
                p.c[SYM_OK as usize] = th.ok;
                p.c[SYM_WARN as usize] = th.warn;
                p.c[SYM_CRIT as usize] = th.crit;
            }
            p.c[SYM_SHADE as usize] = if th.dark { 0xFF16_181B } else { 0xFFFF_FFFF };
            syms[i].1.paint(g, (x - g.dc.ox) as f32, (y - g.dc.oy) as f32, em / 24.0, &p);
            true
        })));
        let i = Icons { theme };
        i.update(ui);
        i
    }

    pub fn update(&self, ui: &Ui) {
        self.theme.set(Theme {
            accent: ui.color(T_ACCENT),
            disabled: ui.color(T_TEXT_DISABLED),
            ok: ui.color(T_OK),
            warn: ui.color(T_WARN),
            crit: ui.color(T_CRIT),
            dark: ui.theme_dark(),
            contrast: ui.high_contrast(),
        });
    }
}

// a file icon: the letters of the language in its colour, a page for plain text
fn letters(g: &mut Gfx, l: &Lang, x: i32, y: i32, size: i32, argb: u32, th: Theme) {
    let px = size >> 8;
    let c = if th.contrast || argb == th.disabled { argb } else { lit(l.color, th.dark) };
    if l.mark.is_empty() {
        let (w, h) = (px * 5 / 8, px * 3 / 4);
        let (a, b) = (x + (px - w) / 2, y + (px - h) / 2);
        g.dc.set_color(c);
        let t = (px / 16).max(1);
        for r in [[a, b, w, t], [a, b + h - t, w, t], [a, b, t, h], [a + w - t, b, t, h], [a + 3 * t, b + 3 * t, w - 6 * t, t], [a + 3 * t, b + 6 * t, w - 6 * t, t]] {
            g.dc.fill(g.sf, r[0] - g.dc.ox, r[1] - g.dc.oy, r[2], r[3]);
        }
        return;
    }
    let old = g.text.get_font();
    let n = l.mark.chars().count() as i32;
    g.text.set_font(FONT_BOLD, if n > 1 { size * 10 / 16 } else { size * 12 / 16 });
    let w = g.text.width(l.mark);
    let cap = g.text.ascent() * 72 / 100;
    g.dc.set_color(c);
    let (tx, ty) = (x + (px - w) / 2 - g.dc.ox, y + (px + cap) / 2 - g.dc.oy);
    g.text.draw(g.dc, g.sf, tx, ty, l.mark.as_bytes());
    g.text.set_font(old.0, old.1);
}

pub fn file_icon(l: &Lang) -> u32 {
    JC_LANG0 + l.index() as u32
}

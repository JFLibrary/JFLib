// android_keys -- Android's key events (android/GalleryKeys.java) as the events of every platform
//
//   key_code_android(keycode) -> code     Android's KEYCODE_* -> the USB HID usage of the place the
//                                         key has on a US keyboard (KC_*); 0 unknown
//   key_android(code) -> keycode          the other way
//   android_key_event(down, repeat, keycode, scan, meta, shown, base) -> Option<Event>
//                                         a KeyEvent -> E_KEY_DOWN / E_KEY_UP
//
// Android names a key twice: the key code (KEYCODE_*) says what it does (the layout and the
// user's remapping of the modifiers are in it), the scan code is Linux's evdev code and says where
// it sits (0 for a key of the on-screen keyboard and of `input keyevent`).  Event::x is the scan
// code, as on Linux.  The virtual key follows linux_xkb.rs and the browser: a letter or digit by
// the layout's own, + , - . as VK_OEM_PLUS / COMMA / MINUS / PERIOD, any other key that writes by
// its place (US names), everything else by its key code; the number block is the arrows, Home, End
// ... while Num Lock is off.
//
// All of it is plain arithmetic, built on every target (plattest --test input compares it with
// Linux's tables); only Android calls it (web.rs jfgui_key).

use crate::keycode::*;
use crate::{
    E_KEY_DOWN, E_KEY_UP, Event, KL_LEFT, KL_NUMPAD, KL_RIGHT, KL_STANDARD, MOD_ALT, MOD_ALTGR, MOD_CAPS, MOD_CTRL, MOD_NUM,
    MOD_SHIFT, MOD_SUPER, key_y,
};

// KeyEvent.META_*: what `meta` of android_key_event holds
/// META_SHIFT_ON: a Shift is held
pub const AMETA_SHIFT: u32 = 0x1;
/// META_ALT_ON: an Alt is held, the left or the right
pub const AMETA_ALT: u32 = 0x2;
/// META_ALT_LEFT_ON
pub const AMETA_ALT_LEFT: u32 = 0x10;
/// META_ALT_RIGHT_ON
pub const AMETA_ALT_RIGHT: u32 = 0x20;
/// META_CTRL_ON: a Ctrl is held
pub const AMETA_CTRL: u32 = 0x1000;
/// META_META_ON: a Windows / Super key is held
pub const AMETA_META: u32 = 0x1_0000;
/// META_CAPS_LOCK_ON
pub const AMETA_CAPS: u32 = 0x10_0000;
/// META_NUM_LOCK_ON
pub const AMETA_NUM: u32 = 0x20_0000;
/// (GalleryKeys.java) the layout has a third level on the right Alt: it is AltGr, no Alt
pub const AMETA_ALTGR: u32 = 0x4000_0000;
/// (GalleryKeys.java) in `shown` and `base`: a dead key, as KeyCharacterMap.COMBINING_ACCENT
pub const AKEY_DEAD: u32 = 0x8000_0000;

// KEYCODE_* and the usage of the key (letters, digits, F keys and the number block's digits run on)
static KEYS: [(u16, u8); 65] = [
    (23, KC_ENTER as u8), // the middle of a directional pad (a remote control)
    (19, KC_UP as u8),
    (20, KC_DOWN as u8),
    (21, KC_LEFT as u8),
    (22, KC_RIGHT as u8),
    (55, KC_COMMA as u8),
    (56, KC_PERIOD as u8),
    (57, KC_ALT_LEFT as u8),
    (58, KC_ALT_RIGHT as u8),
    (59, KC_SHIFT_LEFT as u8),
    (60, KC_SHIFT_RIGHT as u8),
    (61, KC_TAB as u8),
    (62, KC_SPACE as u8),
    (66, KC_ENTER as u8),
    (67, KC_BACKSPACE as u8),
    (68, KC_BACKQUOTE as u8),
    (69, KC_MINUS as u8),
    (70, KC_EQUAL as u8),
    (71, KC_BRACKET_LEFT as u8),
    (72, KC_BRACKET_RIGHT as u8),
    (73, KC_BACKSLASH as u8),
    (74, KC_SEMICOLON as u8),
    (75, KC_QUOTE as u8),
    (76, KC_SLASH as u8),
    (82, KC_CONTEXT_MENU as u8),
    (92, KC_PAGE_UP as u8),
    (93, KC_PAGE_DOWN as u8),
    (111, KC_ESCAPE as u8),
    (112, KC_DELETE as u8),
    (113, KC_CONTROL_LEFT as u8),
    (114, KC_CONTROL_RIGHT as u8),
    (115, KC_CAPS_LOCK as u8),
    (116, KC_SCROLL_LOCK as u8),
    (117, KC_META_LEFT as u8),
    (118, KC_META_RIGHT as u8),
    (120, KC_PRINT_SCREEN as u8),
    (121, KC_PAUSE as u8),
    (122, KC_HOME as u8),
    (123, KC_END as u8),
    (124, KC_INSERT as u8),
    (143, KC_NUM_LOCK as u8),
    (154, KC_NUMPAD_DIVIDE as u8),
    (155, KC_NUMPAD_MULTIPLY as u8),
    (156, KC_NUMPAD_SUBTRACT as u8),
    (157, KC_NUMPAD_ADD as u8),
    (158, KC_NUMPAD_DECIMAL as u8),
    (159, KC_NUMPAD_COMMA as u8),
    (160, KC_NUMPAD_ENTER as u8),
    (161, KC_NUMPAD_EQUAL as u8),
    (213, KC_NON_CONVERT as u8),
    (214, KC_CONVERT as u8),
    (215, KC_KANA_MODE as u8),
    (216, KC_INTL_YEN as u8),
    (217, KC_INTL_RO as u8),
    (326, KC_F13 as u8), // F13 .. F24: API 36
    (327, KC_F14 as u8),
    (328, KC_F15 as u8),
    (329, KC_F16 as u8),
    (330, KC_F17 as u8),
    (331, KC_F18 as u8),
    (332, KC_F19 as u8),
    (333, KC_F20 as u8),
    (334, KC_F21 as u8),
    (335, KC_F22 as u8),
    (336, KC_F23 as u8),
];

/// the USB HID usage (KC_*) of the place an Android key code (KEYCODE_*) has on a US keyboard; 0
/// unknown (the volume, media and Back keys are the system's)
pub fn key_code_android(keycode: u32) -> u32 {
    match keycode {
        7 => KC_0,
        8..=16 => KC_1 + (keycode - 8),
        29..=54 => KC_A + (keycode - 29),
        131..=142 => KC_F1 + (keycode - 131),
        144 => KC_NUMPAD0,
        145..=153 => KC_NUMPAD1 + (keycode - 145),
        337 => KC_F24,
        _ => KEYS.iter().find(|k| k.0 as u32 == keycode).map_or(0, |k| k.1 as u32),
    }
}

/// Android's key code (KEYCODE_*) of the key at a usage on a US keyboard; 0 none
pub fn key_android(code: u32) -> u32 {
    // (Enter: 66, not the middle of a directional pad)
    (24..=337).chain(7..24).find(|&k| code != 0 && key_code_android(k) == code).unwrap_or(0)
}

// the virtual key of a place (US names), as linux_xkb.rs gives it; 0 none
fn vk_of_place(code: u32) -> u32 {
    match code {
        KC_A..=KC_Z => 0x41 + (code - KC_A),
        KC_1..=KC_9 => 0x31 + (code - KC_1),
        KC_0 => 0x30,
        KC_ENTER | KC_NUMPAD_ENTER => 0x0D,
        KC_ESCAPE => 0x1B,
        KC_BACKSPACE => 0x08,
        KC_TAB => 0x09,
        KC_SPACE => 0x20,
        KC_MINUS => 0xBD,
        KC_EQUAL => 0xBB,
        KC_BRACKET_LEFT => 0xDB,
        KC_BRACKET_RIGHT => 0xDD,
        KC_BACKSLASH => 0xDC,
        KC_SEMICOLON => 0xBA,
        KC_QUOTE => 0xDE,
        KC_BACKQUOTE => 0xC0,
        KC_COMMA => 0xBC,
        KC_PERIOD => 0xBE,
        KC_SLASH => 0xBF,
        KC_CAPS_LOCK => 0x14,
        KC_F1..=KC_F12 => 0x70 + (code - KC_F1),
        KC_F13..=KC_F24 => 0x7C + (code - KC_F13),
        KC_PRINT_SCREEN => 0x2C,
        KC_SCROLL_LOCK => 0x91,
        KC_PAUSE => 0x13,
        KC_INSERT => 0x2D,
        KC_HOME => 0x24,
        KC_PAGE_UP => 0x21,
        KC_DELETE => 0x2E,
        KC_END => 0x23,
        KC_PAGE_DOWN => 0x22,
        KC_RIGHT => 0x27,
        KC_LEFT => 0x25,
        KC_DOWN => 0x28,
        KC_UP => 0x26,
        KC_NUM_LOCK => 0x90,
        KC_NUMPAD_DIVIDE => 0x6F,
        KC_NUMPAD_MULTIPLY => 0x6A,
        KC_NUMPAD_SUBTRACT => 0x6D,
        KC_NUMPAD_ADD => 0x6B,
        KC_NUMPAD0 => 0x60,
        KC_NUMPAD1..=KC_NUMPAD9 => 0x61 + (code - KC_NUMPAD1),
        KC_NUMPAD_DECIMAL => 0x6E,
        KC_INTL_BACKSLASH => 0xE2,
        KC_CONTEXT_MENU => 0x5D,
        KC_CONTROL_LEFT | KC_CONTROL_RIGHT => 0x11,
        KC_SHIFT_LEFT | KC_SHIFT_RIGHT => 0x10,
        KC_ALT_LEFT | KC_ALT_RIGHT => 0x12,
        KC_META_LEFT => 0x5B,
        KC_META_RIGHT => 0x5C,
        _ => 0,
    }
}

// the number block without Num Lock: 1 .. 9, 0, the decimal key
static NUMPAD_OFF: [u8; 11] = [0x23, 0x28, 0x22, 0x25, 0x0C, 0x27, 0x24, 0x26, 0x21, 0x2D, 0x2E];

/// an Android KeyEvent as this library's event: `keycode` and `scan` its key and scan code, `meta`
/// its META_* state with AMETA_ALTGR, `shown` the character the key gives with Shift, Caps Lock,
/// Num Lock and AltGr as they are whatever Ctrl, Alt and Meta say, `base` the one without any
/// modifier (0 none; AKEY_DEAD for a dead key).  None: a key without a virtual key (it may still
/// write its character).
pub fn android_key_event(down: bool, repeat: bool, keycode: u32, scan: u32, meta: u32, shown: u32, base: u32) -> Option<Event> {
    let key = key_code_android(keycode);
    let place = key_code_evdev(scan);
    let number = matches!(key, KC_NUMPAD_DIVIDE..=KC_NUMPAD_DECIMAL | KC_NUMPAD_EQUAL | KC_NUMPAD_COMMA);
    let writes = !number && key != KC_SPACE && (matches!(key, KC_A..=KC_0 | KC_MINUS..=KC_SLASH) || (key == 0 && base != 0));
    let vk = if writes {
        match base {
            0x61..=0x7A => base - 32,
            0x41..=0x5A | 0x30..=0x39 => base,
            0x2B => 0xBB, // +
            0x2C => 0xBC, // ,
            0x2D => 0xBD, // -
            0x2E => 0xBE, // .
            _ => vk_of_place(if place != 0 { place } else { key }),
        }
    } else if meta & AMETA_NUM == 0 && matches!(key, KC_NUMPAD1..=KC_NUMPAD_DECIMAL) {
        NUMPAD_OFF[(key - KC_NUMPAD1) as usize] as u32
    } else {
        vk_of_place(key)
    };
    if vk == 0 {
        return None;
    }
    let mut mods = 0;
    for (bit, m) in [(AMETA_SHIFT, MOD_SHIFT), (AMETA_CTRL, MOD_CTRL), (AMETA_META, MOD_SUPER), (AMETA_CAPS, MOD_CAPS), (AMETA_NUM, MOD_NUM)] {
        if meta & bit != 0 {
            mods |= m;
        }
    }
    // the right Alt of a layout with a third level is AltGr alone, as on Linux
    let altgr = meta & (AMETA_ALTGR | AMETA_ALT_RIGHT) == AMETA_ALTGR | AMETA_ALT_RIGHT;
    if altgr {
        mods |= MOD_ALTGR;
    }
    if meta & AMETA_ALT_LEFT != 0 || (meta & AMETA_ALT != 0 && !altgr) {
        mods |= MOD_ALT;
    }
    let side = match key {
        KC_CONTROL_LEFT..=KC_META_LEFT => KL_LEFT,
        KC_CONTROL_RIGHT..=KC_META_RIGHT => KL_RIGHT,
        _ if number => KL_NUMPAD,
        _ => KL_STANDARD,
    };
    let c = shown & !AKEY_DEAD;
    let c = if c < 0x20 || c == 0x7F { 0 } else { c };
    Some(Event {
        typ: if down { E_KEY_DOWN } else { E_KEY_UP },
        mods,
        x: scan as i32,
        y: key_y(side, c, shown & AKEY_DEAD != 0),
        data: vk | if down && repeat { 1 << 31 } else { 0 },
        ..Default::default()
    })
}

// android_keys -- (AND2) a hardware keyboard on Android: the numbers of a KeyEvent -> the key event
// every platform gives (E_KEY_DOWN / E_KEY_UP: the virtual key, MOD_*, where the key sits, its
// character)
//
//   jfgui_key(..)                     the Java host's keys (android/GalleryKeys.java); also what a
//                                     soft keyboard sends as a key (Enter, Backspace, the arrows)
//   android_key_label(code)           key_label (keycode.rs): what the keyboard's layout prints on a
//                                     key, asked of the system once per key and layout
//   android_key_test(..)              the same step without a device, on every target (tests)
//
// The virtual key follows the rule of Linux (linux_xkb.rs): a key whose layout prints A to Z, a
// digit or + , - . without Shift is that key (Ctrl+Z on a German keyboard is the key marked Z), any
// other key with a character goes by its place, all others by their name.  Android's key codes are
// names of the US layout which the layouts move for some keys and not for others, so the character
// and the scan code decide where there is one.  The scan code is Linux's evdev code (Event::x); a
// key without one -- a soft keyboard's, `adb shell input keyevent` -- has no place (0), as in the
// browser.
//
// AltGr: Android calls it the right Alt.  It is AltGr where the layout gives it characters: on a
// layout with characters for the right Alt alone (German, French ...) always, on the one a keyboard
// has without a layout chosen (Generic.kcm, characters on both Alts) for the keys that have one
// (right Alt+E, then E: é).  Else -- the US layout -- it is Alt, as the left one always is.
// GalleryKeys decides it, it has the layout.
//
// What this gives no event for stays the system's (Back, the volume and media keys, the
// brightness), so a headset's button still reaches the music player.  A game pad's buttons are the
// app's, but give no event yet (its B would else be Back).

use crate::keycode::{EVDEV_VK, KP_NAV};
use crate::{KL_LEFT, KL_NUMPAD, KL_RIGHT, KL_STANDARD, MOD_ALT, MOD_ALTGR, MOD_CAPS, MOD_CTRL, MOD_NUM, MOD_SHIFT, MOD_SUPER};

// android.view.KeyEvent's KEYCODE_* used here by name
const SHIFT_LEFT: u32 = 59;
const SHIFT_RIGHT: u32 = 60;
const ALT_LEFT: u32 = 57;
const ALT_RIGHT: u32 = 58;
const CTRL_LEFT: u32 = 113;
const CTRL_RIGHT: u32 = 114;
const META_LEFT: u32 = 117;
const META_RIGHT: u32 = 118;
const NUMPAD_0: u32 = 144;
const NUMPAD_DOT: u32 = 158;

// KeyEvent.META_*_ON
const META_SHIFT: u32 = 0x1;
const META_ALT: u32 = 0x2;
const META_CTRL: u32 = 0x1000;
const META_META: u32 = 0x1_0000;
const META_CAPS: u32 = 0x10_0000;
const META_NUM: u32 = 0x20_0000;

/// KeyCharacterMap.COMBINING_ACCENT: the character is a dead key's accent
const ACCENT: u32 = 0x8000_0000;

/// a KeyEvent as the host hands it over
#[derive(Clone, Copy, Default)]
struct Key {
    down: bool,
    /// KeyEvent.getKeyCode, getScanCode, getMetaState
    code: u32,
    scan: u32,
    meta: u32,
    /// the layout's character with Shift, Caps Lock, Num Lock and AltGr as they are, whatever Ctrl,
    /// Alt and Meta say (| ACCENT for a dead key); 0 none
    ch: u32,
    /// its character without any modifier
    base: u32,
    /// the right Alt is held (or is this key) and is AltGr
    altgr: bool,
}

/// the key event of it
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Out {
    vk: u32,
    mods: u8,
    y: i32,
    /// it types `ch`
    types: bool,
}

/// the spacing character of an accent as the other platforms have it: Android names ^ ` ~ ° by
/// their modifier letters
fn spacing(c: u32) -> u32 {
    match c & !ACCENT {
        0x2C6 => 0x5E,
        0x2CB => 0x60,
        0x2DC => 0x7E,
        0x2DA => 0xB0,
        c => c,
    }
}

/// a character key's virtual key on the US layout, where Android's key codes have their names
const fn us_vk(code: u32) -> u32 {
    match code {
        7..=16 => 0x30 + code - 7,   // KEYCODE_0..9
        29..=54 => 0x41 + code - 29, // KEYCODE_A..Z
        55 => 0xBC,                  // COMMA
        56 => 0xBE,                  // PERIOD
        68 => 0xC0,                  // GRAVE
        69 => 0xBD,                  // MINUS
        70 => 0xBB,                  // EQUALS
        71 => 0xDB,                  // LEFT_BRACKET
        72 => 0xDD,                  // RIGHT_BRACKET
        73 => 0xDC,                  // BACKSLASH
        74 => 0xBA,                  // SEMICOLON
        75 => 0xDE,                  // APOSTROPHE
        76 => 0xBF,                  // SLASH
        _ => 0,
    }
}

/// the virtual key of a key that is no character key, by its name; 0 none
fn named_vk(code: u32, num: bool) -> u32 {
    match code {
        19 => 0x26,                      // DPAD_UP
        20 => 0x28,                      // DPAD_DOWN
        21 => 0x25,                      // DPAD_LEFT
        22 => 0x27,                      // DPAD_RIGHT
        23 | 66 | 160 => 0x0D,           // DPAD_CENTER (a remote's OK), ENTER, NUMPAD_ENTER
        28 => 0x0C,                      // CLEAR
        ALT_LEFT | ALT_RIGHT => 0x12,    // VK_MENU
        SHIFT_LEFT | SHIFT_RIGHT => 0x10,
        CTRL_LEFT | CTRL_RIGHT => 0x11,
        META_LEFT => 0x5B,               // VK_LWIN
        META_RIGHT => 0x5C,              // VK_RWIN
        61 => 0x09,                      // TAB
        62 => 0x20,                      // SPACE
        67 => 0x08,                      // DEL (Backspace)
        82 => 0x5D,                      // MENU (the context menu's key)
        92 => 0x21,                      // PAGE_UP
        93 => 0x22,                      // PAGE_DOWN
        111 => 0x1B,                     // ESCAPE
        112 => 0x2E,                     // FORWARD_DEL
        115 => 0x14,                     // CAPS_LOCK
        116 => 0x91,                     // SCROLL_LOCK
        120 => 0x2C,                     // SYSRQ (Print)
        121 => 0x13,                     // BREAK (Pause)
        122 => 0x24,                     // MOVE_HOME
        123 => 0x23,                     // MOVE_END
        124 => 0x2D,                     // INSERT
        131..=142 => 0x70 + code - 131,  // F1..F12
        326..=337 => 0x7C + code - 326,  // F13..F24 (names since API 36)
        143 => 0x90,                     // NUM_LOCK
        NUMPAD_0..=153 if num => 0x60 + code - NUMPAD_0,
        NUMPAD_DOT if num => 0x6E,
        NUMPAD_0..=153 | NUMPAD_DOT => KP_NAV[match code {
            NUMPAD_0 => 11,
            NUMPAD_DOT => 12,
            145..=147 => code - 145 + 8, // 1 2 3
            148..=150 => code - 148 + 4, // 4 5 6
            _ => code - 151,             // 7 8 9
        } as usize] as u32,
        154 => 0x6F,                     // NUMPAD_DIVIDE
        155 => 0x6A,                     // NUMPAD_MULTIPLY
        156 => 0x6D,                     // NUMPAD_SUBTRACT
        157 => 0x6B,                     // NUMPAD_ADD
        _ => 0,
    }
}

fn vk_of(k: &Key) -> u32 {
    let named = named_vk(k.code, k.meta & META_NUM != 0);
    if named != 0 {
        return named;
    }
    // NUMPAD_COMMA, NUMPAD_EQUALS and the brackets type their character, as on Linux
    if (NUMPAD_0..=163).contains(&k.code) {
        return 0;
    }
    let place = if k.scan < 256 { EVDEV_VK[k.scan as usize] as u32 } else { 0 };
    if k.code == 0 {
        return place; // a key without a name in this Android (F13 before API 36)
    }
    if k.base == 0 && us_vk(k.code) == 0 {
        return 0; // no character key: the system's (volume, media, Back ...)
    }
    match k.base {
        0x61..=0x7A => k.base - 32,
        0x41..=0x5A | 0x30..=0x39 => k.base,
        0x2B => 0xBB, // + , - . : VK_OEM_PLUS, COMMA, MINUS, PERIOD
        0x2C => 0xBC,
        0x2D => 0xBD,
        0x2E => 0xBE,
        _ if place != 0 => place,
        _ => us_vk(k.code),
    }
}

fn location(code: u32) -> u32 {
    match code {
        SHIFT_LEFT | ALT_LEFT | CTRL_LEFT | META_LEFT => KL_LEFT,
        SHIFT_RIGHT | ALT_RIGHT | CTRL_RIGHT | META_RIGHT => KL_RIGHT,
        NUMPAD_0..=163 => KL_NUMPAD,
        _ => KL_STANDARD,
    }
}

fn mods_of(k: &Key) -> u8 {
    let mut m = 0;
    for (meta, bit) in [(META_SHIFT, MOD_SHIFT), (META_CTRL, MOD_CTRL), (META_META, MOD_SUPER), (META_CAPS, MOD_CAPS), (META_NUM, MOD_NUM)] {
        if k.meta & meta != 0 {
            m |= bit;
        }
    }
    // KeyEvent.META_ALT_LEFT_ON, META_ALT_RIGHT_ON; an event may carry META_ALT_ON alone
    let (left, right) = (k.meta & 0x10 != 0, k.meta & 0x20 != 0);
    if left || (k.meta & META_ALT != 0 && !right) || (right && !k.altgr) {
        m |= MOD_ALT;
    }
    if right && k.altgr {
        m |= MOD_ALTGR;
    }
    // like Win32, a modifier's own key event already carries its new state
    if k.down {
        m |= match k.code {
            SHIFT_LEFT | SHIFT_RIGHT => MOD_SHIFT,
            CTRL_LEFT | CTRL_RIGHT => MOD_CTRL,
            META_LEFT | META_RIGHT => MOD_SUPER,
            ALT_RIGHT if k.altgr => MOD_ALTGR,
            ALT_LEFT | ALT_RIGHT => MOD_ALT,
            _ => 0,
        };
    }
    m
}

/// the key event of a KeyEvent; None: not ours, the system's default takes it
fn key(k: &Key) -> Option<Out> {
    let (vk, mods) = (vk_of(k), mods_of(k));
    let dead = k.ch & ACCENT != 0;
    let c = spacing(k.ch);
    let c = if c < 0x20 || c == 0x7F || c > 0x10_FFFF { 0 } else { c };
    let types = k.down && c != 0 && (mods & (MOD_CTRL | MOD_ALT | MOD_SUPER) == 0 || mods & MOD_ALTGR != 0);
    (vk != 0 || c != 0).then(|| Out { vk, mods, y: crate::key_y(location(k.code), c, dead), types })
}

/// (test aid, plattest --test input) what a KeyEvent of Android becomes: down, its key code, scan
/// code and META_* state, the layout's character now (bit 31: a dead key) and without modifiers,
/// whether the right Alt is AltGr -> the virtual key, MOD_*, Event::y (key_y) and whether it types
/// the character; None: the system's
pub fn android_key_test(down: bool, codes: [u32; 3], chars: [u32; 2], altgr: bool) -> Option<(u32, u8, i32, bool)> {
    key(&Key { down, code: codes[0], scan: codes[1], meta: codes[2], ch: chars[0], base: chars[1], altgr }).map(|o| (o.vk, o.mods, o.y, o.types))
}

/// (test aid) the key code of Android at the place of a usage (KC_*) on a US keyboard, as key_label
/// asks the system for it; 0: a key without a character
pub fn android_place_test(code: u32) -> u32 {
    place(code)
}

/// the key code of the character key at usage `code` on a US keyboard (KEYCODE_W for KC_W); 0 none
fn place(code: u32) -> u32 {
    let vk = EVDEV_VK[(crate::keycode::evdev_of(code) & 255) as usize] as u32;
    if vk == 0 { 0 } else { (7..=76).find(|&k| us_vk(k) == vk).unwrap_or(0) }
}

/// the host's key: phase 0 up, 1 down, 2 held (a repeat); the rest as in Key -> 0 not ours (the
/// system's default), 1 taken, 2 taken and it types its character: the host commits it (a dead key
/// is held back there, KeyCharacterMap composes it)
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "C" fn jfgui_key(phase: u32, code: u32, scan: u32, meta: u32, ch: u32, base: u32, altgr: u32) -> u32 {
    let k = Key { down: phase != 0, code, scan, meta, ch, base, altgr: altgr != 0 };
    let Some(o) = key(&k) else {
        return 0;
    };
    if o.vk != 0 {
        let typ = if k.down { crate::E_KEY_DOWN } else { crate::E_KEY_UP };
        let repeat = if phase == 2 { 1 << 31 } else { 0 };
        crate::web::jfgui_event(typ as u32, 0, o.mods as u32, 0, scan as i32, o.y, o.vk | repeat);
    }
    1 + o.types as u32
}

#[cfg(target_os = "android")]
const CALL_KEY_LABEL: u32 = 61;

/// (keycode.rs key_label) the character the layout of the keyboard typed on last (before that: the
/// first real one with letters) prints on the key at usage `code`; None without a keyboard, before Android 13 and
/// for keys without a character
#[cfg(target_os = "android")]
pub(crate) fn android_key_label(code: u32) -> Option<alloc::string::String> {
    let at = place(code);
    if at == 0 {
        return None;
    }
    let r = crate::web::android_host::call(CALL_KEY_LABEL, &at.to_le_bytes())?;
    crate::keycode::label_of(spacing(u32::from_le_bytes(r.try_into().ok()?)))
}

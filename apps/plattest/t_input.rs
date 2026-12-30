// t_input -- (G7a) where keys sit and the pointer lock without real input: the translation
// tables of the platforms' key codes to USB HID usages, the decoding of raw motion (Windows'
// RAWINPUT records, XInput 2 raw events, Wayland's fixed point), the shared state of the lock
// (events, motion that adds up, Esc), (AND2) what a KeyEvent of Android becomes and, on Linux, the Wayland and X11 paths with synthetic
// events (no compositor, no server)
//
//   plattest --test input

use alloc::format;
use alloc::vec::Vec;

use plat::*;

use crate::T;

pub fn t_input(t: &mut T) {
    tables(t);
    android(t);
    decoding(t);
    state(t);
    #[cfg(target_os = "linux")]
    linux(t);
}

// ------------------------------------------------------------------ the key tables

fn tables(t: &mut T) {
    let rows = key_code_rows_test();
    t.check(rows.len() >= 120, &format!("input: {} rows in the key table", rows.len()));
    let (mut bad, mut dup) = (Vec::new(), Vec::new());
    for (i, &(u, win, ev, mac, name)) in rows.iter().enumerate() {
        if win != 0 && key_code_set1(win) != u {
            bad.push(format!("set1 {win:#x}"));
        }
        if ev != 0 && key_code_evdev(ev) != u {
            bad.push(format!("evdev {ev}"));
        }
        if mac != 0xFF && key_code_mac(mac) != u {
            bad.push(format!("mac {mac:#x}"));
        }
        if key_code_from_name(name) != u || key_code_name(u) != name {
            bad.push(format!("name {name}"));
        }
        // each platform's code at most once (else a key would come out as two usages)
        for &(u2, win2, ev2, mac2, name2) in &rows[i + 1..] {
            if u2 == u || name2 == name || (win != 0 && win2 == win) || (ev != 0 && ev2 == ev) || (mac != 0xFF && mac2 == mac) {
                dup.push(format!("{name}/{name2}"));
            }
        }
        // this platform's scan code goes back to the usage
        let sc = key_scancode(u);
        if sc != 0 && key_code(sc) != u {
            bad.push(format!("scancode of {name}"));
        }
    }
    t.check(bad.is_empty(), &format!("input: every row's codes give its usage {bad:?}"));
    t.check(dup.is_empty(), &format!("input: no usage, name or platform code twice {dup:?}"));
    // the usages of the USB HID tables (keyboard page) and the places that matter for games
    let fixed = [(KC_A, 0x04), (KC_Z, 0x1D), (KC_1, 0x1E), (KC_0, 0x27), (KC_ENTER, 0x28), (KC_ESCAPE, 0x29), (KC_SPACE, 0x2C),
                 (KC_F1, 0x3A), (KC_F12, 0x45), (KC_RIGHT, 0x4F), (KC_UP, 0x52), (KC_NUMPAD0, 0x62), (KC_INTL_BACKSLASH, 0x64),
                 (KC_CONTROL_LEFT, 0xE0), (KC_SHIFT_LEFT, 0xE1), (KC_META_RIGHT, 0xE7)];
    t.check(fixed.iter().all(|&(k, v)| k == v), "input: KC_* are the HID usages");
    // Windows: set 1 with 0xE0.. for the extended keys, its two swapped ones, Alt+Print, Ctrl+Pause
    let win = [(0x11, KC_W), (0x1E, KC_A), (0x2A, KC_SHIFT_LEFT), (0x36, KC_SHIFT_RIGHT), (0x1D, KC_CONTROL_LEFT),
               (0xE01D, KC_CONTROL_RIGHT), (0xE038, KC_ALT_RIGHT), (0xE048, KC_UP), (0x48, KC_NUMPAD8), (0xE01C, KC_NUMPAD_ENTER),
               (0x1C, KC_ENTER), (0x45, KC_PAUSE), (0xE045, KC_NUM_LOCK), (0x54, KC_PRINT_SCREEN), (0xE037, KC_PRINT_SCREEN),
               (0xE046, KC_PAUSE), (0x56, KC_INTL_BACKSLASH), (0xE05B, KC_META_LEFT), (0x57, KC_F11), (0, 0), (0xE0FF, 0)];
    let w_bad: Vec<_> = win.iter().filter(|&&(sc, k)| key_code_set1(sc) != k).collect();
    t.check(w_bad.is_empty(), &format!("input: Windows scan codes {w_bad:x?}"));
    // Linux: evdev (the X keycode minus 8)
    let lx = [(17, KC_W), (30, KC_A), (1, KC_ESCAPE), (28, KC_ENTER), (96, KC_NUMPAD_ENTER), (97, KC_CONTROL_RIGHT),
              (100, KC_ALT_RIGHT), (103, KC_UP), (125, KC_META_LEFT), (127, KC_CONTEXT_MENU), (86, KC_INTL_BACKSLASH),
              (119, KC_PAUSE), (183, KC_F13), (0, 0), (255, 0)];
    let l_bad: Vec<_> = lx.iter().filter(|&&(c, k)| key_code_evdev(c) != k).collect();
    t.check(l_bad.is_empty(), &format!("input: evdev codes {l_bad:?}"));
    // macOS: kVK_* (kVK_ANSI_A is 0)
    let mac = [(0x00, KC_A), (0x0D, KC_W), (0x01, KC_S), (0x02, KC_D), (0x0C, KC_Q), (0x06, KC_Z), (0x32, KC_BACKQUOTE),
               (0x0A, KC_INTL_BACKSLASH), (0x24, KC_ENTER), (0x4C, KC_NUMPAD_ENTER), (0x35, KC_ESCAPE), (0x37, KC_META_LEFT),
               (0x36, KC_META_RIGHT), (0x3A, KC_ALT_LEFT), (0x3D, KC_ALT_RIGHT), (0x7E, KC_UP), (0x72, KC_INSERT), (0x7A, KC_F1),
               (0x3F, 0), (0xFF, 0), (0x1000, 0)];
    let m_bad: Vec<_> = mac.iter().filter(|&&(c, k)| key_code_mac(c) != k).collect();
    t.check(m_bad.is_empty(), &format!("input: macOS key codes {m_bad:x?}"));
    // the browser: KeyboardEvent.code names, Firefox's older ones
    let web = [("KeyW", KC_W), ("ShiftLeft", KC_SHIFT_LEFT), ("Space", KC_SPACE), ("ArrowUp", KC_UP), ("NumpadEnter", KC_NUMPAD_ENTER),
               ("IntlBackslash", KC_INTL_BACKSLASH), ("MetaLeft", KC_META_LEFT), ("OSLeft", KC_META_LEFT), ("OSRight", KC_META_RIGHT),
               ("VolumeUp", KC_VOLUME_UP), ("AudioVolumeUp", KC_VOLUME_UP), ("", 0), ("Fn", 0), ("keyw", 0)];
    let b_bad: Vec<_> = web.iter().filter(|&&(n, k)| key_code_from_name(n) != k).collect();
    t.check(b_bad.is_empty(), &format!("input: browser code names {b_bad:?}"));
    t.check(key_code_name(KC_W) == "KeyW" && key_code_name(0) == "" && key_code_name(0x32) == "" && key_code_name(0x1_0000) == "",
            "input: the browser's name of a usage; none for 0, 0x32 (no row) and beyond");
    t.check(key_label(0).is_none() && key_label(0x32).is_none(), "input: key_label of no key: none");
    // what this platform's events carry
    let w = key_scancode(KC_W);
    #[cfg(windows)]
    t.check(w == 0x11 && key_code(0xE048) == KC_UP, "input: Windows' Event::x is set 1");
    #[cfg(any(target_os = "linux", target_os = "android"))]
    t.check(w == 17 && key_code(103) == KC_UP, "input: Linux's Event::x is evdev");
    #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
    t.check(w == KC_W && key_code(KC_UP) == KC_UP && key_code(0x32) == 0, "input: Event::x is the usage itself");
    t.info(&format!("  (key_label: W {:?}, A {:?}, Esc {:?})\n", key_label(KC_W), key_label(KC_A), key_label(KC_ESCAPE)));
}

// ------------------------------------------------------------------ Android's keys (AND2)

/// a US keyboard on Android: (scan code = evdev, KEYCODE_* of Generic.kl, the character without
/// modifiers of Generic.kcm, the virtual key)
const ANDROID_US: &[(u32, u32, u32, u32)] = &[
    (1, 111, 0, 0x1B), (2, 8, 0x31, 0x31), (3, 9, 0x32, 0x32), (4, 10, 0x33, 0x33), (5, 11, 0x34, 0x34), (6, 12, 0x35, 0x35), (7, 13, 0x36, 0x36),
    (8, 14, 0x37, 0x37), (9, 15, 0x38, 0x38), (10, 16, 0x39, 0x39), (11, 7, 0x30, 0x30), (12, 69, 0x2D, 0xBD), (13, 70, 0x3D, 0xBB), (14, 67, 0, 8),
    (15, 61, 9, 9), (16, 45, 0x71, 0x51), (17, 51, 0x77, 0x57), (18, 33, 0x65, 0x45), (19, 46, 0x72, 0x52), (20, 48, 0x74, 0x54), (21, 53, 0x79, 0x59),
    (22, 49, 0x75, 0x55), (23, 37, 0x69, 0x49), (24, 43, 0x6F, 0x4F), (25, 44, 0x70, 0x50), (26, 71, 0x5B, 0xDB), (27, 72, 0x5D, 0xDD), (28, 66, 10, 13),
    (29, 113, 0, 0x11), (30, 29, 0x61, 0x41), (31, 47, 0x73, 0x53), (32, 32, 0x64, 0x44), (33, 34, 0x66, 0x46), (34, 35, 0x67, 0x47), (35, 36, 0x68, 0x48),
    (36, 38, 0x6A, 0x4A), (37, 39, 0x6B, 0x4B), (38, 40, 0x6C, 0x4C), (39, 74, 0x3B, 0xBA), (40, 75, 0x27, 0xDE), (41, 68, 0x60, 0xC0), (42, 59, 0, 0x10),
    (43, 73, 0x5C, 0xDC), (44, 54, 0x7A, 0x5A), (45, 52, 0x78, 0x58), (46, 31, 0x63, 0x43), (47, 50, 0x76, 0x56), (48, 30, 0x62, 0x42), (49, 42, 0x6E, 0x4E),
    (50, 41, 0x6D, 0x4D), (51, 55, 0x2C, 0xBC), (52, 56, 0x2E, 0xBE), (53, 76, 0x2F, 0xBF), (54, 60, 0, 0x10), (55, 155, 0x2A, 0x6A), (56, 57, 0, 0x12),
    (57, 62, 0x20, 0x20), (58, 115, 0, 0x14), (59, 131, 0, 0x70), (60, 132, 0, 0x71), (61, 133, 0, 0x72), (62, 134, 0, 0x73), (63, 135, 0, 0x74),
    (64, 136, 0, 0x75), (65, 137, 0, 0x76), (66, 138, 0, 0x77), (67, 139, 0, 0x78), (68, 140, 0, 0x79), (69, 143, 0, 0x90), (70, 116, 0, 0x91),
    (71, 151, 0, 0x24), (72, 152, 0, 0x26), (73, 153, 0, 0x21), (74, 156, 0x2D, 0x6D), (75, 148, 0, 0x25), (76, 149, 0, 0x0C), (77, 150, 0, 0x27),
    (78, 157, 0x2B, 0x6B), (79, 145, 0, 0x23), (80, 146, 0, 0x28), (81, 147, 0, 0x22), (82, 144, 0, 0x2D), (83, 158, 0, 0x2E), (87, 141, 0, 0x7A),
    (88, 142, 0, 0x7B), (96, 160, 10, 13), (97, 114, 0, 0x11), (98, 154, 0x2F, 0x6F), (99, 120, 0, 0x2C), (100, 58, 0, 0x12), (102, 122, 0, 0x24),
    (103, 19, 0, 0x26), (104, 92, 0, 0x21), (105, 21, 0, 0x25), (106, 22, 0, 0x27), (107, 123, 0, 0x23), (108, 20, 0, 0x28), (109, 93, 0, 0x22),
    (110, 124, 0, 0x2D), (111, 112, 0, 0x2E), (119, 121, 0, 0x13), (125, 117, 0, 0x5B), (126, 118, 0, 0x5C), (127, 82, 0, 0x5D),
    // F13 .. F15 have no name before Android 16: KEYCODE_UNKNOWN, then KEYCODE_F13
    (183, 0, 0, 0x7C), (184, 0, 0, 0x7D), (183, 326, 0, 0x7C), (194, 337, 0, 0x87),
];

fn android(t: &mut T) {
    const SHIFT: u32 = 0x41; // META_SHIFT_ON | META_SHIFT_LEFT_ON
    const CTRL: u32 = 0x3000;
    const ALT: u32 = 0x12; // the left Alt
    const ALT_GR: u32 = 0x22; // the right one
    const META: u32 = 0x3_0000;
    const CAPS: u32 = 0x10_0000;
    const NUM: u32 = 0x20_0000;
    const ACCENT: u32 = 0x8000_0000;
    // a key's press: what it becomes with (scan, code, meta, its character now and without modifiers, AltGr)
    let down = |scan: u32, code: u32, meta: u32, ch: u32, base: u32, altgr: bool| android_key_test(true, [code, scan, meta], [ch, base], altgr);
    let bad: Vec<_> = ANDROID_US.iter().filter(|&&(s, c, b, vk)| down(s, c, 0, b, b, false).map(|k| k.0) != Some(vk)).collect();
    t.check(bad.is_empty(), &format!("input: Android's keys of a US keyboard give their virtual keys {bad:?}"));
    // the same keys on Linux: the same virtual key, location and character
    #[cfg(target_os = "linux")]
    {
        xkb_use_fallback();
        xkb_set_mods(0, 0, 0, 0);
        let bad: Vec<_> = ANDROID_US.iter().filter(|&&(s, c, b, _)| s < 183 && s != 86 && xkb_key(s).0 != 0
            && down(s, c, 0, b, b, false).map(|k| (k.0, k.2)) != Some((xkb_key(s).0, xkb_key_y(s)))).map(|&(s, ..)| (s, xkb_key(s))).collect();
        t.check(bad.is_empty(), &format!("input: and Linux gives the same for them {bad:x?}"));
        // what a layout prints on its keys: letters as capitals, but ß as it is (its capital is SS)
        let mut map = alloc::string::String::from("xkb_keymap { xkb_keycodes \"t\" { <A12> = 20; <A26> = 34; ");
        (30..=53).for_each(|k| map.push_str(&format!("<A{k}> = {}; ", k + 8)));
        map.push_str("}; xkb_symbols \"t\" { key <A12> { [ ssharp, question ] }; key <A26> { [ udiaeresis, Udiaeresis ] }; ");
        (30..=53).for_each(|k| map.push_str(&format!("key <A{k}> {{ [ a, A ] }}; ")));
        map.push_str("}; };");
        let read = xkb_parse(map.as_bytes());
        let label = [key_label(KC_MINUS), key_label(KC_BRACKET_LEFT), key_label(KC_A)];
        xkb_use_fallback();
        t.check(read == 0 && label.iter().map(|l| l.as_deref()).eq([Some("ß"), Some("Ü"), Some("A")]), &format!("input: labels of a German keyboard {label:?}"));
    }
    // the same keys without a scan code (a soft keyboard's, `input keyevent`)
    let bad: Vec<_> = ANDROID_US.iter().filter(|&&(_, c, b, vk)| c != 0 && down(0, c, 0, b, b, false).map(|k| k.0) != Some(vk)).collect();
    t.check(bad.is_empty(), &format!("input: Android's keys without a scan code {bad:?}"));
    // the number block with Num Lock: digits that type
    let n = down(71, 151, NUM, 0x37, 0, false);
    t.check(n == Some((0x67, MOD_NUM, key_y(KL_NUMPAD, 0x37, false), true)), &format!("input: Android's keypad 7 with Num Lock {n:x?}"));
    t.check(down(83, 158, NUM, 0x2E, 0, false).is_some_and(|k| k.0 == 0x6E && k.3), "input: Android's keypad . with Num Lock");
    // a letter types, held too; let go it does not; with Ctrl, the left Alt or Meta it is a shortcut
    t.check(down(30, 29, 0, 0x61, 0x61, false) == Some((0x41, 0, key_y(KL_STANDARD, 0x61, false), true)), "input: Android's A types a");
    t.check(android_key_test(false, [29, 30, 0], [0x61, 0x61], false).is_some_and(|k| k.0 == 0x41 && !k.3), "input: Android's A let go types nothing");
    t.check(down(30, 29, SHIFT | CAPS, 0x61, 0x61, false).is_some_and(|k| k.1 == MOD_SHIFT | MOD_CAPS), "input: Android's Shift and Caps Lock");
    for (meta, m) in [(CTRL, MOD_CTRL), (ALT, MOD_ALT), (0x02, MOD_ALT), (META, MOD_SUPER), (CTRL | ALT, MOD_CTRL | MOD_ALT)] {
        let k = down(8, 14, meta, 0x37, 0x37, false);
        t.check(k == Some((0x37, m, key_y(KL_STANDARD, 0x37, false), false)), &format!("input: Android's 7 with META {meta:#x} is a shortcut {k:x?}"));
    }
    // AltGr: Q types @ on a German keyboard, whatever Android calls it; the right Alt of a layout
    // without characters on it is Alt
    let k = down(16, 45, ALT_GR, 0x40, 0x71, true);
    t.check(k == Some((0x51, MOD_ALTGR, key_y(KL_STANDARD, 0x40, false), true)), &format!("input: Android's AltGr+Q {k:x?}"));
    let k = down(33, 34, ALT_GR, 0x66, 0x66, false);
    t.check(k == Some((0x46, MOD_ALT, key_y(KL_STANDARD, 0x66, false), false)), &format!("input: Android's right Alt+F {k:x?}"));
    // a German keyboard: the keys are named after what is printed on them; those the layout has no
    // US name for go by their place, as on Linux
    let de = [(21, 54, 0x7A, 0x5A), (44, 53, 0x79, 0x59), (12, 76, 0xDF, 0xBD), (53, 69, 0x2D, 0xBD), (27, 72, 0x2B, 0xBB), (86, 81, 0x3C, 0xE2),
              (26, 71, 0xFC, 0xDB), (43, 73, 0x23, 0xDC), (41, 68, 0x2C6 | ACCENT, 0xC0), (13, 70, 0xB4 | ACCENT, 0xBB)];
    let bad: Vec<_> = de.iter().filter(|&&(s, c, b, vk)| down(s, c, 0, b, b, false).map(|k| k.0) != Some(vk)).collect();
    t.check(bad.is_empty(), &format!("input: Android's keys of a German keyboard {bad:x?}"));
    // a Russian one: no Latin letter, so its place
    t.check(down(16, 45, CTRL, 0x439, 0x439, false).is_some_and(|k| k.0 == 0x51), "input: Android's Ctrl+Q on a Russian keyboard");
    // dead keys: marked, with the spacing character the other platforms name
    for (c, want) in [(0x2C6, 0x5E), (0x2CB, 0x60), (0x2DC, 0x7E), (0x2DA, 0xB0), (0xB4, 0xB4), (0xA8, 0xA8)] {
        let k = down(41, 68, 0, c | ACCENT, c | ACCENT, false);
        t.check(k.is_some_and(|k| key_dead(k.2) && key_char(k.2) == want && k.3), &format!("input: Android's dead key {c:#x} {k:x?}"));
    }
    // a modifier's own press carries its new state and its side
    let side = [(42, 59, MOD_SHIFT, KL_LEFT), (54, 60, MOD_SHIFT, KL_RIGHT), (97, 114, MOD_CTRL, KL_RIGHT), (56, 57, MOD_ALT, KL_LEFT), (125, 117, MOD_SUPER, KL_LEFT)];
    let bad: Vec<_> = side.iter().filter(|&&(s, c, m, l)| down(s, c, 0, 0, 0, false).map(|k| (k.1, k.2)) != Some((m, key_y(l, 0, false)))).collect();
    t.check(bad.is_empty(), &format!("input: Android's modifiers {bad:?}"));
    t.check(down(100, 58, 0, 0, 0, true).is_some_and(|k| k.1 == MOD_ALTGR && key_location(k.2) == KL_RIGHT), "input: Android's AltGr itself");
    // what stays the system's: Back, the volume, the power key, a headset's button, play and pause, the brightness
    let bad: Vec<_> = [4, 24, 25, 26, 79, 85, 87, 126, 127, 164, 220, 221].into_iter().filter(|&c| down(114, c, 0, 0, 0, false).is_some()).collect();
    t.check(bad.is_empty(), &format!("input: Android's own keys stay the system's {bad:?}"));
    // a character without a virtual key still types (KEYCODE_AT of a soft keyboard, a keypad's comma)
    t.check(down(0, 77, 0, 0x40, 0x40, false).is_some_and(|k| k.0 == 0 && k.3), "input: Android's @ key types");
    t.check(down(121, 159, 0, 0x2C, 0x2C, false).is_some_and(|k| k.0 == 0 && k.3), "input: Android's keypad comma types");
    // the places key_label asks for
    let place = [(KC_W, 51), (KC_Z, 54), (KC_1, 8), (KC_0, 7), (KC_BACKQUOTE, 68), (KC_SLASH, 76), (KC_BACKSLASH, 73), (KC_INTL_BACKSLASH, 0),
                 (KC_F1, 0), (KC_NUMPAD7, 0), (KC_SPACE, 0), (0, 0)];
    let bad: Vec<_> = place.iter().filter(|&&(k, c)| android_place_test(k) != c).collect();
    t.check(bad.is_empty(), &format!("input: Android's key codes of the places {bad:?}"));
}

// ------------------------------------------------------------------ raw motion decoding

/// a RAWINPUT record of 64-bit Windows: header (dwType, dwSize, hDevice, wParam), RAWMOUSE
fn rawinput(typ: u32, flags: u16, x: i32, y: i32) -> Vec<u8> {
    let mut b = alloc::vec![0u8; 48];
    b[0..4].copy_from_slice(&typ.to_le_bytes());
    b[4..8].copy_from_slice(&48u32.to_le_bytes());
    b[8..16].copy_from_slice(&0x1234u64.to_le_bytes()); // hDevice
    b[24..26].copy_from_slice(&flags.to_le_bytes());
    b[28..30].copy_from_slice(&1u16.to_le_bytes()); // usButtonFlags: left down
    b[36..40].copy_from_slice(&x.to_le_bytes());
    b[40..44].copy_from_slice(&y.to_le_bytes());
    b
}

/// an XI_RawMotion: device, source, time, the mask words, then transformed and raw values (FP3232)
fn xi_raw(op: u8, dev: u16, src: u16, time: u32, mask: &[u32], acc: &[f64], raw: &[f64]) -> Vec<u8> {
    let mut b = alloc::vec![0u8; 32];
    b[0] = 35;
    b[1] = op;
    b[8..10].copy_from_slice(&17u16.to_le_bytes());
    b[10..12].copy_from_slice(&dev.to_le_bytes());
    b[12..16].copy_from_slice(&time.to_le_bytes());
    b[20..22].copy_from_slice(&src.to_le_bytes());
    b[22..24].copy_from_slice(&(mask.len() as u16).to_le_bytes());
    for m in mask {
        b.extend_from_slice(&m.to_le_bytes());
    }
    for v in acc.iter().chain(raw) {
        let int = libm_floor(*v);
        let frac = ((*v - int) * 4_294_967_296.0) as u64 as u32;
        b.extend_from_slice(&(int as i32).to_le_bytes());
        b.extend_from_slice(&frac.to_le_bytes());
    }
    let extra = ((b.len() - 32) / 4) as u32;
    b[4..8].copy_from_slice(&extra.to_le_bytes());
    b
}

fn libm_floor(v: f64) -> f64 {
    let i = v as i64 as f64;
    if i > v { i - 1.0 } else { i }
}

fn decoding(t: &mut T) {
    t.check(raw_mouse_decode(&rawinput(0, 0, -7, 12)) == Some((0, -7, 12)), "input: RAWMOUSE relative motion -7, 12");
    t.check(raw_mouse_decode(&rawinput(0, 1, 32768, 16384)) == Some((1, 32768, 16384)), "input: RAWMOUSE absolute (MOUSE_MOVE_ABSOLUTE)");
    t.check(raw_mouse_decode(&rawinput(1, 0, 5, 5)).is_none(), "input: RAWINPUT of a keyboard: none");
    t.check(raw_mouse_decode(&rawinput(0, 0, 5, 5)[..40]).is_none(), "input: a short RAWINPUT: none");
    let mut small = rawinput(0, 0, 5, 5);
    small[4..8].copy_from_slice(&40u32.to_le_bytes());
    t.check(raw_mouse_decode(&small).is_none(), "input: RAWINPUT whose dwSize is too small: none");
    let (dx, dy) = raw_abs_delta(Some([0, 0]), [32768, 16384], [1920, 1080]);
    t.check((dx - 960.0146).abs() < 0.01 && (dy - 270.0041).abs() < 0.01, &format!("input: absolute motion in pixels ({dx}, {dy})"));
    t.check(raw_abs_delta(None, [32768, 16384], [1920, 1080]) == (0.0, 0.0), "input: the first absolute position moves nothing");
    // XInput 2: raw values (after the transformed ones), valuators 0 and 1
    let e = xi_raw(131, 2, 9, 1000, &[0b11], &[20.0, -10.0], &[5.5, -2.25]);
    t.check(xi_raw_decode(&e) == Some((2, 9, 1000, 5.5, -2.25, 3)), &format!("input: XI_RawMotion x, y raw {:?}", xi_raw_decode(&e)));
    let e = xi_raw(131, 2, 9, 1001, &[0b1010], &[1.0, 2.0], &[-3.0, 7.0]);
    t.check(xi_raw_decode(&e) == Some((2, 9, 1001, 0.0, -3.0, 2)), "input: XI_RawMotion with valuators 1 and 3: y alone");
    let e = xi_raw(131, 2, 9, 1002, &[0, 1], &[4.0], &[8.0]);
    t.check(xi_raw_decode(&e) == Some((2, 9, 1002, 0.0, 0.0, 0)), "input: XI_RawMotion of valuator 32 only: neither x nor y");
    let mut e = xi_raw(131, 2, 9, 1003, &[0b11], &[1.0, 1.0], &[1.0, 1.0]);
    e.truncate(e.len() - 8);
    t.check(xi_raw_decode(&e).is_none() && xi_raw_decode(&e[..20]).is_none(), "input: a short XI_RawMotion: none");
    t.check(wl_fixed(3 * 256 + 128) == 3.5 && wl_fixed(-64) == -0.25, "input: Wayland's 24.8 fixed point");
}

// ------------------------------------------------------------------ the shared state

fn pop_typ(typ: u8) -> Option<Event> {
    let mut found = None;
    while let Some(e) = evq_pop() {
        if e.typ == typ && found.is_none() {
            found = Some(e);
        }
    }
    found
}

fn state(t: &mut T) {
    evq_clear();
    // no such window: refused, nothing changes
    t.check(win_pointer_lock(7, true) == PointerLock::Refused || cfg!(any(target_os = "android", target_os = "ios")),
            "input: the lock of a window that does not exist: refused");
    t.check(win_pointer_lock(7, false) != PointerLock::Locked, "input: letting a missing window's lock go");
    evq_clear();
    pointer_lock_test(0, PointerLock::Locked);
    let e = pop_typ(E_POINTER_LOCK);
    t.check(e.is_some_and(|e| e.win == 0 && e.data == 1), "input: locked -> E_POINTER_LOCK data 1");
    t.check(win_pointer_lock_state(0) == PointerLock::Locked && win_pointer_lock_state(1) == PointerLock::Off,
            "input: the state of the window that holds it, Off for another");
    raw_motion_test(0, 3.0, -2.0);
    raw_motion_test(0, 1.5, 0.5);
    raw_motion_test(1, 100.0, 100.0); // (another window)
    raw_motion_test(0, f64::NAN, 1.0);
    t.check(evq_count() == 1 && evq_pop().is_some_and(|e| e.typ == E_RAW_MOTION && e.win == 0),
            "input: one E_RAW_MOTION for the motion until it is taken");
    t.check(win_raw_motion_take(0) == (4.5, -1.5) && win_raw_motion_take(0) == (0.0, 0.0), "input: the motion adds up, taken once");
    t.check(win_raw_motion_take(1) == (0.0, 0.0), "input: nothing for a window without the lock");
    raw_motion_test(0, 1.0, 1.0);
    t.check(pop_typ(E_RAW_MOTION).is_some(), "input: after the take the next motion has an event of its own");
    // Esc: down and its repeat and up belong to the lock; other keys do not
    t.check(!pointer_lock_key_test(0x41, true), "input: another key is the app's");
    t.check(pointer_lock_key_test(0x1B, true), "input: Esc going down while locked is the lock's");
    t.check(pointer_lock_key_test(0x1B, true), "input: so is its auto-repeat");
    t.check(pointer_lock_key_test(0x1B, false) && !pointer_lock_key_test(0x1B, false), "input: its up too, once");
    // let go: the motion that waited goes, motion is dropped
    pointer_lock_test(0, PointerLock::Off);
    t.check(pop_typ(E_POINTER_LOCK).is_some_and(|e| e.data == 0), "input: let go -> E_POINTER_LOCK data 0");
    t.check(win_raw_motion_take(0) == (0.0, 0.0), "input: the motion that waited went with the lock");
    raw_motion_test(0, 1.0, 1.0);
    t.check(evq_count() == 0, "input: no motion without the lock");
    t.check(!pointer_lock_key_test(0x1B, true) && !pointer_lock_key_test(0x1B, false), "input: Esc without the lock is the app's");
    // another window asks: the first one's change comes first
    pointer_lock_test(0, PointerLock::Locked);
    evq_clear();
    pointer_lock_test(1, PointerLock::Pending);
    let (a, b) = (evq_pop(), evq_pop());
    t.check(a.is_some_and(|e| e.typ == E_POINTER_LOCK && e.win == 0 && e.data == 0) && b.is_some_and(|e| e.typ == E_POINTER_LOCK && e.win == 1),
            "input: another window takes it: window 0 hears first");
    t.check(win_pointer_lock_state(0) == PointerLock::Off && win_pointer_lock_state(1) == PointerLock::Pending, "input: window 1 waits");
    t.check(pointer_lock_key_test(0x1B, true) && pointer_lock_key_test(0x1B, false), "input: Esc while it waits is the lock's (it cancels)");
    pointer_lock_test(1, PointerLock::Off);
    evq_clear();
}

// ------------------------------------------------------------------ Linux: Wayland and X11 synthetic

#[cfg(target_os = "linux")]
fn linux(t: &mut T) {
    let u = |v: i32| v as u32 as u64;
    // ---- Wayland: zwp_locked_pointer_v1, zwp_relative_pointer_v1, Esc on wl_keyboard
    evq_clear();
    wl_test_lock(0);
    t.check(win_pointer_lock_state(0) == PointerLock::Pending, "input wl: lock_pointer sent: Pending");
    t.check(wl_test_event("zwp_relative_pointer_v1", "relative_motion", &[0, 0, u(9 * 256), 0, u(640), 0]), "input wl: relative_motion handled");
    t.check(win_raw_motion_take(0) == (0.0, 0.0), "input wl: no motion before the compositor says locked");
    evq_clear();
    wl_test_event("zwp_locked_pointer_v1", "locked", &[]);
    t.check(win_pointer_lock_state(0) == PointerLock::Locked && pop_typ(E_POINTER_LOCK).is_some_and(|e| e.data == 1), "input wl: locked -> Locked");
    wl_test_event("zwp_relative_pointer_v1", "relative_motion", &[0, 0, u(9 * 256), u(9 * 256), u(640), u(-256)]);
    wl_test_event("zwp_relative_pointer_v1", "relative_motion", &[0, 0, u(1), u(1), u(128), u(64)]);
    t.check(pop_typ(E_RAW_MOTION).is_some(), "input wl: E_RAW_MOTION");
    t.check(win_raw_motion_take(0) == (3.0, -0.75), "input wl: the unaccelerated motion adds up (2.5 + 0.5, -1 + 0.25)");
    evq_clear();
    wl_test_event("wl_keyboard", "key", &[1, 0, 1, 1]); // Esc (evdev 1) down
    wl_test_event("wl_keyboard", "key", &[2, 0, 1, 0]); // and up
    let mut keys = 0;
    let mut off = false;
    while let Some(e) = evq_pop() {
        keys += matches!(e.typ, E_KEY_DOWN | E_KEY_UP) as u32;
        off |= e.typ == E_POINTER_LOCK && e.data == 0;
    }
    t.check(off && keys == 0 && win_pointer_lock_state(0) == PointerLock::Off, "input wl: Esc lets it go and is no key");
    wl_test_event("wl_keyboard", "key", &[3, 0, 1, 1]);
    wl_test_event("wl_keyboard", "key", &[4, 0, 1, 0]);
    t.check(pop_typ(E_KEY_DOWN).is_some(), "input wl: Esc without the lock is a key");
    wl_test_lock(0);
    wl_test_event("zwp_locked_pointer_v1", "locked", &[]);
    evq_clear();
    wl_test_event("zwp_locked_pointer_v1", "unlocked", &[]);
    t.check(win_pointer_lock_state(0) == PointerLock::Off && pop_typ(E_POINTER_LOCK).is_some(), "input wl: unlocked (the compositor let go) -> Off");
    evq_clear();

    // ---- X11: XI_RawMotion, repeats, absolute devices, Esc on the core keyboard
    x11t::xi_setup(131, [500, 501, 502]);
    x11t::lock_setup(0, true, &[(12, [0, 65535], [0, 65535])]);
    evq_clear();
    x11t::event_bytes(&xi_raw(131, 2, 9, 2000, &[0b11], &[20.0, -10.0], &[5.5, -2.25]));
    x11t::event_bytes(&xi_raw(131, 9, 9, 2000, &[0b11], &[20.0, -10.0], &[5.5, -2.25])); // (the same of the slave)
    t.check(pop_typ(E_RAW_MOTION).is_some(), "input x11: XI_RawMotion -> E_RAW_MOTION");
    t.check(win_raw_motion_take(0) == (5.5, -2.25), "input x11: the raw values, a repeat once");
    // a fast mouse (over 1000 Hz): two events of one millisecond with the same values are both motion
    x11t::event_bytes(&xi_raw(131, 2, 9, 2000, &[0b11], &[1.0, 0.0], &[1.0, 0.0]));
    x11t::event_bytes(&xi_raw(131, 2, 9, 2000, &[0b11], &[1.0, 0.0], &[1.0, 0.0]));
    t.check(win_raw_motion_take(0) == (2.0, 0.0), "input x11: two equal events of one millisecond count twice");
    // an absolute device: the first position starts, the next moves (scaled to the screen; 1 px wide
    // without a server)
    x11t::event_bytes(&xi_raw(131, 2, 12, 2001, &[0b11], &[0.0, 0.0], &[0.0, 0.0]));
    x11t::event_bytes(&xi_raw(131, 2, 12, 2002, &[0b11], &[0.0, 0.0], &[32768.0, 65535.0]));
    let (dx, dy) = win_raw_motion_take(0);
    t.check((dx - 0.5).abs() < 0.001 && (dy - 1.0).abs() < 0.001, &format!("input x11: an absolute device's positions -> motion ({dx}, {dy})"));
    // a core keymap with Esc (keycode 9) as the X server would give it
    x11t::kb_set_keysyms(&[0xFF1B, 0, 0, 0, 0, 0, 0, 0], 9, 1, 8);
    x11t::kb_build(0);
    evq_clear();
    let mut p = [0u8; 32];
    p[0] = 2; // KeyPress
    p[1] = 9; // Esc (evdev 1 + 8)
    p[4] = 1;
    x11t::event(&p);
    p[0] = 3;
    p[4] = 2;
    x11t::event(&p);
    let mut keys = 0;
    let mut off = false;
    while let Some(e) = evq_pop() {
        keys += matches!(e.typ, E_KEY_DOWN | E_KEY_UP) as u32;
        off |= e.typ == E_POINTER_LOCK && e.data == 0;
    }
    t.check(off && keys == 0 && win_pointer_lock_state(0) == PointerLock::Off, "input x11: Esc lets it go and is no key");
    x11t::event_bytes(&xi_raw(131, 2, 9, 2003, &[0b11], &[1.0, 1.0], &[1.0, 1.0]));
    t.check(win_raw_motion_take(0) == (0.0, 0.0) && evq_count() == 0, "input x11: no motion after the release");
    x11t::lock_setup(0, false, &[]);
    x11t::xi_setup(0, [0; 3]);
    evq_clear();
}

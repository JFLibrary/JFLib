/* The keys of a keyboard (USB, Bluetooth, DeX, a tablet's cover; the on-screen keyboard's key events and
 * `input keyevent` too) for the library: every key goes down, repeats while it is held and comes up
 * (lib/plat/android_keys.rs), and a key that writes gives its text beside it.
 * - The characters are the layout's (KeyCharacterMap): with Shift, Caps Lock, Num Lock and the third
 *   level as they are.  The third level is the right Alt where the layout has one (AltGr: @ on a German
 *   Q); on a layout without one the right Alt is an Alt like the left.  Ctrl, Alt and Meta take the
 *   text away, not the key.
 * - Dead keys wait for the next key, as on Windows and Linux: ´ e writes é, ´ and the space bar or ´
 *   twice ´, a letter that has none (´ x) both.  A modifier keeps the dead key, a key without text or
 *   the loss of the focus drops it; a held dead key does not repeat.
 * - A key the library does not know stays the system's (media keys, brightness); Back and the volume
 *   keys never come here (GalleryActivity).
 * All of it on the UI thread. */
package org.jflib.gallery;

import android.os.Build;
import android.view.InputDevice;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import java.nio.charset.StandardCharsets;

final class GalleryKeys {
    // android_keys.rs: AMETA_ALTGR, AKEY_DEAD (KeyCharacterMap.COMBINING_ACCENT)
    private static final int META_ALTGR = 0x40000000, RIGHT_ALT = KeyEvent.META_ALT_ON | KeyEvent.META_ALT_RIGHT_ON;
    private static final int DEAD = KeyCharacterMap.COMBINING_ACCENT, CHARACTER = KeyCharacterMap.COMBINING_ACCENT_MASK;

    /** bridge.c: flags 1 down, 2 repeat; the text beside the key (UTF-8) or null -> the app has the key. */
    static native boolean nativeKey(int flags, int code, int scan, int meta, int shown, int base, byte[] text);

    // the dead key held back (Android's own accent character), 0 none
    private static int accent;
    // the hardware keyboard of the last key
    private static int device = -1;

    private GalleryKeys() {}

    /** the focus went: a dead key waits no more */
    static void reset() { accent = 0; }

    /** A key event of the view -> the app has it. */
    static boolean key(KeyEvent event) {
        int code = event.getKeyCode();
        boolean down = event.getAction() == KeyEvent.ACTION_DOWN, repeat = event.getRepeatCount() > 0;
        KeyCharacterMap map = event.getKeyCharacterMap();
        if (event.getScanCode() != 0 && event.getDeviceId() > 0) device = event.getDeviceId();
        int meta = meta(event);
        boolean third = (meta & KeyEvent.META_ALT_RIGHT_ON) != 0 && thirdLevel(map);
        int level = meta & (KeyEvent.META_SHIFT_ON | KeyEvent.META_CAPS_LOCK_ON | KeyEvent.META_NUM_LOCK_ON) | (third ? RIGHT_ALT : 0);
        int shown = map.get(code, level), base = map.get(code, 0);
        String text = null;
        if (down && !KeyEvent.isModifierKey(code)) {
            boolean writes = third || (meta & (KeyEvent.META_CTRL_ON | KeyEvent.META_ALT_ON | KeyEvent.META_META_ON)) == 0;
            text = text(writes ? shown : 0, repeat);
        }
        boolean has = nativeKey((down ? 1 : 0) | (repeat ? 2 : 0), code, event.getScanCode(), third ? meta | META_ALTGR : meta,
            spacing(shown), spacing(base), text == null ? null : text.getBytes(StandardCharsets.UTF_8));
        return has || writes(shown);
    }
    /** A key pressed and let go (the keyboard's edits outside its composition, "Done"). */
    static void press(int code) {
        key(new KeyEvent(KeyEvent.ACTION_DOWN, code));
        key(new KeyEvent(KeyEvent.ACTION_UP, code));
    }

    // the meta state after the event: a modifier's own key event carries its new state (as on Windows)
    private static int meta(KeyEvent event) {
        int meta = event.getMetaState(), own = 0;
        switch (event.getKeyCode()) {
            case KeyEvent.KEYCODE_SHIFT_LEFT: own = KeyEvent.META_SHIFT_LEFT_ON; break;
            case KeyEvent.KEYCODE_SHIFT_RIGHT: own = KeyEvent.META_SHIFT_RIGHT_ON; break;
            case KeyEvent.KEYCODE_ALT_LEFT: own = KeyEvent.META_ALT_LEFT_ON; break;
            case KeyEvent.KEYCODE_ALT_RIGHT: own = KeyEvent.META_ALT_RIGHT_ON; break;
            case KeyEvent.KEYCODE_CTRL_LEFT: own = KeyEvent.META_CTRL_LEFT_ON; break;
            case KeyEvent.KEYCODE_CTRL_RIGHT: own = KeyEvent.META_CTRL_RIGHT_ON; break;
            case KeyEvent.KEYCODE_META_LEFT: own = KeyEvent.META_META_LEFT_ON; break;
            case KeyEvent.KEYCODE_META_RIGHT: own = KeyEvent.META_META_RIGHT_ON; break;
            default: return KeyEvent.normalizeMetaState(meta);
        }
        int both = own == KeyEvent.META_SHIFT_LEFT_ON || own == KeyEvent.META_SHIFT_RIGHT_ON ? KeyEvent.META_SHIFT_MASK
            : (own & (KeyEvent.META_ALT_LEFT_ON | KeyEvent.META_ALT_RIGHT_ON)) != 0 ? KeyEvent.META_ALT_MASK
            : (own & (KeyEvent.META_CTRL_LEFT_ON | KeyEvent.META_CTRL_RIGHT_ON)) != 0 ? KeyEvent.META_CTRL_MASK : KeyEvent.META_META_MASK;
        int sides = meta & both & ~(KeyEvent.META_SHIFT_ON | KeyEvent.META_ALT_ON | KeyEvent.META_CTRL_ON | KeyEvent.META_META_ON);
        sides = event.getAction() == KeyEvent.ACTION_DOWN ? sides | own : sides & ~own;
        return KeyEvent.normalizeMetaState(meta & ~both | sides); // (the side's bit brings the common one)
    }
    // some key of the letters, digits and signs writes with the right Alt alone
    private static boolean thirdLevel(KeyCharacterMap map) {
        for (int code = KeyEvent.KEYCODE_0; code <= KeyEvent.KEYCODE_AT; code++)
            if (map.get(code, RIGHT_ALT) != 0) return true;
        return false;
    }
    private static boolean writes(int shown) { return (shown & CHARACTER) >= 0x20 && (shown & CHARACTER) != 0x7f; }

    // the text of a key that writes `shown`, with the dead key before it; null for none
    private static String text(int shown, boolean repeat) {
        int before = accent, c = shown & CHARACTER;
        if ((shown & DEAD) != 0) {
            if (repeat) return null;
            accent = before == c ? 0 : c; // (twice: its character once)
            return before != 0 ? string(spacing(before)) : null;
        }
        accent = 0;
        if (!writes(shown)) return null;
        if (before == 0) return string(c);
        if (c == ' ') return string(spacing(before));
        int composed = KeyCharacterMap.getDeadChar(before, c);
        return composed != 0 ? string(composed) : string(spacing(before)) + string(c);
    }
    private static String string(int c) { return new String(Character.toChars(c)); }
    // Android's circumflex and tilde are modifier letters; everywhere else the keys give ^ and ~
    private static int spacing(int c) {
        int dead = c & DEAD;
        switch (c & CHARACTER) {
            case 0x02c6: return dead | '^';
            case 0x02dc: return dead | '~';
            case 0x02cb: return dead | '`';
            case 0x02ca: return dead | 0xb4;
            default: return c;
        }
    }

    /** CALL_KEY_LABEL (keycode.rs key_label): the character without Shift the hardware keyboard writes
     * with the key that is `code` on a US keyboard, 0 without a keyboard or a character. */
    static int label(int code) {
        InputDevice keyboard = keyboard();
        if (keyboard == null) return 0;
        if (Build.VERSION.SDK_INT >= 33) {
            int here = keyboard.getKeyCodeForKeyLocation(code);
            if (here != KeyEvent.KEYCODE_UNKNOWN) code = here;
        }
        return spacing(keyboard.getKeyCharacterMap().get(code, 0)) & CHARACTER;
    }
    // the keyboard of the last key, else the first with letters that is no virtual one
    private static InputDevice keyboard() {
        InputDevice last = device > 0 ? InputDevice.getDevice(device) : null;
        if (last != null) return last;
        for (int id : InputDevice.getDeviceIds()) {
            InputDevice d = InputDevice.getDevice(id);
            if (d != null && !d.isVirtual() && d.getKeyboardType() == InputDevice.KEYBOARD_TYPE_ALPHABETIC) return d;
        }
        return null;
    }
}

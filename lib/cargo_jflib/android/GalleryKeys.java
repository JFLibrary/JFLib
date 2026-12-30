/* The keys of a hardware keyboard, and those a soft keyboard sends as keys (lib/plat/android_keys.rs):
 * down, held and up one by one, with the key's scan code and the character its layout gives it; the
 * Rust side makes the key event every platform has out of it and says whether the key types.  What
 * it types goes as text; a dead key (´ ^ ` ...) is held back until the next character, which
 * KeyCharacterMap composes with it.  A key without an event of its own (Back, volume, media) stays
 * the system's, but for a game pad's buttons.  call: what the layout prints on a key (plat::key_label). */
package org.jflib.gallery;

import android.content.Context;
import android.hardware.input.InputManager;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.util.SparseIntArray;
import android.view.InputDevice;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

final class GalleryKeys {
    static final int CALL_KEY_LABEL = 61; // lib/plat/android_keys.rs
    private static final int UP = 0, DOWN = 1, HELD = 2;
    // jfgui_key's answers: the system's default, taken, taken and it types its character
    private static final int NOT_OURS = 0, TYPES = 2;
    private static final int ALT = KeyEvent.META_ALT_ON | KeyEvent.META_ALT_LEFT_ON | KeyEvent.META_ALT_RIGHT_ON;
    private static final int LEFT_ALT = KeyEvent.META_ALT_ON | KeyEvent.META_ALT_LEFT_ON;
    private static final int RIGHT_ALT = KeyEvent.META_ALT_ON | KeyEvent.META_ALT_RIGHT_ON;

    interface Typed { void text(String text); }

    private static native int nativeKey(int phase, int code, int scan, int meta, int character, int base, boolean altGr);

    private final Typed typed;
    // the dead key held back (KeyCharacterMap's accent), 0: none (one view has the keyboard)
    private static int accent;

    GalleryKeys(Typed typed) { this.typed = typed; }

    /** A key went down or repeats; false: it is the system's. */
    boolean down(KeyEvent event) {
        int character = character(event), phase = event.getRepeatCount() > 0 ? HELD : DOWN;
        int answer = send(event, phase, character);
        typedOn(event.getDeviceId());
        boolean dead = (character & KeyCharacterMap.COMBINING_ACCENT) != 0;
        if (answer == TYPES) { if (!dead || phase == DOWN) type(character); } // (a held dead key does not repeat)
        else if (!modifier(event.getKeyCode())) accent = 0; // (Shift or Caps Lock for a capital keeps it)
        return answer != NOT_OURS;
    }
    /** A key went up, or the system took it away (another window has the keyboard now). */
    boolean up(KeyEvent event) { return send(event, UP, character(event)) != NOT_OURS; }
    /** The keyboard's focus went, or text came from the on-screen keyboard: no dead key waits any longer. */
    static void reset() { accent = 0; }
    private static boolean modifier(int code) {
        return KeyEvent.isModifierKey(code) || code == KeyEvent.KEYCODE_CAPS_LOCK || code == KeyEvent.KEYCODE_NUM_LOCK
            || code == KeyEvent.KEYCODE_SCROLL_LOCK;
    }

    private static int send(KeyEvent event, int phase, int character) {
        int code = event.getKeyCode(), meta = event.getMetaState();
        if (KeyEvent.isGamepadButton(code)) return 1; // (a pad's B is not Back; no events for pads yet)
        return nativeKey(phase, code, event.getScanCode(), meta, character, event.getUnicodeChar(0), altGr(event));
    }
    /* The character the key has with Shift, Caps Lock, Num Lock and AltGr as they are, whatever Ctrl,
     * the left Alt and Meta say (with COMBINING_ACCENT for a dead key); 0: none. */
    private static int character(KeyEvent event) {
        int meta = event.getMetaState() & ~(KeyEvent.META_CTRL_MASK | KeyEvent.META_META_MASK | ALT);
        return event.getUnicodeChar(altGr(event) ? meta | RIGHT_ALT : meta);
    }
    /* The right Alt is AltGr: on a layout with characters for it alone (German, French ...) always, on
     * one with characters on both Alts (a keyboard without a layout chosen) for a key that has one. */
    private static boolean altGr(KeyEvent event) {
        boolean itself = event.getKeyCode() == KeyEvent.KEYCODE_ALT_RIGHT;
        if (!itself && (event.getMetaState() & KeyEvent.META_ALT_RIGHT_ON) == 0) return false;
        int shift = event.getMetaState() & (KeyEvent.META_SHIFT_MASK | KeyEvent.META_CAPS_LOCK_ON);
        if (!itself && event.getUnicodeChar(shift | RIGHT_ALT) != 0) return true;
        KeyCharacterMap map = event.getKeyCharacterMap();
        for (int code = KeyEvent.KEYCODE_0; code <= KeyEvent.KEYCODE_SLASH; code++)
            if (map.get(code, RIGHT_ALT) != 0 && map.get(code, LEFT_ALT) == 0) return true;
        return false;
    }

    // ---- dead keys, as Windows and Linux have them

    private void type(int character) {
        int held = accent, c = character & KeyCharacterMap.COMBINING_ACCENT_MASK;
        accent = 0;
        if ((character & KeyCharacterMap.COMBINING_ACCENT) != 0) {
            if (held == 0) { accent = c; return; }
            // the same dead key twice: its character; another one: the first's, the second waits
            if (held != c) accent = c;
            typed.text(spacing(held));
        } else if (held == 0) {
            typed.text(text(c));
        } else if (c == ' ') {
            typed.text(spacing(held));
        } else {
            int composed = KeyCharacterMap.getDeadChar(held, c);
            typed.text(composed != 0 ? text(composed) : spacing(held) + text(c));
        }
    }
    private static String text(int c) { return new String(Character.toChars(c)); }
    // Android names ^ ` ~ ° by their modifier letters
    private static String spacing(int c) {
        return text(c == 0x2C6 ? '^' : c == 0x2CB ? '`' : c == 0x2DC ? '~' : c == 0x2DA ? 0xB0 : c);
    }

    // ---- what the layout prints on a key (an app may ask in every frame)

    private static final SparseIntArray labels = new SparseIntArray();
    private static boolean listening;
    // the keyboard whose layout the labels are: the one typed on last, before that the first one
    private static int keyboard = KeyCharacterMap.VIRTUAL_KEYBOARD;

    static void attach(Context context) {
        InputManager manager = (InputManager) context.getSystemService(Context.INPUT_SERVICE);
        if (listening || manager == null) return;
        listening = true; // (for the process: the application's service holds no activity)
        manager.registerInputDeviceListener(new InputManager.InputDeviceListener() {
            @Override public void onInputDeviceAdded(int id) { forget(); }
            @Override public void onInputDeviceRemoved(int id) { forget(); }
            @Override public void onInputDeviceChanged(int id) { forget(); } // (also another layout)
        }, new Handler(Looper.getMainLooper()));
    }
    private static void forget() { synchronized (labels) { labels.clear(); } }
    private static void typedOn(int id) {
        synchronized (labels) {
            if (id == keyboard || real(id) == null) return;
            keyboard = id;
            labels.clear();
        }
    }
    // the device when it is a keyboard with letters and no on-screen one
    private static InputDevice real(int id) {
        InputDevice device = InputDevice.getDevice(id);
        return device == null || device.isVirtual() || device.getKeyboardType() != InputDevice.KEYBOARD_TYPE_ALPHABETIC ? null : device;
    }
    // u32 the key code at that place of a US keyboard -> u32 the character of that key without Shift
    // (COMBINING_ACCENT: a dead key), 0 unknown
    static byte[] call(byte[] in) {
        int place = ByteBuffer.wrap(in).order(ByteOrder.LITTLE_ENDIAN).getInt();
        int label;
        synchronized (labels) {
            label = labels.get(place, -1);
            if (label == -1) labels.put(place, label = label(place));
        }
        return ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(label).array();
    }
    private static int label(int place) {
        if (Build.VERSION.SDK_INT < 33) return 0;
        InputDevice device = real(keyboard);
        int[] ids = InputDevice.getDeviceIds();
        for (int i = 0; device == null && i < ids.length; i++) device = real(ids[i]);
        int code = device == null ? KeyEvent.KEYCODE_UNKNOWN : device.getKeyCodeForKeyLocation(place);
        return code == KeyEvent.KEYCODE_UNKNOWN ? 0 : device.getKeyCharacterMap().get(code, 0);
    }
}

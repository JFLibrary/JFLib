/* Game pads (USB, Bluetooth) for the library (lib/plat/android_pad.rs maps them to the standard layout).
 * While the app watches (plat::pad_watch, CALL_PADS) every device with a joystick's axes and a pad's
 * buttons is one: InputManager says which are there, which come and go; its KeyEvents and joystick
 * MotionEvents go to it instead of the app's keys.  Without watching a pad's buttons do nothing and its
 * directional pad moves as arrow keys, as Android has it.
 * Android gives input to the window with the focus only: when that goes, nothing is held any more.
 * All of it on the UI thread. */
package org.jflib.gallery;

import android.content.Context;
import android.hardware.input.InputManager;
import android.util.SparseBooleanArray;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import java.nio.charset.StandardCharsets;

final class GalleryPads implements InputManager.InputDeviceListener {
    // web_system.rs CALL_PADS (60 is the GPU's output, GalleryActivity)
    static final int CALL_PADS = 80;
    // android_pad.rs: APAD_*
    private static final int[] AXES = {
        MotionEvent.AXIS_X, MotionEvent.AXIS_Y, MotionEvent.AXIS_Z, MotionEvent.AXIS_RZ, MotionEvent.AXIS_RX, MotionEvent.AXIS_RY,
        MotionEvent.AXIS_HAT_X, MotionEvent.AXIS_HAT_Y, MotionEvent.AXIS_LTRIGGER, MotionEvent.AXIS_RTRIGGER,
        MotionEvent.AXIS_BRAKE, MotionEvent.AXIS_GAS};
    private static final int CONNECTED = 1, STANDARD = 2;

    private static native void nativePad(int id, int vendor, int axes, int flags, byte[] name);
    private static native boolean nativePadKey(int id, int code, boolean down);
    private static native void nativePadAxes(int id, float[] values);
    private static native void nativePadsRest();
    // the events that wait go to the app
    private static native void nativePadInput();

    private final View view;
    private final Runnable frame, input = this::input;
    private final InputManager manager;
    private final SparseBooleanArray known = new SparseBooleanArray(); // the ids of the pads told of
    private final float[] values = new float[AXES.length];
    private boolean watching;

    // the view of the app now; what the app asked for lasts longer than a view
    private static GalleryPads current;
    private static boolean wanted;

    GalleryPads(View view, Runnable frame) {
        this.view = view;
        this.frame = frame;
        manager = (InputManager)view.getContext().getSystemService(Context.INPUT_SERVICE);
        if (current != null) current.watch(false);
        current = this;
        if (wanted) watch(true);
    }

    /** Asked by Rust (web_system.rs CALL_PADS): 1 watch, 0 stop. */
    static byte[] call(byte[] in) {
        if (in == null || in.length < 1 || current == null) return null;
        wanted = in[0] != 0;
        current.watch(wanted);
        return new byte[0];
    }
    private void watch(boolean on) {
        if (on == watching || manager == null) return;
        watching = on;
        if (on) {
            manager.registerInputDeviceListener(this, null);
            for (int id : manager.getInputDeviceIds()) tell(id);
            view.post(input); // (the app is in a pass of its own now)
        } else {
            manager.unregisterInputDeviceListener(this);
            for (int i = known.size(); i-- > 0; ) nativePad(known.keyAt(i), 0, 0, 0, null);
            known.clear();
        }
    }

    private static boolean has(InputDevice d, int source) { return (d.getSources() & source) == source; }
    /** Device id as it is now: a pad, or none (any more). */
    private void tell(int id) {
        InputDevice d = InputDevice.getDevice(id);
        boolean[] keys = d == null ? null : d.hasKeys(KeyEvent.KEYCODE_BUTTON_A, KeyEvent.KEYCODE_BUTTON_1);
        // (a fingerprint reader or a remote control may call itself a pad: it has no stick)
        if (d == null || d.isVirtual() || !has(d, InputDevice.SOURCE_JOYSTICK) || !(keys[0] || keys[1])) {
            gone(id);
            return;
        }
        int axes = 0;
        for (int i = 0; i < AXES.length; i++)
            if (d.getMotionRange(AXES[i], InputDevice.SOURCE_JOYSTICK) != null) axes |= 1 << i;
        String name = d.getName();
        known.put(id, true);
        nativePad(id, d.getVendorId(), axes, CONNECTED | (keys[0] ? STANDARD : 0), (name == null ? "" : name).getBytes(StandardCharsets.UTF_8));
    }
    private void gone(int id) {
        if (!known.get(id)) return;
        known.delete(id);
        nativePad(id, 0, 0, 0, null);
    }
    @Override public void onInputDeviceAdded(int id) { tell(id); input(); }
    @Override public void onInputDeviceChanged(int id) { tell(id); input(); }
    @Override public void onInputDeviceRemoved(int id) { gone(id); input(); }

    private void input() {
        nativePadInput();
        frame.run();
    }
    /** A key event of a pad that is watched: its button -> taken. */
    boolean key(KeyEvent e) {
        if (!watching || !known.get(e.getDeviceId())) return false;
        if (!nativePadKey(e.getDeviceId(), e.getKeyCode(), e.getAction() == KeyEvent.ACTION_DOWN)) return false;
        input();
        return true;
    }
    /** A pad's sticks, triggers and directional pad -> taken. */
    boolean motion(MotionEvent e) {
        if (!watching || !e.isFromSource(InputDevice.SOURCE_JOYSTICK) || !known.get(e.getDeviceId())) return false;
        if (e.getActionMasked() == MotionEvent.ACTION_MOVE) {
            // (every sample: a short press of the directional pad is an axis there and back)
            for (int h = 0, n = e.getHistorySize(); h <= n; h++) {
                for (int i = 0; i < AXES.length; i++)
                    values[i] = h < n ? e.getHistoricalAxisValue(AXES[i], h) : e.getAxisValue(AXES[i]);
                nativePadAxes(e.getDeviceId(), values);
            }
            input();
        }
        return true;
    }
    /** The app lost the focus: what was held is let go, its release goes to somebody else. */
    void rest() {
        if (!watching) return;
        nativePadsRest();
        input();
    }
}

// GalleryPointer: the mouse, the pen and the touchpad of one view as the library's pointer events
// (GalleryActivity.GalleryView hands their MotionEvents over; fingers go the way of lib/ui/touch.rs).
//
// Mouse and pen: every sample goes to lib/plat/android_pointer.rs as Android has it (tool, buttons
// held, pressure, tilt, orientation); which button went down or up is found out there.  The side
// buttons are BTN_X1 / X2; for the back one Android sends its own Back too.
//
// The touchpad moves a mouse.  Two fingers scroll it: Android 14 and later says so (its
// classification) and gives the pixels, which go on as a wheel that scrolls by pixels, with a fling
// after them, as macOS sends one; a pinch is Ctrl and the wheel, as on the other systems.  Before
// Android 14 the system plays a finger that drags: it stays one.
//
// The system may take a stylus that writes over a text field for its handwriting input (Android 14).
// The whole app is one such view, so a stroke on any canvas would end after a few pixels: off here.
package org.jflib.gallery;

import android.os.Build;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.PointerIcon;
import android.view.VelocityTracker;
import android.view.View;
import android.view.ViewConfiguration;
import android.widget.OverScroller;

import java.util.function.DoubleSupplier;

final class GalleryPointer {
    // android_pointer.rs: APTR_*, AWHEEL_*
    private static final int MOVE = 0, DOWN = 1, UP = 2, CANCEL = 3, LEAVE = 4;
    private static final int NOTCHES = 0, PIXELS = 1;
    // a tool that is neither pen nor finger
    private static final int MOUSE = MotionEvent.TOOL_TYPE_MOUSE;
    // the exit before a press or a scroll is none: the pointer leaves only when nothing follows it
    private static final int LEAVE_MS = 60;

    // px of the library's canvas; pressure 1.0 full, tilt and orientation in radians as Android's axes
    private static native void nativePointer(int phase, int tool, int buttons, int meta, int x, int y,
        float pressure, float tilt, float orientation, boolean last);
    private static native void nativeWheel(int unit, int meta, int x, int y, float dy, float dx);

    private final View view;
    private final DoubleSupplier scale; // library px per view px
    private final Runnable frame, leave = this::left, fling = this::flingStep;
    private boolean mouse, pad; // the press is the mouse's; two fingers on the touchpad
    private float padX, padY;        // where the pointer is meanwhile (the played finger moves)
    private int flingX, flingY, flingMeta;
    private long flingAt;
    private VelocityTracker speed;
    private final OverScroller scroller;

    // the view of the app now, for the pointer's shape
    private static GalleryPointer current;
    private static int shape;

    GalleryPointer(View view, DoubleSupplier scale, Runnable frame) {
        this.view = view;
        this.scale = scale;
        this.frame = frame;
        scroller = new OverScroller(view.getContext());
        current = this;
        if (Build.VERSION.SDK_INT >= 33) view.setAutoHandwritingEnabled(false);
        show();
    }

    // ---- what is whose

    private static boolean stylus(int tool) {
        return tool == MotionEvent.TOOL_TYPE_STYLUS || tool == MotionEvent.TOOL_TYPE_ERASER;
    }
    /** Pointer i of a touch event is the mouse or a pen, not a finger. */
    boolean has(MotionEvent e, int i) {
        int tool = e.getToolType(i);
        return stylus(tool) || tool == MOUSE || (mouse && e.isFromSource(InputDevice.SOURCE_MOUSE));
    }
    /** A gesture starts (ACTION_DOWN).  A touchpad's button or tap is a press of a mouse whose tool is
     * a finger; without a button it is the finger older systems play for a scroll. */
    void begins(MotionEvent e) {
        int tool = e.getToolType(0);
        mouse = !stylus(tool) && e.isFromSource(InputDevice.SOURCE_MOUSE)
            && (tool == MOUSE || tool == MotionEvent.TOOL_TYPE_UNKNOWN || e.getButtonState() != 0);
    }

    // ---- mouse and pen

    private int px(float v) { return (int)Math.round(v * scale.getAsDouble()); }

    /** Pointer i of the event, h: a sample of its history, -1 the last one; last: the batch ends. */
    private void sample(MotionEvent e, int i, int h, int phase, boolean last) {
        view.removeCallbacks(leave); // (it did not leave)
        int tool = stylus(e.getToolType(i)) ? e.getToolType(i) : MOUSE;
        boolean old = h >= 0;
        nativePointer(phase, tool, e.getButtonState(), e.getMetaState(),
            px(old ? e.getHistoricalX(i, h) : e.getX(i)), px(old ? e.getHistoricalY(i, h) : e.getY(i)),
            old ? e.getHistoricalPressure(i, h) : e.getPressure(i),
            old ? e.getHistoricalAxisValue(MotionEvent.AXIS_TILT, i, h) : e.getAxisValue(MotionEvent.AXIS_TILT, i),
            old ? e.getHistoricalOrientation(i, h) : e.getOrientation(i), last);
    }
    void down(MotionEvent e, int i) {
        stop();
        sample(e, i, -1, DOWN, true);
    }
    void move(MotionEvent e, int i, int h, boolean last) { sample(e, i, h, MOVE, last); }
    void up(MotionEvent e, int i) {
        sample(e, i, -1, UP, true);
        if (!stylus(e.getToolType(i))) mouse = false;
    }
    /** The system took it, or the app goes: nothing is held, no click. */
    void cancel() {
        stop();
        view.removeCallbacks(leave);
        mouse = pad = false;
        nativePointer(CANCEL, MOUSE, 0, 0, 0, 0, 0, 0, 0, true);
    }
    /** Without a button (or with only a side button): the mouse, a pen above the screen. */
    boolean hover(MotionEvent e) {
        boolean ours = stylus(e.getToolType(0)) || e.isFromSource(InputDevice.SOURCE_MOUSE);
        if (!ours) return false;
        if (e.getActionMasked() == MotionEvent.ACTION_HOVER_EXIT) {
            view.removeCallbacks(leave);
            view.postDelayed(leave, LEAVE_MS);
            return true;
        }
        // a finger on the touchpad ends its fling; the pointer that comes back after the scroll does not
        if (e.getActionMasked() == MotionEvent.ACTION_HOVER_MOVE
            && (e.getX() != padX || e.getY() != padY || e.getEventTime() - flingAt > 100)) stop();
        sample(e, 0, -1, MOVE, true);
        frame.run();
        return true;
    }
    private void left() {
        nativePointer(LEAVE, MOUSE, 0, 0, 0, 0, 0, 0, 0, true);
        frame.run();
    }

    /** ACTION_SCROLL and the buttons of a mouse (each has its own event beside the touch event). */
    boolean motion(MotionEvent e) {
        int action = e.getActionMasked();
        if (!e.isFromSource(InputDevice.SOURCE_CLASS_POINTER)) return false;
        if (action == MotionEvent.ACTION_BUTTON_PRESS || action == MotionEvent.ACTION_BUTTON_RELEASE) {
            if (stylus(e.getToolType(0))) return false; // (the barrel counts when the tip touches)
            sample(e, 0, -1, MOVE, true);
        } else if (action == MotionEvent.ACTION_SCROLL) {
            stop();
            sample(e, 0, -1, MOVE, false);
            nativeWheel(NOTCHES, e.getMetaState(), px(e.getX()), px(e.getY()),
                e.getAxisValue(MotionEvent.AXIS_VSCROLL), e.getAxisValue(MotionEvent.AXIS_HSCROLL));
        } else return false;
        frame.run();
        return true;
    }

    // ---- the touchpad's gestures (Android 14)

    /** Two fingers on a touchpad: a touch event of theirs is taken. */
    boolean gesture(MotionEvent e) {
        if (Build.VERSION.SDK_INT < 34) return false;
        int kind = e.getClassification(), action = e.getActionMasked();
        boolean swipe = kind == MotionEvent.CLASSIFICATION_TWO_FINGER_SWIPE, pinch = kind == MotionEvent.CLASSIFICATION_PINCH;
        if (action == MotionEvent.ACTION_DOWN) {
            pad = swipe || pinch || kind == 4; // (4: three and more, CLASSIFICATION_MULTI_FINGER_SWIPE, hidden)
            if (pad) {
                view.removeCallbacks(leave);
                stop();
                padX = e.getX();
                padY = e.getY();
                if (speed != null) speed.recycle();
                speed = swipe ? VelocityTracker.obtain() : null;
            }
        }
        if (!pad) return false;
        if (speed != null) speed.addMovement(e);
        int meta = e.getMetaState();
        if (action == MotionEvent.ACTION_MOVE) {
            float x = 0, y = 0;
            for (int h = 0, n = e.getHistorySize(); h <= n; h++) {
                if (swipe) {
                    x += axis(e, MotionEvent.AXIS_GESTURE_SCROLL_X_DISTANCE, h);
                    y += axis(e, MotionEvent.AXIS_GESTURE_SCROLL_Y_DISTANCE, h);
                } else if (pinch) {
                    float f = axis(e, MotionEvent.AXIS_GESTURE_PINCH_SCALE_FACTOR, h);
                    if (f > 0) y += (f - 1) * 5; // a notch per 0.2, as macOS (apple_mac.rs)
                }
            }
            double k = scale.getAsDouble();
            // (the distance is the content's way to scroll: down and right positive)
            if (swipe) nativeWheel(PIXELS, meta, px(padX), px(padY), (float)(-y * k), (float)(x * k));
            else if (pinch) nativeWheel(NOTCHES, meta | android.view.KeyEvent.META_CTRL_ON, px(padX), px(padY), y, 0);
        } else if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
            pad = false;
            if (speed != null) {
                ViewConfiguration c = ViewConfiguration.get(view.getContext());
                speed.computeCurrentVelocity(1000, c.getScaledMaximumFlingVelocity());
                float vx = speed.getXVelocity(), vy = speed.getYVelocity();
                speed.recycle();
                speed = null;
                if (action == MotionEvent.ACTION_UP && Math.hypot(vx, vy) >= c.getScaledMinimumFlingVelocity()) {
                    flingX = flingY = 0;
                    flingMeta = meta;
                    flingAt = e.getEventTime();
                    scroller.fling(0, 0, Math.round(vx), Math.round(vy), -1000000, 1000000, -1000000, 1000000);
                    view.postOnAnimation(fling);
                }
            }
        }
        return true;
    }
    private static float axis(MotionEvent e, int axis, int h) {
        return h < e.getHistorySize() ? e.getHistoricalAxisValue(axis, h) : e.getAxisValue(axis);
    }
    private void flingStep() {
        if (!scroller.computeScrollOffset()) return;
        int x = scroller.getCurrX(), y = scroller.getCurrY();
        double k = scale.getAsDouble();
        nativeWheel(PIXELS, flingMeta, px(padX), px(padY), (float)((y - flingY) * k), (float)((flingX - x) * k));
        flingX = x;
        flingY = y;
        frame.run();
        view.postOnAnimation(fling);
    }
    private void stop() {
        view.removeCallbacks(fling);
        scroller.forceFinished(true);
    }

    // ---- asked by Rust (web_system.rs CALL_POINTER)

    static byte[] call(byte[] in) {
        if (in == null || in.length < 1) return null;
        if (in[0] == 0 && in.length >= 5) {
            shape = (in[1] & 255) | (in[2] & 255) << 8;
            if (current != null) current.show();
            return new byte[0];
        }
        if (in[0] == 1) {
            int n = 0;
            for (int id : InputDevice.getDeviceIds()) {
                InputDevice d = InputDevice.getDevice(id);
                if (d != null && d.supportsSource(InputDevice.SOURCE_STYLUS)) n++;
            }
            return new byte[] {(byte)Math.min(n, 100)};
        }
        return null;
    }
    // CUR_ARROW .. CUR_NONE, then CUR_X0 .. (lib/plat/consts.rs)
    private static final int[] SHAPES = {
        PointerIcon.TYPE_ARROW, PointerIcon.TYPE_TEXT, PointerIcon.TYPE_HAND, PointerIcon.TYPE_CROSSHAIR, PointerIcon.TYPE_ALL_SCROLL,
        PointerIcon.TYPE_WAIT, PointerIcon.TYPE_VERTICAL_DOUBLE_ARROW, PointerIcon.TYPE_HORIZONTAL_DOUBLE_ARROW,
        PointerIcon.TYPE_TOP_LEFT_DIAGONAL_DOUBLE_ARROW, PointerIcon.TYPE_TOP_RIGHT_DIAGONAL_DOUBLE_ARROW, PointerIcon.TYPE_NULL};
    private static final int[] MORE = {
        PointerIcon.TYPE_NO_DROP, PointerIcon.TYPE_NO_DROP, PointerIcon.TYPE_GRAB, PointerIcon.TYPE_GRABBING, PointerIcon.TYPE_HELP,
        PointerIcon.TYPE_WAIT, PointerIcon.TYPE_ZOOM_IN, PointerIcon.TYPE_ZOOM_OUT, PointerIcon.TYPE_CELL, PointerIcon.TYPE_VERTICAL_TEXT,
        PointerIcon.TYPE_ALIAS, PointerIcon.TYPE_COPY, PointerIcon.TYPE_CONTEXT_MENU, PointerIcon.TYPE_ALL_SCROLL,
        PointerIcon.TYPE_HORIZONTAL_DOUBLE_ARROW, PointerIcon.TYPE_VERTICAL_DOUBLE_ARROW,
        PointerIcon.TYPE_VERTICAL_DOUBLE_ARROW, PointerIcon.TYPE_VERTICAL_DOUBLE_ARROW,
        PointerIcon.TYPE_HORIZONTAL_DOUBLE_ARROW, PointerIcon.TYPE_HORIZONTAL_DOUBLE_ARROW,
        PointerIcon.TYPE_TOP_RIGHT_DIAGONAL_DOUBLE_ARROW, PointerIcon.TYPE_TOP_LEFT_DIAGONAL_DOUBLE_ARROW,
        PointerIcon.TYPE_TOP_LEFT_DIAGONAL_DOUBLE_ARROW, PointerIcon.TYPE_TOP_RIGHT_DIAGONAL_DOUBLE_ARROW};
    private static final int MORE_FIRST = 64;
    static int icon(int shape) {
        if (shape >= 0 && shape < SHAPES.length) return SHAPES[shape];
        int k = shape - MORE_FIRST;
        return k >= 0 && k < MORE.length ? MORE[k] : PointerIcon.TYPE_ARROW;
    }
    private void show() {
        view.setPointerIcon(PointerIcon.getSystemIcon(view.getContext(), icon(shape)));
    }
}

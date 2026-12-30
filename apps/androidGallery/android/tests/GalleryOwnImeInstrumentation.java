/* The on-screen keyboard and a field the app draws itself (ui.richtext; ui.code_editor and a
 * canvas with ime_inline take the same way): with no text box published GalleryInputConnection
 * hands the keyboard's composition over as the field's preedit and its commits as typed text
 * (docs/ANDROID.md AN5, finding 1 of the A56).  The field is the last one of the page
 * "Texteingabe" (pg_text.rs); its text comes back through the accessibility tree, as TalkBack
 * reads it.  adb shell input text sends keys instead and hid that such fields got nothing.
 *   adb shell am instrument -w org.jflib.gallery/.GalleryOwnImeInstrumentation
 */
package org.jflib.gallery;

import android.app.Activity;
import android.app.Instrumentation;
import android.app.UiAutomation;
import android.content.Intent;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.View;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.inputmethod.EditorInfo;
import java.lang.reflect.Field;
import java.util.function.Supplier;

public final class GalleryOwnImeInstrumentation extends Instrumentation {
    private int checks;
    private UiAutomation ui;
    @Override public void onCreate(Bundle arguments) { super.onCreate(arguments); start(); }
    private static <T> T until(Supplier<T> probe, String what) {
        long end = SystemClock.uptimeMillis() + 8000;
        while (SystemClock.uptimeMillis() < end) {
            T v = probe.get();
            if (v != null && !Boolean.FALSE.equals(v)) return v;
            SystemClock.sleep(50);
        }
        throw new AssertionError("timed out: " + what);
    }
    private static String label(AccessibilityNodeInfo n) {
        CharSequence t = n.getText() != null ? n.getText() : n.getContentDescription();
        return t == null ? "" : t.toString();
    }
    private static AccessibilityNodeInfo find(AccessibilityNodeInfo root, java.util.function.Predicate<AccessibilityNodeInfo> match) {
        if (root == null) return null;
        if (match.test(root)) return root;
        for (int i = 0; i < root.getChildCount(); i++) {
            AccessibilityNodeInfo found = find(root.getChild(i), match);
            if (found != null) return found;
        }
        return null;
    }
    private static boolean editable(AccessibilityNodeInfo n) {
        return "android.widget.EditText".contentEquals(n.getClassName() == null ? "" : n.getClassName());
    }
    private static Object field(Object object, String name) throws Exception {
        Field f = object.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f.get(object);
    }
    // the field's text as the accessibility tree has it, once it is this
    private void expect(AccessibilityNodeInfo node, String text) {
        until(() -> node.refresh() && text.equals(label(node)), "the field has \"" + text + "\" (has \"" + label(node) + "\")");
        checks++;
    }
    private void main(Runnable step) {
        final Throwable[] failure = new Throwable[1];
        runOnMainSync(() -> { try { step.run(); } catch (Throwable e) { failure[0] = e; } });
        if (failure[0] != null) throw new AssertionError(failure[0]);
    }
    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            ui = getUiAutomation();
            Intent intent = new Intent(getTargetContext(), GalleryActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            intent.putExtra("jfgui_LANG", "de"); // debug builds: the texts these checks look for
            Activity activity = startActivitySync(intent);
            waitForIdleSync();
            View view = (View)field(activity, "gallery");
            // the page "Texteingabe" through its card on the start page
            AccessibilityNodeInfo card = until(() -> {
                AccessibilityNodeInfo root = ui.getRootInActiveWindow();
                AccessibilityNodeInfo c = find(root, n -> n.isClickable() && label(n).startsWith("Texteingabe"));
                if (c == null) {
                    AccessibilityNodeInfo s = find(root, AccessibilityNodeInfo::isScrollable);
                    if (s != null) s.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD);
                }
                return c;
            }, "the card Texteingabe");
            if (!card.performAction(AccessibilityNodeInfo.ACTION_CLICK)) throw new AssertionError("card click refused");
            // the rich text field: the multi-line field without text at the end of the page
            AccessibilityNodeInfo rich = until(() -> {
                AccessibilityNodeInfo root = ui.getRootInActiveWindow();
                AccessibilityNodeInfo f = find(root, n -> editable(n) && n.isMultiLine() && label(n).isEmpty());
                if (f == null) {
                    AccessibilityNodeInfo s = find(root, AccessibilityNodeInfo::isScrollable);
                    if (s != null) s.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD);
                }
                return f;
            }, "the rich text field");
            if (!rich.performAction(AccessibilityNodeInfo.ACTION_FOCUS)) throw new AssertionError("focus refused");
            until(() -> rich.refresh() && rich.isFocused(), "the field has the focus");
            checks++;
            final GalleryInputConnection[] input = new GalleryInputConnection[1];
            main(() -> input[0] = new GalleryInputConnection(view, view::postInvalidateOnAnimation));
            // a composition is the field's preedit, not its text: revisions replace each other
            main(() -> { input[0].setComposingText("h", 1); input[0].setComposingText("ha", 1); input[0].setComposingText("hallo", 1); });
            SystemClock.sleep(300);
            expect(rich, "");
            // its commit is typed once
            main(() -> input[0].commitText("Hallo ", 1));
            expect(rich, "Hallo ");
            main(() -> { input[0].setComposingText("We", 1); input[0].setComposingText("Welt", 1); });
            SystemClock.sleep(300);
            expect(rich, "Hallo ");
            main(() -> input[0].finishComposingText());
            expect(rich, "Hallo Welt");
            // deleting past the composition is the key
            main(() -> input[0].deleteSurroundingText(1, 0));
            expect(rich, "Hallo Wel");
            main(() -> input[0].deleteSurroundingTextInCodePoints(1, 0));
            expect(rich, "Hallo We");
            // a composition shortened by the keyboard, then committed with a line break: Enter
            main(() -> { input[0].setComposingText("lt", 1); input[0].setComposingText("l", 1); input[0].commitText("lt" + (char)10 + "Zwei", 1); });
            expect(rich, "Hallo Welt" + (char)10 + "Zwei");
            // Unicode beyond the BMP
            main(() -> input[0].commitText(" 🙂", 1));
            expect(rich, "Hallo Welt" + (char)10 + "Zwei 🙂");
            // a key of a hardware keyboard while the on-screen one composes: the word is typed first, then
            // the key's letter; a modifier alone leaves the composition
            main(() -> input[0] = (GalleryInputConnection)view.onCreateInputConnection(new EditorInfo()));
            main(() -> {
                input[0].setComposingText(" dre", 1); input[0].setComposingText(" drei", 1);
                view.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_SHIFT_LEFT));
                view.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_SHIFT_LEFT));
            });
            SystemClock.sleep(300);
            expect(rich, "Hallo Welt" + (char)10 + "Zwei 🙂");
            main(() -> {
                view.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_X));
                view.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_X));
            });
            expect(rich, "Hallo Welt" + (char)10 + "Zwei 🙂 dreix");
            // a stale session types nothing
            main(() -> { input[0].closeConnection(); input[0].commitText("obsolete", 1); });
            SystemClock.sleep(300);
            expect(rich, "Hallo Welt" + (char)10 + "Zwei 🙂 dreix");
            result.putInt("checks", checks);
            result.putString("stream", "PASS: a field the app draws itself takes the keyboard's compositions as preedit, commits, deletions and Enter (" + checks + " checks).\n");
            activity.finish();
            finish(Activity.RESULT_OK, result);
        } catch (Throwable error) {
            result.putString("stream", "FAIL: " + error + "\n");
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}

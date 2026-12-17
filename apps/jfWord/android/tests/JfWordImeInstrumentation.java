/* jfWord's page and the on-screen keyboard (docs/ANDROID.md AN5, finding 1 of the A56): the
 * edits of an input method go through a real GalleryInputConnection -- commitText, the composing
 * text of a keyboard with suggestions (setComposingText, finishComposingText, setComposingRegion),
 * deleteSurroundingText, the selection -- into ui.textbox_surface and jfWord's document, which
 * publishes its text again (nativeEditorState).  adb shell input text sends keys instead and hid
 * that the page took none of them.
 *   adb shell am instrument -w org.jfreund.jfWord/org.jflib.gallery.JfWordImeInstrumentation
 */
package org.jflib.gallery;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Intent;
import android.graphics.Bitmap;
import android.os.Bundle;
import android.view.View;
import java.lang.reflect.Field;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;

public final class JfWordImeInstrumentation extends Instrumentation {
    private int checks;
    private Bitmap frame;
    private int dpi;
    @Override public void onCreate(Bundle arguments) { super.onCreate(arguments); start(); }
    private static Object field(Object object, String name) throws Exception {
        Field field = object.getClass().getDeclaredField(name);
        field.setAccessible(true);
        return field.get(object);
    }
    private void frames(int n) { for (int i = 0; i < n; i++) GalleryActivity.nativeRender(frame, dpi, false); }
    private int editorId() {
        byte[] state = GalleryActivity.nativeEditorState();
        return state == null || state.length < 16 ? 0 : ByteBuffer.wrap(state).order(ByteOrder.LITTLE_ENDIAN).getInt();
    }
    // the text the page published and its caret (UTF-8 byte offset), after the frames that take an edit
    private void expect(String text, int caretChars) {
        frames(2);
        byte[] state = GalleryActivity.nativeEditorState();
        String actual = new String(state, 16, state.length - 16, StandardCharsets.UTF_8);
        if (!actual.equals(text)) throw new AssertionError("page has \"" + actual + "\", expected \"" + text + "\"");
        if (caretChars >= 0) {
            int caret = ByteBuffer.wrap(state).order(ByteOrder.LITTLE_ENDIAN).getInt(12);
            int want = text.substring(0, caretChars).getBytes(StandardCharsets.UTF_8).length;
            if (caret != want) throw new AssertionError("caret at byte " + caret + " of \"" + actual + "\", expected " + want);
        }
        checks++;
    }
    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            Intent intent = new Intent(getTargetContext(), GalleryActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            Activity activity = startActivitySync(intent);
            waitForIdleSync();
            final Throwable[] failure = new Throwable[1];
            runOnMainSync(() -> {
                try {
                    View view = (View)field(activity, "gallery");
                    frame = (Bitmap)field(view, "frame");
                    dpi = (Integer)field(view, "dpi");
                    GalleryActivity.nativeRender(frame, dpi, true);
                    // a new document (Ctrl+N, MOD_CTRL 2): its page has the keyboard focus
                    GalleryActivity.nativeEvent(5, 0, 2, 0, 0, 'N');
                    GalleryActivity.nativeEvent(6, 0, 2, 0, 0, 'N');
                    for (int i = 0; i < 40 && editorId() == 0; i++) frames(1);
                    if (editorId() == 0) throw new AssertionError("no page took the keyboard after Ctrl+N");
                    expect("", 0);
                    GalleryInputConnection input = new GalleryInputConnection(view, view::postInvalidateOnAnimation);
                    // a keyboard with suggestions: each revision replaces the last, nothing doubles
                    input.setComposingText("h", 1); expect("h", 1);
                    input.setComposingText("ha", 1); expect("ha", 2);
                    input.setComposingText("hallo", 1); expect("hallo", 5);
                    input.commitText("Hallo ", 1); expect("Hallo ", 6);
                    input.setComposingText("Wel", 1); expect("Hallo Wel", 9);
                    input.setComposingText("Welt", 1); expect("Hallo Welt", 10);
                    input.finishComposingText(); expect("Hallo Welt", 10);
                    // backspace through the input method, then the word again
                    input.deleteSurroundingText(1, 0); expect("Hallo Wel", 9);
                    input.commitText("t", 1); expect("Hallo Welt", 10);
                    // autocorrect: an earlier word composed again and replaced
                    input.setComposingRegion(0, 5); input.setComposingText("Hello", 1); expect("Hello Welt", 5);
                    input.finishComposingText(); expect("Hello Welt", 5);
                    // typing in the middle, a repeated letter where the caret is
                    input.commitText(",", 1); expect("Hello, Welt", 6);
                    input.setSelection(3, 3); input.commitText("l", 1); expect("Helllo, Welt", 4);
                    input.deleteSurroundingText(1, 0); expect("Hello, Welt", 3);
                    // a selection replaced, Unicode beyond the BMP
                    input.setSelection(7, 11); input.commitText("Erde 🙂", 1); expect("Hello, Erde 🙂", 14);
                    input.deleteSurroundingTextInCodePoints(1, 0); expect("Hello, Erde ", 12);
                    // the keyboard's Enter (a line break committed) is a new paragraph, and editing
                    // the second one keeps the break before it
                    final String br = String.valueOf((char)10); // (a line break)
                    input.commitText(br, 1); expect("Hello, Erde " + br, 13);
                    input.setComposingText("Zw", 1); expect("Hello, Erde " + br + "Zw", 15);
                    input.setComposingText("Zwei", 1); expect("Hello, Erde " + br + "Zwei", 17);
                    input.finishComposingText(); expect("Hello, Erde " + br + "Zwei", 17);
                    input.setSelection(5, 5); input.commitText("!", 1); expect("Hello!, Erde " + br + "Zwei", 6);
                    // a stale session never writes into the page
                    input.closeConnection();
                    input.commitText("obsolete", 1); expect("Hello!, Erde " + br + "Zwei", -1);
                    result.putInt("checks", checks);
                } catch (Throwable error) { failure[0] = error; }
            });
            if (failure[0] != null) throw new AssertionError(failure[0]);
            result.putString("stream", "PASS: jfWord's page takes the input method's commits, compositions, deletions and selection (" + checks + " checks).\n");
            activity.finish();
            finish(Activity.RESULT_OK, result);
        } catch (Throwable error) {
            result.putString("stream", "FAIL: " + error + "\n");
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}

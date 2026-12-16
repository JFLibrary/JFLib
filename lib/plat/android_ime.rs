// Android editor snapshots and edits. UTF-8 byte offsets cross JNI; Java owns UTF-16.
// This adapter shares the host's single UI thread and never invokes Android under a lock.
use alloc::vec::Vec;
use rt::sync::SpinLock;

struct Editor {
    id: u32, flags: u32, anchor: usize, caret: usize, text: Vec<u8>,
    /// counts the changes of `text` (publish with another text)
    changes: u64,
    /// the part of the text the last snapshot gave (start, end, the text's length then, its changes): a
    /// text longer than MIRROR goes to the IME as a window around the caret
    win: (usize, usize, usize, u64),
}
static EDITOR: SpinLock<Editor> = SpinLock::new(Editor {
    id: 0, flags: 0, anchor: 0, caret: 0, text: Vec::new(), changes: 0, win: (0, 0, 0, 0),
});
/// the most text a snapshot carries (bridge.c and the replacement take 256 KiB); a longer text:
/// WINDOW bytes around the caret, so the IME never works on a stale copy (a text past 256 KiB
/// gave no snapshot, and the next key replaced it by the IME's old copy)
const MIRROR: usize = 256 * 1024;
const WINDOW: usize = 192 * 1024;
static EDIT: SpinLock<Option<(u32, Vec<u8>, usize, usize)>> = SpinLock::new(None);
static SNAPSHOT: SpinLock<Vec<u8>> = SpinLock::new(Vec::new());

/// Publish the focused editor's actual text, flags and UTF-8 selection to Android's IME.
pub fn android_ime_publish(id: u32, text: &[u8], anchor: usize, caret: usize, flags: u32) {
    let mut state = EDITOR.lock();
    state.id = id;
    state.flags = flags;
    state.anchor = anchor;
    state.caret = caret;
    if state.text != text {
        state.text.clear();
        state.text.extend_from_slice(text);
        state.changes = state.changes.wrapping_add(1);
    }
}
/// Close the Android input session when library focus leaves an editor.
pub fn android_ime_clear() {
    android_ime_publish(0, &[], 0, 0, 0);
    *EDIT.lock() = None;
}
/// Consume one host edit for the focused widget, including the requested UTF-8 selection.
pub fn android_ime_take(id: u32) -> Option<(Vec<u8>, usize, usize)> {
    let edit = EDIT.lock().take()?;
    (edit.0 == id).then_some((edit.1, edit.2, edit.3))
}
/// Build a JNI snapshot: id, flags, anchor, caret (little-endian u32), then UTF-8 text.
#[unsafe(no_mangle)]
pub extern "C" fn jfgui_editor_snapshot() -> u32 {
    let mut editor = EDITOR.lock();
    let len = editor.text.len();
    let (ws, we) = if len <= MIRROR {
        (0, len)
    } else {
        // the window: WINDOW bytes centred on the caret, at character starts
        let t = &editor.text;
        let start = |mut i: usize| {
            while i > 0 && i < t.len() && t[i] & 0xC0 == 0x80 {
                i -= 1;
            }
            i
        };
        let from = editor.caret.min(len).saturating_sub(WINDOW / 2).min(len - WINDOW);
        (start(from), start(from + WINDOW))
    };
    editor.win = (ws, we, len, editor.changes);
    let clip = |i: usize| i.clamp(ws, we) - ws;
    let mut out = SNAPSHOT.lock();
    out.clear();
    for v in [editor.id, editor.flags, clip(editor.anchor) as u32, clip(editor.caret) as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&editor.text[ws..we]);
    out.len() as u32
}
/// Snapshot address, valid until the next snapshot call on this same host thread.
#[unsafe(no_mangle)]
pub extern "C" fn jfgui_editor_data() -> usize { SNAPSHOT.lock().as_ptr() as usize }
/// Queue a bounded, valid editor replacement from the shared JNI input buffer.
#[unsafe(no_mangle)]
pub extern "C" fn jfgui_editor_replace(id: u32, len: u32, anchor: u32, caret: u32) -> u32 {
    if id == 0 || EDITOR.lock().id != id || len > 262144 { return 0; }
    let Some(bytes) = super::input(len) else { return 0; };
    let Ok(text) = core::str::from_utf8(&bytes) else { return 0; };
    if !text.is_char_boundary(anchor as usize) || !text.is_char_boundary(caret as usize) { return 0; }
    // the IME's text replaces the window of the last snapshot (the whole text when it was all)
    let (bytes, anchor, caret) = {
        let editor = EDITOR.lock();
        let (ws, we, len, changes) = editor.win;
        if ws == 0 && we == len {
            (bytes, anchor as usize, caret as usize)
        } else {
            // the text changed since that snapshot: the window no longer fits it (the next
            // snapshot gives the IME the new one).  By its generation, not its length (a change of
            // the same length was overwritten by the IME's old window), and the window's ends at
            // character starts (else the text put together is no UTF-8, and the editor drops it all)
            let starts = |i: usize| i == editor.text.len() || editor.text.get(i).is_some_and(|&b| b & 0xC0 != 0x80);
            if editor.changes != changes || editor.text.len() != len || we > len || !starts(ws) || !starts(we) {
                return 0;
            }
            let mut full = Vec::with_capacity(len - (we - ws) + bytes.len());
            full.extend_from_slice(&editor.text[..ws]);
            full.extend_from_slice(&bytes);
            full.extend_from_slice(&editor.text[we..]);
            (full, anchor as usize + ws, caret as usize + ws)
        }
    };
    *EDIT.lock() = Some((id, bytes, anchor, caret));
    super::jfgui_event(crate::E_WAKE as u32, 0, 0, 0, 0, 0, 0)
}
/// A field the app draws itself (ui.richtext, ui.code_editor, a canvas with ime_inline) has the
/// keyboard and no text box is published: GalleryInputConnection hands the keyboard's composition
/// over as the preedit the field draws at its caret (text from the shared JNI input buffer, the
/// caret a byte offset in it; empty: none), as iOS does; the commit comes as text (jfgui_text).
#[unsafe(no_mangle)]
pub extern "C" fn jfgui_preedit(len: u32, caret: u32) -> u32 {
    if len > 16384 { return 0; }
    let Some(bytes) = super::input(len) else { return 0; };
    let Ok(text) = core::str::from_utf8(&bytes) else { return 0; };
    let Some(win) = super::windows::text_target() else { return 0; };
    crate::ime_preedit_set(win, text, caret as usize);
    super::jfgui_event(crate::E_WAKE as u32, 0, 0, 0, 0, 0, 0)
}

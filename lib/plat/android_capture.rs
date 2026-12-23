// android_capture -- (android_audio.rs) the microphone through AAudio (android/audio.c), after the runtime
// permission RECORD_AUDIO (android/GalleryAudio.java)
//
//   open(sink, name) -> Dev   asks GalleryAudio (CALL_MICROPHONE): granted opens the AAudio input at once,
//                             else Android asks the user (CaptureState::Asking) and kick, which Capture
//                             calls while it looks, opens it after the yes; a no is CaptureState::Denied.
//                             A manifest without RECORD_AUDIO is refused without a question
//   Lost                      a stream that did not open after the yes, or did not start or stop: closed, and
//                             kick opens another one, once a second while the app wants to record
//   recorded                  AAudio's data callback, on its thread: the frames into the Sink (the box the
//                             stream points to), converted when AAudio opened at another rate
//   voice                     the input preset VoiceCommunication (Android 9 and later): the device's echo
//                             canceller, noise suppression and gain control for calls
//   kick / close              START / STOP / CLOSE, as for an output stream; a stopped input no
//                             longer counts as recording: the system's sign for a microphone in
//                             use goes out.  One caller at a time (Turn): what the app wants now and what
//                             the stream does stay the same thing, whichever thread calls start() or pause()
//
// A disconnected microphone makes audio.c reopen the stream on the new default one, on a thread of its own: kick, which
// Capture calls for device() and device_changes(), takes over the count and the new device's id.
// Android hands an app in the background silence instead of the microphone.

use super::super::capture::{D_ASKING, D_DENIED, InCore, Sink};
use super::super::{D_LOST, D_STARTING};
use super::*;
use crate::sync::Mutex;

unsafe extern "C" {
    fn jfgui_host_audio_capture(sink: *mut c_void, recorded: RecordedFn, rate: i32, channels: i32, voice: i32, start: i32) -> usize;
}
type RecordedFn = extern "C" fn(*mut c_void, *const f32, i32, i32);

const CALL_MICROPHONE: u32 = 41;
// CALL_MICROPHONE's answers (GalleryAudio.java)
const ASKING: u32 = 1;
const GRANTED: u32 = 2;

const RETRY_US: u64 = 1_000_000;

/// a capture on AAudio
pub(crate) struct Dev {
    turn: Mutex<Turn>,
    sink: *mut Sink,
    core: Arc<InCore>,
}

/// the stream and what was asked of it; whoever holds the lock may change it
struct Turn {
    /// 0: none (before the user's yes, or it was given up)
    h: usize,
    running: bool,
    /// the last time one was to be opened
    tried_us: u64,
    /// device changes of the streams before this one
    changes: u32,
}

// SAFETY: as super::Dev -- the handle goes through audio.c, which locks; the box is touched by the callback
// alone from the open of the stream until its CLOSE, and one stream exists at a time.
unsafe impl Send for Dev {}
unsafe impl Sync for Dev {}

// (audio.c) what the microphone heard
extern "C" fn recorded(user: *mut c_void, data: *const f32, frames: i32, rate: i32) {
    if data.is_null() || frames <= 0 {
        return;
    }
    // SAFETY: user is the Sink box of a capture that is open (close waits for callbacks), AAudio hands over
    // `frames` frames of our format (f32 x channels) for this callback.
    unsafe {
        let sink = &mut *(user as *mut Sink);
        let n = frames as usize * sink.core.channels as usize;
        sink.push(core::slice::from_raw_parts(data, n), rate.max(0) as u32);
    }
}

// what Android says of the permission (ask: the user, when it is open)
fn permission(ask: bool) -> u32 {
    let r = crate::web::android_host::call(CALL_MICROPHONE, &(ask as u32).to_le_bytes());
    r.and_then(|r| Some(u32::from_le_bytes(r.get(..4)?.try_into().ok()?))).unwrap_or(0)
}

pub(crate) fn open(sink: Sink, _name: &str) -> Result<Dev, AudioError> {
    let core = sink.core.clone();
    let turn = Mutex::new(Turn { h: 0, running: false, tried_us: 0, changes: 0 });
    let d = Dev { turn, sink: Box::into_raw(Box::new(sink)), core };
    let r = match permission(true) {
        GRANTED => make(&d, &mut d.turn.lock()),
        ASKING => {
            d.core.dev.store(D_ASKING, Ordering::Release);
            Ok(())
        }
        _ => Err(AudioError::Denied),
    };
    match r {
        Ok(()) => Ok(d),
        Err(e) => {
            close(d);
            Err(e)
        }
    }
}

// the stream, after the yes (there is none): started when the app wants to record now, else the microphone stays shut
fn make(d: &Dev, t: &mut Turn) -> Result<(), AudioError> {
    let core = &d.core;
    let want = core.want();
    t.tried_us = crate::time_us();
    // SAFETY: the box stays valid until close; audio.c calls back only while the stream is open.
    let h = unsafe {
        jfgui_host_audio_capture(d.sink as *mut c_void, recorded, core.rate as i32, core.channels as i32, core.voice as i32, want as i32)
    };
    if h == 0 {
        core.dev.store(D_LOST, Ordering::Release);
        return Err(AudioError::Unavailable);
    }
    (t.h, t.running) = (h, want);
    name(core, h);
    core.dev.store(D_RUNNING, Ordering::Release);
    Ok(())
}

pub(crate) fn kick(d: &Dev) {
    let core = &d.core;
    let mut t = d.turn.lock();
    let due = match core.dev.load(Ordering::Acquire) {
        D_ASKING => true,
        D_LOST => t.h == 0 && core.want() && crate::time_us().saturating_sub(t.tried_us) >= RETRY_US,
        _ => false,
    };
    if due {
        match permission(false) {
            ASKING => return,
            GRANTED => {
                core.dev.store(D_STARTING, Ordering::Release);
                let _ = make(d, &mut t); // (none: D_LOST, the next look tries again)
            }
            _ => core.dev.store(D_DENIED, Ordering::Release),
        }
    }
    if t.h == 0 {
        return;
    }
    let want = core.want();
    if t.running != want {
        // SAFETY: our open handle (each call locks in audio.c).
        let r = unsafe { jfgui_host_audio_ctl(t.h, if want { OP_START } else { OP_PAUSE }) };
        if r < 0 {
            // one that does not start records nothing, one that does not stop would go on listening: neither stays
            t.changes = changes(&t) + 1;
            // SAFETY: our open handle; no callback runs after it.
            unsafe { jfgui_host_audio_ctl(t.h, OP_CLOSE) };
            (t.h, t.running, t.tried_us) = (0, false, 0);
            core.dev.store(D_LOST, Ordering::Release);
            return;
        }
        t.running = want;
    }
    let n = changes(&t);
    if core.changes.swap(n, Ordering::Relaxed) != n {
        name(core, t.h);
    }
}

// the device's name: AAudio has only its id
fn name(core: &InCore, h: usize) {
    // SAFETY: an open handle (the caller holds its Turn).
    core.set_device(&alloc::format!("{}", unsafe { jfgui_host_audio_info(h, INFO_DEVICE) }));
}

// how often another device was taken: by the stream (there is one), and by those before it
fn changes(t: &Turn) -> u32 {
    // SAFETY: our open handle.
    t.changes + unsafe { jfgui_host_audio_info(t.h, INFO_CHANGES) }.max(0) as u32
}

pub(crate) fn close(d: Dev) {
    // SAFETY: after CLOSE no callback runs any more: the box is ours again.
    unsafe {
        let h = d.turn.lock().h;
        if h != 0 {
            jfgui_host_audio_ctl(h, OP_CLOSE);
        }
        drop(Box::from_raw(d.sink));
    }
}

pub(crate) fn available() -> bool {
    true
}

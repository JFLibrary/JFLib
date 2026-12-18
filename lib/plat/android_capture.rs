// android_capture -- (android_audio.rs) the microphone through AAudio (android/audio.c), after the runtime
// permission RECORD_AUDIO (android/GalleryAudio.java)
//
//   open(sink, name) -> Dev   asks GalleryAudio (CALL_MICROPHONE): granted opens the AAudio input at once,
//                             else Android asks the user (CaptureState::Asking) and kick, which Capture
//                             calls while it looks, opens it after the yes; a no is CaptureState::Denied.
//                             A manifest without RECORD_AUDIO is refused without a question
//   recorded                  AAudio's data callback, on its thread: the frames into the Sink (the box the
//                             stream points to), converted when AAudio opened at another rate
//   voice                     the input preset VoiceCommunication (Android 9 and later): the device's echo
//                             canceller, noise suppression and gain control for calls
//   kick / close              START / STOP / CLOSE, as for an output stream; a stopped input no
//                             longer counts as recording: the system's sign for a microphone in
//                             use goes out
//
// A disconnected microphone makes audio.c reopen the stream on the new default one (device_changes()).
// Android hands an app in the background silence instead of the microphone.

use super::super::capture::{D_ASKING, D_DENIED, InCore, Sink};
use super::super::D_STARTING;
use super::*;

unsafe extern "C" {
    fn jfgui_host_audio_capture(sink: *mut c_void, recorded: RecordedFn, rate: i32, channels: i32, voice: i32) -> usize;
}
type RecordedFn = extern "C" fn(*mut c_void, *const f32, i32, i32);

const CALL_MICROPHONE: u32 = 41;
// CALL_MICROPHONE's answers (GalleryAudio.java)
const ASKING: u32 = 1;
const GRANTED: u32 = 2;

/// a capture on AAudio
pub(crate) struct Dev {
    /// the stream, 0 before the user's yes
    h: AtomicUsize,
    sink: *mut Sink,
    core: Arc<InCore>,
    running: AtomicBool,
}

// SAFETY: as super::Dev -- the handle goes through audio.c, which locks; the box is touched by the callback
// alone from the open of the stream until close.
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
    let d = Dev { h: AtomicUsize::new(0), sink: Box::into_raw(Box::new(sink)), core, running: AtomicBool::new(true) };
    let r = match permission(true) {
        GRANTED => make(&d),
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

// the stream, after the yes
fn make(d: &Dev) -> Result<(), AudioError> {
    let core = &d.core;
    // SAFETY: the box stays valid until close; audio.c calls back only while the stream is open.
    let h = unsafe { jfgui_host_audio_capture(d.sink as *mut c_void, recorded, core.rate as i32, core.channels as i32, core.voice as i32) };
    if h == 0 {
        return Err(AudioError::Unavailable);
    }
    d.h.store(h, Ordering::Release);
    // SAFETY: our open handle.
    core.set_device(&alloc::format!("{}", unsafe { jfgui_host_audio_info(h, INFO_DEVICE) }));
    core.dev.store(D_RUNNING, Ordering::Release);
    Ok(())
}

pub(crate) fn kick(d: &Dev) {
    let core = &d.core;
    if core.dev.load(Ordering::Acquire) == D_ASKING {
        match permission(false) {
            ASKING => return,
            // (one of the threads that look opens it)
            GRANTED if core.dev.compare_exchange(D_ASKING, D_STARTING, Ordering::AcqRel, Ordering::Acquire).is_ok() => {
                if make(d).is_err() {
                    core.dev.store(super::super::D_LOST, Ordering::Release);
                }
            }
            GRANTED => return,
            _ => core.dev.store(D_DENIED, Ordering::Release),
        }
    }
    let h = d.h.load(Ordering::Acquire);
    if h == 0 {
        return;
    }
    let want = core.want();
    // SAFETY: our open handle (each call locks in audio.c).
    unsafe {
        if d.running.swap(want, Ordering::AcqRel) != want {
            jfgui_host_audio_ctl(h, if want { OP_START } else { OP_PAUSE });
        }
        core.changes.store(jfgui_host_audio_info(h, INFO_CHANGES).max(0) as u32, Ordering::Relaxed);
    }
}

pub(crate) fn close(d: Dev) {
    // SAFETY: after CLOSE no callback runs any more: the box is ours again.
    unsafe {
        let h = d.h.load(Ordering::Acquire);
        if h != 0 {
            jfgui_host_audio_ctl(h, OP_CLOSE);
        }
        drop(Box::from_raw(d.sink));
    }
}

pub(crate) fn available() -> bool {
    true
}

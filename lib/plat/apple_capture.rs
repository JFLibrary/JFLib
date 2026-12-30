// apple_capture -- (apple_audio.rs) the microphone through Core Audio: the input side of the same units the
// output uses, one control thread per capture
//
//   open(sink, name) -> Dev    the thread looks at the permission, then opens the unit: AUHAL on the default input
//                              device (macOS), RemoteIO (iOS), with CaptureConfig::voice Apple's voice-processing
//                              unit (VoiceProcessingIO: echo cancellation, noise suppression, gain control).
//                              Element 1 gives f32 at the device's rate (the Sink converts); open waits for that
//                              first answer (no device: Unavailable)
//   the permission             AVCaptureDevice's authorization for sound (AVFoundation, loaded when an app first
//                              records: one that does not links nothing more).  Not decided yet: the system asks
//                              (CaptureState::Asking, looked at every 200 ms), no: Denied.  An app bundle without
//                              NSMicrophoneUsageDescription would be ended by the system for asking: refused here,
//                              with a line to stderr.  A program outside a bundle is the terminal's affair: the
//                              system asks for that one when the unit starts
//   input_cb                   on Core Audio's IO thread: AudioUnitRender into a buffer made beforehand, then the Sink
//   the thread                 as a stream's: kicks, a new default input device (macOS), a unit that stopped calling
//                              back; pause stops the unit, and the system's sign for the microphone goes out
//   iOS                        the app's audio session in the category PlayAndRecord while a capture is open
//                              (session::RECORDING: the open captures are counted and the category is set under
//                              one lock), Ambient again after the last one

use alloc::vec::Vec;
use core::ffi::CStr;
use core::sync::atomic::AtomicPtr;

use super::super::D_STARTING;
use super::super::capture::{D_ASKING, D_DENIED, InCore, Sink};
use super::*;
use crate::apple::objc::{Id, class, msg, nsstring, objc_autoreleasePoolPop, objc_autoreleasePoolPush, release};
pub(crate) use super::{Dev, close, kick};

const SUBTYPE_VOICE: u32 = fcc(b"vpio"); // kAudioUnitSubType_VoiceProcessingIO
const SCOPE_OUTPUT: u32 = 2;
const PROP_ENABLE_IO: u32 = 2003;
const PROP_INPUT_CALLBACK: u32 = 2005;
/// the most frames a callback brings
const FRAMES_MAX: usize = 8192;
/// the app may not use the microphone ('!mic', ours)
const REFUSED: i32 = fcc(b"!mic") as i32;
const ASK_MS: i32 = 200;

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioUnitRender(unit: *mut c_void, flags: *mut u32, stamp: *const c_void, bus: u32, frames: u32, data: *mut BufferList) -> i32;
}

unsafe extern "C" {
    fn dlopen(path: *const core::ffi::c_char, mode: i32) -> *mut c_void;
}

#[cfg(target_os = "macos")]
static INPUT: hal::Watched = hal::Watched::new(fcc(b"dIn ")); // kAudioHardwarePropertyDefaultInputDevice

/// the capture's side of the callback (its refcon); nobody else touches it while a unit exists
struct Hear {
    sink: Sink,
    ctl: Arc<Ctl>,
    au: *mut c_void,
    rate: u32,
    /// the unit's channels (at most the capture's)
    channels: usize,
    buf: Vec<f32>,
    wide: Vec<f32>,
}

extern "C" fn input_cb(refcon: *mut c_void, flags: *mut u32, stamp: *const c_void, _bus: u32, frames: u32, _data: *mut BufferList) -> i32 {
    // SAFETY: refcon is the capture's Hear box, alive while a unit points to it; only this callback uses it.
    let h = unsafe { &mut *(refcon as *mut Hear) };
    h.ctl.calls.fetch_add(1, Ordering::Relaxed);
    let n = frames as usize * h.channels;
    if n > h.buf.len() {
        return 0;
    }
    let mut list = BufferList { count: 1, buffers: [AudioBuffer { channels: h.channels as u32, size: 4 * n as u32, data: h.buf.as_mut_ptr() as *mut c_void }] };
    // SAFETY: our unit, from its own callback with that call's flags and time stamp; the list describes buf.
    let r = unsafe { AudioUnitRender(h.au, flags, stamp, 1, frames, &mut list) };
    if r != 0 {
        return r;
    }
    let want = h.sink.core.channels as usize;
    if h.channels == want {
        h.sink.push(&h.buf[..n], h.rate);
    } else {
        h.wide.clear();
        for f in h.buf[..n].chunks_exact(h.channels) {
            h.wide.extend((0..want).map(|c| f[c.min(h.channels - 1)]));
        }
        h.sink.push(&h.wide, h.rate);
    }
    0
}

// what the voice-processing unit plays (its output side runs along): nothing
extern "C" fn silence_cb(_refcon: *mut c_void, _flags: *mut u32, _stamp: *const c_void, _bus: u32, _frames: u32, data: *mut BufferList) -> i32 {
    if !data.is_null() {
        // SAFETY: the one interleaved buffer of the format set below, mDataByteSize bytes long.
        unsafe {
            let b = &mut (*data).buffers[0];
            if (*data).count > 0 && !b.data.is_null() {
                core::ptr::write_bytes(b.data as *mut u8, 0, b.size as usize);
            }
        }
    }
    0
}

/// the input unit for a capture (stopped)
fn open_unit(hear: *mut Hear, core: &InCore) -> Result<Unit, i32> {
    #[cfg(target_os = "macos")]
    let device = INPUT.device().ok_or(NO_DEVICE)?;
    #[cfg(not(target_os = "macos"))]
    let (name, rate) = {
        session::start(core.dev_ms).ok_or(NO_DEVICE)?; // (its name is the output's)
        (session::port_name(c"inputs"), session_rate().unwrap_or(core.rate as f64))
    };
    #[cfg(target_os = "macos")]
    let rate = hal::get::<f64>(device, hal::NOMINAL_RATE, hal::SCOPE_GLOBAL).filter(|r| *r > 0.0).unwrap_or(core.rate as f64);
    let au = new_unit(if core.voice { SUBTYPE_VOICE } else { SUBTYPE })?;
    let mut u = Unit { au, initialized: false, running: false };
    check(set_prop_of(au, PROP_ENABLE_IO, SCOPE_INPUT, 1, &1u32))?;
    if !core.voice {
        check(set_prop_of(au, PROP_ENABLE_IO, SCOPE_OUTPUT, 0, &0u32))?;
    }
    #[cfg(target_os = "macos")]
    check(set_prop_of(au, hal::UNIT_DEVICE, SCOPE_GLOBAL, u32::from(core.voice), &device))?;
    // the device's channels, as many as the capture wants; speech is one
    let mut dev = float_format(rate, 1);
    let mut size = core::mem::size_of::<Asbd>() as u32;
    // SAFETY: an AudioStreamBasicDescription of our unit, `size` bytes.
    let r = unsafe { AudioUnitGetProperty(au, PROP_STREAM_FORMAT, SCOPE_INPUT, 1, &mut dev as *mut Asbd as *mut c_void, &mut size) };
    let channels = if core.voice || r != 0 { 1 } else { dev.channels.clamp(1, core.channels as u32) };
    check(set_prop_of(au, PROP_STREAM_FORMAT, SCOPE_OUTPUT, 1, &float_format(rate, channels)))?;
    set_prop(au, PROP_MAX_FRAMES, SCOPE_GLOBAL, &(FRAMES_MAX as u32));
    let cb = RenderCallback { proc_: input_cb, refcon: hear as *mut c_void };
    check(set_prop(au, PROP_INPUT_CALLBACK, SCOPE_GLOBAL, &cb))?;
    if core.voice {
        check(set_prop(au, PROP_STREAM_FORMAT, SCOPE_INPUT, &float_format(rate, 1)))?;
        check(set_prop(au, PROP_RENDER_CALLBACK, SCOPE_INPUT, &RenderCallback { proc_: silence_cb, refcon: core::ptr::null_mut() }))?;
    }
    // SAFETY: no unit calls back yet (this one is not started, the one before it is gone): the box is ours.
    unsafe {
        let h = &mut *hear;
        (h.au, h.rate, h.channels) = (au, rate as u32, channels as usize);
        h.buf.clear();
        h.buf.resize(FRAMES_MAX * channels as usize, 0.0);
        h.wide.reserve(FRAMES_MAX * core.channels as usize);
    }
    #[cfg(target_os = "macos")]
    {
        let range = hal::get::<hal::Range>(device, hal::BUFFER_RANGE, hal::SCOPE_GLOBAL).unwrap_or(hal::Range { min: 0.0, max: 1e9 });
        let lo = range.min.max(16.0);
        let want = (rate * core.dev_ms as f64 / 1000.0).clamp(lo, range.max.max(lo)) as u32;
        set_prop(au, hal::BUFFER_FRAMES, SCOPE_GLOBAL, &want);
        const SCOPE_IN: u32 = fcc(b"inpt"); // kAudioObjectPropertyScopeInput
        let of = |p| hal::get::<u32>(device, p, SCOPE_IN).unwrap_or(0);
        let frames = hal::get::<u32>(device, hal::BUFFER_FRAMES, hal::SCOPE_GLOBAL).unwrap_or(want) + of(hal::LATENCY) + of(hal::SAFETY_OFFSET);
        core.dev_extra_us.store((frames as f64 * 1e6 / rate) as u32, Ordering::Relaxed);
        core.set_device(&hal::device_name(device));
    }
    #[cfg(not(target_os = "macos"))]
    {
        core.dev_extra_us.store(core.dev_ms * 1000, Ordering::Relaxed);
        core.set_device(&name);
    }
    // SAFETY: our unit, set up above.
    check(unsafe { AudioUnitInitialize(au) })?;
    u.initialized = true;
    Ok(u)
}

// ---------------------------------------------------------------- the session (iOS)

#[cfg(not(target_os = "macos"))]
#[link(name = "AVFAudio", kind = "framework")]
unsafe extern "C" {
    static AVAudioSessionCategoryPlayAndRecord: Id;
}

// the category for a capture: playing goes on, through the loudspeaker rather than the earpiece, mixed with
// other apps' sound
#[cfg(not(target_os = "macos"))]
fn recording_category(s: Id) {
    const MIX: usize = 0x1; // AVAudioSessionCategoryOptionMixWithOthers
    const BLUETOOTH: usize = 0x4; // AllowBluetooth (a headset's microphone)
    const SPEAKER: usize = 0x8; // DefaultToSpeaker
    let mut err: Id = crate::apple::objc::NIL;
    // SAFETY: the shared session and its documented setter.
    unsafe {
        let _: bool = msg!(s, c"setCategory:withOptions:error:", AVAudioSessionCategoryPlayAndRecord => Id, MIX | BLUETOOTH | SPEAKER => usize, &mut err => *mut Id; bool);
    }
}

#[cfg(not(target_os = "macos"))]
fn session_rate() -> Option<f64> {
    // SAFETY: the shared session and its documented getter.
    let r = unsafe {
        let s: Id = msg!(class(c"AVAudioSession"), c"sharedInstance"; Id);
        if s.is_null() { 0.0 } else { msg!(s, c"sampleRate"; f64) }
    };
    (r > 0.0).then_some(r)
}

// ---------------------------------------------------------------- the permission

#[derive(Clone, Copy, PartialEq)]
enum Access {
    Granted,
    Asking,
    Refused,
}

extern "C" fn answered(_block: *const c_void, _granted: i8) {}

// what the system says; ask: let it ask the user, when nothing is decided yet
fn access(ask: bool) -> Access {
    static BLOCK: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
    let framework: &CStr = c"/System/Library/Frameworks/AVFoundation.framework/AVFoundation";
    // SAFETY: loading a system framework; AVCaptureDevice's class methods with their documented signatures (the
    // media type is the string "soun", AVMediaTypeAudio); the block has no captures and lives for the process.
    unsafe {
        dlopen(framework.as_ptr(), 1);
        let dev = class(c"AVCaptureDevice");
        if dev.is_null() {
            return Access::Granted; // (the unit itself tells)
        }
        let pool = objc_autoreleasePoolPush();
        let soun = nsstring("soun");
        let r = match msg!(dev, c"authorizationStatusForMediaType:", soun => Id; isize) {
            3 => Access::Granted,
            0 if !ask => Access::Asking,
            0 => match usage_text() {
                Some(true) => {
                    let b = crate::apple::block::global(&BLOCK, answered as *const c_void);
                    let _: () = msg!(dev, c"requestAccessForMediaType:completionHandler:", soun => Id, b => *const c_void; ());
                    Access::Asking
                }
                Some(false) => {
                    crate::write_stderr(b"audio.input: the app's Info.plist lacks NSMicrophoneUsageDescription, so the system would end it for asking\n");
                    Access::Refused
                }
                None => Access::Granted,
            },
            _ => Access::Refused, // restricted, denied
        };
        release(soun);
        objc_autoreleasePoolPop(pool);
        r
    }
}

// whether the app's Info.plist says what the microphone is for (None: a program outside a bundle)
fn usage_text() -> Option<bool> {
    // SAFETY: NSBundle's main bundle and its documented getters, inside the caller's pool.
    unsafe {
        let b: Id = msg!(class(c"NSBundle"), c"mainBundle"; Id);
        if b.is_null() || msg!(b, c"bundleIdentifier"; Id).is_null() {
            return None;
        }
        let key = nsstring("NSMicrophoneUsageDescription");
        let text: Id = msg!(b, c"objectForInfoDictionaryKey:", key => Id; Id);
        release(key);
        Some(!text.is_null())
    }
}

// ---------------------------------------------------------------- the capture

pub(crate) fn open(sink: Sink, _name: &str) -> Result<Dev, AudioError> {
    start(move |c| run(sink, c)).map_err(|r| if r == REFUSED { AudioError::Denied } else { map_err(r) })
}

pub(crate) fn available() -> bool {
    #[cfg(target_os = "macos")]
    return INPUT.device().is_some();
    #[cfg(not(target_os = "macos"))]
    true
}

// the capture's thread
fn run(sink: Sink, ctl: Arc<Ctl>) {
    let core = sink.core.clone();
    let hear = Box::into_raw(Box::new(Hear { sink, ctl: ctl.clone(), au: core::ptr::null_mut(), rate: 0, channels: 1, buf: Vec::new(), wide: Vec::new() }));
    #[cfg(target_os = "macos")]
    INPUT.register(&ctl);
    #[cfg(not(target_os = "macos"))]
    {
        let mut r = session::RECORDING.lock();
        *r = (r.0 + 1, Some(recording_category));
    }
    let answer = |r: i32| {
        ctl.result.store(r, Ordering::Release);
        ctl.ready.post(1);
    };
    let mut may = access(true);
    if may == Access::Asking {
        core.dev.store(D_ASKING, Ordering::Release);
        answer(0);
        while may == Access::Asking && !ctl.closing.load(Ordering::Acquire) {
            ctl.sem.wait(ASK_MS);
            may = access(false);
        }
        match may {
            Access::Granted => {
                core.dev.store(D_STARTING, Ordering::Release);
                let unit = open_unit(hear, &core).ok();
                capture_loop(&ctl, &core, hear, unit);
            }
            _ => core.dev.store(D_DENIED, Ordering::Release),
        }
    } else if may == Access::Refused {
        answer(REFUSED);
    } else {
        match open_unit(hear, &core) {
            Ok(u) => {
                answer(0);
                capture_loop(&ctl, &core, hear, Some(u));
            }
            Err(r) => answer(if r == 0 || r == 1 { -1 } else { r }),
        }
    }
    #[cfg(target_os = "macos")]
    INPUT.unregister(&ctl);
    #[cfg(not(target_os = "macos"))]
    {
        let mut r = session::RECORDING.lock();
        r.0 -= 1;
        let last = r.0 == 0;
        if last {
            r.1 = None;
        }
        drop(r);
        if last {
            // (what plays goes on in Ambient; a capture that opened meanwhile has its category again)
            session::start(core.dev_ms);
        }
    }
    // SAFETY: every unit is gone (capture_loop drops its own): no callback uses the box any more.
    drop(unsafe { Box::from_raw(hear) });
}

fn capture_loop(ctl: &Ctl, core: &InCore, hear: *mut Hear, mut unit: Option<Unit>) {
    #[cfg(target_os = "macos")]
    let mut seen = INPUT.epoch();
    let (mut calls, mut quiet_since) = (0u64, 0u64);
    // (a unit after the first one that ran is another device's)
    let (mut had, mut another) = (unit.is_some(), false);
    while !ctl.closing.load(Ordering::Acquire) {
        #[cfg(target_os = "macos")]
        if core::mem::replace(&mut seen, INPUT.epoch()) != seen {
            unit = None; // a new default device
        }
        if core.test_change.swap(false, Ordering::AcqRel) {
            unit = None;
        }
        let Some(u) = unit.as_mut() else {
            match open_unit(hear, core) {
                Ok(u) => {
                    unit = Some(u);
                    another = core::mem::replace(&mut had, true);
                }
                Err(_) => {
                    core.dev.store(D_LOST, Ordering::Release);
                    ctl.sem.wait(1000);
                }
            }
            continue;
        };
        let now = crate::time_us();
        let mut failed = false;
        if core.want() && !u.running {
            failed = u.start() != 0;
            (calls, quiet_since) = (ctl.calls.load(Ordering::Relaxed), now);
        } else if !core.want() {
            u.stop();
        } else {
            // a unit that stopped calling back (iOS: an interruption by a call): opened again
            let c = ctl.calls.load(Ordering::Relaxed);
            if c != calls {
                (calls, quiet_since) = (c, now);
            }
            failed = now.saturating_sub(quiet_since) > QUIET_US;
        }
        if failed {
            unit = None;
            core.dev.store(D_LOST, Ordering::Release);
            ctl.sem.wait(100); // (a unit that opens but does not start would spin)
            continue;
        }
        // (it records, or stands still because the app wants it to)
        core.changes.fetch_add(core::mem::take(&mut another) as u32, Ordering::Relaxed);
        core.dev.store(D_RUNNING, Ordering::Release);
        ctl.sem.wait(if u.running { 500 } else { 1000 });
    }
}

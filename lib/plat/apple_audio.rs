// apple_audio -- (audio.rs) Core Audio's output unit: macOS an AUHAL on the default output device, iOS RemoteIO; one
// control thread per stream, the frames pulled by the unit's render callback
//
//   open(feed, name) -> Dev    the thread opens the unit (macOS: kAudioUnitSubType_HALOutput set to the device of
//                              kAudioHardwarePropertyDefaultOutputDevice; iOS: RemoteIO, the app's audio session in the
//                              category Ambient and active); the input scope of bus 0 takes f32 interleaved at the
//                              stream's rate and channels (the unit converts to the device's), the render callback;
//                              macOS asks the device for an IO buffer of Core::dev_ms (iOS: the session's preferred IO
//                              buffer duration); open waits for that first answer (no device: Unavailable)
//   render_cb (callback)       on Core Audio's IO thread: renders from the Feed; after the end a device buffer's worth
//                              of silence, then Core::ended and a kick: the thread stops the unit (State::Ended; start()
//                              starts it again)
//   the thread                 waits for kicks, the end, a new default device; start: AudioOutputUnitStart, pause: Stop,
//                              stop(): Stop + Reset (the device's buffer dropped), then the ring dropped while no
//                              callback runs; a running unit that has not called back for 1.5 s is started again (iOS:
//                              after an interruption, with the session again)
//   default device (macOS)     one listener for the process on kAudioHardwarePropertyDefaultOutputDevice: every open
//                              stream reopens its unit on the new device (device_changes(), device() its name); no
//                              device at all: State::Lost, tried again every second
//   input                      the microphone (apple_capture.rs)
//   system_sound(kind)         macOS: the alert sound the user chose, at the volume for alerts, for every kind (macOS
//                              has no other event sounds); false when that volume is 0.  iOS offers apps none: a
//                              generated tone, as in the browser, silent with the silent switch
//   dialog_sounds()            false: the message dialogs of both systems open without a sound
//
// Why the output unit and not an AudioQueue: it pulls on Core Audio's own real-time thread, as AAudio's data callback
// does on Android (the Feed renders there, as in android_audio.rs), a device buffer at a time, without the queue's
// buffers and their latency; the same unit and code run on both systems (AUHAL / RemoteIO).  AudioToolbox and
// CoreAudio are C APIs, linked as this backend's other frameworks are; iOS's session is AVFAudio's AVAudioSession
// through the Objective-C runtime (apple_objc.rs).

use alloc::boxed::Box;
use alloc::sync::Arc;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};

use super::{AudioError, Core, D_LOST, D_RUNNING, Feed, W_PLAY};
use crate::{Sem, Thread, thread_spawn};

#[path = "apple_capture.rs"]
pub(crate) mod input;

/// a four-character code as Core Audio writes it ('auou')
const fn fcc(s: &[u8; 4]) -> u32 {
    (s[0] as u32) << 24 | (s[1] as u32) << 16 | (s[2] as u32) << 8 | s[3] as u32
}

const TYPE_OUTPUT: u32 = fcc(b"auou");
#[cfg(target_os = "macos")]
const SUBTYPE: u32 = fcc(b"ahal"); // kAudioUnitSubType_HALOutput
#[cfg(not(target_os = "macos"))]
const SUBTYPE: u32 = fcc(b"rioc"); // kAudioUnitSubType_RemoteIO
const MAKER_APPLE: u32 = fcc(b"appl");
const FORMAT_LPCM: u32 = fcc(b"lpcm");
const FLAG_FLOAT: u32 = 1;
const FLAG_PACKED: u32 = 8;
// AudioUnit scopes and properties
const SCOPE_GLOBAL: u32 = 0;
const SCOPE_INPUT: u32 = 1;
const PROP_STREAM_FORMAT: u32 = 8;
const PROP_LATENCY: u32 = 12;
const PROP_MAX_FRAMES: u32 = 14;
const PROP_RENDER_CALLBACK: u32 = 23;
/// no output device (kAudioHardwareBadDeviceError): Unavailable
const NO_DEVICE: i32 = fcc(b"!dev") as i32;
/// a unit that does not call back after it was started (how long before it is started again)
const QUIET_US: u64 = 1_500_000;

#[repr(C)]
struct ComponentDesc {
    kind: u32,
    sub: u32,
    maker: u32,
    flags: u32,
    mask: u32,
}

/// AudioStreamBasicDescription
#[repr(C)]
struct Asbd {
    rate: f64,
    format: u32,
    flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    bytes_per_frame: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

#[repr(C)]
struct AudioBuffer {
    channels: u32,
    size: u32,
    data: *mut c_void,
}

#[repr(C)]
struct BufferList {
    count: u32,
    buffers: [AudioBuffer; 1],
}

type RenderFn = extern "C" fn(*mut c_void, *mut u32, *const c_void, u32, u32, *mut BufferList) -> i32;

#[repr(C)]
struct RenderCallback {
    proc_: RenderFn,
    refcon: *mut c_void,
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioComponentFindNext(after: *mut c_void, desc: *const ComponentDesc) -> *mut c_void;
    fn AudioComponentInstanceNew(comp: *mut c_void, out: *mut *mut c_void) -> i32;
    fn AudioComponentInstanceDispose(unit: *mut c_void) -> i32;
    fn AudioUnitInitialize(unit: *mut c_void) -> i32;
    fn AudioUnitUninitialize(unit: *mut c_void) -> i32;
    fn AudioUnitSetProperty(unit: *mut c_void, id: u32, scope: u32, element: u32, data: *const c_void, size: u32) -> i32;
    fn AudioUnitGetProperty(unit: *mut c_void, id: u32, scope: u32, element: u32, data: *mut c_void, size: *mut u32) -> i32;
    fn AudioUnitReset(unit: *mut c_void, scope: u32, element: u32) -> i32;
    fn AudioOutputUnitStart(unit: *mut c_void) -> i32;
    fn AudioOutputUnitStop(unit: *mut c_void) -> i32;
    #[cfg(target_os = "macos")]
    fn AudioServicesPlayAlertSound(id: u32);
}

// ---------------------------------------------------------------- the device (macOS)

#[cfg(target_os = "macos")]
mod hal {
    use alloc::string::String;
    use alloc::sync::Arc;
    use alloc::vec::Vec;
    use core::ffi::c_void;
    use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    use rt::sync::SpinLock;

    use super::{Ctl, fcc};

    pub const SYSTEM_OBJECT: u32 = 1;
    pub const SCOPE_GLOBAL: u32 = fcc(b"glob");
    pub const SCOPE_OUTPUT: u32 = fcc(b"outp");
    const DEFAULT_OUTPUT: u32 = fcc(b"dOut");
    pub const NAME: u32 = fcc(b"lnam");
    pub const LATENCY: u32 = fcc(b"ltnc");
    pub const SAFETY_OFFSET: u32 = fcc(b"saft");
    pub const NOMINAL_RATE: u32 = fcc(b"nsrt");
    pub const BUFFER_FRAMES: u32 = fcc(b"fsiz");
    pub const BUFFER_RANGE: u32 = fcc(b"fsz#");
    /// kAudioOutputUnitProperty_CurrentDevice
    pub const UNIT_DEVICE: u32 = 2000;

    #[repr(C)]
    pub struct Address {
        selector: u32,
        scope: u32,
        element: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct Range {
        pub min: f64,
        pub max: f64,
    }

    type Listener = extern "C" fn(u32, u32, *const Address, *mut c_void) -> i32;

    #[link(name = "CoreAudio", kind = "framework")]
    unsafe extern "C" {
        fn AudioObjectGetPropertyData(obj: u32, addr: *const Address, qsize: u32, qdata: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
        fn AudioObjectSetPropertyData(obj: u32, addr: *const Address, qsize: u32, qdata: *const c_void, size: u32, data: *const c_void) -> i32;
        fn AudioObjectAddPropertyListener(obj: u32, addr: *const Address, listener: Listener, data: *mut c_void) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringGetCString(s: *const c_void, buf: *mut u8, n: isize, encoding: u32) -> u8;
        fn CFRelease(cf: *const c_void);
    }

    /// a property of an object (None: it has none of that size)
    pub fn get<T: Copy + Default>(obj: u32, selector: u32, scope: u32) -> Option<T> {
        let a = Address { selector, scope, element: 0 };
        let mut v = T::default();
        let mut size = core::mem::size_of::<T>() as u32;
        // SAFETY: v has `size` writable bytes; the address lives during the call.
        let r = unsafe { AudioObjectGetPropertyData(obj, &a, 0, core::ptr::null(), &mut size, &mut v as *mut T as *mut c_void) };
        (r == 0 && size as usize == core::mem::size_of::<T>()).then_some(v)
    }

    pub fn set<T>(obj: u32, selector: u32, scope: u32, v: &T) -> i32 {
        let a = Address { selector, scope, element: 0 };
        // SAFETY: v is a T of size_of::<T>() bytes; the address lives during the call.
        unsafe { AudioObjectSetPropertyData(obj, &a, 0, core::ptr::null(), core::mem::size_of::<T>() as u32, v as *const T as *const c_void) }
    }

    /// the default output device (None: there is none)
    pub fn default_output() -> Option<u32> {
        OUTPUT.device()
    }

    /// a device's name ("" unknown)
    pub fn device_name(dev: u32) -> String {
        let Some(s) = get::<usize>(dev, NAME, SCOPE_GLOBAL).filter(|&s| s != 0) else { return String::new() };
        let mut buf = [0u8; 256];
        // SAFETY: s is a CFStringRef the property handed to us (released here); buf has its size.
        let ok = unsafe {
            let ok = CFStringGetCString(s as *const c_void, buf.as_mut_ptr(), buf.len() as isize, 0x0800_0100) != 0;
            CFRelease(s as *const c_void);
            ok
        };
        let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        if ok { String::from_utf8_lossy(&buf[..n]).into_owned() } else { String::new() }
    }

    /// one of the system's default devices, watched
    pub struct Watched {
        selector: u32,
        /// how often it changed (the listener counts)
        epoch: AtomicU32,
        listening: AtomicBool,
        /// the open streams' controls: the listener wakes their threads
        streams: SpinLock<Vec<Arc<Ctl>>>,
    }

    pub static OUTPUT: Watched = Watched::new(DEFAULT_OUTPUT);

    extern "C" fn on_default(_obj: u32, _n: u32, _addrs: *const Address, data: *mut c_void) -> i32 {
        // SAFETY: the static Watched that register handed over.
        let d = unsafe { &*(data as *const Watched) };
        d.epoch.fetch_add(1, Ordering::AcqRel);
        for c in d.streams.lock().iter() {
            c.sem.post(1);
        }
        0
    }

    impl Watched {
        pub const fn new(selector: u32) -> Watched {
            Watched { selector, epoch: AtomicU32::new(0), listening: AtomicBool::new(false), streams: SpinLock::new(Vec::new()) }
        }

        /// the device now (None: there is none)
        pub fn device(&self) -> Option<u32> {
            get::<u32>(SYSTEM_OBJECT, self.selector, SCOPE_GLOBAL).filter(|&d| d != 0)
        }

        pub fn epoch(&self) -> u32 {
            self.epoch.load(Ordering::Acquire)
        }

        /// the stream's thread hears of a new one (the listener is registered once a process and stays)
        pub fn register(&'static self, ctl: &Arc<Ctl>) {
            self.streams.lock().push(ctl.clone());
            if !self.listening.swap(true, Ordering::AcqRel) {
                let a = Address { selector: self.selector, scope: SCOPE_GLOBAL, element: 0 };
                // SAFETY: a function and client data of 'static lifetime; the address lives during the call.
                unsafe { AudioObjectAddPropertyListener(SYSTEM_OBJECT, &a, on_default, self as *const Watched as *mut c_void) };
            }
        }

        pub fn unregister(&self, ctl: &Arc<Ctl>) {
            self.streams.lock().retain(|c| !Arc::ptr_eq(c, ctl));
        }
    }
}

// ---------------------------------------------------------------- the audio session (iOS)

#[cfg(not(target_os = "macos"))]
mod session {
    use alloc::string::String;
    use core::ffi::CStr;

    use crate::sync::Mutex;

    use crate::apple::objc::{Id, NIL, class, msg, objc_autoreleasePoolPop, objc_autoreleasePoolPush, string_of};

    #[link(name = "AVFAudio", kind = "framework")]
    unsafe extern "C" {
        static AVAudioSessionCategoryAmbient: Id;
    }

    /// the open captures, and while there are any: what sets the category that allows them (apple_capture.rs) in place
    /// of Ambient.  start holds the lock until the category is set: the session is never left with the one of before
    pub static RECORDING: Mutex<(u32, Option<fn(Id)>)> = Mutex::new((0, None));

    /// the app's session: category Ambient (it mixes with other apps' sound and follows the silent switch, as a
    /// game's and an app's sounds should), an IO buffer of ms, active -> the output's name ("" none)
    pub fn start(ms: u32) -> Option<String> {
        // SAFETY: AVAudioSession's shared instance and its documented setters; the errors and the route are
        // autoreleased into the pool popped here, the name is copied before.
        unsafe {
            let pool = objc_autoreleasePoolPush();
            let s: Id = msg!(class(c"AVAudioSession"), c"sharedInstance"; Id);
            let mut name = None;
            if !s.is_null() {
                let mut err: Id = NIL;
                let recording = RECORDING.lock();
                match recording.1 {
                    Some(set) => set(s),
                    None => {
                        let _: bool = msg!(s, c"setCategory:error:", AVAudioSessionCategoryAmbient => Id, &mut err => *mut Id; bool);
                    }
                }
                let _: bool = msg!(s, c"setPreferredIOBufferDuration:error:", ms as f64 / 1000.0 => f64, &mut err => *mut Id; bool);
                if msg!(s, c"setActive:error:", true => bool, &mut err => *mut Id; bool) {
                    name = Some(port_name(c"outputs"));
                }
                drop(recording);
            }
            objc_autoreleasePoolPop(pool);
            name
        }
    }

    /// the name of the route's first port, of its c"outputs" or c"inputs" ("" none)
    pub fn port_name(ports: &CStr) -> String {
        // SAFETY: the shared session and its documented getters; the route is autoreleased into the pool popped here,
        // the name is copied before.
        unsafe {
            let pool = objc_autoreleasePoolPush();
            let s: Id = msg!(class(c"AVAudioSession"), c"sharedInstance"; Id);
            let route: Id = if s.is_null() { NIL } else { msg!(s, c"currentRoute"; Id) };
            let all: Id = if route.is_null() { NIL } else { msg!(route, ports; Id) };
            let first: Id = if all.is_null() { NIL } else { msg!(all, c"firstObject"; Id) };
            let name = if first.is_null() { String::new() } else { string_of(msg!(first, c"portName"; Id)) };
            objc_autoreleasePoolPop(pool);
            name
        }
    }
}

// ---------------------------------------------------------------- the stream

/// what the stream's thread, its callback and the device listener share
pub(crate) struct Ctl {
    /// kicks: state changes, the end, a new default device, closing
    sem: Sem,
    /// the first open's answer
    ready: Sem,
    closing: AtomicBool,
    /// the first open: 1 pending, 0 done, else the OSStatus
    result: AtomicI32,
    /// the device buffer in the stream's frames (the callback's estimate of what is still to be heard)
    buffer: AtomicUsize,
    /// the callback's calls (a running unit that stopped calling back is started again)
    calls: AtomicU64,
    /// the callback played the end: the thread stops the unit
    end: AtomicBool,
}

/// what the render callback owns (its refcon); nobody else touches it while a unit exists
struct Render {
    feed: Feed,
    /// frames of silence rendered after the end
    silence: usize,
    ctl: Arc<Ctl>,
}

/// a running stream: its thread
pub(crate) struct Dev {
    ctl: Arc<Ctl>,
    thread: Option<Thread>,
}

/// Core Audio's render callback: frames at the stream's rate into the one interleaved buffer
extern "C" fn render_cb(refcon: *mut c_void, _flags: *mut u32, _stamp: *const c_void, _bus: u32, frames: u32, data: *mut BufferList) -> i32 {
    // SAFETY: refcon is the stream's Render box, alive while a unit points to it (the thread disposes the unit, which
    // ends the callbacks, before it frees the box); only this callback uses it.
    let r = unsafe { &mut *(refcon as *mut Render) };
    r.ctl.calls.fetch_add(1, Ordering::Relaxed);
    let core = r.feed.core.clone();
    let ch = core.channels as usize;
    if data.is_null() {
        return 0;
    }
    // SAFETY: the unit hands out a buffer list for this call; ours has one interleaved buffer of f32 (the stream
    // format of the input scope), mDataByteSize bytes long.
    let buf = unsafe {
        let list = &mut *data;
        let b = &mut list.buffers[0];
        let n = (frames as usize).min(b.size as usize / 4 / ch.max(1));
        if list.count == 0 || b.data.is_null() || n == 0 {
            return 0;
        }
        core::slice::from_raw_parts_mut(b.data as *mut f32, n * ch)
    };
    let n = buf.len() / ch;
    let was_done = r.silence > 0 || core.ended.load(Ordering::Acquire);
    let more = r.feed.render(buf, 0);
    let buffer = r.ctl.buffer.load(Ordering::Relaxed).max(n);
    if !core.ended.load(Ordering::Acquire) {
        // (after the end the unit may ask once more before the thread stops it: nothing is left to play)
        core.dev_queued.store(buffer as u32, Ordering::Relaxed);
    }
    if more {
        r.silence = 0;
        return 0;
    }
    if was_done || r.silence > 0 {
        r.silence += n;
    } else {
        r.silence = 1; // the last real frames are in this buffer
    }
    if r.silence > buffer && !core.ended.load(Ordering::Acquire) {
        core.set_ended();
        r.silence = 0;
        r.ctl.end.store(true, Ordering::Release);
        r.ctl.sem.post(1);
    }
    0
}

/// an output unit set up for a stream (stopped)
struct Unit {
    au: *mut c_void,
    initialized: bool,
    running: bool,
}

fn set_prop<T>(au: *mut c_void, id: u32, scope: u32, v: &T) -> i32 {
    set_prop_of(au, id, scope, 0, v)
}

// the same for an element (bus): 0 the output, 1 the microphone
fn set_prop_of<T>(au: *mut c_void, id: u32, scope: u32, element: u32, v: &T) -> i32 {
    // SAFETY: au is a live unit, v a T of size_of::<T>() bytes.
    unsafe { AudioUnitSetProperty(au, id, scope, element, v as *const T as *const c_void, core::mem::size_of::<T>() as u32) }
}

// f32, ch interleaved channels
fn float_format(rate: f64, ch: u32) -> Asbd {
    Asbd { rate, format: FORMAT_LPCM, flags: FLAG_FLOAT | FLAG_PACKED, bytes_per_packet: 4 * ch, frames_per_packet: 1, bytes_per_frame: 4 * ch, channels: ch, bits: 32, reserved: 0 }
}

// a new instance of one of Apple's output units (disposed by the caller)
fn new_unit(sub: u32) -> Result<*mut c_void, i32> {
    let desc = ComponentDesc { kind: TYPE_OUTPUT, sub, maker: MAKER_APPLE, flags: 0, mask: 0 };
    // SAFETY: a valid description.
    let comp = unsafe { AudioComponentFindNext(core::ptr::null_mut(), &desc) };
    if comp.is_null() {
        return Err(NO_DEVICE);
    }
    let mut au = core::ptr::null_mut();
    // SAFETY: as above.
    check(unsafe { AudioComponentInstanceNew(comp, &mut au) })?;
    if au.is_null() { Err(NO_DEVICE) } else { Ok(au) }
}

fn check(r: i32) -> Result<(), i32> {
    if r == 0 { Ok(()) } else { Err(r) }
}

impl Unit {
    /// the unit for the stream (see the module header); render: the callback's refcon
    fn open(render: *mut Render, core: &Core, ctl: &Ctl) -> Result<Unit, i32> {
        #[cfg(target_os = "macos")]
        let device = hal::default_output().ok_or(NO_DEVICE)?;
        #[cfg(not(target_os = "macos"))]
        let name = session::start(core.dev_ms).ok_or(NO_DEVICE)?;
        let au = new_unit(SUBTYPE)?; // (disposed by Drop)
        let mut u = Unit { au, initialized: false, running: false };
        #[cfg(target_os = "macos")]
        check(set_prop(au, hal::UNIT_DEVICE, SCOPE_GLOBAL, &device))?;
        check(set_prop(au, PROP_STREAM_FORMAT, SCOPE_INPUT, &float_format(core.rate as f64, core.channels as u32)))?;
        // (more frames than a device buffer may come at once when the unit converts the rate)
        set_prop(au, PROP_MAX_FRAMES, SCOPE_GLOBAL, &8192u32);
        let cb = RenderCallback { proc_: render_cb, refcon: render as *mut c_void };
        check(set_prop(au, PROP_RENDER_CALLBACK, SCOPE_INPUT, &cb))?;
        // the device buffer: Core::dev_ms within what the device allows (the unit passes it on; else the device)
        #[cfg(target_os = "macos")]
        let (dev_rate, dev_frames, dev_extra) = {
            let rate = hal::get::<f64>(device, hal::NOMINAL_RATE, hal::SCOPE_GLOBAL).filter(|r| *r > 0.0).unwrap_or(core.rate as f64);
            let range = hal::get::<hal::Range>(device, hal::BUFFER_RANGE, hal::SCOPE_GLOBAL).unwrap_or(hal::Range { min: 0.0, max: 1e9 });
            let lo = range.min.max(16.0);
            let want = (rate * core.dev_ms as f64 / 1000.0).clamp(lo, range.max.max(lo)) as u32;
            if set_prop(au, hal::BUFFER_FRAMES, SCOPE_GLOBAL, &want) != 0 {
                hal::set(device, hal::BUFFER_FRAMES, hal::SCOPE_GLOBAL, &want);
            }
            let frames = hal::get::<u32>(device, hal::BUFFER_FRAMES, hal::SCOPE_GLOBAL).unwrap_or(want);
            let extra = hal::get::<u32>(device, hal::LATENCY, hal::SCOPE_OUTPUT).unwrap_or(0) + hal::get::<u32>(device, hal::SAFETY_OFFSET, hal::SCOPE_OUTPUT).unwrap_or(0);
            (rate, frames, extra)
        };
        #[cfg(not(target_os = "macos"))]
        let (dev_rate, dev_frames, dev_extra) = (core.rate as f64, (core.rate as u64 * core.dev_ms as u64 / 1000) as u32, 0u32);
        // SAFETY: our unit, set up above.
        check(unsafe { AudioUnitInitialize(au) })?;
        u.initialized = true;
        let mut unit_latency = 0.0f64;
        let mut size = 8u32;
        // SAFETY: a Float64 property of our unit (seconds).
        unsafe { AudioUnitGetProperty(au, PROP_LATENCY, SCOPE_GLOBAL, 0, &mut unit_latency as *mut f64 as *mut c_void, &mut size) };
        let buffer = (dev_frames as f64 * core.rate as f64 / dev_rate) as usize;
        ctl.buffer.store(buffer, Ordering::Relaxed);
        core.dev_queued.store(buffer as u32, Ordering::Relaxed);
        let extra_us = dev_extra as f64 * 1e6 / dev_rate + unit_latency.clamp(0.0, 1.0) * 1e6;
        core.dev_extra_us.store(extra_us as u32, Ordering::Relaxed);
        #[cfg(target_os = "macos")]
        core.set_device(&hal::device_name(device));
        #[cfg(not(target_os = "macos"))]
        core.set_device(&name);
        Ok(u)
    }

    fn start(&mut self) -> i32 {
        // SAFETY: our initialized unit.
        let r = unsafe { AudioOutputUnitStart(self.au) };
        self.running = r == 0;
        r
    }

    /// stopped: no callback runs after this returns
    fn stop(&mut self) {
        if self.running {
            // SAFETY: our unit; from this thread (not the IO thread) Stop waits for the callback to end.
            unsafe { AudioOutputUnitStop(self.au) };
            self.running = false;
        }
    }

    /// the device buffer dropped (after stop)
    fn reset(&self) {
        // SAFETY: our stopped unit.
        unsafe { AudioUnitReset(self.au, SCOPE_GLOBAL, 0) };
    }
}

impl Drop for Unit {
    fn drop(&mut self) {
        self.stop();
        // SAFETY: our unit, stopped: uninitialized and disposed once; no callback after this.
        unsafe {
            if self.initialized {
                AudioUnitUninitialize(self.au);
            }
            AudioComponentInstanceDispose(self.au);
        }
    }
}

fn map_err(r: i32) -> AudioError {
    if r == NO_DEVICE { AudioError::Unavailable } else { AudioError::Failed(r) }
}

pub(crate) fn open(feed: Feed, _name: &str) -> Result<Dev, AudioError> {
    start(move |c| run(feed, c)).map_err(map_err)
}

// a thread doing work, once it answered through Ctl::result -> Err: its OSStatus (-1: no thread, no answer)
fn start(work: impl FnOnce(Arc<Ctl>) + Send + 'static) -> Result<Dev, i32> {
    let (Some(sem), Some(ready)) = (Sem::new(0), Sem::new(0)) else { return Err(-1) };
    let ctl = Arc::new(Ctl { sem, ready, closing: AtomicBool::new(false), result: AtomicI32::new(1), buffer: AtomicUsize::new(0), calls: AtomicU64::new(0), end: AtomicBool::new(false) });
    let c = ctl.clone();
    let thread = thread_spawn(256 * 1024, Box::new(move || work(c))).ok_or(-1)?;
    ctl.ready.wait(10_000);
    match ctl.result.load(Ordering::Acquire) {
        0 => Ok(Dev { ctl, thread: Some(thread) }),
        r => {
            ctl.closing.store(true, Ordering::Release);
            ctl.sem.post(1);
            thread.join();
            Err(if r == 1 { -1 } else { r })
        }
    }
}

pub(crate) fn kick(d: &Dev) {
    d.ctl.sem.post(1);
}

pub(crate) fn close(mut d: Dev) {
    d.ctl.closing.store(true, Ordering::Release);
    kick(&d);
    if let Some(t) = d.thread.take() {
        t.join();
    }
}

// the stream's thread
fn run(feed: Feed, ctl: Arc<Ctl>) {
    let core = feed.core.clone();
    let render = Box::into_raw(Box::new(Render { feed, silence: 0, ctl: ctl.clone() }));
    #[cfg(target_os = "macos")]
    hal::OUTPUT.register(&ctl);
    #[cfg(target_os = "macos")]
    let seen = hal::OUTPUT.epoch();
    #[cfg(not(target_os = "macos"))]
    let seen = 0;
    match Unit::open(render, &core, &ctl) {
        Ok(u) => {
            core.dev.store(D_RUNNING, Ordering::Release);
            ctl.result.store(0, Ordering::Release);
            ctl.ready.post(1);
            stream_loop(&ctl, &core, render, u, seen);
        }
        Err(r) => {
            ctl.result.store(if r == 0 || r == 1 { -1 } else { r }, Ordering::Release);
            ctl.ready.post(1);
        }
    }
    #[cfg(target_os = "macos")]
    hal::OUTPUT.unregister(&ctl);
    // SAFETY: every unit is gone (stream_loop drops its own): no callback uses the box any more.
    drop(unsafe { Box::from_raw(render) });
}

fn stream_loop(ctl: &Ctl, core: &Core, render: *mut Render, first: Unit, mut seen: u32) {
    let mut unit = Some(first);
    let (mut calls, mut quiet_since) = (0u64, 0u64);
    loop {
        if ctl.closing.load(Ordering::Acquire) {
            break;
        }
        // a new default device, a test's change, or no unit: open one (anew; the ring stays)
        #[cfg(target_os = "macos")]
        let epoch = hal::OUTPUT.epoch();
        #[cfg(not(target_os = "macos"))]
        let epoch = seen;
        let changed = epoch != seen;
        seen = epoch;
        if changed || core.test_change.swap(false, Ordering::AcqRel) || unit.is_none() {
            let had = unit.is_some();
            unit = None;
            match Unit::open(render, core, ctl) {
                Ok(u) => {
                    unit = Some(u);
                    if had || core.dev.load(Ordering::Acquire) == D_LOST {
                        core.changes.fetch_add(1, Ordering::Relaxed);
                    }
                    core.dev.store(D_RUNNING, Ordering::Release);
                }
                Err(_) => {
                    core.dev.store(D_LOST, Ordering::Release);
                    core.dev_queued.store(0, Ordering::Relaxed);
                    ctl.sem.wait(1000);
                    continue;
                }
            }
        }
        let Some(u) = unit.as_mut() else { continue };
        let mut failed = false;
        if core.take_flush_device() {
            u.stop();
            u.reset();
            // (the ring too, at once: a stopped unit calls no render, which would drop it first)
            // SAFETY: the unit is stopped, so no callback runs: the box is this thread's for the call.
            unsafe { (*render).feed.apply_flush() };
        }
        if ctl.end.swap(false, Ordering::AcqRel) && core.ended.load(Ordering::Acquire) {
            u.stop();
        }
        let want = core.want() == W_PLAY && !core.ended.load(Ordering::Acquire);
        let now = crate::time_us();
        if want && !u.running {
            failed = u.start() != 0;
            calls = ctl.calls.load(Ordering::Relaxed);
            quiet_since = now;
        } else if !want && u.running {
            u.stop();
        } else if u.running {
            // a unit that stopped calling back (iOS: an interruption by a call or an alarm): started again
            let c = ctl.calls.load(Ordering::Relaxed);
            if c != calls {
                (calls, quiet_since) = (c, now);
            } else if now.saturating_sub(quiet_since) > QUIET_US {
                u.stop();
                #[cfg(not(target_os = "macos"))]
                session::start(core.dev_ms);
                failed = u.start() != 0;
                quiet_since = now;
            }
        }
        if failed {
            // the device went away or refused: open the default device again
            unit = None;
            continue;
        }
        ctl.sem.wait(if u.running { 500 } else { 1000 });
    }
}

pub(crate) fn available() -> bool {
    #[cfg(target_os = "macos")]
    return hal::default_output().is_some();
    #[cfg(not(target_os = "macos"))]
    true
}

#[cfg(target_os = "macos")]
pub(crate) fn system_sound(_kind: u32) -> Option<bool> {
    const USER_ALERT: u32 = 0x1000; // kSystemSoundID_UserPreferredAlert
    // (asked for at volume 0 too: the screen flashes then where the user wants that)
    // SAFETY: a C function that takes a sound's number; the system's sound server plays it, the call returns at once.
    unsafe { AudioServicesPlayAlertSound(USER_ALERT) };
    Some(alert_volume() > 0.0 && available())
}

// the volume for alerts (System Settings, Sound), 0 ..= 1; never set: full
#[cfg(target_os = "macos")]
fn alert_volume() -> f64 {
    use crate::apple::objc::{Id, class, msg, nsstring, objc_autoreleasePoolPop, objc_autoreleasePoolPush, release};
    // SAFETY: NSUserDefaults' shared instance and its documented getter (the global domain is in its search list);
    // the number is autoreleased into the pool popped here, its value is copied before.
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let d: Id = msg!(class(c"NSUserDefaults"), c"standardUserDefaults"; Id);
        let key = nsstring("com.apple.sound.beep.volume");
        let v: Id = if d.is_null() { d } else { msg!(d, c"objectForKey:", key => Id; Id) };
        let number = !v.is_null() && msg!(v, c"isKindOfClass:", class(c"NSNumber") => Id; bool);
        let volume = if number { msg!(v, c"doubleValue"; f64) } else { 1.0 };
        release(key);
        objc_autoreleasePoolPop(pool);
        volume
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn system_sound(_kind: u32) -> Option<bool> {
    None // a generated tone through play()
}

pub(crate) fn dialog_sounds() -> bool {
    false
}

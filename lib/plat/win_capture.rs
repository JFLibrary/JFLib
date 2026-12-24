// win_capture -- (win_audio.rs) the microphone through WASAPI in shared mode: a thread per capture, as a
// stream has one
//
//   open(sink, name) -> Dev    the thread opens the default capture device (eCapture; eConsole, with
//                              CaptureConfig::voice eCommunications, the device the user chose for calls),
//                              IAudioClient::Initialize in f32 at the capture's rate and channels
//                              (AUTOCONVERTPCM: the engine converts), event-driven, a buffer of
//                              InCore::dev_ms; open waits for that first answer: no device is Unavailable,
//                              E_ACCESSDENIED (Settings, Privacy, Microphone) is Denied
//   voice                      IAudioClient2::SetClientProperties with AudioCategory_Communications: Windows
//                              runs the effects the device's driver has for calls (echo cancellation, noise
//                              suppression, gain control; a driver may have none), and lowers other sounds
//                              while the capture is open as the user set it ("Communications" in the sound
//                              control panel)
//   the loop                   waits for the engine's event or a kick and moves what has been recorded into
//                              the Sink (GetNextPacketSize / GetBuffer / ReleaseBuffer); pause: Stop and
//                              Reset, the stream stays initialised but the microphone stands still
//   default device             another one, or the old one gone: opened anew as an output stream is; none
//                              at all, or one that opens but does not start: CaptureState::Lost, tried again
//                              (Running, and counted as a device change, once it does)
//
// The name is not shown: the system names the program (Settings, Privacy; the microphone in the
// notification area).

use super::super::capture::{D_DENIED, InCore, Sink};
use super::*;
pub(crate) use super::{Dev, close, kick};

const E_CAPTURE: u32 = 1;
const E_COMMUNICATIONS: u32 = 2;
const E_ACCESSDENIED: i32 = 0x8007_0005u32 as i32;
const AC_SET_PROPERTIES: usize = 16; // IAudioClient2::SetClientProperties
const CATEGORY_COMMUNICATIONS: u32 = 3;
static IID_IAUDIOCLIENT2: Guid = Guid(0x7267_78CD, 0xF60A, 0x4EDA, [0x82, 0xDE, 0xE4, 0x76, 0x10, 0xCD, 0x78, 0xAA]);

/// AudioClientProperties
#[repr(C)]
struct ClientProperties {
    size: u32,
    offload: i32,
    category: u32,
    options: u32,
}

fn role(core: &InCore) -> u32 {
    if core.voice { E_COMMUNICATIONS } else { E_CONSOLE }
}

pub(crate) fn open(sink: Sink, _name: &str) -> Result<Dev, AudioError> {
    start(move |c| run(sink, c)).map_err(|hr| if hr == E_ACCESSDENIED { AudioError::Denied } else { map_err(hr) })
}

pub(crate) fn available() -> bool {
    has_default(E_CAPTURE, E_CONSOLE)
}

/// an initialised IAudioClient with its capture client
struct Mic {
    client: usize,
    capture: usize,
    running: bool,
}

impl Mic {
    fn open(en: usize, core: &InCore, audio_event: isize) -> Result<Mic, i32> {
        let dev = default_device(en, E_CAPTURE, role(core))?;
        core.set_device(&device_name(dev));
        let client = activate_client(dev);
        release(dev);
        let mut m = Mic { client: client?, capture: 0, running: false };
        if core.voice {
            m.set_communications();
        }
        let fmt = float_format(core.rate, core.channels);
        let flags = FLAG_EVENTCALLBACK | FLAG_AUTOCONVERTPCM | FLAG_SRC_DEFAULT_QUALITY | FLAG_NOPERSIST;
        // (twice what the app wants to wait: the engine's event comes every period, and a late thread loses nothing)
        let dur = core.dev_ms as i64 * 20_000;
        // SAFETY: Initialize(mode, flags, duration, periodicity, format, NULL) on our client; the
        // format lives during the call.
        let hr = unsafe {
            let f: unsafe extern "system" fn(usize, u32, u32, i64, i64, *const u8, usize) -> i32 = core::mem::transmute(vfn(m.client, AC_INITIALIZE));
            f(m.client, SHAREMODE_SHARED, flags, dur, 0, fmt.0.as_ptr(), 0)
        };
        if hr < 0 {
            return Err(hr);
        }
        let mut lat = 0i64;
        if call_out(m.client, AC_GET_STREAM_LATENCY, &mut lat) >= 0 {
            core.dev_extra_us.store((lat / 10).clamp(0, u32::MAX as i64) as u32, Ordering::Relaxed);
        }
        // SAFETY: GetService(riid, void**) and SetEventHandle(handle) on our client.
        let hr = unsafe {
            let f: unsafe extern "system" fn(usize, *const Guid, *mut usize) -> i32 = core::mem::transmute(vfn(m.client, AC_GET_SERVICE));
            f(m.client, &IID_IAUDIOCAPTURECLIENT, &mut m.capture)
        };
        if hr < 0 || m.capture == 0 {
            return Err(if hr < 0 { hr } else { E_NOINTERFACE });
        }
        // SAFETY: as above.
        let hr = unsafe {
            let f: unsafe extern "system" fn(usize, isize) -> i32 = core::mem::transmute(vfn(m.client, AC_SET_EVENT));
            f(m.client, audio_event)
        };
        if hr < 0 { Err(hr) } else { Ok(m) }
    }

    // the category of a call, before Initialize (Windows 8 and later; without it the capture is a plain one)
    fn set_communications(&self) {
        let mut c2 = 0usize;
        // SAFETY: QueryInterface (slot 0) on our client, SetClientProperties on the IAudioClient2 it gives,
        // released here; the record lives during the call.
        unsafe {
            let qi: unsafe extern "system" fn(usize, *const Guid, *mut usize) -> i32 = core::mem::transmute(vfn(self.client, 0));
            if qi(self.client, &IID_IAUDIOCLIENT2, &mut c2) >= 0 && c2 != 0 {
                let p = ClientProperties { size: core::mem::size_of::<ClientProperties>() as u32, offload: 0, category: CATEGORY_COMMUNICATIONS, options: 0 };
                let f: unsafe extern "system" fn(usize, *const ClientProperties) -> i32 = core::mem::transmute(vfn(c2, AC_SET_PROPERTIES));
                f(c2, &p);
            }
        }
        release(c2);
    }

    /// everything the device has recorded into the sink
    fn drain(&self, sink: &mut Sink) -> Result<(), i32> {
        let ch = sink.core.channels as usize;
        loop {
            let mut next = 0u32;
            let hr = call_out(self.capture, CC_NEXT_PACKET, &mut next);
            if hr < 0 {
                return Err(hr);
            }
            if next == 0 {
                return Ok(());
            }
            let (mut p, mut frames, mut flags) = (core::ptr::null_mut::<u8>(), 0u32, 0u32);
            // SAFETY: GetBuffer(BYTE**, frames*, flags*, NULL, NULL) on our capture client.
            let hr = unsafe {
                let f: unsafe extern "system" fn(usize, *mut *mut u8, *mut u32, *mut u32, usize, usize) -> i32 =
                    core::mem::transmute(vfn(self.capture, CC_GET_BUFFER));
                f(self.capture, &mut p, &mut frames, &mut flags, 0, 0)
            };
            if hr < 0 {
                return Err(hr);
            }
            let n = frames as usize * ch;
            if flags & BUFFERFLAGS_SILENT != 0 || p.is_null() {
                sink.push(&alloc::vec![0.0; n], 0);
            } else {
                // SAFETY: `frames` frames of our format (f32 x channels), aligned for f32, from the engine until
                // ReleaseBuffer.
                sink.push(unsafe { core::slice::from_raw_parts(p as *const f32, n) }, 0);
            }
            // SAFETY: releases the packet just read.
            let hr = unsafe {
                let f: unsafe extern "system" fn(usize, u32) -> i32 = core::mem::transmute(vfn(self.capture, CC_RELEASE_BUFFER));
                f(self.capture, frames)
            };
            if hr < 0 {
                return Err(hr);
            }
        }
    }

    fn stop(&mut self) {
        if self.running {
            call0(self.client, AC_STOP);
            self.running = false;
        }
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.stop();
        release(self.capture);
        release(self.client);
    }
}

// the capture's thread
fn run(mut sink: Sink, ctl: Arc<Ctl>) {
    audio_thread(&ctl, E_CAPTURE, role(&sink.core), |en, notify, audio_event| {
        match en.and_then(|en| Mic::open(en, &sink.core, audio_event).map(|m| (en, m))) {
            Ok((en, mic)) => {
                // (Running once it started, capture_loop)
                ctl.result.store(0, Ordering::Release);
                ctl.ready.post(1);
                capture_loop(&mut sink, &ctl, notify, en, audio_event, mic);
            }
            Err(hr) => {
                ctl.result.store(hr, Ordering::Release);
                ctl.ready.post(1);
            }
        }
    });
}

fn capture_loop(sink: &mut Sink, ctl: &Ctl, notify: &Notify, en: usize, audio_event: isize, first: Mic) {
    let core = sink.core.clone();
    let mut mic = Some(first);
    // (the first one is no change of the device)
    let mut another = false;
    while !ctl.closing.load(Ordering::Acquire) {
        // a new default device, or the old one went away: open it (the ring stays)
        if notify.changed.swap(false, Ordering::AcqRel) || core.test_change.swap(false, Ordering::AcqRel) {
            mic = None;
        }
        let Some(m) = mic.as_mut() else {
            match Mic::open(en, &core, audio_event) {
                Ok(m) => {
                    mic = Some(m);
                    another = true;
                }
                Err(hr) => {
                    // (refused in the settings while it ran: looked at again as well)
                    core.dev.store(if hr == E_ACCESSDENIED { D_DENIED } else { D_LOST }, Ordering::Release);
                    // SAFETY: our event; wakes for kicks, closing and device changes.
                    unsafe { WaitForMultipleObjects(1, &ctl.event, 0, 1000) };
                }
            }
            continue;
        };
        let ok = if !core.want() {
            if m.running {
                m.stop();
                call0(m.client, AC_RESET);
            }
            true
        } else if !m.running {
            m.running = call0(m.client, AC_START) >= 0;
            m.running
        } else {
            m.drain(sink).is_ok()
        };
        if !ok {
            // invalidated: the default device again, in a moment (one that opens but does not start would spin)
            mic = None;
            core.dev.store(D_LOST, Ordering::Release);
            // SAFETY: our event.
            unsafe { WaitForMultipleObjects(1, &ctl.event, 0, 100) };
            continue;
        }
        // (it records, or stands still because the app wants it to)
        core.changes.fetch_add(core::mem::take(&mut another) as u32, Ordering::Relaxed);
        core.dev.store(D_RUNNING, Ordering::Release);
        let handles = [audio_event, ctl.event];
        let ms = if m.running { 200 } else { INFINITE };
        // SAFETY: two valid event handles.
        unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, ms) };
    }
}

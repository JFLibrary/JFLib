// web_capture -- (web_audio.rs) the microphone in the browser, through the page's host (web/audio.js):
// getUserMedia, an AudioWorklet that collects the samples, a MessagePort to the worker
//
//   open(sink, name) -> Dev   a REQUEST_AUDIO notice (CAPTURE: id, rate, channels and `voice`, frames a message);
//                             the page asks the user (CaptureState::Asking) and answers through
//                             jfgui_audio_input.  `voice` switches the browser's echo canceller, noise
//                             suppression and gain control on, else off
//   kick                      pause() ends the page's track, so that the browser's sign for a microphone in
//                             use goes out; start() asks for a new one (the browser remembers the user's yes)
//   jfgui_audio_input(id, what, v)   the host: 0 the buffer for v samples, at most 65536 (0: no such capture), 1 they
//                             are in it (dropped unless the capture starts or runs),
//                             2 a state: v's low byte 1 asking, 2 granted (the context's rate above it),
//                             3 refused, 4 no microphone (the page tries again when a device appears)
//
// The buffer is web_audio.rs's BUF: one for everything the host copies, one thing after the other on its one thread, and
// not a capture's own, which another thread may close between 0 and 1.
//
// The export reaches this module through HOST, which open() fills: an app that never records carries a
// function that returns 0, nothing else.

use super::super::capture::{D_ASKING, D_DENIED, InCore, Sink};
use super::super::{AudioError, D_STARTING};
use super::*;

const OP_CAPTURE: u32 = 6;
const OP_CAPTURE_CLOSE: u32 = 7;

type Host = fn(u32, u32, u32) -> u32;
static HOST: SpinLock<Option<Host>> = SpinLock::new(None);

struct Mic {
    /// the page's track; 0 while paused
    id: u32,
    key: u32,
    sink: Sink,
    rate: u32,
    lost: bool,
}

static MICS: SpinLock<Vec<Mic>> = SpinLock::new(Vec::new());

/// a capture of the page
pub(crate) struct Dev {
    key: u32,
    core: alloc::sync::Arc<InCore>,
}

pub(crate) fn open(sink: Sink, _name: &str) -> Result<Dev, AudioError> {
    *HOST.lock() = Some(host);
    let (core, key) = (sink.core.clone(), NEXT_ID.fetch_add(1, Ordering::Relaxed));
    MICS.lock().push(Mic { id: 0, key, sink, rate: 0, lost: false });
    let d = Dev { key, core };
    kick(&d);
    Ok(d)
}

pub(crate) fn kick(d: &Dev) {
    let mut mics = MICS.lock();
    let Some(m) = mics.iter_mut().find(|m| m.key == d.key) else { return };
    let core = &d.core;
    if core.want() && m.id == 0 {
        m.id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        core.dev.store(D_STARTING, Ordering::Release);
        let frames = (core.rate as u64 * core.dev_ms as u64 / 1000) as u32;
        notice(OP_CAPTURE, m.id, core.rate, core.channels as u32 | (core.voice as u32) << 8, frames);
    } else if !core.want() && m.id != 0 {
        notice(OP_CAPTURE_CLOSE, m.id, 0, 0, 0);
        m.id = 0;
        core.dev.store(D_RUNNING, Ordering::Release); // (CaptureState::Paused, whatever the page said last)
    }
}

pub(crate) fn close(d: Dev) {
    let mut mics = MICS.lock();
    if let Some(i) = mics.iter().position(|m| m.key == d.key) {
        let m = mics.remove(i);
        if m.id != 0 {
            notice(OP_CAPTURE_CLOSE, m.id, 0, 0, 0);
        }
    }
}

/// (whether there is one only getUserMedia tells, after it asked the user)
pub(crate) fn available() -> bool {
    true
}

/// (worker.js) see the module header
#[unsafe(no_mangle)]
pub extern "C" fn jfgui_audio_input(id: u32, what: u32, v: u32) -> u32 {
    let host = *HOST.lock();
    host.map_or(0, |f| f(id, what, v))
}

fn host(id: u32, what: u32, v: u32) -> u32 {
    let mut mics = MICS.lock();
    let Some(m) = mics.iter_mut().find(|m| m.id == id && id != 0) else { return 0 };
    let core = m.sink.core.clone();
    match what {
        0 => {
            let mut buf = BUF.lock();
            buf.clear();
            buf.resize(v.min(1 << 16) as usize, 0.0);
            return buf.as_ptr() as u32;
        }
        1 => {
            // (a chunk still under way from a track that ended, or from before the user was asked again, says nothing)
            if !matches!(core.dev.load(Ordering::Acquire), D_STARTING | D_RUNNING) {
                return 1;
            }
            core.dev.store(D_RUNNING, Ordering::Release);
            let buf = BUF.lock();
            m.sink.push(&buf[..buf.len().min(v as usize)], m.rate);
        }
        _ => {
            if v & 0xFF == 2 {
                m.rate = v >> 8;
                core.changes.fetch_add(core::mem::take(&mut m.lost) as u32, Ordering::Relaxed);
            }
            m.lost |= v & 0xFF == 4;
            // (Running with the first samples: a suspended AudioContext gives none)
            let now = match v & 0xFF {
                1 => D_ASKING,
                2 => D_STARTING,
                3 => D_DENIED,
                _ => D_LOST,
            };
            core.dev.store(now, Ordering::Release);
        }
    }
    1
}

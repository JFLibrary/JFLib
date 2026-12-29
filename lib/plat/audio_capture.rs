// audio_capture -- (audio.rs) sound input: a stream the app reads what the microphone hears from
//
//   Capture::open(&CaptureConfig) -> Result<Capture, AudioError>   the system's default microphone,
//                           recording at once (some systems ask the user first: CaptureState::Asking)
//   c.read(&mut [f32]) -> frames     what has been recorded since the last read (never blocks)
//   c.readable(), c.clear() (drops it), c.start() / c.pause() (the device stands still meanwhile)
//   c.state() -> CaptureState, c.level() (a meter), c.latency_ms(), c.captured(), c.overruns(),
//   c.device(), c.device_changes()
//   capture_available() -> bool      a microphone may be here and the app may use it
//
// The model is Stream's with the ends swapped: the platform's audio thread writes into a ring, the
// app reads from it when it likes, interleaved f32 at the rate and the channels it asked for.  The
// ring holds half a second at least; what comes while it is full is lost and counted (overruns), so an app
// that was busy calls clear() rather than hear the past.
//
// The microphone is open only while a Capture records: pause() and drop close or stop the device,
// and the system's own sign for a microphone in use goes out with it.
//
// CaptureConfig::voice asks the system to treat the sound as speech for a call, where it can: it
// takes the echo of the loudspeakers out, quietens noise and evens the level.  What that means is
// the system's affair (see "Platforms"); without it the sound comes as the device gives it.
//
// Platforms: Windows WASAPI shared mode (win_capture.rs), `voice` the communications category and
// the default communications device; Linux a record stream of the PulseAudio server
// (linux_capture.rs), `voice` asks for its echo canceller; the browser getUserMedia
// (web_capture.rs, web/audio.js), `voice` its echo canceller, noise suppression and gain control;
// Android AAudio with the runtime permission RECORD_AUDIO (android_capture.rs), `voice` the preset
// VoiceCommunication; macOS and iOS Core Audio (apple_capture.rs), `voice` Apple's voice-processing
// unit.  No microphone or service: AudioError::Unavailable.
//
// Permissions: an app with a manifest needs `audio.input` (policy.rs, docs/PERMISSIONS.md); open
// gives AudioError::Denied without it ("PERMDENY audio.input").  The system asks the user itself
// where it does that (the browser, Android, macOS, iOS).  Where its no shows:
//   browser       open gives Ok, the no is CaptureState::Denied a moment later, also one remembered from before
//                 (and a page without https, which has no microphone)
//   Android       while an activity is there open asks and gives Ok (Asking); the no is CaptureState::Denied, also
//                 one Android remembers.  Without an activity (the app is in the background) AudioError::Denied
//   macOS, iOS    not decided yet: Ok (Asking), then CaptureState::Denied; refused before: AudioError::Denied
//   Windows, Linux  AudioError::Denied; Windows, switched off while it records: CaptureState::Denied
//
// Tests never open a microphone: in the UI's headless runs (from App::init on) and in a dry run
// (jfgui_AUDIO_DRYRUN=1 or set_dry_run) a Capture hears silence, and jfgui_AUDIO_INPUT names what it
// hears instead, in every run: silence, tone or tone:HZ, a WAV file (a path or app://...,
// repeated), none (Unavailable), asking, denied, or device: the microphone after all.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use rt::sync::SpinLock;

use super::dsp::{Resampler, Ring};
use super::native::input;
use super::{AudioError, D_LOST, D_RUNNING, D_STARTING, Sound};

/// what a capture does
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CaptureState {
    /// the device is being opened
    Starting,
    /// the system asks the user for the microphone; nothing is recorded yet
    Asking,
    Running,
    Paused,
    /// the user or the system's settings refused the microphone (open a new Capture to try again).  Some systems say
    /// so already in open, with AudioError::Denied: an app looks at both (audio_capture.rs, "Permissions")
    Denied,
    /// no microphone right now (it was unplugged); the capture goes on when one appears
    Lost,
}

/// what a capture records
#[derive(Clone, Copy, Debug)]
pub struct CaptureConfig<'a> {
    /// frames per second (8000 ..= 192000); the system or this module converts
    pub rate: u32,
    /// interleaved channels (1 ..= 8)
    pub channels: u16,
    /// the device's buffer aimed for (10 ..= 200 ms); the app reads that much later at least
    pub latency_ms: u32,
    /// speech for a call: the system's echo cancellation and what belongs to it, where it has that
    pub voice: bool,
    /// the stream's name in the system's mixer ("" = the app's name)
    pub name: &'a str,
}

impl CaptureConfig<'static> {
    /// rate and channels, 20 ms, the sound as the device gives it, the app's name
    pub const fn new(rate: u32, channels: u16) -> CaptureConfig<'static> {
        CaptureConfig { rate, channels, latency_ms: 20, voice: false, name: "" }
    }
}

// InCore::dev beside D_STARTING, D_RUNNING and D_LOST
pub(crate) const D_ASKING: u8 = 4;
pub(crate) const D_DENIED: u8 = 5;

/// the state a capture's app side and its platform side share
pub(crate) struct InCore {
    pub(crate) rate: u32,
    pub(crate) channels: u16,
    /// the device's buffer aimed for (ms; AAudio chooses its own)
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub(crate) dev_ms: u32,
    #[cfg_attr(not(any(windows, target_os = "linux", target_arch = "wasm32", target_os = "android", target_vendor = "apple")), allow(dead_code))]
    pub(crate) voice: bool,
    ring: Ring,
    want: AtomicBool,
    /// how often recording began (open, start)
    takes: AtomicU32,
    pub(crate) dev: AtomicU8,
    captured: AtomicU64,
    lost: AtomicU64,
    level: AtomicU32,
    /// the device's own latency (platform, microseconds)
    pub(crate) dev_extra_us: AtomicU32,
    pub(crate) device: SpinLock<String>,
    pub(crate) changes: AtomicU32,
    /// (tests) act as if the default device changed / the connection broke
    #[cfg_attr(not(any(windows, target_os = "linux", target_vendor = "apple")), allow(dead_code))]
    pub(crate) test_change: AtomicBool,
}

impl InCore {
    /// record now (not paused)
    pub(crate) fn want(&self) -> bool {
        self.want.load(Ordering::Acquire)
    }

    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn set_device(&self, name: &str) {
        let mut d = self.device.lock();
        if d.as_str() != name {
            d.clear();
            d.push_str(name);
        }
    }
}

/// the platform side of a capture: takes the frames the device hands over
pub(crate) struct Sink {
    pub(crate) core: Arc<InCore>,
    /// the converter from the device's rate; it holds the last few samples of this take
    rs: Option<Resampler>,
    rs_rate: u32,
    take: u32,
    buf: Vec<f32>,
    peak: f32,
}

impl Sink {
    fn new(core: Arc<InCore>) -> Sink {
        Sink { core, rs: None, rs_rate: 0, take: 0, buf: Vec::new(), peak: 0.0 }
    }

    /// whole frames of the capture's channels at the device's rate (0: the capture's)
    pub(crate) fn push(&mut self, samples: &[f32], dev_rate: u32) {
        if !self.core.want() {
            return;
        }
        let take = self.core.takes.load(Ordering::Acquire);
        if self.take != take {
            // (after a pause: nothing of what was heard before it goes on, neither in the converter nor in the meter)
            self.take = take;
            (self.rs, self.rs_rate, self.peak) = (None, 0, 0.0);
        }
        if dev_rate == 0 || dev_rate == self.core.rate {
            self.store(samples);
            return;
        }
        if self.rs_rate != dev_rate {
            self.rs = Some(Resampler::new(dev_rate, self.core.rate, self.core.channels as usize));
            self.rs_rate = dev_rate;
        }
        let mut buf = core::mem::take(&mut self.buf);
        buf.clear();
        if let Some(rs) = &mut self.rs {
            rs.feed(samples, &mut buf);
        }
        self.store(&buf);
        self.buf = buf;
    }

    fn store(&mut self, samples: &[f32]) {
        let core = &self.core;
        let ch = core.channels as usize;
        let frames = samples.len() / ch;
        if frames == 0 || !core.want() {
            return;
        }
        let clean = |x: f32| if x.is_finite() { x.clamp(-1.0, 1.0) } else { 0.0 };
        // (whole frames: the ring's room is a power of two, no multiple of 3, 5, 6 or 7 channels)
        let room = (core.ring.capacity() - core.ring.len()) / ch;
        let taken = core.ring.push_with(frames.min(room) * ch, |i| clean(samples[i])) / ch;
        core.captured.fetch_add(taken as u64, Ordering::Relaxed);
        core.lost.fetch_add((frames - taken) as u64, Ordering::Relaxed);
        // the meter: up at once, down to nothing within 300 ms
        let loud = samples.iter().fold(0.0f32, |m, &x| m.max(clean(x).abs()));
        let fall = frames as f32 / (core.rate as f32 * 0.3);
        self.peak = loud.max(self.peak - fall);
        core.level.store(self.peak.to_bits(), Ordering::Relaxed);
    }
}

/// a microphone being recorded
pub struct Capture {
    core: Arc<InCore>,
    src: Source,
}

enum Source {
    Device(Option<input::Dev>),
    Fake(SpinLock<Fake>),
}

impl Capture {
    /// record from the system's default microphone.  Ok does not mean that the user allowed it: where the system asks,
    /// the answer comes later, in state() (CaptureState::Asking, Denied)
    pub fn open(cfg: &CaptureConfig) -> Result<Capture, AudioError> {
        if !(8000..=192_000).contains(&cfg.rate) || !(1..=8).contains(&cfg.channels) {
            return Err(AudioError::Invalid);
        }
        if !crate::policy::audio_input_allowed() {
            return Err(AudioError::Denied);
        }
        let core = Arc::new(InCore {
            rate: cfg.rate,
            channels: cfg.channels,
            dev_ms: cfg.latency_ms.clamp(10, 200),
            voice: cfg.voice,
            ring: Ring::new((cfg.rate / 2) as usize * cfg.channels as usize),
            want: AtomicBool::new(true),
            takes: AtomicU32::new(0),
            dev: AtomicU8::new(D_STARTING),
            captured: AtomicU64::new(0),
            lost: AtomicU64::new(0),
            level: AtomicU32::new(0),
            dev_extra_us: AtomicU32::new(0),
            device: SpinLock::new(String::new()),
            changes: AtomicU32::new(0),
            test_change: AtomicBool::new(false),
        });
        let sink = Sink::new(core.clone());
        let src = match fake_input() {
            Some(what) => Source::Fake(SpinLock::new(Fake::new(&what, sink)?)),
            None => {
                let name: String = if cfg.name.is_empty() { crate::vfs::app_id() } else { cfg.name.chars().filter(|&c| c != '\0').take(128).collect() };
                Source::Device(Some(input::open(sink, &name)?))
            }
        };
        Ok(Capture { core, src })
    }

    /// frames per second
    pub fn rate(&self) -> u32 {
        self.core.rate
    }

    pub fn channels(&self) -> u16 {
        self.core.channels
    }

    /// the recorded frames, the oldest first -> whole frames written to out (0: nothing yet)
    pub fn read(&mut self, out: &mut [f32]) -> usize {
        self.look();
        let ch = self.core.channels as usize;
        let n = out.len() / ch * ch;
        self.core.ring.pop(&mut out[..n]) / ch
    }

    /// frames read() has now
    pub fn readable(&self) -> usize {
        self.look();
        self.core.ring.len() / self.core.channels as usize
    }

    /// drop what has been recorded and not read
    pub fn clear(&mut self) {
        self.look();
        self.core.ring.drop_until(self.core.ring.mark());
    }

    /// record again after pause() (from the time of the call on)
    pub fn start(&self) {
        if !self.core.want() {
            self.core.takes.fetch_add(1, Ordering::AcqRel);
            self.core.want.store(true, Ordering::Release);
            if let Source::Fake(f) = &self.src {
                f.lock().restart();
            }
            self.kick();
        }
    }

    /// stop recording: the device stands still; what was recorded can still be read
    pub fn pause(&self) {
        self.look();
        if self.core.want.swap(false, Ordering::AcqRel) {
            self.core.level.store(0, Ordering::Relaxed);
            self.kick();
        }
    }

    pub fn state(&self) -> CaptureState {
        self.look();
        match self.core.dev.load(Ordering::Acquire) {
            D_STARTING => CaptureState::Starting,
            D_ASKING => CaptureState::Asking,
            D_DENIED => CaptureState::Denied,
            D_LOST => CaptureState::Lost,
            _ if self.core.want() => CaptureState::Running,
            _ => CaptureState::Paused,
        }
    }

    /// how loud it is: the highest sample of the last moments (0 ..= 1, falling slowly), for a meter
    pub fn level(&self) -> f32 {
        self.look();
        f32::from_bits(self.core.level.load(Ordering::Relaxed))
    }

    /// how old the oldest frame read() gives is, about (the ring and the device's own latency; ms)
    pub fn latency_ms(&self) -> f32 {
        self.readable() as f32 * 1000.0 / self.core.rate as f32 + self.core.dev_extra_us.load(Ordering::Relaxed) as f32 / 1000.0
    }

    /// frames recorded so far
    pub fn captured(&self) -> u64 {
        self.look();
        self.core.captured.load(Ordering::Relaxed)
    }

    /// frames lost because the app did not read for half a second
    pub fn overruns(&self) -> u64 {
        self.look();
        self.core.lost.load(Ordering::Relaxed)
    }

    /// the microphone's name ("" not known)
    pub fn device(&self) -> String {
        self.follow();
        self.core.device.lock().clone()
    }

    /// how often the capture followed a new default microphone
    pub fn device_changes(&self) -> u32 {
        self.follow();
        self.core.changes.load(Ordering::Relaxed)
    }

    /// (tests) act as if the default microphone changed (see Stream::test_device_change)
    #[doc(hidden)]
    pub fn test_device_change(&self) {
        self.core.test_change.store(true, Ordering::Release);
        self.kick();
    }

    fn kick(&self) {
        if let Source::Device(Some(d)) = &self.src {
            input::kick(d);
        }
    }

    // the sides that have no thread of their own: the fake's clock; Android's question to the user, and its stream that
    // could not be opened (android_capture.rs tries again, once a second)
    fn look(&self) {
        match &self.src {
            Source::Fake(f) => f.lock().run(),
            Source::Device(Some(d)) => match self.core.dev.load(Ordering::Acquire) {
                D_ASKING => input::kick(d),
                D_LOST if cfg!(target_os = "android") => input::kick(d),
                _ => {}
            },
            Source::Device(None) => {}
        }
    }

    // Android's stream takes another device without telling us (audio.c): it is asked when the app is
    fn follow(&self) {
        match &self.src {
            Source::Device(Some(d)) if cfg!(target_os = "android") => input::kick(d),
            _ => self.look(),
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        if let Source::Device(d) = &mut self.src
            && let Some(d) = d.take()
        {
            input::close(d);
        }
    }
}

impl core::fmt::Debug for Capture {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "Capture({} Hz, {} ch, {:?})", self.core.rate, self.core.channels, self.state())
    }
}

/// a microphone may be here and the app may use it (a quick probe: nothing is opened, the user is not
/// asked, nothing is recorded as refused); false without `audio.input`
pub fn capture_available() -> bool {
    crate::policy::audio_input_granted()
        && match fake_input() {
            Some(what) => what != "none",
            None => input::available(),
        }
}

/// the platform side where there is none
#[cfg(not(any(windows, target_os = "linux", target_arch = "wasm32", target_os = "android", target_vendor = "apple")))]
pub(crate) mod none {
    use super::{AudioError, Sink};
    pub(crate) struct Dev;
    pub(crate) fn open(_sink: Sink, _name: &str) -> Result<Dev, AudioError> {
        Err(AudioError::Unavailable)
    }
    pub(crate) fn kick(_d: &Dev) {}
    pub(crate) fn close(_d: Dev) {}
    pub(crate) fn available() -> bool {
        false
    }
}

// ---------------------------------------------------------------- instead of a microphone (tests)

static SILENT: AtomicU32 = AtomicU32::new(0);

/// while one lives a Capture that opens hears silence unless jfgui_AUDIO_INPUT names more, and nothing else changes.  For
/// the UI's headless runs: set_dry_run would print the system's sounds too, and each ui.beep sets that anew
#[doc(hidden)]
#[must_use = "the silence ends when this is dropped"]
pub struct CaptureSilence(());

impl CaptureSilence {
    pub fn begin() -> CaptureSilence {
        SILENT.fetch_add(1, Ordering::Relaxed);
        CaptureSilence(())
    }
}

impl Drop for CaptureSilence {
    fn drop(&mut self) {
        SILENT.fetch_sub(1, Ordering::Relaxed);
    }
}

// what a Capture hears instead of the device (None: the device)
fn fake_input() -> Option<String> {
    match crate::env("jfgui_AUDIO_INPUT").filter(|v| !v.is_empty()) {
        Some(v) => (v != "device").then_some(v),
        None => (SILENT.load(Ordering::Relaxed) > 0 || super::dry_run()).then(|| String::from("silence")),
    }
}

const FAKE_RATE: u32 = 48_000; // (a WAV file: its own), converted like a device's
const TONE_HZ: f32 = 440.0;
const TONE_AMP: f64 = 0.25;

enum Wave {
    Silence,
    /// the sine's step and phase in turns
    Tone(f64, f64),
    /// interleaved frames with the capture's channels, repeated; the next sample
    Loop(Vec<f32>, usize),
    /// nothing ever comes: the state alone (asking, denied)
    Nothing,
}

/// the fake input: no thread, the frames that are due by the clock are made when the app looks
struct Fake {
    wave: Wave,
    rate: u32,
    sink: Sink,
    from_us: u64,
    made: u64,
}

impl Fake {
    fn new(what: &str, sink: Sink) -> Result<Fake, AudioError> {
        let core = sink.core.clone();
        let (mut dev, mut rate) = (D_RUNNING, FAKE_RATE);
        let wave = match what {
            "silence" => Wave::Silence,
            "none" => return Err(AudioError::Unavailable),
            "asking" | "denied" => {
                dev = if what == "asking" { D_ASKING } else { D_DENIED };
                Wave::Nothing
            }
            _ => match what.strip_prefix("tone") {
                Some(hz) => {
                    let hz = match hz.strip_prefix(':') {
                        Some(n) => n.parse::<f32>().ok().filter(|f| *f > 0.0 && *f < 20_000.0).ok_or(AudioError::Invalid)?,
                        None if hz.is_empty() => TONE_HZ,
                        None => return Err(AudioError::Invalid),
                    };
                    Wave::Tone(hz as f64 / FAKE_RATE as f64, 0.0)
                }
                // (a path is the tester's file, not one the app opens: not under its fs rules)
                None => {
                    let file = if what.contains("://") { crate::read_file(what) } else { crate::read_file_raw(what) };
                    let s = Sound::wav(&file.ok_or(AudioError::Io)?)?;
                    rate = s.rate();
                    Wave::Loop(with_channels(&s, core.channels as usize)?, 0)
                }
            },
        };
        core.set_device(what);
        core.dev.store(dev, Ordering::Release);
        Ok(Fake { wave, rate, sink, from_us: crate::time_us(), made: 0 })
    }

    fn restart(&mut self) {
        (self.from_us, self.made) = (crate::time_us(), 0);
    }

    fn run(&mut self) {
        let core = self.sink.core.clone();
        if !core.want() || matches!(self.wave, Wave::Nothing) {
            return;
        }
        let due = (crate::time_us().saturating_sub(self.from_us) as u128 * self.rate as u128 / 1_000_000) as u64;
        let ch = core.channels as usize;
        // (an app that did not look for long: more than the ring holds is lost anyway)
        let skip = (due - self.made).saturating_sub(self.rate as u64);
        core.lost.fetch_add(skip * core.rate as u64 / self.rate as u64, Ordering::Relaxed);
        self.made += skip;
        while self.made < due {
            // (in the pieces of a device)
            let n = (due - self.made).min(self.rate as u64 / 100) as usize;
            let mut buf = alloc::vec![0.0f32; n * ch];
            for f in buf.chunks_exact_mut(ch) {
                match &mut self.wave {
                    Wave::Tone(step, at) => {
                        f.fill((TONE_AMP * rt::x87::sin(core::f64::consts::TAU * *at)) as f32);
                        *at += *step;
                        if *at >= 1.0 {
                            *at -= 1.0;
                        }
                    }
                    Wave::Loop(v, at) => {
                        f.copy_from_slice(&v[*at..*at + ch]);
                        *at = (*at + ch) % v.len();
                    }
                    Wave::Silence | Wave::Nothing => {}
                }
            }
            self.sink.push(&buf, self.rate);
            self.made += n as u64;
        }
    }
}

// a sound's frames with other channels (several mixed into one, that one copied to all)
fn with_channels(s: &Sound, to: usize) -> Result<Vec<f32>, AudioError> {
    let from = s.channels() as usize;
    let mut v = Vec::with_capacity(s.frames() * to);
    for f in s.samples().chunks_exact(from) {
        if from == to {
            v.extend_from_slice(f);
        } else {
            let m = f.iter().sum::<f32>() / from as f32;
            v.extend(core::iter::repeat_n(m, to));
        }
    }
    if v.is_empty() { Err(AudioError::Format) } else { Ok(v) }
}

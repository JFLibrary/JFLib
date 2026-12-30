// capture -- audiotest --test capture: plat::audio::Capture without a microphone.  Every case names
// its fake input (jfgui_AUDIO_INPUT, or the dry run's silence), so no device is ever opened: what
// is tested is all that lies between the platform and the app -- the ring, the conversion to the
// app's rate, pause, the meter, the states, the refusals, and that the UI's headless runs hear silence
// by themselves.  (Linux) --test capture-server is the app's side of tests/pulse_capture.py, a
// PulseAudio server made up for the test.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use plat::audio::{self, AudioError, Capture, CaptureConfig, CaptureState, capture_available};

use crate::tests::T;

/// open a capture that hears `input`
fn open(input: &str, rate: u32, channels: u16) -> Result<Capture, AudioError> {
    plat::setenv("jfgui_AUDIO_INPUT", Some(input));
    let c = Capture::open(&CaptureConfig { name: "audiotest", ..CaptureConfig::new(rate, channels) });
    plat::setenv("jfgui_AUDIO_INPUT", None);
    c
}

/// read for ms, as an app does each frame: all there is, also after a frame that took long
pub fn hear(c: &mut Capture, ms: u32) -> Vec<f32> {
    let (mut v, mut buf) = (Vec::new(), vec![0.0f32; 4096]);
    let end = plat::time_us() + ms as u64 * 1000;
    loop {
        let over = plat::time_us() >= end;
        loop {
            let n = c.read(&mut buf) * c.channels() as usize;
            v.extend_from_slice(&buf[..n]);
            if n < buf.len() / 2 {
                break;
            }
        }
        if over {
            return v;
        }
        plat::sleep_ms(5);
    }
}

pub fn run(t: &mut T) {
    // whatever the caller set: each case says what it hears
    plat::setenv("jfgui_AUDIO_INPUT", None);
    audio::set_dry_run(true);
    t.check(capture_available(), "capture: a dry run has a microphone");
    match Capture::open(&CaptureConfig::new(48_000, 1)) {
        Ok(mut c) => {
            let v = hear(&mut c, 100);
            t.check(c.device() == "silence" && c.state() == CaptureState::Running, &format!("capture: a dry run hears silence ({:?})", c));
            t.check(v.len() > 2400 && v.iter().all(|x| *x == 0.0) && c.level() == 0.0, &format!("capture: {} frames of it", v.len()));
        }
        Err(e) => t.check(false, &format!("capture: open in a dry run ({e})")),
    }
    tone(t);
    ring(t);
    wav(t);
    refusals(t);
    #[cfg(target_os = "linux")]
    headless(t);
}

/// the tone arrives at the rate asked for, on every channel, at its level
fn tone(t: &mut T) {
    for (rate, channels) in [(48_000u32, 2u16), (16_000, 1), (44_100, 1)] {
        let what = format!("capture: 1 kHz at {rate} Hz, {channels} channel(s)");
        let Ok(mut c) = open("tone:1000", rate, channels) else {
            t.check(false, &what);
            continue;
        };
        let from = plat::time_us();
        let v = hear(&mut c, 400);
        let ms = (plat::time_us() - from) as f32 / 1000.0;
        let (ch, frames) = (channels as usize, v.len() / channels as usize);
        let want = rate as f32 * ms / 1000.0;
        t.check((frames as f32 - want).abs() < want * 0.1, &format!("{what}: {frames} frames in {ms:.0} ms"));
        // (the first 20 ms fill the converter)
        let body = &v[(rate as usize / 50 * ch).min(v.len())..];
        let (at, off) = (audio::level(body, ch, ch - 1, rate, 1000.0), audio::level(body, ch, ch - 1, rate, 1370.0));
        t.check((at - 0.25).abs() < 0.01 && off < 0.01, &format!("{what}: level {at:.3}, {off:.4} beside it"));
        t.check((c.level() - 0.25).abs() < 0.02, &format!("{what}: the meter shows {:.3}", c.level()));
        t.check(c.captured() >= frames as u64 && c.overruns() == 0 && c.rate() == rate && c.channels() == channels, &format!("{what}: nothing lost"));
    }
}

/// pause, start, clear, and an app that does not read for too long
fn ring(t: &mut T) {
    let Ok(mut c) = open("tone", 16_000, 1) else {
        t.check(false, "capture: open a tone");
        return;
    };
    plat::sleep_ms(120);
    t.check(c.readable() > 1200 && c.latency_ms() > 75.0, &format!("capture: {} frames wait, {:.0} ms old", c.readable(), c.latency_ms()));
    c.pause();
    let (waiting, captured) = (c.readable(), c.captured());
    plat::sleep_ms(80);
    t.check(c.state() == CaptureState::Paused && c.captured() == captured && c.level() == 0.0, "capture: paused, nothing is recorded");
    let mut buf = vec![0.0f32; 16_000];
    t.check(waiting > 0 && c.read(&mut buf) == waiting, "capture: what was recorded can still be read");
    let from = plat::time_us();
    c.start();
    let n = hear(&mut c, 100).len();
    let ms = (plat::time_us() - from) as usize / 1000;
    t.check(c.state() == CaptureState::Running && n > 800 && n < (ms + 20) * 16, &format!("capture: started again, from now on ({n} frames in {ms} ms)"));
    plat::sleep_ms(900);
    t.check((8000..11_200).contains(&c.readable()), &format!("capture: the ring holds half a second at least ({} frames)", c.readable()));
    t.check(c.overruns() > 4000, &format!("capture: the rest is counted as lost ({})", c.overruns()));
    c.clear();
    t.check(c.readable() < 1600, "capture: clear drops what waits");
    // whole frames only
    let Ok(mut c) = open("tone", 48_000, 2) else { return };
    plat::sleep_ms(30);
    t.check(c.read(&mut buf[..7]) == 3 && c.read(&mut []) == 0, "capture: read gives whole frames");
    // ... and only those are recorded: a full ring's room is no multiple of three (every channel hears the same)
    let Ok(mut c) = open("tone", 48_000, 3) else { return };
    plat::sleep_ms(1300);
    let mut v = hear(&mut c, 20);
    let lost = c.overruns();
    v.extend(hear(&mut c, 100));
    let whole = v.as_chunks::<3>().0.iter().all(|f| f[0].to_bits() == f[1].to_bits() && f[1].to_bits() == f[2].to_bits());
    t.check(lost > 0 && whole && v.len() > 48_000, &format!("capture: three channels stay apart after {lost} lost frames ({} heard)", v.len() / 3));
    // a new take begins from nothing: 60 ms of loud sound, then silence for long; paused and started in the silence
    let loud = (0..48_000 * 4).map(|i| if i < 2880 { 0.9 } else { 0.0 }).collect();
    let wav = audio::Sound::new(48_000, 1, loud).map(|s| s.to_wav());
    let file = "mem://take.wav";
    let written = wav.is_ok_and(|w| plat::write_file(file, &w));
    let mut before = 0.0;
    let mut take = None;
    // (once more where the machine stood still for so long that the loud part was over before the meter was read)
    for _ in 0..10 {
        take = open(file, 16_000, 1).ok().filter(|_| written);
        plat::sleep_ms(100);
        before = take.as_mut().map_or(0.0, |c| c.level());
        if before > 0.4 {
            break;
        }
    }
    let Some(mut c) = take else {
        t.check(false, "capture: a WAV file of the test's own");
        return;
    };
    c.pause();
    c.clear();
    c.start();
    let v = hear(&mut c, 60);
    t.check(before > 0.4 && c.level() == 0.0 && v.iter().all(|x| *x == 0.0), &format!("capture: nothing of the take before a pause is left in the next one (the meter: {before:.2}, then {:.2})", c.level()));
}

/// a WAV file is heard again and again: the app's chime has one 880 Hz tone at 22,050 Hz
fn wav(t: &mut T) {
    let Ok(mut c) = open("app://klang.wav", 16_000, 1) else {
        t.check(false, "capture: open app://klang.wav");
        return;
    };
    let v = hear(&mut c, 1400);
    let half = v.len() / 2;
    let of = |v: &[f32]| v.chunks_exact(1600).map(|w| audio::level(w, 1, 0, 16_000, 880.0)).fold(0.0f32, f32::max);
    let (a, b) = (of(&v[..half]), of(&v[half..]));
    t.check(a > 0.05 && b > 0.05, &format!("capture: app://klang.wav repeated (880 Hz: {a:.3}, {b:.3})"));
    t.check(open("app://none.wav", 16_000, 1).err() == Some(AudioError::Io), "capture: a missing file");
    t.check(open("app://klang.oga", 16_000, 1).err() == Some(AudioError::Format), "capture: a file that is no WAV");
}

/// the UI's headless runs hear silence before anything else asked for a dry run (no jfgui_AUDIO_*, no ui.beep), and
/// jfgui_AUDIO_INPUT still names more, the device too; nothing but the microphone changes: a Stream and sound() go to
/// the real output (sound() in a dry run says true and prints a line, which --agent-json's stdout cannot have).  On
/// Linux only: $PULSE_SERVER names a server that is not there, so a run that wants the device gets Unavailable and no
/// microphone is opened
#[cfg(target_os = "linux")]
fn headless(t: &mut T) {
    use alloc::rc::Rc;
    use alloc::string::String;
    use core::cell::RefCell;

    fn mic() -> String {
        Capture::open(&CaptureConfig::new(48_000, 1)).map_or_else(|e| format!("{e:?}"), |c| c.device())
    }
    /// opens a capture and a stream in App::init and plays a system sound: what each of them got; then a capture again
    /// after what ui.beep of a window in the same process does
    #[derive(Clone, Default)]
    struct Opens(Rc<RefCell<(String, Option<AudioError>, bool, String)>>);
    impl ui::App for Opens {
        fn init(&mut self, _ui: &mut ui::Ui) -> bool {
            let got = (mic(), audio::Stream::open(&audio::Config::new(48_000, 2)).err(), audio::sound(audio::SOUND_INFO));
            audio::set_dry_run(false);
            *self.0.borrow_mut() = (got.0, got.1, got.2, mic());
            true
        }
        fn frame(&mut self, _ui: &mut ui::Ui) {}
    }

    let names = ["PULSE_SERVER", "jfgui_AUDIO_DRYRUN", "jfgui_AUDIO_INPUT"];
    let saved = names.map(plat::env);
    plat::setenv(names[0], Some("unix:/nonexistent/pulse"));
    plat::setenv(names[1], None);
    for (input, want) in [(None, "silence"), (Some("tone"), "tone"), (Some("device"), "Unavailable")] {
        plat::setenv(names[2], input);
        let check = |t: &mut T, what: &str, run: &dyn Fn(Opens) -> bool| {
            audio::set_dry_run(false);
            let app = Opens::default();
            let ran = run(app.clone());
            let (heard, stream, sound, later) = app.0.take();
            t.check(ran && heard == want, &format!("capture: {what}, jfgui_AUDIO_INPUT {input:?}: hears {heard:?}"));
            t.check(stream == Some(AudioError::Unavailable) && !sound, &format!("capture: {what}: a Stream and sound() still ask for the output ({stream:?}, {sound})"));
            t.check(later == want, &format!("capture: {what}: ... also after a window's ui.beep ({later:?})"));
        };
        check(t, "ui::Runtime::new", &|app| ui::Runtime::new(&crate::DESC, app, &style::STYLE).is_ok());
        if input.is_none() {
            let after = mic();
            t.check(after == "Unavailable", &format!("capture: the runtime is gone: the device again ({after:?})"));
        }
        // (this program's own --script, which has comments only; without one ui::run would open a window.  Its silence
        // stays: the first turn, without an input, comes before it)
        if plat::arg_value("--script").is_some() {
            check(t, "ui::run --script", &|mut app| ui::run(&crate::DESC, &mut app, &style::STYLE) == 0);
        }
    }
    if plat::arg_value("--script").is_none() {
        t.skip("capture: ui::run --script (this run has no --script)");
    }
    audio::set_dry_run(true);
    for (name, value) in names.iter().zip(saved) {
        plat::setenv(name, value.as_deref());
    }
}

/// (Linux) what linux_capture.rs does with the server of tests/pulse_capture.py, and with no other
#[cfg(target_os = "linux")]
pub fn server(t: &mut T) {
    if !plat::env("PULSE_SERVER").is_some_and(|s| s.starts_with("unix:") && s.ends_with("/fake-pulse") && !s.contains(' ')) {
        t.skip("capture-server: run by tests/pulse_capture.py");
        return;
    }
    let speech = CaptureConfig { voice: true, ..CaptureConfig::new(16_000, 1) };
    let mut c = match Capture::open(&speech) {
        Ok(c) => c,
        Err(e) => return t.check(false, &format!("capture-server: open ({e})")),
    };
    let heard = |c: &mut Capture| audio::level(&hear(c, 300), 1, 0, 16_000, 440.0);
    let level = heard(&mut c);
    t.check(c.state() == CaptureState::Running && (level - 0.25).abs() < 0.01, &format!("capture-server: the tone ({level:.3}) from {:?}", c.device()));
    t.check(c.device() == "fake-mic" && c.latency_ms() >= 5.0, "capture-server: the source's name and latency");
    c.pause();
    plat::sleep_ms(100);
    let captured = c.captured();
    plat::sleep_ms(100);
    t.check(c.state() == CaptureState::Paused && c.captured() == captured, "capture-server: paused");
    c.start();
    c.clear();
    let level = heard(&mut c);
    t.check((level - 0.25).abs() < 0.01, &format!("capture-server: started again ({level:.3})"));
    let until = |f: &dyn Fn() -> bool| (0..300).any(|_| f() || { plat::sleep_ms(10); false });
    t.check(until(&|| c.device() == "other-mic") && c.device_changes() == 1, "capture-server: the source moved");
    t.check(until(&|| c.state() == CaptureState::Lost), "capture-server: the stream was killed");
    t.check(until(&|| c.state() == CaptureState::Running) && c.device_changes() == 2, "capture-server: a new one");
    c.clear();
    let level = heard(&mut c);
    t.check((level - 0.25).abs() < 0.01, &format!("capture-server: the tone again ({level:.3})"));
    // paused and started again: now the server moves the stream to what the speakers play, which is louder than the tone
    c.pause();
    plat::sleep_ms(100);
    c.start();
    let (mut most, mut buf) = (0.0f32, [0.0f32; 4096]);
    let lost = (0..300).any(|_| {
        let n = c.read(&mut buf);
        most = buf[..n].iter().fold(most, |m, x| m.max(x.abs()));
        plat::sleep_ms(10);
        c.state() == CaptureState::Lost
    });
    let n = c.read(&mut buf);
    most = buf[..n].iter().fold(most, |m, x| m.max(x.abs()));
    t.check(lost && most > 0.2 && most < 0.3, &format!("capture-server: moved to a monitor: lost, and nothing of the speakers is heard ({most:.3} at most)"));
    t.check(c.device_changes() == 2, &format!("capture-server: ... which is no new microphone ({} changes)", c.device_changes()));
    t.check(until(&|| c.state() == CaptureState::Running) && c.device_changes() == 3 && c.device() == "fake-mic", "capture-server: a microphone again");
    drop(c);
    for (what, e) in [("no access", AudioError::Denied), ("no source", AudioError::Unavailable), ("only a monitor", AudioError::Unavailable)] {
        let r = Capture::open(&speech).err();
        t.check(r == Some(e), &format!("capture-server: {what}: {r:?}"));
    }
}

/// a sound server that hangs (tests/pulse_capture.py: its queue of connections is full, nobody takes one): no sound
/// and no microphone, said soon, and the app goes on
#[cfg(target_os = "linux")]
pub fn stuck_server(t: &mut T) {
    if !plat::env("PULSE_SERVER").is_some_and(|s| s.starts_with("unix:") && s.ends_with("/stuck-pulse") && !s.contains(' ')) {
        t.skip("stuck-server: run by tests/pulse_capture.py");
        return;
    }
    let mut soon = |what: &str, f: &dyn Fn() -> bool| {
        let from = plat::time_us();
        let ok = f();
        let ms = (plat::time_us() - from) / 1000;
        t.check(ok && ms < 5000, &format!("stuck-server: {what} (after {ms} ms)"));
    };
    soon("available() is false", &|| !audio::available());
    soon("a Stream is Unavailable", &|| audio::Stream::open(&audio::Config::new(48_000, 2)).err() == Some(AudioError::Unavailable));
    soon("a Capture is Unavailable", &|| Capture::open(&CaptureConfig::new(16_000, 1)).err() == Some(AudioError::Unavailable));
}

/// no microphone, a question that is open, a user who refuses, nonsense
fn refusals(t: &mut T) {
    t.check(open("none", 48_000, 1).err() == Some(AudioError::Unavailable), "capture: no microphone");
    plat::setenv("jfgui_AUDIO_INPUT", Some("none"));
    t.check(!capture_available(), "capture: capture_available() without a microphone");
    plat::setenv("jfgui_AUDIO_INPUT", None);
    for (input, state) in [("asking", CaptureState::Asking), ("denied", CaptureState::Denied)] {
        let Ok(mut c) = open(input, 48_000, 1) else {
            t.check(false, &format!("capture: open with \"{input}\""));
            continue;
        };
        let v = hear(&mut c, 60);
        t.check(c.state() == state && v.is_empty() && c.captured() == 0, &format!("capture: {:?}: nothing is heard", c.state()));
    }
    for (rate, channels) in [(7999, 1), (192_001, 1), (48_000, 0), (48_000, 9)] {
        t.check(open("silence", rate, channels).err() == Some(AudioError::Invalid), &format!("capture: {rate} Hz, {channels} channel(s) refused"));
    }
    t.check(open("tone:abc", 48_000, 1).err() == Some(AudioError::Invalid), "capture: a tone without a number");
}

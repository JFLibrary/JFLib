// room -- audiotest --test hear / listen: the real loudspeaker and the real microphone, through the air
//
//   --test hear     this device plays quiet tones and hears itself: a stream that goes on while the microphone
//                   opens and closes, the room before, a tone at its frequency (Goertzel level against the room and
//                   against a frequency nobody plays), the quiet after it, play(), a system sound, the microphone
//                   as speech for a call (its echo canceller takes the tone out: shown, not judged), a stream again
//                   when no microphone is open any more.  No microphone or no output: SKIP
//   --test listen [--seconds N]   only hears, for N seconds (20): the levels of the tones that --test play plays on
//                   another machine beside this one, four times a second, the highest at the end
//
// Both open the microphone, so no script starts them (tests/*.uis): only a person does, or a tool on a test
// device.  The system asks for the permission the first time; both wait a minute for the answer.  What the
// microphone hears is measured and dropped, never written anywhere.

use alloc::format;
use alloc::vec::Vec;

use plat::audio::{self, AudioError, Capture, CaptureConfig, CaptureState, Config, Sound, State, Stream};

use crate::capture::hear;
use crate::tests::{T, peak_level, wait_for};

const RATE: u32 = 48_000;
/// the tones' amplitude (-14 dBFS: through the air, over the noise of a room)
const LOUD: f32 = 0.2;
/// a frequency that nothing here plays
const BESIDE: f32 = 1870.0;

/// the microphone, recording (None: said why)
fn microphone(t: &mut T, what: &str, voice: bool) -> Option<Capture> {
    let c = match Capture::open(&CaptureConfig { name: "audiotest", voice, ..CaptureConfig::new(RATE, 1) }) {
        Ok(c) => c,
        Err(AudioError::Unavailable) => {
            t.skip(&format!("{what}: no microphone here"));
            return None;
        }
        Err(e) => {
            t.check(false, &format!("{what}: the microphone opens ({e})"));
            return None;
        }
    };
    if c.state() == CaptureState::Asking {
        t.info("the system asks for the microphone: please answer on the device");
    }
    wait_for(60_000, || !matches!(c.state(), CaptureState::Asking | CaptureState::Starting));
    let runs = c.state() == CaptureState::Running && wait_for(3000, || c.captured() > 0);
    t.check(runs, &format!("{what}: the microphone records ({c:?})"));
    runs.then_some(c)
}

fn sine(freq: f32, ms: u32) -> Vec<f32> {
    let n = (RATE as u64 * ms as u64 / 1000) as usize;
    // (10 ms up and down: no clicks)
    let ramp = |i: usize| (i.min(n - i) as f32 / 480.0).min(1.0);
    (0..n).map(|i| LOUD * ramp(i) * rt::x87::sin(2.0 * core::f64::consts::PI * freq as f64 * i as f64 / RATE as f64) as f32).collect()
}

/// a stream that plays freq (0: silence) until it is dropped
fn tone(freq: f32) -> Result<Stream, AudioError> {
    let mut i = 0u64;
    Stream::open_fill(&Config { rate: RATE, channels: 1, latency_ms: 40, name: "audiotest" }, move |buf: &mut [f32]| {
        for s in buf.iter_mut() {
            *s = if freq > 0.0 { LOUD * rt::x87::sin(2.0 * core::f64::consts::PI * freq as f64 * i as f64 / RATE as f64) as f32 } else { 0.0 };
            i += 1;
        }
        true
    })
}

fn level(v: &[f32], freq: f32) -> f32 {
    audio::level(v, 1, 0, RATE, freq)
}

/// the loudest 50 ms
fn loudest(v: &[f32]) -> f32 {
    v.chunks(2400).map(|c| rt::fx::sqrt(c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32)).fold(0.0, f32::max)
}

/// a stream plays on: frames go out for a second
fn goes_on(t: &mut T, s: &Stream, what: &str) {
    // (iOS changes the session for the microphone: a unit that stands still is started again after 1.5 s)
    let gap = plat::time_us();
    let from = s.played();
    let again = wait_for(4000, || s.played() > from + RATE as u64 / 10);
    let ms = (plat::time_us() - gap) / 1000;
    let (from, start) = (s.played(), plat::time_us());
    plat::sleep_ms(1000);
    let rate = (s.played() - from) as f32 * 1e6 / (plat::time_us() - start) as f32;
    t.check(again && s.state() == State::Playing && (rate / RATE as f32 - 1.0).abs() < 0.1, &format!("hear: a stream goes on {what}: {rate:.0} frames a second, 100 ms of it after {ms} ms, on \"{}\"", s.device()));
}

pub fn hear_itself(t: &mut T) {
    if !audio::available() {
        t.skip("hear: no output device here");
        return;
    }
    let before = tone(0.0).ok();
    let Some(mut c) = microphone(t, "hear", false) else { return };
    t.info(&format!("microphone \"{}\", latency {:.0} ms", c.device(), c.latency_ms()));
    if let Some(s) = &before {
        goes_on(t, s, "while the microphone opens");
    }
    plat::sleep_ms(300);
    c.clear();
    let room = hear(&mut c, 600);
    let (quiet, noise) = (level(&room, 1234.0), loudest(&room));
    t.check(room.iter().any(|x| *x != 0.0), &format!("hear: the room is not digital silence (loudest 50 ms: {noise:.5})"));

    // a stream
    match tone(1234.0) {
        Ok(s) => {
            plat::sleep_ms(400);
            c.clear();
            let v = hear(&mut c, 600);
            let (on, beside) = (level(&v, 1234.0), level(&v, BESIDE));
            t.check(!c.device().is_empty() && c.device() != s.device(), &format!("hear: the microphone has a name of its own (\"{}\", the output \"{}\")", c.device(), s.device()));
            t.check(on > 1e-4 && on > quiet * 8.0 && on > beside * 8.0, &format!("hear: 1234 Hz from the loudspeaker: {on:.5}, the room before {quiet:.6}, {beside:.6} beside it, on \"{}\"", s.device()));
            drop(s);
            plat::sleep_ms(500);
            c.clear();
            let off = level(&hear(&mut c, 400), 1234.0);
            t.check(off < on / 4.0, &format!("hear: quiet again after the stream: {off:.6}"));
        }
        Err(e) => t.check(false, &format!("hear: a stream opens ({e})")),
    }

    // a sound through the mixer
    c.clear();
    let v = Sound::new(RATE, 1, sine(777.0, 700)).and_then(|s| audio::play(&s));
    let heard = hear(&mut c, 1300);
    let (on, beside) = (peak_level(&heard, 1, RATE, 777.0), peak_level(&heard, 1, RATE, BESIDE));
    t.check(v.is_ok() && on > 1e-4 && on > beside * 4.0, &format!("hear: play() of 777 Hz: {on:.5}, {beside:.6} beside it"));

    // the system's sound (a quiet system plays none)
    c.clear();
    if audio::sound(audio::SOUND_WARNING) {
        let loud = loudest(&hear(&mut c, 1200));
        t.check(loud > noise * 2.0, &format!("hear: the system's warning: loudest 50 ms {loud:.5}, the room {noise:.5}"));
    } else {
        t.skip("hear: the system plays no warning (switched off, or none here)");
    }
    drop(c);
    if let Some(s) = &before {
        goes_on(t, s, "when the microphone has closed");
    }

    // speech for a call
    if let Some(mut c) = microphone(t, "hear: voice", true) {
        plat::sleep_ms(500);
        c.clear();
        let any = hear(&mut c, 500).iter().any(|x| *x != 0.0);
        t.check(any, "hear: voice: the room is not digital silence");
        if let Some(s) = &before {
            goes_on(t, s, "beside a call's microphone");
        }
        if let Ok(_s) = tone(1234.0) {
            plat::sleep_ms(1500); // (the canceller learns)
            c.clear();
            let v = hear(&mut c, 600);
            t.info(&format!("voice: the own tone of 1234 Hz is left at {:.5} (without voice see above)", level(&v, 1234.0)));
        }
    }
    drop(before);
    match tone(0.0) {
        Ok(s) => goes_on(t, &s, "opened after the last microphone"),
        Err(e) => t.check(false, &format!("hear: a stream opens after the last microphone ({e})")),
    }
}

pub fn listen(t: &mut T) {
    let seconds = plat::arg_value("--seconds").and_then(|s| s.parse::<u32>().ok()).unwrap_or(20).clamp(1, 300);
    let Some(mut c) = microphone(t, "listen", false) else { return };
    t.info(&format!("microphone \"{}\": listening for {seconds} s", c.device()));
    const TONES: [f32; 3] = [1234.0, 777.0, BESIDE];
    let mut top = [0.0f32; 4];
    c.clear();
    for i in 0..seconds * 4 {
        let v = hear(&mut c, 250);
        let now = [level(&v, TONES[0]), level(&v, TONES[1]), level(&v, TONES[2]), loudest(&v)];
        for (a, b) in top.iter_mut().zip(now) {
            *a = a.max(b);
        }
        t.info(&format!("{:6.2} s: 1234 Hz {:.5}, 777 Hz {:.5}, beside {:.5}, loudest {:.5}", i as f32 / 4.0, now[0], now[1], now[2], now[3]));
    }
    t.info(&format!("highest: 1234 Hz {:.5}, 777 Hz {:.5}, beside {:.5}, loudest {:.5}", top[0], top[1], top[2], top[3]));
}

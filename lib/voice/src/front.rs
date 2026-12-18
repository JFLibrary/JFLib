// front -- what happens between the microphone and the encoder: rumble out, an even level, is somebody speaking?
//
//   Front::new(FrontConfig)
//   front.run(&mut [f32; FRAME]) -> Heard { speech, input_db, output_db, gain_db }
//
// The background is learnt by itself (the quietest of the last moments), speech is what stands out of it by
// threshold_db and has its energy where speech has it, and stays on for 240 ms after the last sound, so that the
// end of a word is not cut off.  The level control listens to speech only, so it does not pull up the
// background in a pause.  No echo canceller and no noise suppression: the system has those
// (plat::audio::CaptureConfig::voice).

use crate::math;
use crate::{FRAME, RATE};

/// how the microphone's sound is treated
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrontConfig {
    /// a fixed gain first (dB)
    pub gain_db: f32,
    /// bring speech to target_db by itself
    pub auto_gain: bool,
    /// the level speech is brought to (dB below full scale, rms)
    pub target_db: f32,
    /// auto_gain raises and lowers by this much at most (dB)
    pub max_gain_db: f32,
    /// speech is this much louder than the background (dB)
    pub threshold_db: f32,
}

impl FrontConfig {
    pub const DEFAULT: FrontConfig = FrontConfig { gain_db: 0.0, auto_gain: true, target_db: -20.0, max_gain_db: 24.0, threshold_db: 8.0 };
}

impl Default for FrontConfig {
    fn default() -> Self {
        FrontConfig::DEFAULT
    }
}

/// what Front::run found in a frame (levels: dB below full scale, rms; -100 is silence)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub speech: bool,
    /// before the level control
    pub input_db: f32,
    /// after it
    pub output_db: f32,
    pub gain_db: f32,
}

/// frames speech stays on after the last one that was
const HANG: u32 = 12;
/// the quietest speech there is (dB)
const QUIETEST: f32 = -62.0;
/// the background is never thought louder than this (dB)
const LOUDEST_FLOOR: f32 = -30.0;

/// the microphone's side of a speaker
#[derive(Clone)]
pub struct Front {
    /// may be changed at any time
    pub config: FrontConfig,
    cut: [Biquad; 2],
    mid: Biquad,
    high: Biquad,
    /// the background's level, and the quietest frame of the window it follows (dB)
    floor: f32,
    quietest: f32,
    frames: u32,
    /// the level of speech (dB), the gain wanted (dB) and the one in use
    speech_db: f32,
    gain_db: f32,
    gain: f32,
    hang: u32,
    loud_frames: u32,
}

impl Front {
    pub fn new(config: FrontConfig) -> Front {
        Front {
            config,
            // a Butterworth high-pass of fourth order at 90 Hz
            cut: [Biquad::high_pass(90.0, 0.541_2), Biquad::high_pass(90.0, 1.306_6)],
            mid: Biquad::band_pass(700.0, 0.6),
            high: Biquad::high_pass(3500.0, 0.707),
            floor: -60.0,
            quietest: 0.0,
            frames: 0,
            speech_db: -26.0,
            gain_db: 0.0,
            gain: 1.0,
            hang: 0,
            loud_frames: 0,
        }
    }

    /// treat 20 ms in place
    pub fn run(&mut self, x: &mut [f32; FRAME]) -> Heard {
        let cfg = self.config;
        let manual = math::from_db(finite(cfg.gain_db, 0.0).clamp(-40.0, 40.0));
        let (mut mid, mut high) = (0.0f32, 0.0f32);
        for v in x.iter_mut() {
            let s = if v.is_finite() { v.clamp(-1.0, 1.0) * manual } else { 0.0 };
            let s = self.cut[0].run(s);
            *v = self.cut[1].run(s);
            mid += square(self.mid.run(*v));
            high += square(self.high.run(*v));
        }
        let level = math::db(math::rms(x));
        let speech = self.speech(level, mid > 0.04 * high);
        let target = math::from_db(self.level_control(level, speech));
        let step = (target - self.gain) / FRAME as f32;
        for v in x.iter_mut() {
            self.gain += step;
            *v = limit(*v * self.gain);
        }
        self.gain = target;
        Heard { speech, input_db: level, output_db: math::db(math::rms(x)), gain_db: self.gain_db }
    }

    /// speech in a frame of this level; like_speech: not mostly hiss
    fn speech(&mut self, level: f32, like_speech: bool) -> bool {
        // the background: the first 200 ms, then the quietest of each 1.5 s; up slowly, down at once
        self.frames += 1;
        if self.frames <= 10 {
            let l = level.min(-35.0);
            self.floor = if self.frames == 1 { l } else { self.floor + 0.5 * (l - self.floor) };
        }
        if level < self.floor {
            self.floor += 0.4 * (level - self.floor);
        }
        self.quietest = self.quietest.min(level);
        if self.frames.is_multiple_of(75) {
            self.floor += (self.quietest - self.floor).clamp(-20.0, 6.0);
            self.quietest = level;
        }
        let over = level - self.floor.clamp(-90.0, LOUDEST_FLOOR) - self.config.threshold_db;
        if over > 0.0 && level > QUIETEST && like_speech {
            self.loud_frames += 1;
            // a single frame is a click, unless it is loud
            if self.loud_frames >= 2 || over > 10.0 {
                self.hang = HANG;
            }
        } else {
            self.loud_frames = 0;
            self.hang = self.hang.saturating_sub(1);
        }
        self.hang > 0
    }

    /// the gain for the frame (dB)
    fn level_control(&mut self, level: f32, speech: bool) -> f32 {
        if speech && self.loud_frames > 0 {
            let k = if level > self.speech_db { 0.25 } else { 0.03 };
            self.speech_db += k * (level - self.speech_db);
        }
        // (settings the app may change at any time: one that is no number counts as its default, nothing stays NaN)
        let most = finite(self.config.max_gain_db, FrontConfig::DEFAULT.max_gain_db).clamp(0.0, 40.0);
        let target = finite(self.config.target_db, FrontConfig::DEFAULT.target_db);
        let want = if self.config.auto_gain { (target - self.speech_db).clamp(-most, most) } else { 0.0 };
        let k = if want < self.gain_db { 0.3 } else { 0.06 };
        self.gain_db += k * (want - self.gain_db);
        self.gain_db
    }
}

fn square(x: f32) -> f32 {
    x * x
}

fn finite(v: f32, instead: f32) -> f32 {
    if v.is_finite() { v } else { instead }
}

/// as it is up to 0.7, then bent towards 1
pub(crate) fn limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.7 {
        return x;
    }
    // (0.3 * over / (1 + over) with over = (a - 0.7) / 0.3, without the quotient that overflows for huge a)
    let excess = a - 0.7;
    (0.7 + 0.3 * excess / (0.3 + excess)).copysign(x)
}

/// a filter of second order (transposed direct form II) at RATE
#[derive(Clone)]
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    fn new(freq: f64, q: f32, b: impl Fn(f32, f32) -> [f32; 3]) -> Biquad {
        let (s, c) = math::sin_cos(core::f64::consts::TAU * freq / RATE as f64);
        let alpha = s / (2.0 * q);
        let n = 1.0 / (1.0 + alpha);
        Biquad { b: b(c, alpha).map(|b| b * n), a: [-2.0 * c * n, (1.0 - alpha) * n], z: [0.0; 2] }
    }

    fn high_pass(freq: f64, q: f32) -> Biquad {
        Biquad::new(freq, q, |c, _| [(1.0 + c) * 0.5, -(1.0 + c), (1.0 + c) * 0.5])
    }

    fn band_pass(freq: f64, q: f32) -> Biquad {
        Biquad::new(freq, q, |_, alpha| [alpha, 0.0, -alpha])
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        // (numbers too small for anything but slow arithmetic end here)
        let settle = |z: f32| if z.abs() < 1.0e-20 { 0.0 } else { z };
        self.z = [settle(self.b[1] * x - self.a[0] * y + self.z[1]), settle(self.b[2] * x - self.a[1] * y)];
        y
    }
}

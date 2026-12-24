// say -- a synthetic voice for the tests: glottal pulses and hiss through resonances that glide from
// sound to sound (a formant synthesiser), so that no recording of a person is needed anywhere.  It is
// meant to have what a codec and a speech detector meet -- melody, formants, hiss, bursts, pauses --
// not to sound pleasant.
//
//   say(&Speaker, "h a l o:' ,") -> 16 kHz samples, the loudest 0.6.  Sounds are separated by blanks
//   (German ones, after SAMPA, see PHONES); `,` is a short and `.` a long pause, a ' stresses a vowel

use alloc::vec::Vec;

use rt::x87::{cos, exp2};

use crate::Noise;

/// "Hallo, hörst du mich? Eins, zwei, drei, vier, fünf."
pub const HELLO: &str = "h a l o:' , h 2:' 6 s t d u: m I C . aI' n s , t s v aI' , d R aI' , f i:' 6 , f y:' n f .";
/// "Guten Morgen, wie geht es? Das Wetter ist schön."
pub const MORNING: &str = "g u:' t @ n m O' 6 g @ n , v i: g e:' t E s . d a s v E' t 6 I S t S 2:' n .";
/// "Acht Katzen machen Krach. Bis gleich."
pub const CATS: &str = "a' x t k a' t s @ n m a' x @ n k R a' x . b I s g l aI' C .";

#[derive(Clone, Copy)]
pub struct Speaker {
    /// the average pitch (Hz)
    pub pitch: f32,
    /// the resonances relative to a man's
    pub tract: f32,
    /// breath in the voice (0 .. 1)
    pub breath: f32,
    /// speed (1 is normal)
    pub rate: f32,
    pub seed: u32,
}

pub const MAN: Speaker = Speaker { pitch: 112.0, tract: 1.0, breath: 0.12, rate: 1.0, seed: 1 };
pub const WOMAN: Speaker = Speaker { pitch: 208.0, tract: 1.16, breath: 0.2, rate: 1.05, seed: 2 };
/// deep, hoarse and slow
pub const HOARSE: Speaker = Speaker { pitch: 84.0, tract: 0.95, breath: 0.45, rate: 0.9, seed: 3 };

/// a sound: its resonances (Hz), duration (ms), the strength of the voice and of the hiss, the hiss' middle
/// and width (Hz), how long the mouth is closed before it (ms)
struct Phone(&'static str, [f32; 3], f32, f32, f32, [f32; 2], f32);

const fn vowel(name: &'static str, f1: f32, f2: f32, f3: f32, ms: f32) -> Phone {
    Phone(name, [f1, f2, f3], ms, 1.0, 0.0, [1000.0, 1000.0], 0.0)
}

/// rounded textbook averages of a man's speech
const PHONES: [Phone; 34] = [
    vowel("a", 700.0, 1300.0, 2500.0, 85.0),
    vowel("aI2", 380.0, 1950.0, 2600.0, 80.0), // (the second half of aI)
    vowel("e:", 370.0, 2150.0, 2750.0, 130.0),
    vowel("E", 530.0, 1800.0, 2500.0, 80.0),
    vowel("i:", 280.0, 2250.0, 3000.0, 125.0),
    vowel("I", 380.0, 1950.0, 2550.0, 70.0),
    vowel("o:", 390.0, 750.0, 2400.0, 130.0),
    vowel("O", 560.0, 1000.0, 2450.0, 80.0),
    vowel("u:", 300.0, 750.0, 2300.0, 125.0),
    vowel("y:", 290.0, 1700.0, 2150.0, 125.0),
    vowel("2:", 380.0, 1450.0, 2200.0, 130.0),
    vowel("@", 450.0, 1500.0, 2450.0, 50.0),
    vowel("6", 620.0, 1300.0, 2400.0, 75.0),
    Phone("m", [260.0, 1050.0, 2200.0], 70.0, 0.42, 0.0, [1000.0, 500.0], 0.0),
    Phone("n", [260.0, 1450.0, 2450.0], 65.0, 0.42, 0.0, [1000.0, 500.0], 0.0),
    Phone("N", [270.0, 2000.0, 2600.0], 75.0, 0.40, 0.0, [1000.0, 500.0], 0.0),
    Phone("l", [330.0, 1400.0, 2700.0], 55.0, 0.60, 0.0, [1000.0, 500.0], 0.0),
    Phone("R", [450.0, 1150.0, 2300.0], 55.0, 0.50, 0.08, [1300.0, 900.0], 0.0),
    Phone("j", [280.0, 2200.0, 2900.0], 55.0, 0.60, 0.03, [3000.0, 1500.0], 0.0),
    Phone("v", [300.0, 1150.0, 2300.0], 60.0, 0.38, 0.06, [4500.0, 4000.0], 0.0),
    Phone("z", [280.0, 1600.0, 2500.0], 70.0, 0.32, 0.16, [5800.0, 2200.0], 0.0),
    Phone("f", [350.0, 1100.0, 2300.0], 95.0, 0.0, 0.11, [4800.0, 5000.0], 0.0),
    Phone("s", [350.0, 1600.0, 2500.0], 100.0, 0.0, 0.26, [5900.0, 2200.0], 0.0),
    Phone("S", [350.0, 1700.0, 2500.0], 105.0, 0.0, 0.28, [3100.0, 1700.0], 0.0),
    Phone("C", [300.0, 2000.0, 2800.0], 85.0, 0.0, 0.18, [3600.0, 1800.0], 0.0),
    Phone("x", [500.0, 1200.0, 2400.0], 85.0, 0.0, 0.17, [1500.0, 1100.0], 0.0),
    Phone("h", [550.0, 1500.0, 2500.0], 55.0, 0.0, 0.07, [1600.0, 2200.0], 0.0),
    Phone("p", [400.0, 1000.0, 2200.0], 28.0, 0.0, 0.22, [1100.0, 1500.0], 60.0),
    Phone("t", [400.0, 1700.0, 2600.0], 32.0, 0.0, 0.28, [4300.0, 2600.0], 55.0),
    Phone("k", [400.0, 1800.0, 2400.0], 34.0, 0.0, 0.26, [2100.0, 1200.0], 55.0),
    Phone("b", [350.0, 1000.0, 2200.0], 16.0, 0.35, 0.08, [900.0, 1200.0], 45.0),
    Phone("d", [350.0, 1700.0, 2600.0], 18.0, 0.35, 0.10, [3800.0, 2500.0], 42.0),
    Phone("g", [350.0, 1900.0, 2400.0], 20.0, 0.35, 0.10, [2000.0, 1200.0], 42.0),
    Phone("_", [450.0, 1500.0, 2450.0], 0.0, 0.0, 0.0, [1000.0, 1000.0], 0.0),
];

/// what sounds during a millisecond
#[derive(Clone, Copy)]
struct Step {
    f: [f32; 3],
    voice: f32,
    hiss: f32,
    hiss_at: [f32; 2],
    /// the hiss comes at once (a stop's release)
    burst: bool,
    pitch: f32,
}

pub fn say(who: &Speaker, text: &str) -> Vec<f32> {
    render(who, &plan(who, text))
}

fn plan(who: &Speaker, text: &str) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    let mut push = |step: Step, ms: f32| steps.extend(core::iter::repeat_n(step, (ms / who.rate) as usize));
    let words = text.split(' ').count() as f32;
    let mut f = [450.0, 1500.0, 2450.0];
    for (i, word) in text.split(' ').enumerate() {
        // the melody falls through the sentence, stress lifts it
        let fall = 1.12 - 0.26 * i as f32 / words;
        let quiet = Step { f, voice: 0.0, hiss: 0.0, hiss_at: [1000.0, 1000.0], burst: false, pitch: fall };
        if word == "," || word == "." {
            push(quiet, if word == "," { 130.0 } else { 320.0 });
            continue;
        }
        let (name, stress) = match word.strip_suffix('\'') {
            Some(n) => (n, true),
            None => (word, false),
        };
        let (one, two) = if name == "aI" { ("a", "aI2") } else { (name, "") };
        for p in [one, two].iter().filter_map(|name| PHONES.iter().find(|p| p.0 == *name)) {
            f = p.1;
            let on = Step { f, hiss_at: p.5, burst: p.6 > 0.0, pitch: fall * if stress { 1.13 } else { 1.0 }, ..quiet };
            push(Step { voice: p.3 * 0.18, ..on }, p.6); // (a voiced stop hums while it is closed)
            push(Step { voice: p.3 * if stress { 1.2 } else { 1.0 }, hiss: p.4, ..on }, p.2 * if stress { 1.35 } else { 1.0 });
        }
    }
    steps.extend(steps.last().map(|s| Step { voice: 0.0, hiss: 0.0, ..*s }).into_iter().cycle().take(60));
    steps
}

/// a resonance of two poles, gain 1 at 0 Hz
#[derive(Clone, Copy, Default)]
struct Resonance {
    a: f32,
    b: f32,
    c: f32,
    z: [f32; 2],
}

impl Resonance {
    fn set(&mut self, f: f32, width: f32) {
        use core::f64::consts::{LOG2_E, PI, TAU};
        let r = exp2(-PI * width as f64 / 16_000.0 * LOG2_E);
        self.c = (-r * r) as f32;
        self.b = (2.0 * r * cos(TAU * f.min(7600.0) as f64 / 16_000.0)) as f32;
        self.a = 1.0 - self.b - self.c;
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.z[0] + self.c * self.z[1];
        self.z = [y, self.z[0]];
        y
    }
}

fn render(who: &Speaker, steps: &[Step]) -> Vec<f32> {
    let mut noise = Noise::new(who.seed);
    let mut out: Vec<f32> = Vec::with_capacity(steps.len() * 16);
    let Some(first) = steps.first() else { return out };
    let (mut now, mut tract, mut hiss) = (Step { voice: 0.0, hiss: 0.0, ..*first }, [Resonance::default(); 5], Resonance::default());
    let (mut phase, mut wobble, mut period, mut flow_before, mut before) = (0.0f32, 0.0f32, 1.0f32, 0.0f32, [0.0f32; 2]);
    for s in steps {
        // the mouth moves with time constants of about 15 ms, the voice starts and stops a little faster
        for (f, to) in now.f.iter_mut().zip(s.f) {
            *f += (to - *f) * 0.065;
        }
        now.voice += (s.voice - now.voice) * 0.11;
        now.hiss += (s.hiss - now.hiss) * if s.burst { 0.6 } else { 0.10 };
        now.pitch += (s.pitch - now.pitch) * 0.03;
        wobble += (noise.even() * 0.05 - wobble) * 0.02;
        let at = [now.f[0], now.f[1], now.f[2], 3500.0, 4500.0];
        for ((t, f), width) in tract.iter_mut().zip(at).zip([70.0, 90.0, 130.0, 220.0, 300.0]) {
            t.set(f * who.tract, width);
        }
        if s.hiss > 0.0 {
            hiss.set(s.hiss_at[0], s.hiss_at[1]);
            hiss.a = 0.5 + 0.5 * hiss.c; // (gain 1 at the resonance, see below)
        }
        for _ in 0..16 {
            phase += who.pitch * now.pitch * (1.0 + wobble) * period / 16_000.0;
            if phase >= 1.0 {
                phase -= 1.0;
                period = 1.0 + 0.008 * noise.gauss();
            }
            // the air through the vocal folds: they open slowly and close fast
            let half = |x: f32| cos(core::f64::consts::PI * x as f64) as f32;
            let flow = if phase < 0.42 {
                0.5 - 0.5 * half(phase / 0.42)
            } else if phase < 0.60 {
                half((phase - 0.42) / 0.36)
            } else {
                0.0
            };
            let air = noise.gauss() * who.breath * 0.10 * (0.3 + flow);
            let voice = ((flow - flow_before) * 6.0 + air) * now.voice;
            flow_before = flow;
            // (the noise less the one two samples before: a band, nothing at 0 Hz and at 8 kHz)
            let n = noise.gauss();
            let hiss = hiss.run(n - before[1]) * now.hiss;
            before = [n, before[0]];
            out.push(0.30 * tract.iter_mut().fold(voice, |x, t| t.run(x)) + 0.55 * hiss);
        }
    }
    let peak = out.iter().fold(1.0e-6f32, |m, v| m.max(v.abs()));
    out.iter_mut().for_each(|v| *v *= 0.6 / peak);
    out
}

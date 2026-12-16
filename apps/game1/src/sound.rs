// sound -- game 1's sounds: a small synthesiser that computes every sound once at the start (the user's decision of
// 2026-12-03: no downloads, no recordings), and a player over lib/game's spatial audio
//
//   Cue              what can be heard: Shot(weapon), Explosion, Impact, Hit, .. (Cue::ALL every one, spec() its name,
//                    levels, reach and class)
//   Bank::render     every cue as 48 kHz mono samples; only + - x / (envelopes and waves below), xorshift noise with a
//                    fixed seed: the same samples on every target (the group "sound" keeps their checksum)
//   Player           play(cue, at): at None is the own ear's (not spatial), at Some(place) comes from there;
//                    update(dt, listener, mixer) once a frame starts and moves the voices; None: no output (scripts,
//                    --mute): nothing is started at all
//   Volumes          overall, effects, menu in percent; 0 is silent (no voice is started for it)
//   write_files      `game1 --sounds DIR`: every cue as a WAV file, a fight of 16 figures and liste.txt
//
// Many voices.  A place in the world has at most MAX_WORLD voices, of a class at most Class::max() (8 shots, 5 steps,
// 5 impacts, ..): when a class is full, a new sound takes the place of the one that has the least left to say (its
// gain where the listener stands times the loudest sample still to come), or is left out when it would be quieter than
// that.  What is quieter than INAUDIBLE is not started.  The sum stays below CEILING: every cue knows the loudest sample
// left after each 10 ms, and from the voices' gains times that the player knows how loud both channels can get: the own
// sounds add up as they are (there are few), the world's as independent noise does, with SPREAD times the root of the
// squares (the same cue started in the same frame adds up), never more than their plain sum.  The own sounds together
// stay within OWN_ROOM, the world's within what they leave below CEILING: their master goes down at once when more
// comes and comes back within about a second.  So the own shot and the hit marker stay audible in a fight, and near
// shots win against far ones.  (The mixer's clamp at 1 remains behind it; the group "sound" never reaches it.)
//
// The device.  plat's mixer opens it with the first sound and closes it after 2 s of silence; opening takes tens of
// milliseconds, so while a room is on (keep) a silent voice holds it open.  Without a device or the permission every
// start fails: the player then tries again after 5 s, then 10, 20, .. at most 60.  In the browser the page may sound
// only after a press: the start menu is silent until its first click, and plat resumes the page's audio then.  A device
// that stands (a suspended page, an unplugged one) does not end the silent voice: then nothing is started and what
// waits is dropped until it ends (within a second of the device's return), so nothing sounds late or all at once.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::audio::{gains, Attenuation, Emitter, Mixer, Rolloff, SpatialAudio, Voice};
use game::{Entity, Pose, Vec3, View, World};
use plat::audio::Sound;

use crate::Rng;

/// the samples' rate: the mixer's (no conversion)
pub const RATE: u32 = 48_000;
/// the sum of both channels stays below this
pub const CEILING: f64 = 0.95;
/// the own sounds together take at most this of it
const OWN_ROOM: f64 = 0.55;
/// how far independent voices reach above the root of their squares
const SPREAD: f64 = 1.6;
/// voices at places in the world, voices of the own ear
pub const MAX_WORLD: usize = 24;
pub const MAX_OWN: usize = 8;
/// a sound whose gain at the listener is below this is not started (-48 dB)
const INAUDIBLE: f64 = 0.004;
/// the same sound again within this time is the same event at the own ear, and at a place closer than NEAR to the first
/// (the pellets of one shot: one impact, one hit marker)
const SAME: f64 = 0.03;
const NEAR: f64 = 1.5;
/// how long after its start a voice may first be mixed (s; the mixer tops its buffer up every 10 to 20 ms): it counts as
/// this much younger in the bound
const LATE: f64 = 0.04;
/// a silent voice (a second long) still there after this time (s): the device stands
const STANDS: f64 = 1.5;
/// the blocks of the bound (samples)
const BLOCK: usize = 480;

/// what can be heard
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// a shot of weapon 0 Funkenwerfer, 1 Streuer, 2 Werfer, 3 Präzisionsgewehr (others: 0)
    Shot(u8),
    Explosion,
    /// a shot met the map
    Impact,
    /// the own shot hit (only the shooter), on the head, and ended somebody
    Hit,
    HeadHit,
    Kill,
    /// the own figure was hurt
    Hurt,
    /// a figure was ended, came back
    Death,
    Spawn,
    /// a step, left and right by turns
    Step(u8),
    Jump,
    Land,
    ReloadStart,
    ReloadEnd,
    /// the trigger without a round
    Empty,
    /// another weapon in the hand
    Switch,
    /// a button of the menus
    Click,
}

/// the voices that crowd each other out
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Shot,
    Blast,
    Impact,
    Step,
    Other,
}

impl Class {
    /// voices of the class at places in the world
    pub const fn max(self) -> usize {
        match self {
            Class::Shot => 8,
            Class::Blast => 4,
            Class::Impact | Class::Step => 5,
            Class::Other => 6,
        }
    }
}

/// a cue's numbers
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// the name of its WAV file
    pub name: &'static str,
    /// what it is (liste.txt)
    pub what: &'static str,
    /// its length (ms)
    pub ms: u32,
    /// the gain at the own ear, and at a place in the world within `att.near`
    pub own: f32,
    pub world: f32,
    pub att: Attenuation,
    pub class: Class,
}

const fn inverse(near: f64, far: f64) -> Attenuation {
    Attenuation { near, far, rolloff: Rolloff::Inverse(1.0) }
}

impl Cue {
    /// every cue
    pub const ALL: [Cue; 21] = [
        Cue::Shot(0),
        Cue::Shot(1),
        Cue::Shot(2),
        Cue::Shot(3),
        Cue::Explosion,
        Cue::Impact,
        Cue::Hit,
        Cue::HeadHit,
        Cue::Kill,
        Cue::Hurt,
        Cue::Death,
        Cue::Spawn,
        Cue::Step(0),
        Cue::Step(1),
        Cue::Jump,
        Cue::Land,
        Cue::ReloadStart,
        Cue::ReloadEnd,
        Cue::Empty,
        Cue::Switch,
        Cue::Click,
    ];

    /// its place in ALL
    pub fn index(self) -> usize {
        let c = match self {
            Cue::Shot(w) => Cue::Shot(if w < 4 { w } else { 0 }),
            Cue::Step(s) => Cue::Step(s & 1),
            c => c,
        };
        Cue::ALL.iter().position(|x| *x == c).unwrap_or(0)
    }

    /// its numbers
    pub fn spec(self) -> Spec {
        use Class as K;
        let s = |name, what, ms, own, world, att, class| Spec { name, what, ms, own, world, att, class };
        match self {
            Cue::Shot(1) => s("schuss1_streuer", "Schuss: Streuer (breiter Schlag)", 360, 0.50, 0.75, inverse(5.0, 60.0), K::Shot),
            Cue::Shot(2) => s("schuss2_werfer", "Schuss: Werfer (Plopp)", 340, 0.50, 0.70, inverse(5.0, 60.0), K::Shot),
            Cue::Shot(3) => s("schuss3_praezision", "Schuss: Präzisionsgewehr (scharfer Knall mit Nachhall)", 700, 0.50, 0.85, inverse(8.0, 80.0), K::Shot),
            Cue::Shot(_) => s("schuss0_funkenwerfer", "Schuss: Funkenwerfer (schneller Funke)", 150, 0.32, 0.55, inverse(4.0, 60.0), K::Shot),
            Cue::Explosion => s("explosion", "Explosion", 1100, 0.50, 0.95, inverse(8.0, 80.0), K::Blast),
            Cue::Impact => s("einschlag", "Einschlag in der Karte", 110, 0.25, 0.30, inverse(2.0, 40.0), K::Impact),
            Cue::Hit => s("treffer", "Treffermarke (nur beim Schützen)", 60, 0.30, 0.30, inverse(2.0, 40.0), K::Other),
            Cue::HeadHit => s("treffer_kopf", "Kopftreffer (nur beim Schützen)", 200, 0.34, 0.34, inverse(2.0, 40.0), K::Other),
            Cue::Kill => s("abschuss", "Abschuss (nur beim Schützen)", 460, 0.36, 0.36, inverse(2.0, 40.0), K::Other),
            Cue::Hurt => s("verletzt", "selbst getroffen", 210, 0.36, 0.36, inverse(3.0, 40.0), K::Other),
            Cue::Death => s("tod", "raus (selbst oder eine andere Figur)", 720, 0.42, 0.55, inverse(4.0, 50.0), K::Other),
            Cue::Spawn => s("rueckkehr", "wieder da", 520, 0.30, 0.35, inverse(3.0, 40.0), K::Other),
            Cue::Step(1) => s("schritt_rechts", "Schritt rechts", 90, 0.14, 0.55, Attenuation::linear(1.5, 22.0), K::Step),
            Cue::Step(_) => s("schritt_links", "Schritt links", 90, 0.14, 0.55, Attenuation::linear(1.5, 22.0), K::Step),
            Cue::Jump => s("sprung", "Sprung", 150, 0.20, 0.35, Attenuation::linear(2.0, 22.0), K::Other),
            Cue::Land => s("landung", "Landung", 190, 0.26, 0.60, Attenuation::linear(2.0, 24.0), K::Other),
            Cue::ReloadStart => s("nachladen_anfang", "Nachladen: Anfang", 240, 0.26, 0.40, Attenuation::linear(1.5, 16.0), K::Other),
            Cue::ReloadEnd => s("nachladen_ende", "Nachladen: fertig", 300, 0.26, 0.40, Attenuation::linear(1.5, 16.0), K::Other),
            Cue::Empty => s("leer", "Abzug ohne Munition", 60, 0.26, 0.26, Attenuation::linear(1.5, 12.0), K::Other),
            Cue::Switch => s("wechsel", "Waffe wechseln", 190, 0.24, 0.26, Attenuation::linear(1.5, 12.0), K::Other),
            Cue::Click => s("menue", "Menü: Klick", 70, 0.30, 0.30, inverse(2.0, 40.0), K::Other),
        }
    }
}

// ---------------------------------------------------------------- the synthesiser

/// e^-x for x >= 0, close enough for an envelope (1 / (1 + x/64))^64: one division, six products
fn fall(x: f64) -> f64 {
    let mut y = 1.0 / (1.0 + x * (1.0 / 64.0));
    for _ in 0..6 {
        y *= y;
    }
    y
}

/// 0 at 0, 1 at 1, flat at both
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// a periodic wave over its phase in turns
#[derive(Clone, Copy)]
enum Wave {
    /// Bhaskara's sine (0.16 % off)
    Sine,
    Triangle,
    /// a triangle pushed into soft edges: between sine and square, hollow
    Hollow,
    /// a saw, its edge rounded over a tenth of the turn
    Saw,
}

fn wave(w: Wave, phase: f64) -> f64 {
    let p = phase - phase as i64 as f64;
    match w {
        Wave::Sine => {
            let (x, s) = if p < 0.5 { (p * 2.0, 1.0) } else { (p * 2.0 - 1.0, -1.0) };
            let q = 4.0 * x * (1.0 - x);
            s * 4.0 * q / (5.0 - q)
        }
        Wave::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        Wave::Hollow => soft(3.0 * wave(Wave::Triangle, p)) * 1.33,
        Wave::Saw => {
            if p < 0.9 {
                p * (2.0 / 0.9) - 1.0
            } else {
                1.0 - (p - 0.9) * 20.0
            }
        }
    }
}

/// a soft limit at 1
fn soft(x: f64) -> f64 {
    x / (1.0 + x.abs())
}

/// a tone: from `at` for `len` (ms), the frequency from f0 towards f1 (glide: how fast, 0 stays at f0), the attack (ms),
/// how fast it dies (decay), its gain
struct Tone {
    at: f64,
    len: f64,
    w: Wave,
    f0: f64,
    f1: f64,
    glide: f64,
    attack: f64,
    decay: f64,
    gain: f64,
}

/// what a filter lets through
#[derive(Clone, Copy)]
enum Pass {
    Low,
    Band,
    High,
}

/// filtered noise: the corner from f0 towards f1 as a Tone's frequency, q the damping (2 dull .. 0.1 ringing)
struct Noise {
    at: f64,
    len: f64,
    pass: Pass,
    f0: f64,
    f1: f64,
    glide: f64,
    q: f64,
    attack: f64,
    decay: f64,
    gain: f64,
}

/// a cue being built
struct Pad {
    v: Vec<f64>,
    rng: Rng,
}

fn samples(ms: f64) -> usize {
    (ms * (RATE as f64 * 0.001)) as usize
}

impl Pad {
    fn new(ms: u32, seed: u64) -> Pad {
        Pad { v: vec![0.0; samples(ms as f64)], rng: Rng::new(seed) }
    }

    /// the envelope of sample i of n: the attack, the decay, the last eighth down to 0
    fn env(i: usize, n: usize, attack: f64, decay: f64) -> f64 {
        let u = i as f64 / n as f64;
        let a = samples(attack).max(1);
        let rise = if i < a { smooth(i as f64 / a as f64) } else { 1.0 };
        rise * fall(decay * u) * smooth((1.0 - u) * 8.0)
    }

    fn tone(&mut self, t: Tone) -> &mut Pad {
        let (from, n) = (samples(t.at), samples(t.len));
        let mut phase = 0.0;
        for i in 0..n {
            let Some(o) = self.v.get_mut(from + i) else { break };
            let f = t.f1 + (t.f0 - t.f1) * fall(t.glide * i as f64 / n as f64);
            *o += t.gain * Pad::env(i, n, t.attack, t.decay) * wave(t.w, phase);
            phase += f * (1.0 / RATE as f64);
            phase -= phase as i64 as f64;
        }
        self
    }

    /// (Chamberlin's state variable filter; its corner stays below a seventh of the rate, where it is stable)
    fn noise(&mut self, t: Noise) -> &mut Pad {
        let (from, n) = (samples(t.at), samples(t.len));
        let (mut low, mut band) = (0.0f64, 0.0f64);
        for i in 0..n {
            let x = self.rng.range(-1.0, 1.0);
            let Some(o) = self.v.get_mut(from + i) else { break };
            let fc = (t.f1 + (t.f0 - t.f1) * fall(t.glide * i as f64 / n as f64)).clamp(20.0, RATE as f64 / 7.0);
            let a = core::f64::consts::PI * fc * (1.0 / RATE as f64);
            let k = 2.0 * (a - a * a * a * (1.0 / 6.0));
            low += k * band;
            let high = x - low - t.q * band;
            band += k * high;
            let s = match t.pass {
                Pass::Low => low,
                Pass::Band => band * t.q,
                Pass::High => high,
            };
            *o += t.gain * Pad::env(i, n, t.attack, t.decay) * s;
        }
        self
    }

    /// what was there so far once more after `ms`, `gain` as loud
    fn echo(&mut self, ms: f64, gain: f64) -> &mut Pad {
        let d = samples(ms).max(1);
        for i in (d..self.v.len()).rev() {
            self.v[i] += self.v[i - d] * gain;
        }
        self
    }

    /// pushed into a soft limit
    fn drive(&mut self, k: f64) -> &mut Pad {
        for x in &mut self.v {
            *x = soft(*x * k);
        }
        self
    }

    /// without what is below 25 Hz, from 0 within half a millisecond, to 0 within the last 10 ms, the loudest sample 1
    fn finish(&mut self) -> Vec<f32> {
        let n = self.v.len();
        let r = 1.0 - core::f64::consts::TAU * 25.0 / RATE as f64;
        let (mut x1, mut y1) = (0.0, 0.0);
        let (head, tail) = (24usize, samples(10.0));
        let mut peak = 0.0f64;
        for (i, x) in self.v.iter_mut().enumerate() {
            let y = *x - x1 + r * y1;
            x1 = *x;
            y1 = y;
            let mut e = 1.0;
            if i < head {
                e = smooth(i as f64 / head as f64);
            }
            if i + tail >= n {
                e *= smooth((n - 1 - i) as f64 / tail as f64);
            }
            *x = y * e;
            peak = peak.max(x.abs());
        }
        let k = if peak > 0.0 { 1.0 / peak } else { 0.0 };
        self.v.iter().map(|x| (x * k) as f32).collect()
    }
}

/// a mechanical click: a short ringing band of noise at f
fn click(p: &mut Pad, at: f64, f: f64, gain: f64) {
    p.noise(Noise { at, len: 34.0, pass: Pass::Band, f0: f, f1: f * 0.8, glide: 2.0, q: 0.18, attack: 0.3, decay: 7.0, gain });
    p.tone(Tone { at, len: 24.0, w: Wave::Triangle, f0: f * 0.52, f1: f * 0.45, glide: 3.0, attack: 0.3, decay: 7.0, gain: gain * 0.35 });
}

/// the samples of a cue
fn synth(c: Cue) -> Vec<f32> {
    let mut pad = Pad::new(c.spec().ms, 0x5f1e1 + c.index() as u64 * 7919);
    let p = &mut pad;
    match c {
        Cue::Shot(1) => {
            // broad: a deep drop under a wide body of noise, then the pump ("tschak-tschak")
            p.tone(Tone { at: 0.0, len: 200.0, w: Wave::Sine, f0: 240.0, f1: 60.0, glide: 6.0, attack: 1.0, decay: 4.0, gain: 1.0 });
            p.noise(Noise { at: 0.0, len: 210.0, pass: Pass::Band, f0: 1300.0, f1: 420.0, glide: 3.0, q: 1.4, attack: 0.5, decay: 4.0, gain: 2.6 });
            p.noise(Noise { at: 0.0, len: 30.0, pass: Pass::High, f0: 2500.0, f1: 2500.0, glide: 0.0, q: 1.4, attack: 0.3, decay: 4.0, gain: 0.35 });
            p.drive(2.2);
            click(p, 238.0, 1250.0, 0.42);
            click(p, 312.0, 1800.0, 0.42);
        }
        Cue::Shot(2) => {
            // a cork: the pitch jumps up and stops, air after it
            p.tone(Tone { at: 0.0, len: 95.0, w: Wave::Sine, f0: 130.0, f1: 560.0, glide: 3.2, attack: 3.0, decay: 2.2, gain: 1.0 });
            p.tone(Tone { at: 14.0, len: 70.0, w: Wave::Hollow, f0: 90.0, f1: 300.0, glide: 3.0, attack: 3.0, decay: 3.0, gain: 0.28 });
            p.noise(Noise { at: 30.0, len: 300.0, pass: Pass::Band, f0: 380.0, f1: 1300.0, glide: 1.6, q: 0.9, attack: 30.0, decay: 3.5, gain: 0.5 });
        }
        Cue::Shot(3) => {
            // a crack, then the yard answers
            p.noise(Noise { at: 0.0, len: 40.0, pass: Pass::Band, f0: 4600.0, f1: 1900.0, glide: 3.0, q: 1.1, attack: 0.2, decay: 4.0, gain: 3.0 });
            p.tone(Tone { at: 0.0, len: 70.0, w: Wave::Saw, f0: 1500.0, f1: 120.0, glide: 8.0, attack: 0.3, decay: 4.0, gain: 1.0 });
            p.noise(Noise { at: 4.0, len: 420.0, pass: Pass::Band, f0: 2200.0, f1: 420.0, glide: 4.0, q: 1.0, attack: 1.0, decay: 7.0, gain: 1.3 });
            p.drive(2.0);
            p.echo(142.0, 0.28);
        }
        Cue::Shot(_) => {
            // a spark: a quick fall from very high with a crackle
            p.tone(Tone { at: 0.0, len: 110.0, w: Wave::Saw, f0: 3200.0, f1: 420.0, glide: 5.0, attack: 0.6, decay: 4.0, gain: 0.7 });
            p.tone(Tone { at: 0.0, len: 120.0, w: Wave::Sine, f0: 1700.0, f1: 240.0, glide: 4.5, attack: 0.6, decay: 3.2, gain: 0.8 });
            p.noise(Noise { at: 0.0, len: 60.0, pass: Pass::Band, f0: 5200.0, f1: 3000.0, glide: 3.0, q: 0.5, attack: 0.4, decay: 5.0, gain: 0.6 });
        }
        Cue::Explosion => {
            p.noise(Noise { at: 0.0, len: 1050.0, pass: Pass::Low, f0: 4200.0, f1: 110.0, glide: 7.0, q: 0.9, attack: 2.0, decay: 4.6, gain: 1.5 });
            p.tone(Tone { at: 0.0, len: 800.0, w: Wave::Sine, f0: 150.0, f1: 42.0, glide: 5.0, attack: 2.0, decay: 4.0, gain: 1.1 });
            p.noise(Noise { at: 0.0, len: 700.0, pass: Pass::Band, f0: 1500.0, f1: 260.0, glide: 4.0, q: 1.0, attack: 3.0, decay: 4.0, gain: 1.4 });
            // (debris: a few ticks that fall behind)
            for k in 0..9u32 {
                let at = 190.0 + 74.0 * k as f64 + p.rng.range(0.0, 50.0);
                let f = p.rng.range(700.0, 2100.0);
                p.noise(Noise { at, len: 40.0, pass: Pass::Band, f0: f, f1: f * 0.7, glide: 2.0, q: 0.3, attack: 0.5, decay: 6.0, gain: 0.34 - 0.03 * k as f64 });
            }
            p.drive(1.8);
        }
        Cue::Impact => {
            p.noise(Noise { at: 0.0, len: 70.0, pass: Pass::Band, f0: 3300.0, f1: 1500.0, glide: 4.0, q: 0.6, attack: 0.3, decay: 6.0, gain: 1.0 });
            p.tone(Tone { at: 0.0, len: 45.0, w: Wave::Triangle, f0: 950.0, f1: 380.0, glide: 5.0, attack: 0.3, decay: 5.0, gain: 0.45 });
            p.noise(Noise { at: 8.0, len: 100.0, pass: Pass::Low, f0: 900.0, f1: 400.0, glide: 2.0, q: 1.2, attack: 4.0, decay: 5.0, gain: 0.5 });
        }
        Cue::Hit => {
            p.tone(Tone { at: 0.0, len: 50.0, w: Wave::Triangle, f0: 1250.0, f1: 1100.0, glide: 3.0, attack: 0.5, decay: 4.5, gain: 1.0 });
            p.tone(Tone { at: 0.0, len: 25.0, w: Wave::Sine, f0: 2500.0, f1: 2200.0, glide: 2.0, attack: 0.5, decay: 5.0, gain: 0.4 });
        }
        Cue::HeadHit => {
            // a small bell, two notes up
            for (at, f) in [(0.0, 1760.0), (52.0, 2637.0)] {
                p.tone(Tone { at, len: 200.0 - at, w: Wave::Sine, f0: f, f1: f, glide: 0.0, attack: 0.6, decay: 5.5, gain: 0.8 });
                p.tone(Tone { at, len: 110.0, w: Wave::Sine, f0: f * 2.76, f1: f * 2.76, glide: 0.0, attack: 0.4, decay: 7.0, gain: 0.22 });
            }
        }
        Cue::Kill => {
            // a short fanfare: C E G C on a marimba
            for (k, f) in [523.25, 659.25, 783.99, 1046.5].into_iter().enumerate() {
                let at = 62.0 * k as f64;
                let len = if k == 3 { 270.0 } else { 130.0 };
                p.tone(Tone { at, len, w: Wave::Sine, f0: f, f1: f, glide: 0.0, attack: 1.0, decay: 4.2, gain: 0.8 });
                p.tone(Tone { at, len: 60.0, w: Wave::Triangle, f0: f * 4.0, f1: f * 4.0, glide: 0.0, attack: 0.5, decay: 6.0, gain: 0.18 });
            }
        }
        Cue::Hurt => {
            // "uff": a buzz that sinks
            p.tone(Tone { at: 0.0, len: 200.0, w: Wave::Saw, f0: 330.0, f1: 120.0, glide: 2.2, attack: 4.0, decay: 2.4, gain: 0.8 });
            p.tone(Tone { at: 0.0, len: 200.0, w: Wave::Hollow, f0: 166.0, f1: 61.0, glide: 2.2, attack: 4.0, decay: 2.4, gain: 0.7 });
            p.noise(Noise { at: 0.0, len: 60.0, pass: Pass::Low, f0: 700.0, f1: 300.0, glide: 3.0, q: 1.0, attack: 0.6, decay: 4.0, gain: 0.9 });
            p.drive(1.2);
        }
        Cue::Death => {
            // a slide whistle down, trembling, and a plop at its end
            let (n, mut phase) = (samples(560.0), 0.0);
            for i in 0..n {
                let u = i as f64 / n as f64;
                let f = (190.0 + 900.0 * (1.0 - u) * (1.0 - u)) * (1.0 + 0.05 * wave(Wave::Sine, u * 8.0));
                let e = Pad::env(i, n, 8.0, 0.5);
                p.v[i] += e * (0.8 * wave(Wave::Sine, phase) + 0.2 * wave(Wave::Triangle, phase * 2.0));
                phase += f / RATE as f64;
            }
            p.tone(Tone { at: 570.0, len: 90.0, w: Wave::Sine, f0: 420.0, f1: 80.0, glide: 5.0, attack: 1.5, decay: 3.0, gain: 1.0 });
            p.noise(Noise { at: 570.0, len: 140.0, pass: Pass::Low, f0: 1400.0, f1: 300.0, glide: 3.0, q: 1.0, attack: 2.0, decay: 4.0, gain: 0.6 });
        }
        Cue::Spawn => {
            // a chord that rises and opens
            for (k, m) in [1.0, 1.25, 1.5, 2.0].into_iter().enumerate() {
                p.tone(Tone { at: 34.0 * k as f64, len: 400.0, w: Wave::Sine, f0: 300.0 * m, f1: 620.0 * m, glide: 3.0, attack: 60.0, decay: 1.6, gain: 0.5 });
            }
            p.noise(Noise { at: 0.0, len: 480.0, pass: Pass::Band, f0: 1200.0, f1: 6000.0, glide: 1.5, q: 0.5, attack: 160.0, decay: 1.5, gain: 0.22 });
        }
        Cue::Step(s) => {
            let k = if s & 1 == 0 { 1.0 } else { 0.86 };
            // a sole on concrete: mostly in the middle, where small speakers play it
            p.tone(Tone { at: 0.0, len: 55.0, w: Wave::Triangle, f0: 330.0 * k, f1: 150.0 * k, glide: 4.0, attack: 1.0, decay: 4.5, gain: 0.8 });
            p.noise(Noise { at: 0.0, len: 60.0, pass: Pass::Band, f0: 1500.0 * k, f1: 600.0 * k, glide: 3.0, q: 1.0, attack: 0.6, decay: 5.0, gain: 1.6 });
            p.noise(Noise { at: 24.0, len: 60.0, pass: Pass::Band, f0: 3000.0 * k, f1: 2200.0 * k, glide: 1.0, q: 1.0, attack: 8.0, decay: 3.0, gain: 0.4 });
        }
        Cue::Jump => {
            p.tone(Tone { at: 0.0, len: 140.0, w: Wave::Triangle, f0: 210.0, f1: 640.0, glide: 1.8, attack: 8.0, decay: 2.2, gain: 0.9 });
            p.noise(Noise { at: 0.0, len: 110.0, pass: Pass::Band, f0: 700.0, f1: 1700.0, glide: 1.5, q: 1.0, attack: 15.0, decay: 3.0, gain: 0.22 });
        }
        Cue::Land => {
            p.tone(Tone { at: 0.0, len: 150.0, w: Wave::Triangle, f0: 170.0, f1: 62.0, glide: 4.0, attack: 1.0, decay: 3.0, gain: 1.3 });
            p.noise(Noise { at: 0.0, len: 120.0, pass: Pass::Low, f0: 1100.0, f1: 240.0, glide: 4.0, q: 1.0, attack: 1.0, decay: 4.5, gain: 1.0 });
            p.drive(2.5);
        }
        Cue::ReloadStart => {
            click(p, 0.0, 2500.0, 1.0);
            p.noise(Noise { at: 40.0, len: 90.0, pass: Pass::Band, f0: 2600.0, f1: 1000.0, glide: 1.5, q: 0.8, attack: 20.0, decay: 2.0, gain: 0.3 });
            click(p, 140.0, 1500.0, 1.0);
        }
        Cue::ReloadEnd => {
            click(p, 0.0, 1500.0, 0.8);
            click(p, 62.0, 2500.0, 1.0);
            // the tank charges
            p.tone(Tone { at: 70.0, len: 220.0, w: Wave::Triangle, f0: 380.0, f1: 1500.0, glide: 1.6, attack: 40.0, decay: 1.2, gain: 0.5 });
        }
        Cue::Empty => {
            p.noise(Noise { at: 0.0, len: 40.0, pass: Pass::Band, f0: 900.0, f1: 700.0, glide: 2.0, q: 0.3, attack: 0.4, decay: 6.0, gain: 1.0 });
            p.tone(Tone { at: 0.0, len: 30.0, w: Wave::Hollow, f0: 420.0, f1: 300.0, glide: 3.0, attack: 0.4, decay: 5.0, gain: 0.4 });
        }
        Cue::Switch => {
            p.noise(Noise { at: 0.0, len: 130.0, pass: Pass::Band, f0: 500.0, f1: 3400.0, glide: 1.3, q: 0.45, attack: 50.0, decay: 0.8, gain: 0.8 });
            click(p, 125.0, 1900.0, 0.9);
        }
        Cue::Click => {
            p.tone(Tone { at: 0.0, len: 60.0, w: Wave::Sine, f0: 620.0, f1: 900.0, glide: 3.0, attack: 1.5, decay: 3.5, gain: 1.0 });
        }
    }
    pad.finish()
}

/// every cue's sound and bound
#[derive(Clone)]
pub struct Bank {
    sounds: Vec<Sound>,
    /// the loudest sample from each 10 ms block to the end
    left: Vec<Vec<f32>>,
    /// a second of nothing (it keeps the device open)
    silence: Sound,
}

impl Bank {
    /// every cue computed
    pub fn render() -> Bank {
        let mut b = Bank { sounds: Vec::new(), left: Vec::new(), silence: sound(vec![0.0; RATE as usize]) };
        for c in Cue::ALL {
            let v = synth(c);
            let mut left: Vec<f32> = v.chunks(BLOCK).map(|k| k.iter().fold(0.0f32, |m, x| m.max(x.abs()))).collect();
            for i in (0..left.len().saturating_sub(1)).rev() {
                left[i] = left[i].max(left[i + 1]);
            }
            b.left.push(left);
            b.sounds.push(sound(v));
        }
        b
    }

    pub fn sound(&self, c: Cue) -> &Sound {
        &self.sounds[c.index()]
    }

    /// the loudest sample a voice of this age (s) still plays, the mixer up to LATE behind
    fn rest(&self, i: usize, age: f64) -> f64 {
        let k = ((age - LATE).max(0.0) * (RATE as f64 / BLOCK as f64)) as usize;
        self.left[i].get(k).copied().unwrap_or(0.0) as f64
    }
}

/// (the rate and the channel count are in range: never refused)
fn sound(v: Vec<f32>) -> Sound {
    Sound::new(RATE, 1, v).unwrap_or_else(|_| Sound::tone(0.0, 1))
}

// ---------------------------------------------------------------- the player

/// the volumes of the settings, 0 ..= 100
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volumes {
    pub all: i32,
    pub effects: i32,
    pub menu: i32,
}

impl Default for Volumes {
    fn default() -> Self {
        Volumes { all: 80, effects: 100, menu: 70 }
    }
}

impl Volumes {
    /// percent as a gain: its square (half the slider sounds about half as loud); 0 is 0
    fn gain(v: i32) -> f64 {
        let x = v.clamp(0, 100) as f64 * 0.01;
        x * x
    }

    /// the gains of the effects and of the menu
    pub fn gains(&self) -> (f64, f64) {
        let a = Volumes::gain(self.all);
        (a * Volumes::gain(self.effects), a * Volumes::gain(self.menu))
    }
}

/// something to hear: a cue, where (None: the own ear), how loud (1: the cue's level)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub cue: Cue,
    pub at: Option<Vec3>,
    pub volume: f32,
}

/// a voice at a place
struct Live {
    e: Entity,
    i: usize,
    class: Class,
    at: Vec3,
    volume: f64,
    att: Attenuation,
    age: f64,
}

/// a voice of the own ear
struct Own {
    i: usize,
    gain: f64,
    menu: bool,
    voice: Option<Voice>,
    set: f32,
    age: f64,
}

/// what the player did so far and does now
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerStats {
    /// voices started, sounds left out (a full class, too quiet, the same again), voices that gave way
    pub started: u64,
    pub left_out: u64,
    pub replaced: u64,
    /// starts the mixer refused (no device)
    pub refused: u64,
    /// voices now
    pub world: usize,
    pub own: usize,
    /// the bound of the world's and the own voices before their masters, and these
    pub bound: f64,
    pub own_bound: f64,
    pub duck: f64,
    pub own_duck: f64,
}

/// plays cues (see the module header)
pub struct Player {
    pub bank: Bank,
    pub vol: Volumes,
    /// hold the device open (a room is on)
    pub keep: bool,
    space: SpatialAudio,
    world: World,
    live: Vec<Live>,
    own: Vec<Own>,
    queue: Vec<Heard>,
    /// the silent voices that keep the device open, and their age
    silence: Vec<(Voice, f64)>,
    duck: f64,
    own_duck: f64,
    /// seconds until the next try after a refusal, and the pause after the next one
    wait: f64,
    pause: f64,
    pub stats: PlayerStats,
}

impl Player {
    /// every sound is computed here
    pub fn new() -> Player {
        Player {
            bank: Bank::render(),
            vol: Volumes::default(),
            keep: false,
            space: SpatialAudio::new(),
            world: World::new(),
            live: Vec::new(),
            own: Vec::new(),
            queue: Vec::new(),
            silence: Vec::new(),
            duck: 1.0,
            own_duck: 1.0,
            wait: 0.0,
            pause: 5.0,
            stats: PlayerStats::default(),
        }
    }

    /// hear a cue with the next update: at None the own ear's, Some a place in the world
    pub fn play(&mut self, cue: Cue, at: Option<Vec3>) {
        self.hear(Heard { cue, at, volume: 1.0 });
    }

    pub fn hear(&mut self, h: Heard) {
        if self.queue.len() < 256 {
            self.queue.push(h);
        }
    }

    /// everything ends now (the room was left)
    pub fn stop(&mut self) {
        self.drop_voices();
        for (v, _) in self.silence.drain(..) {
            v.stop();
        }
    }

    fn drop_voices(&mut self) {
        for l in self.live.drain(..) {
            self.world.despawn(l.e); // (its Emitter stops the voice)
        }
        for o in self.own.drain(..) {
            if let Some(v) = o.voice {
                v.stop();
            }
        }
        self.queue.clear();
        (self.duck, self.own_duck) = (1.0, 1.0);
    }

    /// once a frame: what was queued starts, every voice gets its gains for the listener, what ended goes
    pub fn update(&mut self, dt: f64, listener: &View, out: Option<&mut dyn Mixer>) {
        self.ended(dt);
        let (fx, menu) = self.vol.gains();
        let Some(mixer) = out else {
            self.stop();
            return;
        };
        self.wait = (self.wait - dt).max(0.0);
        // (a silent voice lasts a second: one older than that did not move)
        if self.silence.iter().any(|(_, age)| *age > STANDS) {
            self.drop_voices();
            return;
        }
        if self.wait > 0.0 {
            self.queue.clear();
        }
        let queue = core::mem::take(&mut self.queue);
        for h in queue {
            let on = if h.cue == Cue::Click { menu } else { fx };
            if on <= 0.0 || h.volume.is_nan() || h.volume <= 0.0 {
                continue;
            }
            match h.at {
                None => self.start_own(h),
                Some(at) => self.start_at(h, at, listener),
            }
        }
        // the bound of both groups and their masters: down at once, up slowly
        let own_bound = self.own.iter().fold(0.0, |s, o| s + o.gain * self.bank.rest(o.i, o.age));
        let bound = self.bound(listener);
        let up = (dt * 3.0).min(1.0);
        let master = |now: f64, room: f64, bound: f64| {
            let k = if bound > room { room / bound } else { 1.0 };
            if k < now { k } else { now + (k - now) * up }
        };
        self.own_duck = master(self.own_duck, OWN_ROOM, own_bound);
        self.duck = master(self.duck, CEILING - own_bound.min(OWN_ROOM), bound);
        let mut refused = 0;
        // the world's voices
        self.space.master = (self.duck * fx) as f32;
        self.space.set_listener(listener);
        let st = self.space.update(&mut self.world, 1.0, mixer);
        self.stats.started += st.started as u64;
        refused += st.refused;
        // the own ones
        for o in &mut self.own {
            let g = (o.gain * self.own_duck * if o.menu { menu } else { fx }) as f32;
            match &o.voice {
                Some(v) => {
                    if g != o.set {
                        v.set_gains(g, g);
                    }
                }
                None => match mixer.play(&self.bank.sounds[o.i], g, g) {
                    Ok(v) => {
                        o.voice = Some(v);
                        self.stats.started += 1;
                    }
                    Err(_) => refused += 1,
                },
            }
            o.set = g;
        }
        // the device stays open while a room is on
        if self.keep && fx > 0.0 && refused == 0 && self.wait <= 0.0 && self.silence.iter().all(|(_, age)| *age > 0.8) {
            match mixer.play(&self.bank.silence, 0.0, 0.0) {
                Ok(v) => self.silence.push((v, 0.0)),
                Err(_) => refused += 1,
            }
        }
        if refused > 0 {
            self.stats.refused += refused as u64;
            self.own.retain(|o| o.voice.is_some());
            self.wait = self.pause;
            self.pause = (self.pause * 2.0).min(60.0);
        } else if st.started > 0 {
            self.pause = 5.0;
        }
        self.stats = PlayerStats { world: self.live.len(), own: self.own.len(), bound, own_bound, duck: self.duck, own_duck: self.own_duck, ..self.stats };
    }

    /// how loud the world's voices can get together, before their master (see the module header)
    fn bound(&self, listener: &View) -> f64 {
        let v: Vec<(f64, f64)> = self
            .live
            .iter()
            .map(|v| {
                let g = gains(listener, v.at, v.volume, &v.att);
                let k = self.bank.rest(v.i, v.age);
                (g.left as f64 * k, g.right as f64 * k)
            })
            .collect();
        let side = |f: fn(&(f64, f64)) -> f64| {
            let (mut sum, mut squares) = (0.0, 0.0);
            for (k, a) in self.live.iter().enumerate() {
                // (the same cue of the same age: one louder voice, counted at its first)
                let twin = |b: &Live| b.i == a.i && b.age == a.age;
                if self.live[..k].iter().any(twin) {
                    continue;
                }
                let x: f64 = self.live.iter().zip(&v).filter(|(b, _)| twin(b)).map(|(_, g)| f(g)).sum();
                sum += x;
                squares += x * x;
            }
            sum.min(SPREAD * physics::math::sqrt(squares))
        };
        side(|g| g.0).max(side(|g| g.1))
    }

    /// voices grow older; those that ended go, and those that should have long ago (a device that does not play: the
    /// browser before the first press, an unplugged one): nothing sounds late
    fn ended(&mut self, dt: f64) {
        let bank = &self.bank;
        let over = |i: usize, age: f64| age > bank.sounds[i].frames() as f64 / RATE as f64 + 0.5;
        let world = &mut self.world;
        self.live.retain_mut(|l| {
            l.age += dt;
            let stay = !over(l.i, l.age) && world.get::<Emitter>(l.e).is_some_and(|e| !e.finished());
            if !stay {
                world.despawn(l.e);
            }
            stay
        });
        self.own.retain_mut(|o| {
            o.age += dt;
            let stay = o.voice.as_ref().is_none_or(|v| v.playing()) && !over(o.i, o.age);
            if let (false, Some(v)) = (stay, &o.voice) {
                v.stop();
            }
            stay
        });
        self.silence.retain_mut(|(v, age)| {
            *age += dt;
            v.playing()
        });
    }

    fn start_own(&mut self, h: Heard) {
        let i = h.cue.index();
        if self.own.iter().any(|o| o.i == i && o.age < SAME) {
            self.stats.left_out += 1;
            return;
        }
        if self.own.len() >= MAX_OWN {
            // the one with the least left gives way
            let least = (0..self.own.len()).min_by(|a, b| {
                let k = |x: usize| self.own[x].gain * self.bank.rest(self.own[x].i, self.own[x].age);
                k(*a).total_cmp(&k(*b))
            });
            if let Some(k) = least {
                if let Some(v) = self.own.swap_remove(k).voice {
                    v.stop();
                }
                self.stats.replaced += 1;
            }
        }
        let gain = (h.cue.spec().own * h.volume.min(1.0)) as f64;
        self.own.push(Own { i, gain, menu: h.cue == Cue::Click, voice: None, set: -1.0, age: 0.0 });
    }

    fn start_at(&mut self, h: Heard, at: Vec3, listener: &View) {
        let s = h.cue.spec();
        let i = h.cue.index();
        let volume = (s.world * h.volume.min(1.0)) as f64;
        let new = gains(listener, at, volume, &s.att).gain;
        let twin = self.live.iter().any(|l| l.i == i && l.age < SAME && (l.at - at).length() < NEAR);
        if !at.is_finite() || new < INAUDIBLE || twin {
            self.stats.left_out += 1;
            return;
        }
        let same = self.live.iter().filter(|l| l.class == s.class).count();
        if same >= s.class.max() || self.live.len() >= MAX_WORLD {
            let mut least: Option<(usize, f64)> = None;
            for (k, l) in self.live.iter().enumerate() {
                if same >= s.class.max() && l.class != s.class {
                    continue;
                }
                let left = gains(listener, l.at, l.volume, &l.att).gain * self.bank.rest(l.i, l.age);
                if least.is_none_or(|(_, x)| left < x) {
                    least = Some((k, left));
                }
            }
            match least {
                Some((k, left)) if left < new => {
                    let l = self.live.swap_remove(k);
                    self.world.despawn(l.e);
                    self.stats.replaced += 1;
                }
                _ => {
                    self.stats.left_out += 1;
                    return;
                }
            }
        }
        let em = Emitter::new(self.bank.sounds[i].clone()).with_volume(volume as f32).with_attenuation(s.att);
        let e = self.world.spawn_with((Pose::at(at), em));
        self.live.push(Live { e, i, class: s.class, at, volume, att: s.att, age: 0.0 });
    }
}

// ---------------------------------------------------------------- the files

/// `game1 --sounds DIR`: every cue as a WAV file, `gefecht.wav` (12 s of 16 figures around a listener through the player
/// and the mixer without a device, as the game would play them), liste.txt -> exit code
pub fn write_files(dir: &str) -> i32 {
    let dir = dir.trim_end_matches(['/', '\\']);
    let bank = Bank::render();
    let mut list = String::from("Klang von Spiel 1 (game1 --sounds ORDNER): alles im Programm berechnet, 48 kHz, mono.\r\n");
    list.push_str("Pegel: im Spiel am eigenen Ohr / an einem Ort der Welt bis zur Nah-Grenze; die Dateien sind voll ausgesteuert.\r\n\r\n");
    let mut files = Vec::new();
    for c in Cue::ALL {
        let s = c.spec();
        files.push((format!("{}.wav", s.name), bank.sound(c).to_wav()));
        list.push_str(&format!("{:<24} {:>5} ms  {:.2} / {:.2}  {}\r\n", format!("{}.wav", s.name), bank.sound(c).duration_ms(), s.own, s.world, s.what));
    }
    let fight = fight(12.0);
    list.push_str(&format!("{:<24} {:>5} ms  ein Gefecht: 16 Figuren laufen, springen und schießen um den Hörer, der selbst schießt und trifft (Stereo)\r\n", "gefecht.wav", fight.duration_ms()));
    files.push((String::from("gefecht.wav"), fight.to_wav()));
    files.push((String::from("liste.txt"), list.into_bytes()));
    for (name, bytes) in &files {
        let path = format!("{}/{}", dir, name);
        if !plat::write_file(&path, bytes) {
            crate::out(&format!("sounds: {} cannot be written\n", path));
            return 1;
        }
    }
    crate::out(&format!("sounds: {} files in {}\n", files.len(), dir));
    0
}

/// 16 figures around a listener that also shoots, `secs` long, as stereo at 48 kHz (also the group "sound")
pub fn fight(secs: f64) -> Sound {
    let mut p = Player::new();
    let mut mix = plat::audio::MixTest::new();
    let mut all = Vec::new();
    let mut f = Fight::new(16);
    for _ in 0..(secs * 60.0) as usize {
        f.frame(&mut p);
        p.update(1.0 / 60.0, &f.view, Some(&mut mix));
        all.extend_from_slice(&mix.render(800));
    }
    Sound::new(RATE, 2, all).unwrap_or_else(|_| Sound::tone(0.0, 1))
}

/// a made-up fight (fight, the group "sound"): figures that circle the listener at 3 to 24 m, step, jump, shoot bursts
pub struct Fight {
    pub view: View,
    pub n: usize,
    /// how near the figures are (1: 3 to 24 m)
    pub scale: f64,
    tick: u64,
    rng: Rng,
}

impl Fight {
    pub fn new(n: usize) -> Fight {
        Fight { view: View { eye: Vec3::new(0.0, 1.65, 0.0), forward: Vec3::new(0.0, 0.0, -1.0), up: Vec3::Y }, n, scale: 1.0, tick: 0, rng: Rng::new(99) }
    }

    /// where figure k is now
    pub fn place(&self, k: usize) -> Vec3 {
        let a = k as f64 * 2.4 + self.tick as f64 * 0.006 * (1.0 + (k % 3) as f64) * if k % 2 == 0 { 1.0 } else { -1.0 };
        let (s, c) = physics::math::sincos(a);
        let r = (3.0 + 21.0 * (k * 7 % 16) as f64 / 15.0) * self.scale;
        Vec3::new(s * r, 1.2, c * r)
    }

    /// the cues of a frame (1/60 s)
    pub fn frame(&mut self, p: &mut Player) {
        let t = self.tick;
        for k in 0..self.n {
            let at = self.place(k);
            let phase = t + k as u64 * 13;
            // weapon k & 3, each with its own pace, in bursts
            let pace = [7u64, 44, 50, 78][k & 3];
            if phase / 90 % 3 != 2 && phase % pace == 0 {
                p.play(Cue::Shot(k as u8 & 3), Some(at));
                if k & 3 == 2 {
                    p.play(Cue::Explosion, Some(at + Vec3::new(4.0, -1.0, 2.0)));
                } else {
                    p.play(Cue::Impact, Some(at + Vec3::new(-3.0, 0.0, 5.0)));
                }
            }
            if phase % 10 == 0 {
                p.hear(Heard { cue: Cue::Step((phase / 10) as u8 & 1), at: Some(at), volume: 0.9 });
            }
            if phase % 131 == 0 {
                p.play(Cue::Jump, Some(at));
            }
            if phase % 131 == 42 {
                p.play(Cue::Land, Some(at));
            }
            if phase % 400 == 399 {
                p.play(Cue::Death, Some(at));
            }
        }
        // the listener's own
        let own = t % 360;
        if own < 120 && own % 7 == 0 {
            p.play(Cue::Shot(0), None);
            if own % 21 == 0 {
                p.play(if self.rng.f() < 0.3 { Cue::HeadHit } else { Cue::Hit }, None);
            }
        }
        match own {
            119 => p.play(Cue::Kill, None),
            125 => p.play(Cue::ReloadStart, None),
            209 => p.play(Cue::ReloadEnd, None),
            240 => p.play(Cue::Hurt, None),
            260 => p.play(Cue::Switch, None),
            280 => p.play(Cue::Shot(3), None),
            _ => {}
        }
        if t % 13 == 0 && !(120..180).contains(&own) {
            p.play(Cue::Step((t / 13) as u8 & 1), None);
        }
        self.tick += 1;
    }
}

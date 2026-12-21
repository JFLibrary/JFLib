// codec -- speech at 16 kHz in frames of 20 ms, every packet of the same size: 20 ..= 80 bytes, which is
// 8 ..= 32 kbit/s.  The bit stream is documented in docs/VOICECHAT.md; its first bit is its version.
//
//   Codec::new()                  the tables both directions work with (shared: an Arc)
//   codec.encoder(bytes) -> Encoder      encode(&[f32; FRAME]) -> Packet, reset()
//   codec.decoder() -> Decoder           decode(&packet, &mut [f32; FRAME]) -> bool, conceal(&mut ..), end(&mut ..), reset()
//
// How a frame becomes a packet:
//
//   1. the lapped cosine transform (transform.rs): 300 coefficients of 25 Hz count, up to 7.5 kHz
//   2. a prediction along the frequency when the frame holds an onset: the quantiser's noise then follows
//      the loudness within the frame instead of spreading over it
//   3. the level of 22 bands in steps of 3 dB
//   4. step sizes that follow half of these levels (noise hides under the loud bands), and one gain, searched so
//      that the frame fills its packet exactly
//   5. arithmetic coding (entropy.rs) with distributions picked by the band's level and the two coefficients
//      before, so the packet carries no tables
//   6. at the decoder, noise of the missing level where coefficients became zero
//
// A packet stands alone, nothing refers to an earlier one: a lost packet costs its own 20 ms, and a listener who
// joins in the middle of a word hears from the next packet on.  The size is constant on purpose: the sizes of
// sealed packets of a varying rate tell an eavesdropper something about what is said.
//
// A lost packet is covered: the last pitch period goes on, what has no pitch goes on as noise of the same colour,
// and both fade out within 110 ms.  The decoder never trusts a packet: any bytes give 320 finite samples within
// -1.5 ..= 1.5, in bounded time.

use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::entropy::{DELTA_MAX, ESCAPE, Model, ROUND, Reader, SCALES, Writer};
use crate::math::{self, Noise};
use crate::pitch;
use crate::transform::Lapped;
use crate::{FRAME, RATE};

/// the smallest packet: 8 kbit/s
pub const MIN_BYTES: usize = 20;
/// the largest packet: 32 kbit/s
pub const MAX_BYTES: usize = 80;
/// the decoded sound comes this many samples after the one encoded
pub const DELAY: usize = FRAME;

const BANDS: usize = 22;
/// where the bands begin (coefficients of 25 Hz)
const EDGES: [usize; BANDS + 1] = [0, 4, 8, 12, 16, 20, 24, 28, 32, 38, 44, 52, 60, 70, 82, 96, 112, 130, 152, 178, 208, 244, 300];
const USED: usize = EDGES[BANDS];
/// how much coarser a band is than its level alone would make it (quarter octaves of amplitude)
const TILT: [i32; BANDS] = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 3];

/// a band's level (half octaves of amplitude) is ENV_MIN ..= ENV_MIN + 63
const ENV_MIN: i32 = -40;
const GAIN_MIN: i32 = -80;
const GAINS: usize = 128;
/// a band whose level is this far below its step (quarter octaves) carries no coefficients, only its level
const SKIP_BELOW: i32 = -8;
const RATIO_MIN: i32 = -24;
const RATIOS: usize = 72;
const CONTEXTS: usize = 46;
/// the largest magnitude beyond ESCAPE has this many bits
const ESCAPE_BITS: u32 = 14;

const SHAPE_ORDER: usize = 4;
/// the prediction along the frequency begins here (700 Hz)
const SHAPE_FROM: usize = 28;

struct Tables {
    model: Model,
    lapped: Lapped,
    /// the distribution for (level over step, context of the two coefficients before)
    pick: Vec<[u8; CONTEXTS]>,
    /// 2^(i/4), i = -100 ..= 100
    quarter: Vec<f32>,
}

impl Tables {
    fn amp(&self, quarters: i32) -> f32 {
        self.quarter[(quarters + 100).clamp(0, 200) as usize]
    }

    fn row(&self, ratio: i32) -> &[u8; CONTEXTS] {
        &self.pick[(ratio - RATIO_MIN).clamp(0, RATIOS as i32 - 1) as usize]
    }
}

/// the tables of the codec; cloning shares them
#[derive(Clone)]
pub struct Codec(Arc<Tables>);

impl Default for Codec {
    fn default() -> Codec {
        Codec::new()
    }
}

impl Codec {
    /// compute the tables (once for an app: a fraction of a millisecond)
    pub fn new() -> Codec {
        let row = |i: usize| {
            // the mean magnitude the level promises (two-sided exponential: level / sqrt 2)
            let level = math::exp2((i as i32 + RATIO_MIN) as f32 * 0.25 - 0.5);
            let mut row = [0u8; CONTEXTS];
            for (c, v) in row.iter_mut().enumerate() {
                let mean = 0.5 * level + 0.5 * (c as f32 / 3.0);
                *v = math::round(4.0 * math::log2(mean) + 20.0).clamp(0, SCALES as i32 - 1) as u8;
            }
            row
        };
        Codec(Arc::new(Tables {
            model: Model::new(),
            lapped: Lapped::new(),
            pick: (0..RATIOS).map(row).collect(),
            quarter: (-100..=100).map(|i| math::exp2(i as f32 * 0.25)).collect(),
        }))
    }

    /// an encoder with this many bytes a packet (MIN_BYTES ..= MAX_BYTES; 60 are 24 kbit/s)
    pub fn encoder(&self, bytes: usize) -> Encoder {
        Encoder { t: self.0.clone(), bytes: bytes.clamp(MIN_BYTES, MAX_BYTES), before: [0.0; FRAME], q: [0; USED] }
    }

    pub fn decoder(&self) -> Decoder {
        Decoder {
            t: self.0.clone(),
            tail: [0.0; FRAME],
            history: [0.0; HISTORY],
            noise: Noise(0x5EED),
            lost: 0,
            cover: Cover::default(),
            x: [0.0; FRAME],
            q: [0; USED],
        }
    }

    /// a checksum of the distributions and of the table that picks one: every build has to have the same
    /// (docs/VOICECHAT.md names it)
    pub fn fingerprint(&self) -> u32 {
        self.0.model.fingerprint(self.0.pick.iter().flatten().copied())
    }
}

/// a band's step (quarter octaves)
fn step_of(level: i32, band: usize, gain: i32) -> i32 {
    gain + level + TILT[band]
}

// the quantiser's settings on one scale from fine to coarse: the gain, and how many of the lower bands still use
// the next finer one
fn setting(t: usize) -> (usize, usize) {
    (t / BANDS, BANDS - 1 - t % BANDS)
}

fn band_gain(gain: usize, fine: usize, band: usize) -> i32 {
    gain as i32 + GAIN_MIN - (band < fine) as i32
}

/// the prediction's coefficients go as 4 bits each
fn shape_value(i: u32) -> f32 {
    (i as f32 - 7.5) * (0.96 / 7.5)
}

/// the magnitudes of the two coefficients before k, at most 15
fn neighbours(q: &[i32; USED], k: usize) -> (usize, usize) {
    let at = |d: usize| if k >= d { (q[k - d].unsigned_abs() as usize).min(15) } else { 0 };
    (at(1), at(2))
}

/// frames to packets
pub struct Encoder {
    t: Arc<Tables>,
    bytes: usize,
    before: [f32; FRAME],
    q: [i32; USED],
}

impl Encoder {
    /// bytes a packet
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// forget the sound so far (somebody begins to speak)
    pub fn reset(&mut self) {
        self.before = [0.0; FRAME];
    }

    /// the next 20 ms (full scale is 1.0) as a packet of bytes() bytes
    pub fn encode(&mut self, pcm: &[f32; FRAME]) -> Vec<u8> {
        let now = pcm.map(|s| if s.is_finite() { s.clamp(-2.0, 2.0) } else { 0.0 });
        let mut x = self.t.lapped.forward(&self.before, &now);
        self.before = now;

        let shape = shape_spectrum(&mut x);
        let mut env = envelope(&x);
        let mut packet = alloc::vec![0u8; self.bytes];
        // bands whose levels leap up and down may not fit their levels alone into a small packet (21 steps of 15 are
        // 248 bits): then the steps get smaller, the valleys coming up, until the packet is whole.  A flat envelope
        // always fits (about 80 bits of the smallest packet's 160)
        for most in (0..=DELTA_MAX).rev() {
            if most < DELTA_MAX {
                smooth(&mut env, most);
            }
            if self.fill(&mut packet, &x, shape.as_ref(), &env) {
                break;
            }
        }
        packet
    }

    /// the frame into the packet with these levels -> whether it is whole
    fn fill(&mut self, packet: &mut [u8], x: &[f32; FRAME], shape: Option<&[u32; SHAPE_ORDER]>, env: &[i32; BANDS]) -> bool {
        let head = 2 + if shape.is_some() { 4 * SHAPE_ORDER } else { 0 } + 7 + 5 + 6;
        let delta = &self.t.model.delta;
        let env_cost: i32 = env.windows(2).map(|w| delta.cost[(w[1] - w[0] + DELTA_MAX) as usize] as i32).sum();
        let budget = (self.bytes as i32 * 8 - head as i32 - 3) * 256 - env_cost;

        // the finest setting that fits
        let (mut lo, mut hi) = (0usize, GAINS * BANDS - 1);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.quantise(x, env, mid, budget) <= budget {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        // (the costs are rounded: once in a while the packet is full a bit early)
        for t in hi..GAINS * BANDS {
            self.quantise(x, env, t, i32::MAX);
            if self.write(packet, shape, env, t) {
                return true;
            }
        }
        false
    }

    /// quantise into self.q -> what the coefficients cost (1/256 bit); stops early above limit
    fn quantise(&mut self, x: &[f32; FRAME], env: &[i32; BANDS], t: usize, limit: i32) -> i32 {
        let (gain, fine) = setting(t);
        let tables = &self.t;
        let mut cost = 0i32;
        for b in 0..BANDS {
            let step = step_of(env[b], b, band_gain(gain, fine, b));
            let ratio = 2 * env[b] - step;
            let range = EDGES[b]..EDGES[b + 1];
            if ratio < SKIP_BELOW || env[b] <= ENV_MIN {
                self.q[range].fill(0);
                continue;
            }
            let (inv, row) = (tables.amp(-step), tables.row(ratio));
            let (mut a, mut c) = neighbours(&self.q, range.start);
            for k in range {
                let m = ((x[k].abs() * inv).min(16_000.0) + ROUND) as usize;
                cost += tables.model.magnitude[row[2 * a + c] as usize].cost[m.min(ESCAPE)] as i32;
                if m >= ESCAPE {
                    cost += 256 * (2 * (m - ESCAPE + 1).ilog2() as i32 + 1);
                }
                self.q[k] = if x[k] < 0.0 { -(m as i32) } else { m as i32 };
                c = a;
                a = m.min(15);
            }
            if cost > limit {
                return i32::MAX;
            }
        }
        cost
    }

    fn write(&self, out: &mut [u8], shape: Option<&[u32; SHAPE_ORDER]>, env: &[i32; BANDS], t: usize) -> bool {
        let (gain, fine) = setting(t);
        let model = &self.t.model;
        let mut w = Writer::new(out);
        w.raw(0, 1); // the version
        w.raw(shape.is_some() as u32, 1);
        for &i in shape.into_iter().flatten() {
            w.raw(i, 4);
        }
        w.raw(gain as u32, 7);
        w.raw(fine as u32, 5);
        w.raw((env[0] - ENV_MIN) as u32, 6);
        for p in env.windows(2) {
            model.delta.write(&mut w, (p[1] - p[0] + DELTA_MAX) as usize);
        }
        for b in 0..BANDS {
            let ratio = 2 * env[b] - step_of(env[b], b, band_gain(gain, fine, b));
            if ratio < SKIP_BELOW || env[b] <= ENV_MIN {
                continue;
            }
            let row = self.t.row(ratio);
            let (mut a, mut c) = neighbours(&self.q, EDGES[b]);
            for &q in &self.q[EDGES[b]..EDGES[b + 1]] {
                let m = q.unsigned_abs() as usize;
                model.magnitude[row[2 * a + c] as usize].write(&mut w, m.min(ESCAPE));
                if m >= ESCAPE {
                    // Elias gamma: as many ones as the number has bits after its first, a zero, those bits
                    let e = (m - ESCAPE + 1) as u32;
                    let n = e.ilog2();
                    for _ in 0..n {
                        w.raw(1, 1);
                    }
                    w.raw(0, 1);
                    w.raw(e, n);
                }
                if m > 0 {
                    w.raw((q < 0) as u32, 1);
                }
                c = a;
                a = m.min(15);
            }
        }
        w.finish()
    }
}

/// the level of every band in half octaves of amplitude, neighbours at most DELTA_MAX apart
fn envelope(x: &[f32; FRAME]) -> [i32; BANDS] {
    let mut env = [0i32; BANDS];
    for (b, e) in env.iter_mut().enumerate() {
        let band = &x[EDGES[b]..EDGES[b + 1]];
        *e = math::round(math::log2(math::power(band) / band.len() as f32 + 1.0e-14)).clamp(ENV_MIN, ENV_MIN + 63);
    }
    // valleys beside steep edges come up until every difference has a symbol
    smooth(&mut env, DELTA_MAX);
    env
}

/// neighbouring levels at most `most` apart: the lower ones come up
fn smooth(env: &mut [i32; BANDS], most: i32) {
    for b in 1..BANDS {
        env[b] = env[b].max(env[b - 1] - most);
    }
    for b in (0..BANDS - 1).rev() {
        env[b] = env[b].max(env[b + 1] - most);
    }
}

/// replace the coefficients by what the four below do not predict, when that pays: an onset within the frame makes
/// the spectrum predictable, and the noise added to the rest comes out with the onset's shape
fn shape_spectrum(x: &mut [f32; FRAME]) -> Option<[u32; SHAPE_ORDER]> {
    let mut flat = [0.0f32; USED];
    for b in 0..BANDS {
        let range = EDGES[b]..EDGES[b + 1];
        let g = 1.0 / (math::rms(&x[range.clone()]) + 1.0e-7);
        for k in range {
            flat[k] = x[k] * g;
        }
    }
    let flat = &flat[SHAPE_FROM..];
    let mut r = [0.0f32; SHAPE_ORDER + 1];
    for (lag, v) in r.iter_mut().enumerate() {
        *v = flat[lag..].iter().zip(flat).map(|(a, b)| a * b).sum();
    }
    if r[0] < 1.0 {
        return None;
    }
    // Levinson's recursion: the reflection coefficients and what is left of the energy
    let (mut a, mut k, mut left) = ([0.0f32; SHAPE_ORDER + 1], [0.0f32; SHAPE_ORDER], r[0]);
    a[0] = 1.0;
    for i in 1..=SHAPE_ORDER {
        let sum: f32 = (0..i).map(|j| a[j] * r[i - j]).sum();
        k[i - 1] = (-sum / left).clamp(-0.9995, 0.9995);
        grow(&mut a, i, k[i - 1]);
        left *= 1.0 - k[i - 1] * k[i - 1];
    }
    if left > 0.6 * r[0] {
        return None;
    }
    let idx = k.map(|k| math::round(k * (7.5 / 0.96) + 7.5).clamp(0, 15) as u32);
    let a = predictor(&idx);
    let mut past = [0.0f32; SHAPE_ORDER];
    for v in x[SHAPE_FROM..USED].iter_mut() {
        let s = *v;
        *v = s + (0..SHAPE_ORDER).map(|i| a[i + 1] * past[i]).sum::<f32>();
        past.copy_within(0..SHAPE_ORDER - 1, 1);
        past[0] = s;
    }
    Some(idx)
}

/// the predictor of order i from the one of order i - 1 and a reflection coefficient
fn grow(a: &mut [f32; SHAPE_ORDER + 1], i: usize, k: f32) {
    let old = *a;
    for j in 1..i {
        a[j] = old[j] + k * old[i - j];
    }
    a[i] = k;
}

/// the predictor from the 4-bit values in the packet
fn predictor(idx: &[u32; SHAPE_ORDER]) -> [f32; SHAPE_ORDER + 1] {
    let mut a = [0.0f32; SHAPE_ORDER + 1];
    a[0] = 1.0;
    for (i, &v) in idx.iter().enumerate() {
        grow(&mut a, i + 1, shape_value(v));
    }
    a
}

/// the sound kept for covering a loss (60 ms)
const HISTORY: usize = 960;
/// the pitch periods looked for: 444 Hz to 50 Hz
const PERIODS: core::ops::RangeInclusive<usize> = 36..=320;

/// what covers a loss: the sound before it, its pitch period (samples) and how much of it has one (0 ..= 1)
#[derive(Default)]
struct Cover {
    from: Vec<f32>,
    period: f32,
    voiced: f32,
}

/// packets to frames
pub struct Decoder {
    t: Arc<Tables>,
    /// the second half of the last frame, which the next one adds to
    tail: [f32; FRAME],
    history: [f32; HISTORY],
    noise: Noise,
    /// frames covered since the last packet
    lost: u32,
    cover: Cover,
    x: [f32; FRAME],
    q: [i32; USED],
}

impl Decoder {
    /// forget the sound so far
    pub fn reset(&mut self) {
        self.tail = [0.0; FRAME];
        self.history = [0.0; HISTORY];
        self.lost = 0;
    }

    /// 20 ms of sound from a packet -> false: no packet of this codec, out holds cover for it instead
    pub fn decode(&mut self, packet: &[u8], out: &mut [f32; FRAME]) -> bool {
        if !(MIN_BYTES..=MAX_BYTES).contains(&packet.len()) || self.spectrum(packet).is_none() {
            self.conceal(out);
            return false;
        }
        let halves = self.t.lapped.inverse(&self.x);
        self.join(halves, out);
        self.lost = 0;
        true
    }

    /// 20 ms of sound where a packet is missing
    pub fn conceal(&mut self, out: &mut [f32; FRAME]) {
        if self.lost == 0 {
            let (period, like) = pitch::best_period(&self.history, PERIODS);
            self.cover.period = period;
            self.cover.voiced = if period > 0.0 { ((like - 0.35) / 0.35).clamp(0.0, 1.0) } else { 0.0 };
            self.cover.from.clear();
            self.cover.from.extend_from_slice(&self.history);
        }
        // (after 110 ms there is nothing left to say)
        let start = self.lost.min(8) as usize * FRAME;
        let first = core::array::from_fn(|i| self.cover.sample(start + i));
        let second = core::array::from_fn(|i| self.cover.sample(start + FRAME + i));
        let halves = self.t.lapped.alias(&first, &second);
        self.join(halves, out);
        self.lost = self.lost.saturating_add(1);
    }

    /// the last 20 ms after a speaker stopped: what the last packet left over, fading out; then as after reset()
    pub fn end(&mut self, out: &mut [f32; FRAME]) {
        *out = self.tail.map(|v| v.clamp(-1.5, 1.5));
        self.reset();
    }

    fn join(&mut self, (first, second): ([f32; FRAME], [f32; FRAME]), out: &mut [f32; FRAME]) {
        for ((o, t), f) in out.iter_mut().zip(&self.tail).zip(&first) {
            *o = (t + f).clamp(-1.5, 1.5);
        }
        self.tail = second;
        self.history.copy_within(FRAME.., 0);
        self.history[HISTORY - FRAME..].copy_from_slice(out);
    }

    /// a packet's coefficients into self.x (None: not one of this codec)
    fn spectrum(&mut self, packet: &[u8]) -> Option<()> {
        let t = &self.t;
        let mut r = Reader::new(packet);
        if r.raw(1) != 0 {
            return None; // a later version
        }
        let mut shape = None;
        if r.raw(1) != 0 {
            let mut idx = [0u32; SHAPE_ORDER];
            idx.iter_mut().for_each(|v| *v = r.raw(4));
            shape = Some(predictor(&idx));
        }
        let (gain, fine) = (r.raw(7) as usize, r.raw(5) as usize);
        if fine >= BANDS {
            return None;
        }
        let mut env = [0i32; BANDS];
        env[0] = r.raw(6) as i32 + ENV_MIN;
        for b in 1..BANDS {
            env[b] = env[b - 1] + r.symbol(&t.model.delta.cum) as i32 - DELTA_MAX;
            if !(ENV_MIN..=ENV_MIN + 63).contains(&env[b]) {
                return None;
            }
        }
        self.x = [0.0; FRAME];
        for b in 0..BANDS {
            let range = EDGES[b]..EDGES[b + 1];
            let step = step_of(env[b], b, band_gain(gain, fine, b));
            let ratio = 2 * env[b] - step;
            let level = t.amp(2 * env[b]);
            if env[b] <= ENV_MIN || ratio < SKIP_BELOW {
                self.q[range.clone()].fill(0);
                if env[b] > ENV_MIN {
                    // (noise evenly within -a .. a has the level a / sqrt 3)
                    self.x[range].iter_mut().for_each(|x| *x = level * 0.9 * 1.732 * self.noise.next());
                }
                continue;
            }
            let (delta, row) = (t.amp(step), t.row(ratio));
            let (mut a, mut c) = neighbours(&self.q, range.start);
            let (mut zeros, mut coded) = (0u32, 0.0f32);
            for k in range.clone() {
                let mut m = r.symbol(&t.model.magnitude[row[2 * a + c] as usize].cum);
                if m >= ESCAPE {
                    let mut n = 0;
                    while r.raw(1) == 1 {
                        n += 1;
                        if n > ESCAPE_BITS {
                            return None;
                        }
                    }
                    m = ESCAPE - 1 + ((1 << n) | r.raw(n)) as usize;
                }
                let neg = m > 0 && r.raw(1) == 1;
                self.q[k] = if neg { -(m as i32) } else { m as i32 };
                if m == 0 {
                    zeros += 1;
                } else {
                    // (within a step the smaller values are the likelier ones)
                    let v = (m as f32 - if m == 1 { 0.03 } else { 0.07 }) * delta;
                    coded += v * v;
                    self.x[k] = if neg { -v } else { v };
                }
                c = a;
                a = m.min(15);
            }
            if r.overrun() {
                return None;
            }
            if zeros > 0 {
                let missing = (level * level * range.len() as f32 - coded).max(0.0) / zeros as f32;
                let fill = math::sqrt(missing).min(0.30 * delta) * 1.732;
                for k in range {
                    if self.q[k] == 0 {
                        self.x[k] = fill * self.noise.next();
                    }
                }
            }
        }
        if let Some(a) = shape {
            let mut past = [0.0f32; SHAPE_ORDER];
            for v in self.x[SHAPE_FROM..USED].iter_mut() {
                *v -= (0..SHAPE_ORDER).map(|i| a[i + 1] * past[i]).sum::<f32>();
                past.copy_within(0..SHAPE_ORDER - 1, 1);
                past[0] = *v;
            }
        }
        // a made-up packet may ask for any level
        self.x.iter().all(|v| v.abs() < 400.0).then_some(())
    }
}

impl Cover {
    /// sample n after the last good one
    fn sample(&self, n: usize) -> f32 {
        // whole for 15 ms, then down to nothing at 110 ms
        let gain = 1.0 - (n as f32 / RATE as f32 - 0.015).max(0.0) / 0.095;
        if gain <= 0.0 {
            return 0.0;
        }
        let mut v = 0.0;
        if self.voiced > 0.0 {
            // the last period again and again, faded over into the one before it at the seam
            let (p, end) = (self.period, HISTORY as f32);
            let ph = n as f32 - (n as f32 / p) as u32 as f32 * p;
            let seam = 0.2 * p;
            let w = ((ph - (p - seam)) / seam).max(0.0);
            v += self.voiced * (self.at(end - p + ph) * (1.0 - w) + self.at(end - 2.0 * p + ph) * w);
        }
        if self.voiced < 1.0 {
            // grains of 10 ms from changing places of the last 40 ms, overlapped
            const HOP: usize = 80;
            let grain = |g: usize, off: usize| {
                let place = (g as u32).wrapping_mul(0x9E37_79B1) >> 22; // 0 .. 1024
                self.from[HISTORY - 640 + place as usize * 480 / 1024 + off]
            };
            let (g, off) = (n / HOP, n % HOP);
            let w = off as f32 / HOP as f32;
            let mix = grain(g, off + HOP) * math::sqrt(1.0 - w) + grain(g + 1, off) * math::sqrt(w);
            v += (1.0 - self.voiced) * 0.85 * mix;
        }
        v * gain
    }

    /// the sound before the loss at a place between two samples
    fn at(&self, at: f32) -> f32 {
        let i = at.max(0.0) as usize;
        let a = self.from.get(i).copied().unwrap_or(0.0);
        let b = self.from.get(i + 1).copied().unwrap_or(a);
        a + (b - a) * (at.max(0.0) - i as f32)
    }
}

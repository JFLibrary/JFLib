// entropy -- arithmetic coding into a buffer of a fixed size, and the codec's distributions
//
// The coder is the classic one with a 32-bit interval: symbol() narrows it to a share of 2^prec, bits that are
// settled go out, the decoder follows.  A Writer never writes past its buffer (finish() says whether the
// symbols fitted); a Reader reads zeros past the end (overrun() says that it did).
//
// The distributions are computed, not trained: magnitudes follow a two-sided exponential one, 36 scales in
// quarter octaves, the differences of the envelope another.  Both ends compute them with the same portable
// math (math.rs), so the stream carries none of it; fingerprint() is the check of it (docs/VOICECHAT.md).

use alloc::vec::Vec;

use crate::math;

const HALF: u64 = 1 << 31;
const QUARTER: u64 = 1 << 30;
/// the frequencies of a distribution add up to 2^PREC
pub(crate) const PREC: u32 = 15;

pub(crate) struct Writer<'a> {
    out: &'a mut [u8],
    bits: usize,
    low: u64,
    high: u64,
    pending: usize,
}

impl<'a> Writer<'a> {
    pub(crate) fn new(out: &'a mut [u8]) -> Writer<'a> {
        out.fill(0);
        Writer { out, bits: 0, low: 0, high: 2 * HALF - 1, pending: 0 }
    }

    fn put(&mut self, b: bool) {
        if let Some(o) = self.out.get_mut(self.bits / 8) {
            *o |= (b as u8) << (7 - self.bits % 8);
        }
        self.bits += 1;
    }

    fn bit(&mut self, b: bool) {
        self.put(b);
        for _ in 0..core::mem::take(&mut self.pending) {
            self.put(!b);
        }
    }

    /// a symbol with the share freq / 2^prec that starts at cum
    pub(crate) fn symbol(&mut self, cum: u32, freq: u32, prec: u32) {
        let range = self.high - self.low + 1;
        self.high = self.low + ((range * (cum + freq) as u64) >> prec) - 1;
        self.low += (range * cum as u64) >> prec;
        loop {
            if self.high < HALF {
                self.bit(false);
            } else if self.low >= HALF {
                self.bit(true);
                self.low -= HALF;
                self.high -= HALF;
            } else if self.low >= QUARTER && self.high < HALF + QUARTER {
                self.pending += 1;
                self.low -= QUARTER;
                self.high -= QUARTER;
            } else {
                return;
            }
            self.low *= 2;
            self.high = self.high * 2 + 1;
        }
    }

    /// n equally likely bits (at most 15)
    pub(crate) fn raw(&mut self, value: u32, n: u32) {
        if n > 0 {
            self.symbol(value & ((1 << n) - 1), 1, n);
        }
    }

    /// the last bits -> whether everything fitted into the buffer
    pub(crate) fn finish(mut self) -> bool {
        self.pending += 1;
        let b = self.low >= QUARTER;
        self.bit(b);
        self.bits <= self.out.len() * 8
    }
}

pub(crate) struct Reader<'a> {
    data: &'a [u8],
    bits: usize,
    low: u64,
    high: u64,
    /// always within low ..= high: every symbol taken holds it
    code: u64,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Reader<'a> {
        let mut r = Reader { data, bits: 0, low: 0, high: 2 * HALF - 1, code: 0 };
        for _ in 0..32 {
            r.code = r.code * 2 + r.next();
        }
        r
    }

    fn next(&mut self) -> u64 {
        let b = self.data.get(self.bits / 8).map_or(0, |v| (v >> (7 - self.bits % 8)) & 1);
        self.bits += 1;
        b as u64
    }

    /// where in 0 .. 2^prec the next symbol lies
    fn peek(&self, prec: u32) -> u32 {
        let range = self.high - self.low + 1;
        ((((self.code - self.low + 1) << prec) - 1) / range) as u32
    }

    fn take(&mut self, cum: u32, freq: u32, prec: u32) {
        let range = self.high - self.low + 1;
        self.high = self.low + ((range * (cum + freq) as u64) >> prec) - 1;
        self.low += (range * cum as u64) >> prec;
        loop {
            let off = if self.high < HALF {
                0
            } else if self.low >= HALF {
                HALF
            } else if self.low >= QUARTER && self.high < HALF + QUARTER {
                QUARTER
            } else {
                return;
            };
            self.low = (self.low - off) * 2;
            self.high = (self.high - off) * 2 + 1;
            self.code = (self.code - off) * 2 + self.next();
        }
    }

    /// the next symbol of a distribution (cum: where each symbol begins, 0 first, then the end 2^PREC)
    pub(crate) fn symbol(&mut self, cum: &[u16]) -> usize {
        let v = self.peek(PREC);
        let mut s = 0;
        while s + 2 < cum.len() && cum[s + 1] as u32 <= v {
            s += 1;
        }
        self.take(cum[s] as u32, (cum[s + 1] - cum[s]) as u32, PREC);
        s
    }

    pub(crate) fn raw(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let v = self.peek(n).min((1 << n) - 1);
        self.take(v, 1, n);
        v
    }

    /// more was read than a whole packet holds: a damaged or a foreign one
    pub(crate) fn overrun(&self) -> bool {
        self.bits > self.data.len() * 8 + 34
    }
}

/// magnitudes 0 .. ESCAPE have a symbol of their own, ESCAPE stands for it and everything above
pub(crate) const ESCAPE: usize = 15;
const MAGNITUDES: usize = ESCAPE + 1;
/// the envelope's steps from a band to the next: -DELTA_MAX ..= DELTA_MAX
pub(crate) const DELTA_MAX: i32 = 15;
const DELTAS: usize = 2 * DELTA_MAX as usize + 1;
/// scales of the magnitudes' distribution: 2^(i/4 - 5)
pub(crate) const SCALES: usize = 36;
/// the quantiser takes the magnitude n + 1 from n + 1 - ROUND on
pub(crate) const ROUND: f32 = 0.36;

/// a distribution: where each symbol begins and what it costs (in 1/256 bit)
#[derive(Clone)]
pub(crate) struct Table<const N: usize, const M: usize> {
    pub(crate) cum: [u16; M],
    pub(crate) cost: [u16; N],
}

impl<const N: usize, const M: usize> Table<N, M> {
    // the weights as shares of 2^PREC, each at least 1, what rounding leaves over to the likeliest
    fn new(w: &[f32; N]) -> Table<N, M> {
        let spare = (1u32 << PREC) - N as u32;
        let sum: f32 = w.iter().sum();
        let mut freq = [0u32; N];
        for (f, w) in freq.iter_mut().zip(w) {
            *f = 1 + (w / sum * spare as f32) as u32;
        }
        let top = (0..N).max_by_key(|&i| (freq[i], N - i)).unwrap_or(0);
        freq[top] += (1u32 << PREC).saturating_sub(freq.iter().sum());
        let mut t = Table { cum: [0; M], cost: [0; N] };
        for i in 0..N {
            t.cum[i + 1] = t.cum[i] + freq[i] as u16;
            t.cost[i] = ((PREC as f32 - math::log2(freq[i] as f32)) * 256.0 + 0.5) as u16;
        }
        t
    }

    pub(crate) fn write(&self, w: &mut Writer, symbol: usize) {
        w.symbol(self.cum[symbol] as u32, (self.cum[symbol + 1] - self.cum[symbol]) as u32, PREC);
    }
}

#[derive(Clone)]
pub(crate) struct Model {
    /// magnitudes, one table a scale; a cost includes the sign's bit
    pub(crate) magnitude: Vec<Table<MAGNITUDES, { MAGNITUDES + 1 }>>,
    /// envelope steps, symbol = step + DELTA_MAX
    pub(crate) delta: Table<DELTAS, { DELTAS + 1 }>,
}

impl Model {
    pub(crate) fn new() -> Model {
        let exp = |x: f32| math::exp2(x * core::f32::consts::LOG2_E);
        let magnitude = (0..SCALES)
            .map(|i| {
                // cut at the quantiser's decision points, with a tail a little heavier than exponential
                let b = math::exp2(i as f32 * 0.25 - 5.0);
                let tail = |x: f32| 0.94 * exp(-x / b) + 0.06 * exp(-x / (2.2 * b));
                let mut w = [0.0f32; MAGNITUDES];
                w[0] = 1.0 - tail(1.0 - ROUND);
                for (n, v) in w.iter_mut().enumerate().skip(1) {
                    let above = if n == ESCAPE { 0.0 } else { tail(n as f32 + 1.0 - ROUND) };
                    *v = tail(n as f32 - ROUND) - above;
                }
                let mut t = Table::new(&w);
                for c in t.cost.iter_mut().skip(1) {
                    *c += 256;
                }
                t
            })
            .collect();
        let mut w = [0.0f32; DELTAS];
        for (i, v) in w.iter_mut().enumerate() {
            *v = exp(-((i as i32 - DELTA_MAX).abs() as f32) / 1.9) + 0.0006;
        }
        Model { magnitude, delta: Table::new(&w) }
    }

    /// FNV-1a over every distribution and what chooses among them (pick: a byte each): equal on every target, or the
    /// two ends do not understand each other
    pub(crate) fn fingerprint(&self, pick: impl Iterator<Item = u8>) -> u32 {
        let cums = self.magnitude.iter().flat_map(|t| t.cum.iter()).chain(self.delta.cum.iter());
        cums.flat_map(|c| c.to_le_bytes()).chain(pick).fold(0x811C_9DC5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
    }
}

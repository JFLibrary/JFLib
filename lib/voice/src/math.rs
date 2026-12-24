// math -- the functions the codec's tables and the levels need, from rt's portable math: the same code and
// so the same bits on every target.  An encoder in the browser and a decoder on a phone work with equal
// tables, and a test's numbers hold everywhere.

// rt::x87 is the x87 unit on x86-64 and portable/math.rs elsewhere; rt::portable::math is portable/math.rs
// on every target but the browser, where rt::x87 already is it (as in lib/physics)
#[cfg(not(target_arch = "wasm32"))]
use rt::portable::math as pmath;
#[cfg(target_arch = "wasm32")]
use rt::x87 as pmath;

/// the square root, 0 for what has none
pub(crate) fn sqrt(x: f32) -> f32 {
    if x > 0.0 { rt::fx::sqrtd(x as f64) as f32 } else { 0.0 }
}

/// 2^x
pub(crate) fn exp2(x: f32) -> f32 {
    pmath::exp2(x.clamp(-120.0, 120.0) as f64) as f32
}

/// the binary logarithm, -120 at most for anything too small for it
pub(crate) fn log2(x: f32) -> f32 {
    if x > 1.0e-36 { pmath::log2(x as f64) as f32 } else { -120.0 }
}

/// (sin, cos)
pub(crate) fn sin_cos(x: f64) -> (f32, f32) {
    let (c, s) = pmath::sincos(x); // rt's order is the x87 unit's: cosine first
    (s as f32, c as f32)
}

/// the nearest integer (halves away from zero)
pub(crate) fn round(x: f32) -> i32 {
    if x >= 0.0 { (x + 0.5) as i32 } else { -((0.5 - x) as i32) }
}

/// an amplitude in dB (1 is 0 dB; silence -100)
pub(crate) fn db(x: f32) -> f32 {
    if x > 1.0e-5 { 6.020_6 * log2(x) } else { -100.0 }
}

/// the amplitude of a level in dB
pub(crate) fn from_db(db: f32) -> f32 {
    exp2(db * (1.0 / 6.020_6))
}

pub(crate) fn power(x: &[f32]) -> f32 {
    x.iter().map(|v| v * v).sum()
}

pub(crate) fn rms(x: &[f32]) -> f32 {
    sqrt(power(x) / x.len().max(1) as f32)
}

/// a small generator for noise that fills gaps (not for secrets)
#[derive(Clone)]
pub(crate) struct Noise(pub(crate) u32);

impl Noise {
    /// -1 .. 1, evenly
    pub(crate) fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(self.0 | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) >> 8) as f32 * (2.0 / 16_777_216.0) - 1.0
    }
}

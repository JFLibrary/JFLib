// mix -- voices summed into stereo: gains that move without a click, peaks bent instead of cut

use crate::front::limit;

/// a voice's place in the mix: its gains left and right, moved from the last block's to this one's
#[derive(Clone, Copy, Debug, Default)]
pub struct Ramp {
    last: Option<(f32, f32)>,
}

impl Ramp {
    /// add a mono voice to left / right pairs, as many as both hold (the first block starts with its gains, no ramp)
    pub fn add(&mut self, mono: &[f32], left: f32, right: f32, out: &mut [f32]) {
        let clean = |g: f32| if g.is_finite() { g.clamp(0.0, 4.0) } else { 0.0 };
        let (l1, r1) = (clean(left), clean(right));
        let (l0, r0) = self.last.unwrap_or((l1, r1));
        // (the gains arrive with the last pair written: the next block goes on where this one ended)
        let n = mono.len().min(out.len() / 2);
        if n == 0 {
            return;
        }
        for (i, (f, s)) in out.chunks_exact_mut(2).zip(mono).enumerate() {
            let t = (i + 1) as f32 / n as f32;
            f[0] += s * (l0 + (l1 - l0) * t);
            f[1] += s * (r0 + (r1 - r0) * t);
        }
        self.last = Some((l1, r1));
    }
}

/// the finished sum: -1 ..= 1 whatever was added, untouched up to 0.7
pub fn finish(out: &mut [f32]) {
    for v in out {
        *v = if v.is_finite() { limit(*v) } else { 0.0 };
    }
}

// pitch -- the pitch period of the sound so far (normalised cross-correlation), for covering a loss

use core::ops::RangeInclusive;

use crate::math;

/// the samples compared
const LEN: usize = 320;

/// how like the last LEN samples are to those lag before them (-1 ..= 1)
fn alike(x: &[f32], lag: usize) -> f32 {
    let Some(from) = x.len().checked_sub(LEN + lag) else { return 0.0 };
    let (a, b) = (&x[from + lag..], &x[from..from + LEN]);
    let ab: f32 = a.iter().zip(b).map(|(p, q)| p * q).sum();
    ab / math::sqrt((math::power(a) + 1.0e-9) * (math::power(b) + 1.0e-9))
}

/// the best period at the end of x -> (samples with a fraction, likeness), (0, 0) without one.  A short period wins
/// against its multiples unless they fit clearly better
pub(crate) fn best_period(x: &[f32], lags: RangeInclusive<usize>) -> (f32, f32) {
    let (min, max) = (*lags.start(), *lags.end());
    let best_in = |lags: RangeInclusive<usize>| {
        lags.map(|lag| (lag, alike(x, lag))).fold((0usize, 0.0f32), |best, v| if v.1 > best.1 { v } else { best })
    };
    let best = best_in(lags);
    if best.0 == 0 {
        return (0.0, 0.0);
    }
    let mut pick = best;
    for div in 2..=6 {
        let near = best.0 / div;
        if near < min {
            break;
        }
        let short = best_in((near - 2).max(min)..=(near + 2).min(max));
        if short.1 > 0.86 * best.1 && short.1 > 0.3 {
            pick = short;
        }
    }
    // a parabola through the neighbours gives the fraction
    let (below, above) = (alike(x, pick.0 - 1), alike(x, pick.0 + 1));
    let bend = below - 2.0 * pick.1 + above;
    let frac = if bend < -1.0e-6 { (0.5 * (below - above) / bend).clamp(-0.5, 0.5) } else { 0.0 };
    (pick.0 as f32 + frac, pick.1)
}

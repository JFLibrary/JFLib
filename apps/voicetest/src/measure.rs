// measure -- how much of speech is left, in numbers: for telling whether something broke and which of two
// versions is better.  They do not replace ears.
//
//   snr(a, b)            the signal-to-noise ratio (dB), the mean over the 20 ms pieces that are not silent
//   distance(a, b)       how far the spectra in third octaves are apart (dB), without the overall level
//   likeness(a, b)       how alike the movements of the loudness in 15 bands are over a quarter of a second,
//                        0 ..= 1: speech is understood through these movements (the idea of the published
//                        short-time intelligibility measures; this implementation and its constants are
//                        JFLib's own).  Above about 0.8 speech is understood without effort
//
// a is the original, b what came out, both at 16 kHz and lined up.

use alloc::vec::Vec;

use rt::x87::{cos, exp2, log2, sin};

const SIZE: usize = 512;
const HOP: usize = 128;
const BANDS: usize = 15;

fn sqrt(x: f32) -> f32 {
    rt::fx::sqrt(x.max(0.0))
}

fn power(x: &[f32]) -> f32 {
    x.iter().map(|v| v * v).sum()
}

pub fn rms(x: &[f32]) -> f32 {
    sqrt(power(x) / x.len().max(1) as f32)
}

fn db(x: f32) -> f32 {
    (6.020_6 * log2(x.max(1.0e-9) as f64)) as f32
}

pub fn snr(a: &[f32], b: &[f32]) -> f32 {
    let (mut sum, mut n) = (0.0f32, 0u32);
    for (p, q) in a.chunks_exact(320).zip(b.chunks_exact(320)) {
        if power(p) < 320.0 * 1.0e-5 {
            continue;
        }
        let noise: f32 = p.iter().zip(q).map(|(x, y)| (x - y) * (x - y)).sum();
        sum += (0.5 * db(power(p) / noise.max(1.0e-9))).clamp(-10.0, 35.0);
        n += 1;
    }
    sum / n.max(1) as f32
}

/// the discrete Fourier transform of a power of two, in place (re, im)
fn fft(x: &mut [(f32, f32)], turn: &[(f32, f32)]) {
    let n = x.len();
    if n == 1 {
        return;
    }
    let (mut even, mut odd): (Vec<_>, Vec<_>) = (x.iter().copied().step_by(2).collect(), x.iter().copied().skip(1).step_by(2).collect());
    fft(&mut even, turn);
    fft(&mut odd, turn);
    for k in 0..n / 2 {
        let (w, o) = (turn[k * (SIZE / n)], odd[k]);
        let t = (w.0 * o.0 - w.1 * o.1, w.0 * o.1 + w.1 * o.0);
        x[k] = (even[k].0 + t.0, even[k].1 + t.1);
        x[k + n / 2] = (even[k].0 - t.0, even[k].1 - t.1);
    }
}

/// the amplitude in third octaves from 150 Hz to 4.3 kHz, every 8 ms
fn bands(x: &[f32]) -> Vec<[f32; BANDS]> {
    use core::f64::consts::TAU;
    let turn: Vec<(f32, f32)> = (0..SIZE / 2).map(|k| TAU * k as f64 / SIZE as f64).map(|a| (cos(a) as f32, -sin(a) as f32)).collect();
    let window: Vec<f32> = (0..SIZE).map(|i| (0.5 - 0.5 * cos(TAU * (i as f64 + 0.5) / SIZE as f64)) as f32).collect();
    let edge = |k: f64| (150.0 * exp2(k / 3.0) * SIZE as f64 / 16_000.0 + 0.5) as usize;
    (0..(x.len().max(SIZE) - SIZE) / HOP)
        .map(|s| {
            let mut v: Vec<(f32, f32)> = x[s * HOP..].iter().zip(&window).map(|(x, w)| (x * w, 0.0)).collect();
            fft(&mut v, &turn);
            core::array::from_fn(|k| {
                let (from, to) = (edge(k as f64 - 0.5), edge(k as f64 + 0.5));
                sqrt(v[from..to.max(from + 1)].iter().map(|c| c.0 * c.0 + c.1 * c.1).sum())
            })
        })
        .collect()
}

pub fn distance(a: &[f32], b: &[f32]) -> f32 {
    let (a, b) = (bands(a), bands(b));
    let top = a.iter().map(|r| r.iter().sum::<f32>()).fold(0.0f32, f32::max);
    let (mut sum, mut n) = (0.0f32, 0u32);
    for (p, q) in a.iter().zip(&b).filter(|(p, _)| p.iter().sum::<f32>() > 0.02 * top) {
        let d: [f32; BANDS] = core::array::from_fn(|k| db((q[k] + 1.0e-3 * top) / (p[k] + 1.0e-3 * top)));
        let mean = d.iter().sum::<f32>() / BANDS as f32;
        sum += sqrt(d.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / BANDS as f32);
        n += 1;
    }
    sum / n.max(1) as f32
}

pub fn likeness(a: &[f32], b: &[f32]) -> f32 {
    const PIECE: usize = 32;
    let (a, b) = (bands(a), bands(b));
    let top = a.iter().map(|r| power(r)).fold(0.0f32, f32::max);
    // (pauses do not count: 40 dB below the loudest moment)
    let keep: Vec<usize> = (0..a.len().min(b.len())).filter(|&i| power(&a[i]) > 1.0e-4 * top).collect();
    let (mut sum, mut n) = (0.0f32, 0u32);
    for piece in keep.windows(PIECE).step_by(PIECE / 2) {
        for k in 0..BANDS {
            let x: Vec<f32> = piece.iter().map(|&i| a[i][k]).collect();
            let y: Vec<f32> = piece.iter().map(|&i| b[i][k]).collect();
            if power(&x) < 1.0e-9 {
                continue;
            }
            // the same level, and no more than 15 dB above the original
            let g = sqrt(power(&x) / power(&y).max(1.0e-12));
            let y: Vec<f32> = y.iter().zip(&x).map(|(v, r)| (v * g).min(r * 6.6)).collect();
            let mean = |v: &[f32]| v.iter().sum::<f32>() / PIECE as f32;
            let (mx, my) = (mean(&x), mean(&y));
            let mut s = [0.0f32; 3];
            for (p, q) in x.iter().zip(&y) {
                s[0] += (p - mx) * (q - my);
                s[1] += (p - mx) * (p - mx);
                s[2] += (q - my) * (q - my);
            }
            sum += s[0] / sqrt(s[1] * s[2] + 1.0e-20);
            n += 1;
        }
    }
    (sum / n.max(1) as f32).max(0.0)
}

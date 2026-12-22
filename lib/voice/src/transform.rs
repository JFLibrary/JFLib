// transform -- the codec's lapped cosine transform (MDCT): 640 windowed samples give 320 coefficients of
// 25 Hz, neighbouring frames overlap by half (a sine window).  Orthonormal: the energy stays, and the inverse
// is the same transform.  It runs over a complex FFT of 160 points (4 x 4 x 2 x 5, self-sorting).

use alloc::vec::Vec;

use crate::FRAME;
use crate::math::sin_cos;

const N: usize = FRAME;
const POINTS: usize = N / 2;
const STAGES: [usize; 4] = [4, 4, 2, 5];

#[derive(Clone, Copy)]
struct Complex {
    re: f32,
    im: f32,
}

const ZERO: Complex = Complex { re: 0.0, im: 0.0 };

impl Complex {
    /// e^(i angle) * scale
    fn turn(angle: f64, scale: f32) -> Complex {
        let (s, c) = sin_cos(angle);
        Complex { re: c * scale, im: s * scale }
    }

    #[inline(always)]
    fn mul(self, o: Complex) -> Complex {
        Complex { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }

    #[inline(always)]
    fn add(self, o: Complex) -> Complex {
        Complex { re: self.re + o.re, im: self.im + o.im }
    }

    #[inline(always)]
    fn sub(self, o: Complex) -> Complex {
        Complex { re: self.re - o.re, im: self.im - o.im }
    }
}

/// the window, the twiddles (one set for all encoders and decoders of a Codec)
pub(crate) struct Lapped {
    /// the window's rising half; the falling half is its mirror image
    window: Vec<f32>,
    /// before and after the FFT
    rotate: Vec<Complex>,
    twiddle: Vec<Complex>,
}

impl Lapped {
    pub(crate) fn new() -> Lapped {
        use core::f64::consts::{FRAC_PI_2, PI, TAU};
        // the transform's scale sqrt(2 / N), half of it in each of the two turns
        let scale = crate::math::sqrt(crate::math::sqrt(2.0 / N as f32));
        Lapped {
            window: (0..N).map(|i| sin_cos(FRAC_PI_2 * (i as f64 + 0.5) / N as f64).0).collect(),
            rotate: (0..POINTS).map(|k| Complex::turn(-PI * (8 * k + 1) as f64 / (8 * N) as f64, scale)).collect(),
            twiddle: (0..POINTS).map(|k| Complex::turn(-TAU * k as f64 / POINTS as f64, 1.0)).collect(),
        }
    }

    /// the forward FFT (not normalised): every stage writes to the other buffer, so the order comes out right
    fn fft(&self, x: &mut [Complex; POINTS]) {
        let tw = &self.twiddle;
        let mut work = [ZERO; POINTS];
        let (mut stride, mut rest) = (1usize, POINTS);
        for (stage, p) in STAGES.into_iter().enumerate() {
            let m = rest / p;
            let (src, dst) = if stage % 2 == 0 { (&*x, &mut work) } else { (&work, &mut *x) };
            for k in 0..m {
                for s in 0..stride {
                    let at = |r: usize| src[s + stride * (k + m * r)];
                    let to = stride * p * k + s;
                    if p == 4 {
                        let (a, b, c, d) = (at(0), at(1), at(2), at(3));
                        let (e, f, g, h) = (a.add(c), a.sub(c), b.add(d), b.sub(d));
                        let h = Complex { re: h.im, im: -h.re };
                        dst[to] = e.add(g);
                        dst[to + stride] = f.add(h).mul(tw[k * stride]);
                        dst[to + 2 * stride] = e.sub(g).mul(tw[2 * k * stride]);
                        dst[to + 3 * stride] = f.sub(h).mul(tw[3 * k * stride]);
                        continue;
                    }
                    for q in 0..p {
                        let sum = (1..p).fold(at(0), |sum, r| sum.add(at(r).mul(tw[q * r * (POINTS / p) % POINTS])));
                        dst[to + q * stride] = sum.mul(tw[q * k * stride % POINTS]);
                    }
                }
            }
            stride *= p;
            rest = m;
        }
        // (an even number of stages: the result is in x)
    }

    /// the cosine transform of type IV, in place
    fn cosine(&self, v: &mut [f32; N]) {
        let mut b = [ZERO; POINTS];
        for (k, (b, r)) in b.iter_mut().zip(&self.rotate).enumerate() {
            *b = Complex { re: v[2 * k], im: v[N - 1 - 2 * k] }.mul(*r);
        }
        self.fft(&mut b);
        for (k, (b, r)) in b.iter().zip(&self.rotate).enumerate() {
            let y = b.mul(*r);
            v[2 * k] = y.re;
            v[N - 1 - 2 * k] = -y.im;
        }
    }

    /// window and fold the frame before and this one
    fn fold(&self, before: &[f32; N], now: &[f32; N]) -> [f32; N] {
        let (h, w) = (N / 2, &self.window);
        let mut v = [0.0f32; N];
        for i in 0..h {
            v[i] = -(now[h - 1 - i] * w[h + i]) - now[h + i] * w[h - 1 - i];
            v[h + i] = before[i] * w[i] - before[N - 1 - i] * w[N - 1 - i];
        }
        v
    }

    /// the folded samples back in place, windowed -> the part that adds to the frame before, the part the next adds to
    fn unfold(&self, v: &[f32; N]) -> ([f32; N], [f32; N]) {
        let (h, w) = (N / 2, &self.window);
        let (mut first, mut second) = ([0.0f32; N], [0.0f32; N]);
        for i in 0..h {
            first[i] = v[h + i] * w[i];
            first[N - 1 - i] = -v[h + i] * w[N - 1 - i];
            second[h - 1 - i] = -v[i] * w[h + i];
            second[h + i] = -v[i] * w[h - 1 - i];
        }
        (first, second)
    }

    /// the coefficients of two neighbouring frames
    pub(crate) fn forward(&self, before: &[f32; N], now: &[f32; N]) -> [f32; N] {
        let mut v = self.fold(before, now);
        self.cosine(&mut v);
        v
    }

    /// coefficients back to samples: add the first half to the second half of the call before
    pub(crate) fn inverse(&self, x: &[f32; N]) -> ([f32; N], [f32; N]) {
        let mut v = *x;
        self.cosine(&mut v);
        self.unfold(&v)
    }

    /// what forward and inverse together make of two frames (the overlap a decoder expects): how a concealed frame
    /// joins its neighbours
    pub(crate) fn alias(&self, before: &[f32; N], now: &[f32; N]) -> ([f32; N], [f32; N]) {
        self.unfold(&self.fold(before, now))
    }
}

//! What f32 cannot do without std: roots, angles, powers.  Worked out in f64 with + - * / alone and rounded once at the end, so every machine gets
//! the same bits; right to the last bit or the one before it.

use core::f64::consts::{FRAC_2_PI, FRAC_PI_2, FRAC_PI_4, LN_2, LOG2_E, PI, SQRT_2};

/// c[0] + c[1] x + c[2] x² ..
#[inline]
fn reihe(x: f64, c: &[f64]) -> f64 {
    c.iter().rev().fold(0.0, |s, c| s * x + c)
}

#[inline]
fn runden(x: f64) -> i64 {
    (if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i64
}

/// the smallest whole number not below x
pub fn ceil(x: f32) -> f32 {
    let g = x as i64 as f32;
    if g < x { g + 1.0 } else { g }
}

/// 0 for what has none
pub fn sqrt(x: f32) -> f32 {
    if x.is_nan() || x <= 0.0 {
        return 0.0;
    }
    let x = x as f64;
    // (half the exponent is a root to some percent; Heron doubles the digits with each step)
    let mut w = f64::from_bits(0x1FF7_A3BE_A918_0000 + (x.to_bits() >> 1));
    for _ in 0..4 {
        w = 0.5 * (w + x / w);
    }
    w as f32
}

/// sine and cosine: the quarter turn it lies in, then their series over an eighth to either side
pub fn sin_cos(w: f32) -> (f32, f32) {
    let w = w as f64;
    let n = runden(w * FRAC_2_PI);
    let r = w - n as f64 * FRAC_PI_2;
    let q = r * r;
    let s = r * reihe(q, &[1.0, -1.0 / 6.0, 1.0 / 120.0, -1.0 / 5040.0, 1.0 / 362_880.0, -1.0 / 39_916_800.0]);
    let c = reihe(q, &[1.0, -0.5, 1.0 / 24.0, -1.0 / 720.0, 1.0 / 40_320.0, -1.0 / 3_628_800.0, 1.0 / 479_001_600.0]);
    let (s, c) = match n & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    };
    (s as f32, c as f32)
}

pub fn sin(w: f32) -> f32 {
    sin_cos(w).0
}

pub fn cos(w: f32) -> f32 {
    sin_cos(w).1
}

/// the angle of (x, y) from the x axis, -pi .. pi (0 for the origin)
pub fn atan2(y: f32, x: f32) -> f32 {
    let (y, x) = (y as f64, x as f64);
    let (a, b) = (y.abs(), x.abs());
    if a.max(b) == 0.0 {
        return 0.0;
    }
    // ---- in the eighth beside the x axis; nearer to 45 degrees counted from there: the series wants a small tangent
    let t = a.min(b) / a.max(b);
    let (t, plus) = if t > SQRT_2 - 1.0 { ((t - 1.0) / (t + 1.0), FRAC_PI_4) } else { (t, 0.0) };
    let w = plus + t * reihe(t * t, &[1.0, -1.0 / 3.0, 0.2, -1.0 / 7.0, 1.0 / 9.0, -1.0 / 11.0, 1.0 / 13.0, -1.0 / 15.0, 1.0 / 17.0, -1.0 / 19.0]);
    // ---- and back to where it lay
    let w = if a > b { FRAC_PI_2 - w } else { w };
    let w = if x < 0.0 { PI - w } else { w };
    (if y < 0.0 { -w } else { w }) as f32
}

fn exp64(x: f64) -> f64 {
    let x = x.clamp(-700.0, 700.0);
    let n = runden(x * LOG2_E);
    let r = x - n as f64 * LN_2;
    let s = reihe(r, &[1.0, 1.0, 0.5, 1.0 / 6.0, 1.0 / 24.0, 1.0 / 120.0, 1.0 / 720.0, 1.0 / 5040.0, 1.0 / 40_320.0, 1.0 / 362_880.0]);
    s * f64::from_bits(((1023 + n) as u64) << 52)
}

/// (of what is above 0)
fn ln64(x: f64) -> f64 {
    let b = x.to_bits();
    let mut n = (b >> 52) as i64 - 1023;
    let mut m = f64::from_bits(b & 0x000F_FFFF_FFFF_FFFF | 0x3FF0_0000_0000_0000);
    if m > SQRT_2 {
        m *= 0.5;
        n += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    n as f64 * LN_2 + 2.0 * t * reihe(t * t, &[1.0, 1.0 / 3.0, 0.2, 1.0 / 7.0, 1.0 / 9.0, 1.0 / 11.0, 1.0 / 13.0])
}

pub fn exp(x: f32) -> f32 {
    exp64(x as f64) as f32
}

/// x to the power of e (0 for what is not above 0)
pub fn powf(x: f32, e: f32) -> f32 {
    if e == 0.0 {
        1.0
    } else if x > 0.0 {
        exp64(e as f64 * ln64(x as f64)) as f32
    } else {
        0.0
    }
}

//! Noise over the plane: what a seed says about any place, without asking its neighbours.  Whole numbers and plain f32: the same bits everywhere.

/// the whole number below
#[inline]
pub fn floor_i(x: f32) -> i32 {
    let g = x as i32;
    g - i32::from(x < g as f32)
}

/// a grid point's number: all 32 bits depend on every bit of it (the finaliser of MurmurHash3, A. Appleby, public domain)
#[inline]
pub fn hash2(i: i32, k: i32, salz: u32) -> u32 {
    let mut h = (i as u32).wrapping_mul(0xA24B_AED5).wrapping_add((k as u32).wrapping_mul(0x9FB2_1C65)).wrapping_add(salz.wrapping_mul(0x6C8E_9CF5)).wrapping_add(0x3243_F6A9);
    h = (h ^ h >> 16).wrapping_mul(0x85EB_CA6B);
    h = (h ^ h >> 13).wrapping_mul(0xC2B2_AE35);
    h ^ h >> 16
}

/// a grid point's number as a share, 0 <= .. < 1
#[inline]
pub fn rand01(i: i32, k: i32, salz: u32) -> f32 {
    (hash2(i, k, salz) >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// one of the four bytes of such a number as a share, 0 ..= 1
#[inline]
pub fn unit(h: u32, byte: u32) -> f32 {
    f32::from(h.to_le_bytes()[byte as usize & 3]) * (1.0 / 255.0)
}

/// 0 up to a, 1 from b on, level at both ends
#[inline]
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    (3.0 - 2.0 * t) * t * t
}

/// sixteen slopes, the way each climbs: every 22.5 degrees
const HANG: [[f32; 2]; 16] = {
    const A: f32 = 0.923_879_5;
    const B: f32 = 0.707_106_8;
    const C: f32 = 0.382_683_43;
    [
        [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0], [B, B], [-B, B], [-B, -B], [B, -B],
        [A, C], [-C, A], [-A, -C], [C, -A], [C, A], [-A, C], [-C, -A], [A, -C],
    ]
};

/// gradient noise (K. Perlin 1985, 2002): waves about one unit long, about -1 .. 1, 0 at every grid point
#[inline]
pub fn grad(x: f32, z: f32, salz: u32) -> f32 {
    let (i, k) = (floor_i(x), floor_i(z));
    let (u, v) = (x - i as f32, z - k as f32);
    // (each corner's plane at the place)
    let ebene = |a: i32, b: i32| {
        let h = HANG[(hash2(i + a, k + b, salz) & 15) as usize];
        h[0] * (u - a as f32) + h[1] * (v - b as f32)
    };
    // (from one to the next without a kink, its curvature without one either)
    let weich = |t: f32| ((6.0 * t - 15.0) * t + 10.0) * t * t * t;
    let (p, q) = (weich(u), weich(v));
    let (oben, unten) = ((1.0 - p) * ebene(0, 0) + p * ebene(1, 0), (1.0 - p) * ebene(0, 1) + p * ebene(1, 1));
    1.5 * ((1.0 - q) * oben + q * unten)
}

/// how each layer's grid is turned (cos, sin): none lies as the axes do, no two alike, or their lines show as straight edges running north and east
const DREHEN: [P; 6] = [(0.891_006_5, 0.453_990_5), (0.544_639_05, -0.838_670_6), (0.970_295_7, -0.241_921_9), (0.309_017, 0.951_056_5), (0.777_146, 0.629_320_4), (0.669_130_6, -0.743_144_8)];
type P = (f32, f32);

/// one over the other, each half as long and half as high; what `form` makes of each -> their mean
#[inline]
fn schichten(x: f32, z: f32, salz: u32, zahl: u32, form: impl Fn(f32) -> f32) -> f32 {
    let (mut summe, mut alles) = (0.0f32, 0.0f32);
    for n in 0..zahl {
        let mal = (1u32 << n) as f32;
        let (c, s) = DREHEN[(n % 6) as usize];
        summe += form(grad(mal * (c * x - s * z), mal * (s * x + c * z), salz ^ n.wrapping_mul(0x51ED_270B))) / mal;
        alles += 1.0 / mal;
    }
    summe / alles.max(1.0)
}

/// waves with smaller ones on them, about -1 .. 1
pub fn fbm(x: f32, z: f32, salz: u32, zahl: u32) -> f32 {
    schichten(x, z, salz, zahl, |v| v)
}

/// crests with hollows between: 1 on a crest, 0 deep below
pub fn ridged(x: f32, z: f32, salz: u32, zahl: u32) -> f32 {
    schichten(x, z, salz, zahl, |v| { let g = 1.0 - v.abs(); g * g })
}

/// a root for the inner loops, to about a millionth: halve the exponent, then three steps of Heron
#[inline]
pub fn sqrt_fast(x: f32) -> f32 {
    if x < 1e-30 {
        return 0.0;
    }
    let mut w = f32::from_bits(0x1FBB_4F2E + (x.to_bits() >> 1));
    for _ in 0..3 {
        w = 0.5 * (x / w + w);
    }
    w
}

#[inline]
pub fn sin_cos(w: f32) -> (f32, f32) {
    crate::math::sin_cos(w)
}

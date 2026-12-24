// bild_land/haeuser/baeume -- the trees of a place: near by the woods' models stand there (../baeume, set by modelle.rs), farther out their pictures
// (../wald/waldung.rs)
//
//   Gestalt      a kind's measures as the ground's far picture needs them

use alloc::vec;
use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::typen::Baumart;

use super::form::wuerfel;

pub const ARTEN: [Baumart; 20] = [Baumart::Linde, Baumart::Kastanie, Baumart::Ahorn, Baumart::Eiche, Baumart::Buche, Baumart::Birke, Baumart::Erle, Baumart::Weide, Baumart::Pappel, Baumart::Esche, Baumart::Apfel, Baumart::Birne, Baumart::Kirsche, Baumart::Fichte, Baumart::Tanne, Baumart::Kiefer, Baumart::Laerche, Baumart::Eibe, Baumart::Strauch, Baumart::Hasel];

const N: usize = 256;

/// how a kind grows (all of a tree of height 1)
#[derive(Clone, Copy)]
pub struct Gestalt {
    /// its largest radius
    pub breit: f32,
    /// the height the measures are drawn for (m)
    pub hoch: f32,
    /// the colour from afar (sRGB)
    pub fern: [f64; 3],
}

pub fn gestalt(a: Baumart) -> Gestalt {
    use Baumart as B;
    let g = |breit, hoch, fern| Gestalt { breit, hoch, fern };
    match a {
        B::Linde => g(0.30, 14.0, [0.325, 0.405, 0.205]),
        B::Kastanie => g(0.35, 14.0, [0.275, 0.355, 0.185]),
        B::Ahorn => g(0.32, 14.0, [0.345, 0.420, 0.205]),
        B::Eiche => g(0.42, 16.0, [0.290, 0.350, 0.180]),
        B::Buche => g(0.33, 18.0, [0.305, 0.390, 0.185]),
        B::Birke => g(0.19, 14.0, [0.390, 0.460, 0.235]),
        B::Erle => g(0.22, 14.0, [0.265, 0.345, 0.180]),
        B::Weide => g(0.40, 12.0, [0.400, 0.460, 0.270]),
        B::Pappel => g(0.105, 20.0, [0.310, 0.400, 0.190]),
        B::Esche => g(0.28, 16.0, [0.330, 0.410, 0.210]),
        B::Apfel => g(0.46, 5.0, [0.325, 0.400, 0.215]),
        B::Birne => g(0.30, 6.5, [0.300, 0.380, 0.195]),
        B::Kirsche => g(0.42, 6.0, [0.340, 0.400, 0.210]),
        B::Fichte => g(0.19, 18.0, [0.190, 0.255, 0.165]),
        B::Tanne => g(0.18, 18.0, [0.175, 0.245, 0.170]),
        B::Kiefer => g(0.24, 16.0, [0.230, 0.300, 0.190]),
        B::Laerche => g(0.16, 18.0, [0.380, 0.440, 0.225]),
        B::Eibe => g(0.36, 6.0, [0.145, 0.195, 0.120]),
        B::Strauch => g(0.60, 2.2, [0.320, 0.395, 0.205]),
        // (these two grow in no place: bild_land/wald)
        B::Latsche | B::Wacholder => gestalt(B::Eibe),
        B::Hasel => g(0.50, 4.0, [0.330, 0.405, 0.200]),
    }
}

pub fn nr(a: Baumart) -> usize {
    a as usize
}

/// a hedge: N x N texels full of small leaves (it repeats)
pub fn hecke() -> Vec<u8> {
    let mut p = vec![255u8; N * N * 4];
    let mut z = 9000u32;
    let mut w = |a: f32, b: f32| { z += 1; a + (b - a) * wuerfel(z, 701) };
    for y in 0..N {
        for x in 0..N {
            p[(y * N + x) * 4..(y * N + x) * 4 + 3].copy_from_slice(&[38, 48, 26]);
        }
    }
    for i in 0..5200 {
        let (x, y, l, d) = (w(0.0, 256.0), w(0.0, 256.0), w(4.5, 7.5), w(0.0, 6.3));
        // (the later, the lighter: they lie on top)
        let h = (0.62 + 0.42 * i as f32 / 5200.0) as f64 * w(0.86, 1.10) as f64;
        for (dx, dy) in [(0.0, 0.0), (256.0, 0.0), (-256.0, 0.0), (0.0, 256.0), (0.0, -256.0)] {
            blatt(&mut p, (x + dx, y + dy), l, 0.55 * l, d, [0.36 * h, 0.44 * h, 0.22 * h]);
        }
    }
    p
}

/// one leaf into the picture: its middle, its half length and breadth (texels), its turn, its colour
fn blatt(p: &mut [u8], (mx, my): (f32, f32), l: f32, b: f32, w: f32, c: [f64; 3]) {
    let (s, k) = (sin(w), cos(w));
    let r = l.max(b) + 1.0;
    for y in (my - r).max(0.0) as i32..=(my + r).min(255.0) as i32 {
        for x in (mx - r).max(0.0) as i32..=(mx + r).min(255.0) as i32 {
            let (dx, dy) = (x as f32 - mx, y as f32 - my);
            let (u, v) = ((dx * k + dy * s) / l, (-dx * s + dy * k) / b);
            // (pointed at both ends)
            let e = u * u + v * v * (1.0 + 0.9 * u.abs());
            if e < 1.0 {
                let i = (y as usize * N + x as usize) * 4;
                // (a lighter half, the rib)
                let h = 1.0 + 0.14 * if v > 0.0 { 1.0 } else { -1.0 } - if v.abs() < 0.10 { 0.16 } else { 0.0 } - 0.18 * e as f64;
                for q in 0..3 {
                    p[i + q] = ((c[q] * h).clamp(0.0, 1.0) * 255.0) as u8;
                }
                p[i + 3] = 255;
            }
        }
    }
}

// bild_land/haeuser/baeume -- the trees of a place: near by the woods' models stand there (../baeume, set by modelle.rs), beyond the nearer town they
// are a few faces in the kilometre's mesh (`kugel`)
//
//   Gestalt      a kind's measures as `kugel` and the ground's far picture need them

use alloc::vec;
use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::typen::Baumart;

use super::form::{einheit, wuerfel, V};
use crate::bild_weite::Netz;

pub const ARTEN: [Baumart; 20] = [Baumart::Linde, Baumart::Kastanie, Baumart::Ahorn, Baumart::Eiche, Baumart::Buche, Baumart::Birke, Baumart::Erle, Baumart::Weide, Baumart::Pappel, Baumart::Esche, Baumart::Apfel, Baumart::Birne, Baumart::Kirsche, Baumart::Fichte, Baumart::Tanne, Baumart::Kiefer, Baumart::Laerche, Baumart::Eibe, Baumart::Strauch, Baumart::Hasel];

const N: usize = 256;

/// how a kind grows (all of a tree of height 1)
#[derive(Clone, Copy)]
pub struct Gestalt {
    /// where the crown begins, its largest radius, at which share of the crown's height, how full it is above that (1 an ellipsoid; less: pointed)
    pub ab: f32,
    pub breit: f32,
    pub wo: f32,
    pub voll: f32,
    /// the height the measures are drawn for (m)
    pub hoch: f32,
    /// the colour from afar (sRGB)
    pub fern: [f64; 3],
}

pub fn gestalt(a: Baumart) -> Gestalt {
    use Baumart as B;
    let g = |ab, breit, wo, voll, hoch, fern| Gestalt { ab, breit, wo, voll, hoch, fern };
    match a {
        B::Linde => g(0.20, 0.30, 0.42, 1.0, 14.0, [0.325, 0.405, 0.205]),
        B::Kastanie => g(0.20, 0.35, 0.48, 1.0, 14.0, [0.275, 0.355, 0.185]),
        B::Ahorn => g(0.22, 0.32, 0.50, 1.0, 14.0, [0.345, 0.420, 0.205]),
        B::Eiche => g(0.24, 0.42, 0.52, 1.0, 16.0, [0.290, 0.350, 0.180]),
        B::Buche => g(0.18, 0.33, 0.50, 1.0, 18.0, [0.305, 0.390, 0.185]),
        B::Birke => g(0.24, 0.19, 0.40, 0.7, 14.0, [0.390, 0.460, 0.235]),
        B::Erle => g(0.16, 0.22, 0.38, 0.75, 14.0, [0.265, 0.345, 0.180]),
        B::Weide => g(0.18, 0.40, 0.52, 1.0, 12.0, [0.400, 0.460, 0.270]),
        B::Pappel => g(0.06, 0.105, 0.45, 0.8, 20.0, [0.310, 0.400, 0.190]),
        B::Esche => g(0.26, 0.28, 0.52, 0.95, 16.0, [0.330, 0.410, 0.210]),
        B::Apfel => g(0.28, 0.46, 0.48, 1.0, 5.0, [0.325, 0.400, 0.215]),
        B::Birne => g(0.24, 0.30, 0.45, 0.9, 6.5, [0.300, 0.380, 0.195]),
        B::Kirsche => g(0.26, 0.42, 0.52, 1.0, 6.0, [0.340, 0.400, 0.210]),
        B::Fichte => g(0.05, 0.19, 0.05, 0.0, 18.0, [0.190, 0.255, 0.165]),
        B::Tanne => g(0.08, 0.18, 0.10, 0.1, 18.0, [0.175, 0.245, 0.170]),
        B::Kiefer => g(0.55, 0.24, 0.55, 0.9, 16.0, [0.230, 0.300, 0.190]),
        B::Laerche => g(0.10, 0.16, 0.08, 0.05, 18.0, [0.380, 0.440, 0.225]),
        B::Eibe => g(0.0, 0.36, 0.35, 0.8, 6.0, [0.145, 0.195, 0.120]),
        B::Strauch => g(0.0, 0.60, 0.45, 1.0, 2.2, [0.320, 0.395, 0.205]),
        // (these two grow in no place: bild_land/wald)
        B::Latsche | B::Wacholder => gestalt(B::Eibe),
        B::Hasel => g(0.0, 0.50, 0.55, 1.0, 4.0, [0.330, 0.405, 0.200]),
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

/// from very far: a crown of a few faces (its colour in farben.rs); its foot, its height
pub fn kugel(m: &mut Netz, a: Baumart, o: V, hoch: f32, uv: [f32; 2], wurf: u32) {
    let g = gestalt(a);
    let r = g.breit * hoch * 0.94 * (0.9 + 0.2 * wuerfel(wurf, 5));
    let (y0, y1) = (o[1] + (g.ab * 0.9) * hoch, o[1] + hoch * 0.98);
    let ym = o[1] + (g.ab + (1.0 - g.ab) * g.wo.max(0.12)) * hoch;
    let k = m.0.len() as u32;
    let n = 5u32;
    let mut hin = |p: V, nn: V| { m.0.push(p); m.1.push(nn); m.2.push(uv); };
    hin([o[0], y1, o[2]], [0.0, 1.0, 0.0]);
    hin([o[0], y0, o[2]], [0.0, -0.4, 0.0]);
    // (round ones have a shoulder)
    let schulter = g.voll > 0.5;
    for i in 0..n {
        let w = (i as f32 + wuerfel(wurf, 6)) * core::f32::consts::TAU / n as f32;
        let (c, s) = (cos(w), sin(w));
        hin([o[0] + r * c, ym, o[2] + r * s], einheit([c, 0.35, s]));
        if schulter {
            hin([o[0] + 0.66 * r * c, ym + 0.76 * (y1 - ym), o[2] + 0.66 * r * s], einheit([c, 1.0, s]));
        }
    }
    let je = if schulter { 2 } else { 1 };
    for i in 0..n {
        let (a, b) = (k + 2 + i * je, k + 2 + (i + 1) % n * je);
        m.3.extend([k + 1, a, b]);
        if schulter {
            m.3.extend([a, a + 1, b + 1, a, b + 1, b, a + 1, k, b + 1]);
        } else {
            m.3.extend([a, k, b]);
        }
    }
}

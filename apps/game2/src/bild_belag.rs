// bild_belag -- (the terrain wave) what lies on the valley's ground in bands, its materials: worked out here, not baked
//
//   kies          a country road of 1912, gravel rolled into its bed: the carts' two tracks in the middle, the horses' path between them,
//                 loose stones and the first grass at its edges; the railway's ballast, stone by stone
//   flusswasser   the river: dark clear water, the sky in its ripples

use alloc::vec::Vec;

use physics::math::{sincos, sqrt};
use physics::Vec3;
use render3d::{Detail, Material, MaterialDesc, MaterialId, Renderer, Sampling, TextureData, TextureRef};

/// linear 0 ..= 1 as a byte of sRGB
fn s8(v: f64) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let (a, b) = (sqrt(v), sqrt(sqrt(v)));
    ((0.662002687 * a + 0.684122060 * b - 0.323583601 * sqrt(b) - 0.0225411470 * v) * 255.0 + 0.5) as u8
}

/// a direction as a normal map's texel
fn n8(n: Vec3) -> [u8; 4] {
    let n = n.normalize_or_zero();
    let [x, y, z] = [n.x, n.y, n.z].map(|c| (127.5 + 127.5 * c + 0.5) as u8);
    [x, y, z, 255]
}

fn stufe(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// random numbers on a grid of n × n, smooth between its points; both ways it goes on at its other side
struct Flecken {
    n: usize,
    w: Vec<f64>,
}

impl Flecken {
    fn neu(n: usize, rng: &mut base::rng::Pcg32) -> Flecken {
        Flecken { n, w: (0..n * n).map(|_| rng.f64()).collect() }
    }

    /// at (u, v) of the tile, 0 .. 1
    fn bei(&self, u: f64, v: f64) -> f64 {
        let n = self.n;
        let [x, y] = [u, v].map(|t| (t - (t as i64) as f64 + if t < 0.0 { 1.0 } else { 0.0 }) * n as f64);
        let (i, k) = (x as usize, y as usize);
        let (s, t) = (stufe(0.0, 1.0, x - i as f64), stufe(0.0, 1.0, y - k as f64));
        let w = |i: usize, k: usize| self.w[(k % n) * n + i % n];
        (w(i, k) * (1.0 - s) + w(i + 1, k) * s) * (1.0 - t) + (w(i, k + 1) * (1.0 - s) + w(i + 1, k + 1) * s) * t
    }
}

/// stones close together, n along the tile's edge: per texel how bright (about 1) and which way it looks
fn steine(gross: usize, n: usize, samen: u64) -> Vec<(f64, Vec3)> {
    let mut rng = base::rng::Pcg32::derive(samen, 5);
    // (each: its middle in its square, the lie of its face, how bright)
    let st: Vec<[f64; 5]> = (0..n * n).map(|_| [0.12 + 0.76 * rng.f64(), 0.12 + 0.76 * rng.f64(), rng.f64() - 0.5, rng.f64() - 0.5, 0.62 + 0.76 * rng.f64()]).collect();
    let mut aus = Vec::with_capacity(gross * gross);
    for y in 0..gross {
        for x in 0..gross {
            let (px, py) = ((x as f64 + 0.5) * n as f64 / gross as f64, (y as f64 + 0.5) * n as f64 / gross as f64);
            let (ix, iy) = (px as usize, py as usize);
            let (mut d1, mut d2, mut wer) = (9.0, 9.0, ([0.0; 5], 0.0, 0.0));
            for k in 0..3 {
                for i in 0..3 {
                    let s = st[(iy + n + k - 1) % n * n + (ix + n + i - 1) % n];
                    let (dx, dy) = (ix as f64 + i as f64 - 1.0 + s[0] - px, iy as f64 + k as f64 - 1.0 + s[1] - py);
                    let d = sqrt(dx * dx + dy * dy);
                    if d < d1 {
                        (d2, d1, wer) = (d1, d, (s, dx, dy));
                    } else if d < d2 {
                        d2 = d;
                    }
                }
            }
            let (s, dx, dy) = wer;
            // (0 in the joint between two, 1 on the stone)
            let h = stufe(0.02, 0.30, d2 - d1);
            let rund = 0.9 - 0.5 * h;
            aus.push((s[4] * (0.30 + 0.70 * h), Vec3::new(1.1 * s[2] * h - rund * dx, 1.1 * s[3] * h - rund * dy, 1.0)));
        }
    }
    aus
}

/// a picture to be: texels an edge, its bytes, whether it is a colour
struct Blatt(usize, Vec<u8>, bool);

impl Blatt {
    fn auf(&self, r: &mut Renderer) -> gpu::Result<Option<TextureRef>> {
        let texture = r.add_texture(&TextureData { width: self.0 as u32, height: self.0 as u32, rgba: &self.1, srgb: self.2, nearest: false })?;
        Ok(Some(TextureRef { texture, sampling: Sampling::LINEAR }))
    }
}

/// a map of colours whose mean is `ziel` (linear)
fn farbe(gross: usize, mut px: Vec<[f64; 3]>, ziel: [f64; 3]) -> Blatt {
    let mut m = [0.0; 3];
    for p in &px {
        for k in 0..3 {
            m[k] += p[k] / px.len() as f64;
        }
    }
    let mut b = Vec::with_capacity(4 * px.len());
    for p in &mut px {
        b.extend(core::array::from_fn::<u8, 3, _>(|k| s8(p[k] * ziel[k] / m[k].max(1e-6))));
        b.push(255);
    }
    Blatt(gross, b, true)
}

/// how far across its map a road goes: its two halves and what runs out beside them (tal.rs baender: 2.2 m each side)
pub fn strasse_kachel(halb: f64) -> f64 {
    2.0 * (halb + 2.2)
}

/// the pictures of all of it, worked out without the GPU: what a thread does
pub struct Belag {
    schotter: [Blatt; 2],
    /// (colour, form, the stones of its surface close by)
    strasse: [Blatt; 3],
    wellen: Blatt,
}

pub fn rechnen() -> Belag {
    let (schotter, strasse) = kies();
    Belag { schotter, strasse, wellen: wellen() }
}

const STRASSE_HALB: f64 = 3.0;

impl Belag {
    /// the materials: the country roads (their map lies once across: strasse_kachel), the railway's ballast (1.5 m a tile), the river
    pub fn stoffe(&self, r: &mut Renderer) -> gpu::Result<[MaterialId; 3]> {
        // ---- the ballast
        let nah = self.schotter[1].auf(r)?;
        let mut m = Material::color(1.0, 1.0, 1.0);
        (m.base_color_texture, m.normal_texture, m.normal_scale, m.roughness) = (self.schotter[0].auf(r)?, nah, 0.9, 0.92);
        let schotter = r.add_material(&m)?;
        // ---- the road
        let mut m = Material::color(1.0, 1.0, 1.0);
        (m.base_color_texture, m.normal_texture, m.roughness) = (self.strasse[0].auf(r)?, self.strasse[1].auf(r)?, 0.95);
        let mut d = MaterialDesc::new(m);
        let mut fein = Detail::new((strasse_kachel(STRASSE_HALB) / 0.8) as f32);
        (fein.albedo, fein.normal, fein.strength, fein.normal_scale, fein.fade) = (self.strasse[2].auf(r)?, nah, 0.55, 0.45, [6.0, 30.0]);
        d.detail = Some(fein);
        let strasse = r.add_material_desc(&d)?;
        // ---- the river: dark clear water over its bed, the sky in its ripples
        let kachel = self.wellen.auf(r)?;
        let mut m = Material::color(0.034, 0.046, 0.034);
        (m.base_color[3], m.roughness, m.normal_texture, m.normal_scale) = (0.86, 0.09, kachel, 0.5);
        let mut d = MaterialDesc::new(m);
        d.blend = true;
        let mut fein = Detail::new(3.37);
        (fein.normal, fein.normal_scale, fein.fade, fein.flow) = (kachel, 0.45, [10.0, 45.0], STROEMUNG);
        d.detail = Some(fein);
        Ok([strasse, schotter, r.add_material_desc(&d)?])
    }
}

fn kies() -> ([Blatt; 2], [Blatt; 3]) {
    const FEIN: usize = 512;
    let mut rng = base::rng::Pcg32::derive(1912, 9);
    // ---- the ballast: broken stone of 5 cm, grey and brown, dust between
    let st = steine(FEIN, 30, 24);
    let ton = Flecken::neu(30, &mut rng);
    let schmutz = Flecken::neu(5, &mut rng);
    let px = st.iter().enumerate().map(|(i, s)| {
        let (u, v) = ((i % FEIN) as f64 / FEIN as f64, (i / FEIN) as f64 / FEIN as f64);
        let (w, d) = (ton.bei(u, v) - 0.5, 0.85 + 0.3 * schmutz.bei(u, v));
        [s.0 * d * (1.0 + 0.30 * w), s.0 * d * (1.0 + 0.06 * w), s.0 * d * (1.0 - 0.22 * w)]
    }).collect();
    let farb = farbe(FEIN, px, [0.262, 0.232, 0.194]);
    let nb: Vec<u8> = st.iter().flat_map(|s| n8(s.1)).collect();
    let schotter = [farb, Blatt(FEIN, nb, false)];
    // ---- the road: what the stones of its surface do to its colour close by, the same stones smaller
    let hb: Vec<u8> = st.iter().flat_map(|s| {
        let v = (127.5 + 100.0 * (s.0 - 0.80)).clamp(0.0, 255.0) as u8;
        [v, v, v, 255]
    }).collect();
    let hell = Blatt(FEIN, hb, false);
    let (grob, mittel, klein) = (Flecken::neu(6, &mut rng), Flecken::neu(23, &mut rng), Flecken::neu(90, &mut rng));
    const HALB: f64 = STRASSE_HALB;
    let kachel = strasse_kachel(HALB);
    let hoch = |u: f64, v: f64| -> (f64, f64) {
        // (across in metres; the tracks wander a little, whole waves over the tile)
        let q = (u - 0.5) * kachel + 0.10 * sincos(core::f64::consts::TAU * v).0 + 0.05 * sincos(core::f64::consts::TAU * 3.0 * v + 1.0).0;
        let spur = [-0.74, 0.74].map(|m| 1.0 - stufe(0.10, 0.34, (q - m).abs())).iter().sum::<f64>() * (0.65 + 0.7 * grob.bei(u, v)).min(1.0);
        (q, spur)
    };
    const G: usize = 512;
    let (mut px, mut nb) = (Vec::with_capacity(G * G), Vec::with_capacity(4 * G * G));
    for y in 0..G {
        for x in 0..G {
            let (u, v) = ((x as f64 + 0.5) / G as f64, (y as f64 + 0.5) / G as f64);
            let (q, spur) = hoch(u, v);
            let (a, b, c) = (grob.bei(u, v) - 0.5, mittel.bei(u, v) - 0.5, klein.bei(u, v) - 0.5);
            let mut ton = 1.0 + 0.16 * a + 0.14 * b + 0.16 * c;
            // (rolled hard and pale in the tracks, dark and trodden between them, loose and coarse outside)
            ton *= 1.0 + 0.17 * spur;
            ton *= 1.0 - 0.15 * (1.0 - stufe(0.25, 0.55, q.abs())) * (0.6 + 0.8 * mittel.bei(u + 0.4, v));
            ton *= 1.0 - 0.10 * stufe(1.2, 2.6, q.abs());
            let mut f = [ton; 3];
            // (its edge: earth, and grass that comes in)
            let gruen = stufe(HALB - 0.7, HALB + 1.1, q.abs() + 1.5 * b + 1.1 * c);
            for (t, z) in f.iter_mut().zip([0.40, 0.52, 0.30]) {
                *t += (z * (0.9 + 0.5 * c) - *t) * 0.85 * gruen;
            }
            px.push(f);
            let e = 0.5 / G as f64;
            let dq = (hoch(u + e, v).1 - hoch(u - e, v).1) / (2.0 * e * kachel);
            nb.extend(n8(Vec3::new(0.035 * dq - 0.5 * (klein.bei(u + 0.004, v) - klein.bei(u - 0.004, v)), -0.5 * (klein.bei(u, v + 0.004) - klein.bei(u, v - 0.004)), 1.0)));
        }
    }
    (schotter, [farbe(G, px, [0.360, 0.272, 0.174]), Blatt(G, nb, false), hell])
}

/// the ripples of slow water as a normal map that joins itself on every side: many small waves, most of them across the stream
fn wellen() -> Blatt {
    const GROSS: usize = 256;
    let mut rng = base::rng::Pcg32::derive(41, 77);
    let mut wellen = Vec::new();
    for _ in 0..30 {
        // (whole waves over the tile: along the stream more of them than across)
        let (a, b) = ((rng.f64() * 13.0) as i64 - 6, (rng.f64() * 17.0) as i64 + 2);
        let l = sqrt((a * a + b * b) as f64);
        wellen.push((a as f64, b as f64, 0.55 / sqrt(l) / l, rng.f64() * core::f64::consts::TAU));
    }
    let mut px = Vec::with_capacity(GROSS * GROSS * 4);
    for y in 0..GROSS {
        for x in 0..GROSS {
            let (u, v) = (x as f64 / GROSS as f64, y as f64 / GROSS as f64);
            let (mut du, mut dv) = (0.0, 0.0);
            for &(a, b, hoch, phase) in &wellen {
                let c = sincos(core::f64::consts::TAU * (a * u + b * v) + phase).1 * hoch;
                (du, dv) = (du + a * c, dv + b * c);
            }
            let n = Vec3::new(-0.10 * du, -0.10 * dv, 1.0).normalize_or_zero();
            px.extend([n.x, n.y, n.z].map(|c| (127.5 + 127.5 * c + 0.5) as u8));
            px.push(255);
        }
    }
    Blatt(GROSS, px, false)
}

/// the river's current, in tiles of 7 m a second (0.5 m/s; downstream is where z falls or grows: tal.rs lays the tiles along z)
const STROEMUNG: f32 = 0.07;

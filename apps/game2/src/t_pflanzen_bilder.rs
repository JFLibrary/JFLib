// t_pflanzen_bilder -- (Munster) what grows on the training area from close by: game2 --munster-bilder DIR --nur pflanze (t_munster.rs calls it)
//
//   orte    the places and the cameras: a pine, a birch, a juniper that stand alone (whole, and their crown from below), inside a wood and at its
//           edge, the grass, the heather and the river's bank from a man's height and from the knee
//
// The same places whatever the models are (they come from the ground's own rules), so pictures of two bakes lie side by side.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::munster::{self, Baum, Gelaende, PFLANZEN};
use physics::Vec3;

/// a picture: its name, the eye, the point it looks at, the field of view (degrees)
pub type Bild = (String, Vec3, Vec3, f64);

/// how far away the next tree is
fn allein(g: &Gelaende, b: &Baum, weit: f64) -> bool {
    !g.baeume.iter().any(|x| x.ort != b.ort && (x.ort.x - b.ort.x).abs() < weit && (x.ort.z - b.ort.z).abs() < weit)
}

/// the place of the ground within the camp's surroundings where a layer (0 heather, 1 grass, 2 sand, 3 earth) is thickest
fn dick(g: &Gelaende, k: usize) -> [f64; 2] {
    let mut best = (0u32, [0.0, 0.0]);
    for i in -45..45 {
        for j in -45..45 {
            let (x, z) = (i as f64 * 20.0, j as f64 * 20.0);
            if munster::wald(x, z) > 0.1 || g.beton_da(x, z) {
                continue;
            }
            let n: u32 = (0..25).map(|q| g.boden(x + 4.0 * (q % 5 - 2) as f64, z + 4.0 * (q / 5 - 2) as f64)[k] as u32).sum();
            if n > best.0 {
                best = (n, [x, z]);
            }
        }
    }
    best.1
}

pub fn orte(g: &Gelaende) -> Vec<Bild> {
    let mut v: Vec<Bild> = Vec::new();
    let auf = |x: f64, z: f64, h: f64| g.ort(x, z) + Vec3::new(0.0, h, 0.0);
    // ---- one of each that stands alone
    for (art, (name, _, hoch)) in PFLANZEN.iter().enumerate().take(3) {
        let gut = |b: &&Baum| b.art as usize == art && b.gross > 0.9 && b.ort.x.abs().max(b.ort.z.abs()) < 900.0 && allein(g, b, 12.0);
        for (k, b) in g.baeume.iter().filter(gut).step_by(7).take(3).enumerate() {
            let (o, h) = (b.ort, hoch * b.gross);
            let weg = 1.15 * h + 1.5;
            // (the sun of the morning at the camera's back, a little to the side)
            let s = crate::szene::licht(crate::szene::Ort::Heide, crate::szene::Tageszeit::Morgen, crate::szene::Wetter::Klar).sonne;
            let l = physics::math::sqrt(s[0] * s[0] + s[2] * s[2]).max(1e-6);
            let (sx, sz) = (s[0] / l, s[2] / l);
            let hin = [0.85 * sx - 0.53 * sz, 0.85 * sz + 0.53 * sx];
            v.push((format!("pflanze_{name}{k}"), auf(o.x + hin[0] * weg, o.z + hin[1] * weg, 1.7), o + Vec3::new(0.0, 0.5 * h, 0.0), 56.0));
            if k == 0 {
                let n = 0.30 * h + 0.8;
                v.push((format!("pflanze_{name}_nah"), auf(o.x + hin[0] * n, o.z + hin[1] * n, 1.7), o + Vec3::new(0.0, if art == 2 { 1.0 } else { 0.70 * h }, 0.0), 60.0));
                v.push((format!("pflanze_{name}_fern"), auf(o.x + hin[0] * 5.0 * h, o.z + hin[1] * 5.0 * h, 1.7), o + Vec3::new(0.0, 0.5 * h, 0.0), 24.0));
            }
        }
    }
    // ---- in the wood, at its edge
    if let Some(b) = g.baeume.iter().find(|b| b.art == 0 && b.ort.x.abs().max(b.ort.z.abs()) < 900.0 && (-3..=3).all(|i| (-3..=3).all(|k| munster::wald(b.ort.x + 12.0 * i as f64, b.ort.z + 12.0 * k as f64) > 0.9))) {
        let o = b.ort;
        v.push((String::from("pflanze_im_wald"), auf(o.x + 3.0, o.z + 2.0, 1.7), auf(o.x + 30.0, o.z + 14.0, 3.0), 65.0));
        v.push((String::from("pflanze_waldboden"), auf(o.x + 3.0, o.z + 2.0, 1.3), auf(o.x + 7.0, o.z + 5.0, 0.0), 60.0));
        // (out of the wood towards the west until it ends, 25 m on, back to it)
        let mut x = o.x;
        while munster::wald(x, o.z) > 0.05 && x > -1000.0 {
            x -= 2.0;
        }
        v.push((String::from("pflanze_waldrand"), auf(x - 25.0, o.z + 8.0, 1.7), auf(x + 20.0, o.z - 6.0, 6.0), 62.0));
        v.push((String::from("pflanze_waldrand_fern"), auf(x - 160.0, o.z + 30.0, 2.5), auf(x + 20.0, o.z, 6.0), 40.0));
    }
    // ---- what grows on the ground
    for (k, name) in [(0, "heide"), (1, "gras"), (3, "erde")] {
        let [x, z] = dick(g, k);
        v.push((format!("pflanze_boden_{name}"), auf(x, z + 4.0, 1.7), auf(x + 1.5, z - 6.0, 0.0), 62.0));
        v.push((format!("pflanze_boden_{name}_knie"), auf(x, z, 0.55), auf(x + 0.8, z - 3.0, 0.15), 58.0));
        v.push((format!("pflanze_boden_{name}_fern"), auf(x, z, 9.0), auf(x + 20.0, z - 90.0, 0.0), 58.0));
    }
    // (where the river's bank goes under water along the row z = 560: the reeds)
    let nass = |x: f64| g.hoehe(x, 560.0) < game2_core::fluss::SPIEGEL;
    if let Some(x) = (0..1200).map(|k| 700.0 + 0.5 * k as f64).find(|&x| !nass(x - 0.5) && nass(x)) {
        v.push((String::from("pflanze_schilf"), auf(x - 6.0, 556.0, 1.7), auf(x, 561.0, 0.9), 58.0));
    }
    v.push((String::from("pflanze_ufer"), auf(884.0, 610.0, 2.2), auf(915.0, 585.0, 0.0), 62.0));
    v
}

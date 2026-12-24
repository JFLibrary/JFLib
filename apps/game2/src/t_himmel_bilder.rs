// t_himmel_bilder -- the region's skies in pictures: game2 --landstrich-bilder DIR --landstrich SEED --himmel [NAME,..|alle] [--leicht]
//
//   (nothing more)  the views of `--blick NAME:x,z,height,x,z,height[,fov];..` (heights over the ground; without it four of its own) under every sky
//                   named: NAME_SKY.png
//   --rund          all round from one place (`--ort X,Z`), 8 directions from 30, 300, 1500 and 3500 m: rund_HEIGHT_DIRECTION.png
//   --durch         straight on into the clouds at 1900 m (`--nach X,Z`: which way) and after 19 s up out of them, 150 m a second: durch_NNNN.png every
//                   `--je N` frames (12); `--tempo` other metres a second, `--hoch` another height over the land (the free camera: 1400, up to 6500)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::math::sincos;
use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::luft::{Tageszeit, Wetter, HIMMEL};
use crate::out;

/// a picture as the anti-aliasing leaves it once everything there has come
fn foto(st: &mut Studio, dir: &str, name: &str, auge: Vec3, ziel: Vec3, fov: f64, (w, h): (u32, u32)) -> Result<u32, String> {
    let zeit = st.sz.bild.zeit;
    st.bild(zeit);
    st.sz.bild.im_panzer = false;
    st.sz.bild.ansicht = ansicht(auge, ziel);
    st.sz.bild.fov = fov.to_radians();
    let img = st.bild_lesen(14)?;
    Ok(u32::from(!speichern(dir, name, &img, w, h)))
}

pub fn lauf(dir: &str) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let t0 = plat::time_us();
    let mut st = Studio::munster(w, h)?;
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("keine Karte")?;
    g.land.ok_or("--landstrich fehlt")?;
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let hoch = |x: f64, z: f64, y: f64| Vec3::new(x, g.hoehe(x, z) + y, z);
    let wahl = crate::arg("--himmel").filter(|a| !a.starts_with("--")).unwrap_or_else(|| String::from(HIMMEL[0].1));
    let himmel: Vec<(&str, Tageszeit, Wetter)> = HIMMEL.iter().filter(|x| wahl == "alle" || wahl.split(',').any(|n| n == x.1)).map(|x| (x.1, x.2, x.3)).collect();
    let mut fehler = 0;
    let ort = crate::arg("--ort").and_then(|o| o.split_once(',').and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?)))).unwrap_or((20_000.0, 3000.0));
    for &(name, zeit, wetter) in &himmel {
        (st.sz.bild.zeit, st.sz.bild.wetter) = (zeit, wetter);
        if crate::flag("--rund") {
            for y in [30.0, 300.0, 1500.0, 3500.0] {
                for k in 0..8 {
                    let (s, c) = sincos(core::f64::consts::FRAC_PI_4 * f64::from(k));
                    let auge = hoch(ort.0, ort.1, y);
                    // (a little down from high up, so that land and sky share the picture)
                    let ziel = auge + Vec3::new(s, if y > 1000.0 { -0.16 } else { 0.10 }, -c);
                    fehler += foto(&mut st, dir, &format!("rund_{name}_{y:04}_{k}"), auge, ziel, 60.0, (w, h))?;
                }
            }
            continue;
        }
        if crate::flag("--durch") {
            fehler += durch(&mut st, dir, hoch(ort.0, ort.1, 0.0), (w, h))?;
            continue;
        }
        let blicke = crate::arg("--blick").unwrap_or_else(|| String::from("boden:20450,2600,2,20600,2900,1;tief:20000,3000,150,23000,5000,0;luft:20000,3000,700,14000,-3700,300;oben:20000,3000,3000,40000,10000,0"));
        for b in blicke.split(';') {
            let (n, z) = b.split_once(':').ok_or("--blick NAME:x,z,h,x,z,h")?;
            let z: Vec<f64> = z.split(',').filter_map(|v| v.parse().ok()).collect();
            if z.len() < 6 {
                return Err(format!("--blick {b}: sechs Zahlen"));
            }
            fehler += foto(&mut st, dir, &format!("{n}_{name}"), hoch(z[0], z[1], z[2]), hoch(z[3], z[4], z[5]), z.get(6).copied().unwrap_or(60.0), (w, h))?;
        }
    }
    Ok(fehler)
}

/// through the clouds: level at 1900 m over the land, then up through them until one sees them from above
fn durch(st: &mut Studio, dir: &str, ab: Vec3, (w, h): (u32, u32)) -> Result<u32, String> {
    let zahl = |n: &str, sonst: f64| crate::arg(n).and_then(|v| v.parse::<f64>().ok()).unwrap_or(sonst);
    let tempo = zahl("--tempo", 150.0) / 60.0;
    let je = crate::arg("--je").and_then(|n| n.parse::<u32>().ok()).unwrap_or(12).max(1);
    let zeit = st.sz.bild.zeit;
    let mut p = ab + Vec3::new(0.0, zahl("--hoch", 1900.0), 0.0);
    let nach = crate::arg("--nach").and_then(|o| o.split_once(',').and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?)))).unwrap_or((0.1, -1.0));
    foto(st, dir, "durch_anfang", p, p + Vec3::new(nach.0, 0.0, nach.1), 60.0, (w, h))?;
    let mut fehler = 0;
    for k in 0..1700u32 {
        let steil = (f64::from(k.saturating_sub(1150)) / 120.0).min(1.0) * 0.45;
        let d = Vec3::new(nach.0, steil, nach.1).normalize_or_zero();
        p += d * tempo;
        st.bild(zeit);
        st.sz.bild.im_panzer = false;
        // (as a jet's: the eye goes on, it does not jump)
        st.sz.bild.schnell = tempo;
        st.sz.bild.ansicht = ansicht(p, p + d);
        let lesen = k % je == 0;
        let img = st.off.frame(&st.dev, &mut st.sz, lesen).map_err(|e| format!("{e}"))?;
        if let Some(img) = img {
            fehler += u32::from(!speichern(dir, &format!("durch_{:04}", k), &img, w, h));
        }
    }
    Ok(fehler)
}

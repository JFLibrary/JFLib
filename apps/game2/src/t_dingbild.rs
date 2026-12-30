// t_dingbild -- the things that stand about in the region, one by one on a bare plate, without a land: game2 --dingbild DIR [--arten rundbecken,haufen]
// [--fern] [--winkel 35] [--hoch 0.5] [--nah 1.0] [--bogen 4] [--zeit abend]
//
//   --arten     kinds (a Dingart in small letters; without: all of haeuser/technik), all their variants
//   --fern      as they are from afar (their second stage)
//   --winkel    from which side (degrees from the front), --hoch: how high the eye stands (times the distance), --nah: how close (1: it fills the picture)
//   --zahlen    no pictures: triangles, parts, how many of them have no pattern
//   --koerper   no pictures: the bodies of what stands in works and yards against their pictures and their plans

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::Vec3;
use render3d::{Instance, Material, MeshData, Transform};

use crate::bild_land::haeuser::stoffe::GLATT;
use crate::bild_land::haeuser::{dinge, modelle, technik};
use crate::bild_land::{netz_hin, STOFFE};
use crate::luft::{Tageszeit, Wetter};
use crate::out;
use crate::t_hausbild::{fehler, kleiner, Bank};

fn name(a: landstrich::typen::Dingart) -> String {
    format!("{a:?}").to_lowercase()
}

pub fn lauf(dir: &str) -> i32 {
    match machen(dir.trim_end_matches(['/', '\\'])) {
        Ok(n) => i32::from(n > 0),
        Err(e) => {
            out(&format!("game2 --dingbild: {e}\n"));
            1
        }
    }
}

fn machen(dir: &str) -> Result<u32, String> {
    let arten: Option<Vec<String>> = crate::arg("--arten").map(|v| v.split(',').map(|s| String::from(s.trim())).collect());
    let gewollt: Vec<_> = modelle::DINGE.iter().copied().filter(|a| arten.as_ref().map_or(technik::zahl(*a).is_some(), |v| v.contains(&name(*a)))).collect();
    if crate::flag("--koerper") {
        for z in crate::t_land_haus::technik_deckung(true) {
            out(&format!("  {z}\n"));
        }
        return Ok(0);
    }
    if crate::flag("--zahlen") {
        for a in gewollt {
            for v in 0..dinge::zahl(a) {
                let m = dinge::modell(a, v);
                let zahl = |n: &[(crate::bild_land::Stoff, crate::bild_weite::Netz)]| n.iter().map(|t| t.1.3.len() / 3).sum::<usize>();
                let glatt = m.nah.iter().filter(|t| t.0 == GLATT).map(|t| t.1.3.len() / 3).sum::<usize>();
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for p in m.nah.iter().flat_map(|t| &t.1.0) {
                    (lo, hi) = (core::array::from_fn(|k| lo[k].min(p[k])), core::array::from_fn(|k| hi[k].max(p[k])));
                }
                out(&format!("{:>16} {v:>2}  nah {:>6} fern {:>5}  Teile {:>2}  ohne Muster {:>3} %  {:6.1} x {:5.1} x {:6.1} m\n", name(a), zahl(&m.nah), zahl(&m.fern), m.nah.len(), 100 * glatt / zahl(&m.nah).max(1), hi[0] - lo[0], hi[1], hi[2] - lo[2]));
            }
        }
        return Ok(0);
    }
    let zahl = |n: &str, d: f64| crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (winkel, hoch, nah, fern) = (zahl("--winkel", 35.0) * core::f64::consts::PI / 180.0, zahl("--hoch", 0.5), zahl("--nah", 1.0), crate::flag("--fern"));
    let zeit = crate::arg("--zeit").and_then(|z| Tageszeit::aus(&z)).unwrap_or(Tageszeit::Morgen);
    let texturen: Vec<_> = STOFFE.iter().map(|f| f()).collect();
    let (b, h) = (1280u32, 800u32);
    let mut k = Bank::neu(b, h, &texturen, zeit, Wetter::Quellwolken)?;
    // ---- the plate: light grey, a line every 5 m
    let boden = k.r.add_material(&Material { roughness: 0.95, ..Material::color(0.20, 0.205, 0.195) }).map_err(fehler)?;
    let strich = k.r.add_material(&Material { roughness: 0.95, ..Material::color(0.27, 0.275, 0.265) }).map_err(fehler)?;
    let feld = |x0: f32, x1: f32, z0: f32, z1: f32, y: f32| ([[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]], [0u32, 2, 1, 0, 3, 2]);
    for (mat, v) in [(boden, alloc::vec![feld(-400.0, 400.0, -400.0, 400.0, 0.0)]), (strich, (-20..=20).flat_map(|i| { let a = 5.0 * i as f32; [feld(a - 0.03, a + 0.03, -100.0, 100.0, 0.004), feld(-100.0, 100.0, a - 0.03, a + 0.03, 0.004)] }).collect())] {
        let p: Vec<[f32; 3]> = v.iter().flat_map(|f| f.0).collect();
        let i: Vec<u32> = v.iter().enumerate().flat_map(|(n, f)| f.1.map(|i| i + 4 * n as u32)).collect();
        let mesh = k.r.add_mesh(&MeshData { positions: &p, normals: &alloc::vec![[0.0, 1.0, 0.0]; p.len()], uvs: &alloc::vec![[0.0; 2]; p.len()], indices: &i }).map_err(fehler)?;
        k.s.add(Instance { mesh, material: mat, transform: Transform::at([0.0; 3]) }).map_err(fehler)?;
    }
    let mut klein = Vec::new();
    let mut schlecht = 0;
    for a in gewollt {
        for v in 0..dinge::zahl(a) {
            let m = dinge::modell(a, v);
            let teile = if fern && !m.fern.is_empty() { &m.fern } else { &m.nah };
            let mut da = Vec::new();
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for (s, n) in teile {
                for p in &n.0 {
                    for c in 0..3 {
                        (lo[c], hi[c]) = (lo[c].min(p[c]), hi[c].max(p[c]));
                    }
                }
                let mesh = netz_hin(&mut k.r, n).map_err(fehler)?;
                da.push((mesh, k.s.add(Instance { mesh, material: k.stoffe[s.0 as usize][s.1 as usize], transform: Transform::at([0.0; 3]) }).map_err(fehler)?));
            }
            lo[1] = lo[1].max(0.0);
            let mitte = Vec3::new(0.5 * (lo[0] + hi[0]) as f64, 0.5 * (lo[1] + hi[1]) as f64, 0.5 * (lo[2] + hi[2]) as f64);
            let r = 0.5 * Vec3::new((hi[0] - lo[0]) as f64, (hi[1] - lo[1]) as f64, (hi[2] - lo[2]) as f64).length();
            let w = 1.75 * r / nah;
            let (s, c) = physics::math::sincos(winkel);
            let von = mitte + Vec3::new(s * w, (hoch * w).max(1.2 - mitte.y), c * w);
            let px = k.bild(von, mitte, 48.0 * core::f64::consts::PI / 180.0)?;
            let n = format!("{}_{v}{}", name(a), if fern { "_fern" } else { "" });
            schlecht += u32::from(!crate::bilder::speichern(dir, &n, &px, b, h));
            klein.push(kleiner(&px, b as usize, h as usize, 2));
            for (mesh, i) in da {
                k.s.remove(i).map_err(fehler)?;
                k.r.remove_mesh(mesh).map_err(fehler)?;
            }
        }
    }
    // ---- all on one sheet
    let spalten = zahl("--bogen", 4.0) as usize;
    let (kb, kh) = (b as usize / 2, h as usize / 2);
    for (n, seite) in klein.chunks(spalten * 4).enumerate() {
        let zeilen = seite.len().div_ceil(spalten);
        let mut bogen = alloc::vec![0u8; spalten * kb * zeilen * kh * 4];
        for (i, p) in seite.iter().enumerate() {
            let (x, y) = (i % spalten * kb, i / spalten * kh);
            for q in 0..kh {
                let z = ((y + q) * spalten * kb + x) * 4;
                bogen[z..z + kb * 4].copy_from_slice(&p[q * kb * 4..(q + 1) * kb * 4]);
            }
        }
        schlecht += u32::from(!crate::bilder::speichern(dir, &format!("bogen_{n}"), &bogen, (spalten * kb) as u32, (zeilen * kh) as u32));
    }
    Ok(schlecht)
}

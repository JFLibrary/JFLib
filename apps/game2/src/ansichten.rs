// ansichten -- (foundation round, S35) game2 --ansichten DIR: the town from fixed places, morning and evening, 1920 x 1080 (--res
// WxH), offscreen: what a change of how the world is stored and drawn may not change.  Sixteen places all over the town, each
// loaded around its eye as the game would; --nur NAME[,NAME] only some.  --gegen DIR2: every picture compared with the one of the
// same name there (how many pixels differ by more than 8 and 24 of 255, the mean difference), the differences as
// NAME_unterschied.png in DIR (red: more than 24).  (Engine wave 1) --himmel: places that look at the sky and into the distance instead

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, device, speichern, Off};
use crate::out;
use crate::szene::{Szene, Tageszeit};
use crate::welt::Welt;

/// name, eye, target (the town's metres)
pub const ORTE: [(&str, [f64; 3], [f64; 3]); 16] = [
    ("markt_west", [-224.0, 1.7, -24.0], [-330.0, 5.0, -8.0]),
    ("markt_ost", [-300.0, 1.7, -8.0], [-180.0, 6.0, -26.0]),
    ("rathaus", [-262.0, 1.7, -14.0], [-232.0, 8.0, -50.0]),
    ("werkstatt", [-268.0, 1.7, -2.0], [-284.0, 4.0, 16.0]),
    ("hohe_strasse", [-320.0, 1.7, -11.0], [-430.0, 5.0, 4.0]),
    ("westgasse", [-400.0, 1.7, -1.0], [-520.0, 5.0, 8.0]),
    ("bahnhofstrasse", [-560.0, 1.7, 7.5], [-700.0, 5.0, 7.5]),
    ("stadteinwaerts", [-690.0, 1.7, 7.5], [-560.0, 5.0, 7.5]),
    ("kirche", [-285.0, 1.6, -2.0], [-200.0, 16.0, -75.0]),
    ("bruecke_west", [-20.0, 2.0, -46.0], [-130.0, 6.0, -38.0]),
    ("bruecke_ost", [-80.0, 2.0, -44.0], [60.0, 4.0, -46.0]),
    ("allee", [185.0, 1.7, -81.0], [215.0, 5.0, -187.0]),
    ("park", [228.0, 1.7, -204.0], [330.0, 5.0, -250.0]),
    ("weiler", [640.0, 1.7, 800.0], [560.0, 4.0, 850.0]),
    ("wiese", [40.0, 1.7, 60.0], [-120.0, 8.0, -10.0]),
    ("von_oben", [-430.0, 45.0, 110.0], [-250.0, 0.0, -30.0]),
];

/// (engine wave 1) the sky and the distance (`--himmel`): into the sun of either time, away from it, from a roof over the town, the river
pub const HIMMEL: [(&str, [f64; 3], [f64; 3]); 8] = [
    ("sonne_morgen", [40.0, 1.7, 60.0], [90.0, 38.0, 127.0]),
    ("sonne_abend", [-224.0, 1.7, -24.0], [-299.0, 24.0, 38.0]),
    ("gegen_die_sonne", [40.0, 1.7, 60.0], [-35.0, 22.0, 122.0]),
    ("vom_dach", [-262.0, 24.0, -34.0], [-60.0, 12.0, -40.0]),
    ("vom_dach_west", [-262.0, 24.0, -34.0], [-560.0, 14.0, 60.0]),
    ("fluss", [33.0, 2.6, -47.0], [38.0, -2.0, -160.0]),
    ("fluss_weit", [10.0, 7.0, -110.0], [45.0, -2.0, -220.0]),
    ("hoch", [-250.0, 120.0, 160.0], [-250.0, 60.0, -600.0]),
];

fn gewaehlt(name: &str) -> bool {
    crate::arg("--nur").is_none_or(|n| n.split(',').any(|x| x == name))
}

/// the scene with everything around a place in it
pub fn hinstellen(sz: &mut Szene, dev: &gpu::Device, off: &mut Off, eye: Vec3, ziel: Vec3) -> Result<u32, String> {
    sz.bild.ansicht = ansicht(eye, ziel);
    for k in 0..6000 {
        sz.streamen(eye);
        off.frame(dev, sz, false).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        if sz.alles_da(eye) {
            return Ok(k + 1);
        }
        if !matches!(crate::szene::laden(), game::Loading::Frames { .. }) {
            plat::sleep_ms(1);
        }
    }
    Err(String::from("die Welt um den Ort kommt nicht"))
}

/// pixels that differ by more than 8 and more than 24, the mean difference, a picture of it
pub fn unterschied(a: &[u8], b: &[u8]) -> (usize, usize, f64, Vec<u8>) {
    let (mut n8, mut n24, mut summe) = (0usize, 0usize, 0u64);
    let mut bild = Vec::with_capacity(a.len());
    for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        let d = (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0);
        summe += (0..3).map(|c| p[c].abs_diff(q[c]) as u64).sum::<u64>();
        n8 += (d > 8) as usize;
        n24 += (d > 24) as usize;
        let g = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 6) as u8;
        bild.extend_from_slice(&if d > 24 { [0, 0, 255, 255] } else if d > 8 { [0, 160, 200, 255] } else { [g, g, g, 255] });
    }
    (n8, n24, summe as f64 / (a.len() as f64 * 0.75), bild)
}

fn lesen(pfad: &str) -> Option<(Vec<u8>, usize, usize)> {
    let s = img_png::decode_pargb(&plat::read_file(pfad)?)?;
    // (rows of b g r a, as Off::frame's)
    let (w, h, zeile) = (s.w as usize, s.h as usize, s.stride as usize);
    Some(((0..h).flat_map(|y| s.px[y * zeile..y * zeile + 4 * w].chunks_exact(4)).flat_map(|p| [p[0], p[1], p[2], 255]).collect(), w, h))
}

fn laufen(dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let d = crate::welt::ordner().ok_or("keine gebackene Welt")?;
    let welt = Arc::new(Welt::laden(&d)?);
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    let mut sz = Szene::neu(Some(welt), orte, None)?;
    let dev = device()?;
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
    sz.bild.figur = None;
    let gegen = crate::arg("--gegen");
    let orte: &[(&str, [f64; 3], [f64; 3])] = if crate::flag("--himmel") { &HIMMEL } else { &ORTE };
    for &(name, eye, ziel) in orte {
        if !gewaehlt(name) {
            continue;
        }
        let (eye, ziel) = (Vec3::new(eye[0], eye[1], eye[2]), Vec3::new(ziel[0], ziel[1], ziel[2]));
        for (zeit, z) in [(Tageszeit::Morgen, "morgen"), (Tageszeit::Abend, "abend")] {
            sz.bild.zeit = zeit;
            let n = hinstellen(&mut sz, &dev, &mut off, eye, ziel)?;
            // (the anti-aliasing over time settles; from its beginning, so that how many frames the place took to load does not show)
            sz.scene_mut().ok_or("keine Szene")?.set_temporal_cut();
            for _ in 0..40 {
                off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
            }
            let img = off.frame(&dev, &mut sz, true).map_err(|e| format!("{e}"))?.ok_or("kein Bild")?;
            let datei = format!("{name}_{z}");
            speichern(dir, &datei, &img, w, h);
            out(&format!("    {n} Bilder bis alles da war\n"));
            if let Some((b, bw, bh)) = gegen.as_ref().and_then(|g| lesen(&format!("{}/{datei}.png", g.trim_end_matches(['/', '\\'])))) {
                if (bw, bh) == (w as usize, h as usize) {
                    let (n8, n24, m, bild) = unterschied(&img, &b);
                    let px = (w * h) as f64 / 100.0;
                    out(&format!("    {datei}: {:.2} % der Pixel um mehr als 8 anders, {:.2} % um mehr als 24, im Mittel {m:.2}\n", n8 as f64 / px, n24 as f64 / px));
                    speichern(dir, &format!("{datei}_unterschied"), &bild, w, h);
                }
            }
        }
    }
    Ok(())
}

pub fn run(dir: &str) -> i32 {
    match laufen(dir.trim_end_matches(['/', '\\'])) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --ansichten: {e}\n"));
            1
        }
    }
}

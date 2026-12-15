// ruhe -- (2026-12-15, the user: the picture flickers, roofs and windows far away have black rings that move as one walks)
// game2 --ruhe DIR: how calm the picture is while the player walks, offscreen
//
//   Three views down streets from the player's height, 24 frames each, the eye 2.5 cm further every frame (walking at 60 frames a
//   second).  A calm picture changes evenly: what a pixel shows in the frame between two others is about their mean.  What lies
//   off that mean is flicker: per pixel the mean of |I(t-1) - 2 I(t) + I(t+1)| / 2 over the frames, in steps of 255.  Printed per
//   view: its mean and the share of pixels above 4 steps, for the picture as the game draws it and with one thing changed at a
//   time (what the flicker comes from).  DIR gets a frame, the flicker as a picture (black 0, white 16 steps and more) and a part
//   of the frame three times as large.
//
//   First the walk itself: the eye of the game's own camera over ticks of standing and walking across the market: how far it goes
//   up and down, and the largest jerk (the second difference)

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::spiel::Eingabe;
use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::szene::Tageszeit;

/// name, eye, target (in the town)
const BLICKE: [(&str, [f64; 3], [f64; 3]); 3] = [
    ("hohe_strasse", [-285.0, 1.6, -12.0], [-400.0, 4.0, -1.0]),
    ("kirche", [-285.0, 1.6, -2.0], [-200.0, 9.0, -75.0]),
    ("bruecke", [-235.0, 1.6, -14.0], [-100.0, 6.0, -42.0]),
];
const BILDER: usize = 24;
const SCHRITT: f64 = 0.025;

fn grau(p: &[u8]) -> i32 {
    (p[0] as i32 * 54 + p[1] as i32 * 183 + p[2] as i32 * 19) >> 8
}

/// the flicker of a view: per pixel in steps times 64
fn messen(st: &mut Studio, eye: Vec3, ziel: Vec3) -> Result<(Vec<u16>, Vec<u8>), String> {
    let d = Vec3::new(ziel.x - eye.x, 0.0, ziel.z - eye.z).normalize_or_zero();
    let (mut a, mut b): (Vec<i32>, Vec<i32>) = (Vec::new(), Vec::new());
    let mut summe: Vec<u32> = Vec::new();
    let mut letztes = Vec::new();
    for k in 0..BILDER + 2 {
        let e = eye + d * (SCHRITT * k as f64);
        st.sz.bild.ansicht = ansicht(e, ziel + d * (SCHRITT * k as f64));
        // (the first picture of a view after a change settles: exposure, textures)
        let img = st.bild_lesen(if k == 0 { 30 } else { 0 })?;
        let g: Vec<i32> = img.chunks_exact(4).map(grau).collect();
        if summe.is_empty() {
            summe = vec![0; g.len()];
        }
        if k >= 2 {
            for i in 0..g.len() {
                summe[i] += (a[i] - 2 * b[i] + g[i]).unsigned_abs();
            }
        }
        a = core::mem::replace(&mut b, g);
        letztes = img;
    }
    Ok((summe.iter().map(|s| (s * 32 / BILDER as u32).min(65535) as u16).collect(), letztes))
}

fn gang(st: &mut Studio) {
    for (name, vor, n) in [("stehen", 0.0, 180), ("gehen", 1.0, 300)] {
        let mut y: Vec<f64> = Vec::new();
        for k in 0..n + 60 {
            st.s.tick(&Eingabe { vor, ..Eingabe::default() });
            if k >= 60 {
                y.push(st.s.ansicht().eye.y);
            }
        }
        let (lo, hi) = y.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, &v| (a.0.min(v), a.1.max(v)));
        let ruck = y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f64::max);
        out(&format!("  Kamera beim {name}: {:.3} mm auf und ab, größter Ruck {:.4} mm je Takt\n", (hi - lo) * 1000.0, ruck * 1000.0));
    }
}

pub fn run(dir: &str) -> i32 {
    let dir = String::from(dir.trim_end_matches(['/', '\\']));
    let (w, h) = aufloesung();
    let mut st = match Studio::neu(w, h) {
        Ok(s) => s,
        Err(e) => {
            out(&format!("game2 --ruhe: {e}\n"));
            return 1;
        }
    };
    gang(&mut st);
    match bilder(&mut st, &dir, w, h) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --ruhe: {e}\n"));
            1
        }
    }
}

fn bilder(st: &mut Studio, dir: &str, w: u32, h: u32) -> Result<(), String> {
    let g = |e: gpu::GpuError| format!("{e}");
    for (name, eye, ziel) in BLICKE {
        let (eye, ziel) = (Vec3::new(eye[0], eye[1], eye[2]), Vec3::new(ziel[0], ziel[1], ziel[2]));
        st.bild(Tageszeit::Morgen);
        st.sz.bild.figur = None;
        for was in ["wie im Spiel", "ohne Überblenden der Stufen", "ohne Schatten", "ohne Umgebungsverdeckung", "ohne Kantenglättung"] {
            // (the light and the settings come with a frame: one first, then the change)
            st.bild_lesen(0)?;
            {
                let s = st.sz.scene_mut().ok_or("keine Szene")?;
                match was {
                    "ohne Überblenden der Stufen" => s.set_lod_fade(0.0),
                    "ohne Schatten" => s.set_shadows(None).map_err(g)?,
                    "ohne Umgebungsverdeckung" => s.set_ao(None).map_err(g)?,
                    "ohne Kantenglättung" => s.set_antialias(render3d::Antialias::None),
                    _ => {}
                }
            }
            let (f, img) = messen(st, eye, ziel)?;
            let mittel = f.iter().map(|&x| x as f64).sum::<f64>() / f.len() as f64 / 64.0;
            let viel = f.iter().filter(|&&x| x > 4 * 64).count() as f64 / f.len() as f64 * 100.0;
            out(&format!("  {name}, {was}: im Mittel {mittel:.3} Stufen, {viel:.2} % der Pixel über 4\n"));
            if was == "wie im Spiel" {
                speichern(dir, name, &img, w, h);
                let karte: Vec<u8> = f.iter().flat_map(|&x| { let v = (x / 4).min(255) as u8; [v, v, v, 255] }).collect();
                speichern(dir, &format!("{name}_flimmern"), &karte, w, h);
                // the part around the middle, a bit above it, three times as large
                let (tw, th) = (w / 3, h / 3);
                let (x0, y0) = ((w - tw) / 2, (h - th) / 2 - h / 12);
                let mut teil = Vec::with_capacity((w * h * 4) as usize);
                for y in 0..th * 3 {
                    for x in 0..tw * 3 {
                        let i = (((y0 + y / 3) * w + x0 + x / 3) * 4) as usize;
                        teil.extend_from_slice(&img[i..i + 4]);
                    }
                }
                speichern(dir, &format!("{name}_nah"), &teil, tw * 3, th * 3);
            }
            // (everything as the game has it again)
            st.sz.neu_einstellen();
            if let Some(s) = st.sz.scene_mut() {
                s.set_lod_fade(crate::szene::stufen_band());
            }
        }
    }
    Ok(())
}

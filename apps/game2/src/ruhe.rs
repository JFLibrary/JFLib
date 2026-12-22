// ruhe -- (2026-12-15, the user: the picture flickers, roofs and windows far away have black rings that move as one walks)
// game2 --ruhe DIR: how calm the picture is while the player walks, offscreen
//
//   The honest measure (2026-12-16): every view is drawn three ways over the same steps of a walk (2.5 cm a frame: walking at 60
//   frames a second).  The reference: many samples a pixel (the picture shifted by parts of a pixel and averaged in linear light),
//   16 samples along slanted textures, finer mip levels, the finest detail levels, the noise of shadows and occlusion turned
//   from sample to sample: what the pixel really covers.  The picture as it was before the round (FXAA, trilinear) and as the
//   game draws it now.  What a picture shows beside its reference is its error; an error that stays the same is blur or
//   sharpness, an error that changes from frame to frame is flicker.  Per pixel the flicker is the mean of
//   |E(t-1) - 2 E(t) + E(t+1)| / 2 over the frames, E the error in steps of 255 (sRGB grey), the frames before and after taken where
//   the pixel's surface lies in them (from the depth buffer and the camera's way): a surface that is drawn a little too soft moves
//   with its softness and does not flicker.  The motion of sharp textures is in picture and reference alike and does not count
//   (the first version of this file counted it).  Errors are taken a little blurred (WEICH: a gaussian of one pixel): taking them
//   between the pixels of the neighbouring frames loses their finest part, the frame in the middle kept it, and softness counted as
//   flicker after all.  The measure is measured too: the reference itself, drawn softer (1 2 1), cannot flicker; what it reads is
//   printed beside every place ("das Maß selbst").
//   A second number asks the picture alone ("auf der Fläche"): how much a surface's colour changes from frame to frame, followed on
//   its way, without the reference; the reference has one too (edges that uncover something, glints, and what 36 samples in a
//   pixel's square still miss of a joint finer than it), and what a picture has above it is its own unrest.
//
//   --ruhe-teil NAME[,NAME]   (without: kamera, orte)
//     kamera     the eye of the game's own camera over ticks of standing and walking: how far up and down, the largest jerk
//     orte       the places (--nur NAME,..): flicker and error before and now, the share of pixels above 4 steps; DIR gets a frame
//                of each, a part of it three times as large, the flicker as a picture (black 0, white 16 steps and more)
//     stehen     the eye stands still: by how much a pixel changes over 32 frames (before this round: not at all)
//     ursachen   where the flicker comes from: the picture before with one cause taken out at a time, its reference likewise
//     streifen   60 frames of a walk side by side, the part around the middle (a ring of a cross-fade would be seen)
//     bewegt     a figure and a car crossing the picture, close and in full size (what moves must not leave ghosts)
//     zeit       the frame's GPU time with and without each part (medians)
//     fenster    (2026-12-18) the picture as the window draws it: the game's camera, ticks shown at 72 and 80 pictures a second, the clock,
//                clouds, smoke, people, traffic and tram (ruhe_fenster.rs); fenster-ursachen: the same with one part off at a time
//                (2026-12-21) fenster-schritte: how even the camera goes from picture to picture under a mouse (ruhe_maus.rs)
//     figur      (2026-12-22) the player's figure, which goes with the camera: inside, its edge, just outside, the strip beside it
//     belichtung (2026-12-22) what the automatic exposure would say to the pictures (belichtung.rs); belichtung-munster (alone): on
//                the training area
//   --blick "x,y,z,x,y,z"     a view of your own in place of the places (several: "NAME=x,..;NAME=x,..")
//   --proben N                samples of the reference a side (6: 36 a pixel)
//   --ruhe-lager DIR          the references kept there and taken from there (170 MB each: trials of the same world)

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::spiel::Eingabe;
use physics::Vec3;
use render3d::Antialias;

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::szene::{licht, Ort, Tageszeit, Wetter};

/// name, eye, target (in the town), the evening's light
struct Blick {
    name: String,
    eye: Vec3,
    ziel: Vec3,
    abend: bool,
}

const ORTE: [(&str, [f64; 3], [f64; 3], bool); 8] = [
    ("hohe_strasse", [-285.0, 1.6, -12.0], [-400.0, 4.0, -1.0], false),
    ("kirche", [-285.0, 1.6, -2.0], [-200.0, 9.0, -75.0], false),
    ("bruecke", [-235.0, 1.6, -14.0], [-100.0, 6.0, -42.0], false),
    // (five more: far roofs, wires against the sky, shop windows, a lane, the evening)
    ("ferne_daecher", [-258.0, 1.6, -22.0], [-420.0, 12.0, 40.0], false),
    ("draehte", [-300.0, 1.6, -10.5], [-370.0, 11.0, -4.5], false),
    ("schaufenster", [-285.0, 1.6, 4.0], [-272.0, 2.4, 14.5], false),
    ("gasse", [-304.8, 1.6, 22.0], [-316.0, 3.0, 70.0], false),
    ("abend", [-250.0, 1.6, -9.0], [-340.0, 5.0, -14.0], true),
];

/// frames measured (two more at the ends), frames walked before them (the history settles), metres a frame
const BILDER: usize = 12;
const VORLAUF: usize = 24;
const SCHRITT: f64 = 0.025;

/// the blur the errors are compared with (pixels)
pub(crate) const WEICH: f32 = 1.0;

/// a way to draw the picture
#[derive(Clone, Copy, Debug)]
pub(crate) struct Weise {
    pub aa: Antialias,
    anisotropie: u16,
    /// the mip levels' shift, the normals' spread in the roughness
    stufe: f32,
    streuung: bool,
    schatten: bool,
    ao: bool,
    glanz: bool,
}

/// as the game drew before this round
const VORHER: Weise = Weise { aa: Antialias::Fxaa, anisotropie: 1, stufe: 0.0, streuung: false, schatten: true, ao: true, glanz: true };

pub(crate) fn jetzt(st: &Studio) -> Weise {
    let q = st.sz.quality();
    Weise { aa: crate::szene::kantenglaettung(q.as_ref()), anisotropie: crate::szene::anisotropie(q.as_ref()), stufe: 0.0, streuung: true, ..VORHER }
}

/// the reference of a way: the same light, many samples
pub(crate) fn referenz(w: &Weise) -> Weise {
    Weise { aa: Antialias::None, anisotropie: 16, stufe: if w.stufe > 4.0 { w.stufe } else { -2.0 }, streuung: false, ..*w }
}

pub(crate) fn stellen(st: &mut Studio, w: &Weise) -> Result<(), String> {
    let g = |e: gpu::GpuError| format!("{e}");
    let zeit = st.sz.bild.zeit;
    let q = st.sz.quality().ok_or("keine Szene")?;
    // (the light and the settings come with a frame when the time of day changed: one first, then the changes)
    st.bild_lesen(0)?;
    let s = st.sz.scene_mut().ok_or("keine Szene")?;
    crate::szene::einstellen(s, &q, &licht(Ort::Stadt, zeit, Wetter::Klar)).map_err(g)?;
    s.set_antialias(w.aa);
    if let Some(t) = &st.werte {
        s.set_temporal(t).map_err(g)?;
    }
    s.set_texture_bias(w.stufe);
    s.set_normal_spread(w.streuung);
    if !w.schatten {
        s.set_shadows(None).map_err(g)?;
    }
    if !w.ao {
        s.set_ao(None).map_err(g)?;
    }
    if !w.glanz {
        // (the highlights and the normal maps' light: no sun; the sky's light stays)
        s.set_sun(&render3d::Sun { color: [0.0; 3], ..render3d::Sun::DEFAULT });
    }
    // (the exposure of every picture the same)
    s.set_auto_exposure(None).map_err(g)?;
    s.set_exposure(1.0);
    s.set_subpixel(None);
    st.sz.renderer_mut().ok_or("keine Szene")?.set_anisotropy(w.anisotropie).map_err(g)?;
    Ok(())
}

/// sRGB's codes as linear light, and back (the code whose value is nearest)
pub(crate) struct Tafel {
    pub lin: [f32; 256],
}

impl Tafel {
    pub fn neu() -> Tafel {
        let mut lin = [0.0; 256];
        for (k, v) in lin.iter_mut().enumerate() {
            let c = k as f32 / 255.0;
            *v = if c <= 0.04045 { c / 12.92 } else { crate::szene::hoch((c + 0.055) / 1.055, 2.4) };
        }
        Tafel { lin }
    }

    /// the code of a linear value with its fraction (steps of 255)
    pub fn code(&self, v: f32) -> f32 {
        let k = self.lin.partition_point(|&x| x <= v).clamp(1, 255);
        let (a, b) = (self.lin[k - 1], self.lin[k]);
        (k - 1) as f32 + ((v - a) / (b - a)).clamp(0.0, 1.0)
    }
}

pub(crate) fn grau(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub(crate) fn grau_bild(img: &[u8]) -> Vec<f32> {
    img.chunks_exact(4).map(|p| grau(p[0] as f32, p[1] as f32, p[2] as f32)).collect()
}

/// the eye of step k (the frames measured: 0 ..)
fn schritt(b: &Blick, k: i32) -> game::View {
    let d = Vec3::new(b.ziel.x - b.eye.x, 0.0, b.ziel.z - b.eye.z).normalize_or_zero() * (SCHRITT * k as f64);
    ansicht(b.eye + d, b.ziel + d)
}

/// the reference of a view: per frame its grey and its depth, the first frame as a picture
struct Referenz {
    grau: Vec<Vec<f32>>,
    tiefe: Vec<Vec<f32>>,
    bild: Vec<u8>,
}

/// the reference of VORHER's light for a view, from --ruhe-lager when it is there
fn gelagert(st: &mut Studio, t: &Tafel, b: &Blick, n: u32) -> Result<Referenz, String> {
    let Some(dir) = crate::arg("--ruhe-lager") else { return proben(st, t, b, &VORHER, n) };
    let (pfad, px) = (format!("{dir}/{}_{n}.ref", b.name), (st.off.w * st.off.h) as usize);
    let je = px * 8;
    if let Some(d) = plat::read_file(&pfad) {
        if d.len() == je * (BILDER + 2) + px * 4 {
            let zahlen = |a: &[u8]| a.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect::<Vec<f32>>();
            let (mut grau, mut tiefe) = (Vec::new(), Vec::new());
            for k in 0..BILDER + 2 {
                grau.push(zahlen(&d[k * je..k * je + px * 4]));
                tiefe.push(zahlen(&d[k * je + px * 4..(k + 1) * je]));
            }
            return Ok(Referenz { grau, tiefe, bild: d[je * (BILDER + 2)..].to_vec() });
        }
    }
    let r = proben(st, t, b, &VORHER, n)?;
    let mut d: Vec<u8> = Vec::with_capacity(je * (BILDER + 2) + px * 4);
    for (g, z) in r.grau.iter().zip(&r.tiefe) {
        d.extend(g.iter().flat_map(|x| x.to_le_bytes()));
        d.extend(z.iter().flat_map(|x| x.to_le_bytes()));
    }
    d.extend_from_slice(&r.bild);
    if plat::write_file(&pfad, &d) { Ok(r) } else { Err(format!("{pfad} lässt sich nicht schreiben")) }
}

fn proben(st: &mut Studio, t: &Tafel, b: &Blick, w: &Weise, n: u32) -> Result<Referenz, String> {
    stellen(st, &referenz(w))?;
    let mut alle = Vec::new();
    let mut bild = Vec::new();
    let g = |e: gpu::GpuError| format!("{e}");
    let mut tiefe = crate::tiefe::Tiefe::new(&st.dev, st.off.w, st.off.h).map_err(g)?;
    let mut tiefen = Vec::new();
    for k in 0..BILDER + 2 {
        st.sz.bild.ansicht = schritt(b, k as i32);
        st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(None);
        tiefen.push(tiefe.lesen(&st.dev, &mut st.sz).map_err(g)?);
        let mut sum: Vec<[f32; 3]> = Vec::new();
        for i in 0..n * n {
            let p = [((i % n) as f64 + 0.5) / n as f64 - 0.5, ((i / n) as f64 + 0.5) / n as f64 - 0.5];
            st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(Some(p));
            let img = st.bild_lesen(0)?;
            if sum.is_empty() {
                sum = vec![[0.0; 3]; img.len() / 4];
            }
            for (s, p) in sum.iter_mut().zip(img.chunks_exact(4)) {
                s[0] += t.lin[p[0] as usize];
                s[1] += t.lin[p[1] as usize];
                s[2] += t.lin[p[2] as usize];
            }
        }
        let f = 1.0 / (n * n) as f32;
        let codes: Vec<[f32; 3]> = sum.iter().map(|s| [t.code(s[0] * f), t.code(s[1] * f), t.code(s[2] * f)]).collect();
        if k == 0 {
            bild = codes.iter().flat_map(|c| [(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, 255]).collect();
        }
        alle.push(codes.iter().map(|c| grau(c[0], c[1], c[2])).collect());
    }
    st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(None);
    Ok(Referenz { grau: alle, tiefe: tiefen, bild })
}

/// the places between two pixels the kernel is kept for
pub(crate) const KERN: usize = 1024;

/// the weights of six pixels around a place f (0 ..< 1) behind the third of them: Lanczos' kernel of three, summing to 1
pub(crate) fn lanczos(f: f32) -> [f32; 6] {
    let pi = core::f64::consts::PI;
    let mut g = [0.0f32; 6];
    for (i, v) in g.iter_mut().enumerate() {
        let x = f as f64 + 2.0 - i as f64;
        *v = if x.abs() < 1e-6 { 1.0 } else { (3.0 * physics::math::sincos(pi * x).0 * physics::math::sincos(pi * x / 3.0).0 / (pi * pi * x * x)) as f32 };
    }
    let s: f32 = g.iter().sum();
    g.map(|v| v / s)
}

/// a picture of values at (x, y) between its pixels (Lanczos over 6 x 6; None: outside).  (Catmull-Rom's four pixels lost a tenth of
/// what repeats every four pixels: softness read as flicker)
pub(crate) fn zwischen(kern: &[[f32; 6]], e: &[f32], w: usize, h: usize, x: f32, y: f32) -> Option<f32> {
    if !(x >= 2.0 && y >= 2.0 && x < (w - 3) as f32 && y < (h - 3) as f32) {
        return None;
    }
    let (ix, iy) = (x as usize, y as usize);
    let k = |f: f32| &kern[((f * KERN as f32 + 0.5) as usize).min(KERN)];
    let (wx, wy) = (k(x - ix as f32), k(y - iy as f32));
    let mut s = 0.0;
    for (j, b) in wy.iter().enumerate() {
        let r = &e[(iy + j - 2) * w + ix - 2..][..6];
        s += b * (r[0] * wx[0] + r[1] * wx[1] + r[2] * wx[2] + r[3] * wx[3] + r[4] * wx[4] + r[5] * wx[5]);
    }
    Some(s)
}

/// a picture of values blurred by a gaussian of `sigma` pixels (its edges repeat)
pub(crate) fn weich(e: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma <= 0.0 {
        return e.to_vec();
    }
    let r = (3.0 * sigma + 0.999) as usize;
    let mut g: Vec<f32> = (0..=2 * r).map(|i| { let d = i as f32 - r as f32; crate::szene::hoch(core::f32::consts::E, -d * d / (2.0 * sigma * sigma)) }).collect();
    let s: f32 = g.iter().sum();
    g.iter_mut().for_each(|x| *x /= s);
    falten(e, w, h, &g)
}

/// a picture folded with a kernel of 2 r + 1 values in both directions
fn falten(e: &[f32], w: usize, h: usize, g: &[f32]) -> Vec<f32> {
    let r = (g.len() / 2) as isize;
    let mut a = vec![0.0f32; e.len()];
    for y in 0..h {
        let z = &e[y * w..(y + 1) * w];
        for x in 0..w {
            a[y * w + x] = g.iter().enumerate().map(|(i, k)| k * z[(x as isize + i as isize - r).clamp(0, w as isize - 1) as usize]).sum();
        }
    }
    let mut b = vec![0.0f32; e.len()];
    for y in 0..h {
        for (i, k) in g.iter().enumerate() {
            let q = (y as isize + i as isize - r).clamp(0, h as isize - 1) as usize;
            for x in 0..w {
                b[y * w + x] += k * a[q * w + x];
            }
        }
    }
    b
}

/// the flicker of a pixel's surface between three frames of errors: |a - 2 m + z| / 2 with a and z taken where the surface lies in
/// them; added to `auf`.  tiefe: of the frame in the middle; v: its view; wh: the picture's size
fn flackern(kern: &[[f32; 6]], auf: &mut [f32], a: &[f32], m: &[f32], z: &[f32], tiefe: &[f32], v: &game::View, weg: Vec3, (w, h): (usize, usize)) {
    let (s, c) = physics::math::sincos(0.5 * crate::szene::FELD);
    let ty = (s / c) as f32;
    let tx = ty * w as f32 / h as f32;
    let r = v.right();
    let d = [weg.dot(r) as f32, weg.dot(v.up) as f32, weg.dot(v.forward) as f32];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let (mut xa, mut ya, mut xz, mut yz) = (x as f32, y as f32, x as f32, y as f32);
            if tiefe[i] > 0.0 {
                // (near / distance; the near plane of Szene::prepare)
                let t = 0.05 / tiefe[i];
                let (nx, ny) = ((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0);
                let p = [nx * tx * t, ny * ty * t];
                let wo = |k: f32| {
                    let zz = t - k * d[2];
                    let (qx, qy) = ((p[0] - k * d[0]) / (zz * tx), (p[1] - k * d[1]) / (zz * ty));
                    ((qx + 1.0) * 0.5 * w as f32 - 0.5, (1.0 - qy) * 0.5 * h as f32 - 0.5)
                };
                (xa, ya) = wo(-1.0);
                (xz, yz) = wo(1.0);
            }
            if let (Some(p), Some(q)) = (zwischen(kern, a, w, h, xa, ya), zwischen(kern, z, w, h, xz, yz)) {
                auf[i] += (p - 2.0 * m[i] + q).abs() * 0.5;
            }
        }
    }
}

/// what a way's frames show beside the reference: per pixel the flicker (steps), the mean error, the first frame
struct Messung {
    flimmern: Vec<f32>,
    /// the mean change of the picture itself on its surfaces (steps)
    eigen: f64,
    fehler: f64,
    bild: Vec<u8>,
}

impl Messung {
    fn mittel(&self) -> f64 {
        self.flimmern.iter().map(|&x| x as f64).sum::<f64>() / self.flimmern.len().max(1) as f64
    }

    /// the share of pixels above x steps (percent)
    fn ueber(&self, x: f32) -> f64 {
        self.flimmern.iter().filter(|&&v| v > x).count() as f64 / self.flimmern.len().max(1) as f64 * 100.0
    }
}

/// what the measure reads of a picture that cannot flicker: the reference, drawn softer
fn mass_selbst(b: &Blick, r: &Referenz, wh: (usize, usize)) -> f64 {
    let e: Vec<Vec<f32>> = r.grau.iter().map(|g| falten(g, wh.0, wh.1, &[0.25, 0.5, 0.25]).iter().zip(g).map(|(a, b)| a - b).collect()).collect();
    auf_flaechen(b, &e, &r.tiefe, wh)
}

/// how much the surfaces of a row of pictures change from frame to frame (steps, the mean over the pixels)
fn auf_flaechen(b: &Blick, bilder: &[Vec<f32>], tiefe: &[Vec<f32>], wh: (usize, usize)) -> f64 {
    let kern: Vec<[f32; 6]> = (0..=KERN).map(|i| lanczos(i as f32 / KERN as f32)).collect();
    let e: Vec<Vec<f32>> = bilder.iter().map(|g| weich(g, wh.0, wh.1, WEICH)).collect();
    let mut auf = vec![0.0; e[0].len()];
    for k in 2..e.len() {
        let (v, v1) = (schritt(b, k as i32 - 1), schritt(b, k as i32));
        flackern(&kern, &mut auf, &e[k - 2], &e[k - 1], &e[k], &tiefe[k - 1], &v, v1.eye - v.eye, wh);
    }
    auf.iter().map(|&x| x as f64).sum::<f64>() / auf.len() as f64 / (e.len() - 2) as f64
}

fn messen(st: &mut Studio, b: &Blick, w: &Weise, r: &Referenz) -> Result<Messung, String> {
    stellen(st, w)?;
    let mut graue: Vec<Vec<f32>> = Vec::new();
    let (mut a, mut c): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
    let mut m = Messung { flimmern: vec![0.0; r.grau[0].len()], eigen: 0.0, fehler: 0.0, bild: Vec::new() };
    let wh = (st.off.w as usize, st.off.h as usize);
    let kern: Vec<[f32; 6]> = (0..=KERN).map(|i| lanczos(i as f32 / KERN as f32)).collect();
    let vorlauf = if w.aa == Antialias::Temporal { VORLAUF as i32 } else { 0 };
    st.sz.scene_mut().ok_or("keine Szene")?.set_temporal_cut();
    for k in -vorlauf..(BILDER + 2) as i32 {
        st.sz.bild.ansicht = schritt(b, k);
        if k < 0 {
            st.zeichnen()?;
            continue;
        }
        let img = st.bild_lesen(0)?;
        graue.push(grau_bild(&img));
        let e: Vec<f32> = graue[k as usize].iter().zip(&r.grau[k as usize]).map(|(x, y)| x - y).collect();
        m.fehler += e.iter().map(|x| x.abs() as f64).sum::<f64>() / e.len() as f64 / (BILDER + 2) as f64;
        let e = weich(&e, wh.0, wh.1, WEICH);
        if k >= 2 {
            let (v, v1) = (schritt(b, k - 1), schritt(b, k));
            flackern(&kern, &mut m.flimmern, &a, &c, &e, &r.tiefe[k as usize - 1], &v, v1.eye - v.eye, wh);
        }
        if k == 0 {
            m.bild = img;
        }
        a = core::mem::replace(&mut c, e);
    }
    for f in m.flimmern.iter_mut() {
        *f /= BILDER as f32;
    }
    m.eigen = auf_flaechen(b, &graue, &r.tiefe, wh);
    Ok(m)
}

/// a part of a picture around (x, y) of the picture's size, three times as large
pub fn nah(img: &[u8], w: u32, h: u32, mx: u32, my: u32) -> (Vec<u8>, u32, u32) {
    let (tw, th) = (w / 3, h / 3);
    let (x0, y0) = (mx.saturating_sub(tw / 2).min(w - tw), my.saturating_sub(th / 2).min(h - th));
    let mut teil = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..th * 3 {
        for x in 0..tw * 3 {
            let i = (((y0 + y / 3) * w + x0 + x / 3) * 4) as usize;
            teil.extend_from_slice(&img[i..i + 4]);
        }
    }
    (teil, tw * 3, th * 3)
}

fn nah_speichern(dir: &str, name: &str, img: &[u8], w: u32, h: u32) {
    let (t, tw, th) = nah(img, w, h, w / 2, h / 2 - h / 12);
    speichern(dir, name, &t, tw, th);
}

fn gang(st: &mut Studio) {
    // (from the start across the market; then down the Hohe Straße between the rails and across them to the pavement)
    let gehen = |von: [f64; 2], nach: [f64; 2]| Some((Vec3::new(von[0], -0.15, von[1]), Vec3::new(nach[0], 1.5, nach[1])));
    for (name, vor, n, wo) in [("Stehen", 0.0, 180, None), ("Gehen über den Markt", 1.0, 300, None), ("Gehen die Hohe Straße hinab", 1.0, 1500, gehen([-318.0, -9.0], [-380.0, -3.0])),
                              ("Gehen über die Gleise und auf den Gehweg", 1.0, 420, gehen([-345.0, -4.0], [-350.0, -20.0]))] {
        if let Some((von, nach)) = wo {
            let (von, nach) = (st.s.orte.gelaende.welt(von), st.s.orte.gelaende.welt(nach));
            st.s.figur = physics::CharacterState::new(von);
            st.s.kamera_setzen();
            let (gier, nick) = st.s.blick_auf(nach);
            (st.s.kamera.yaw, st.s.kamera.pitch, st.s.gier) = (gier, nick, gier);
            st.s.kamera_setzen();
        }
        let mut y: Vec<f64> = Vec::new();
        for k in 0..n + 60 {
            st.s.tick(&Eingabe { vor, ..Eingabe::default() });
            if k >= 60 {
                y.push(st.s.ansicht().eye.y);
            }
        }
        let (lo, hi) = y.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, &v| (a.0.min(v), a.1.max(v)));
        let ruck = y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f64::max);
        let oft = y.windows(2).filter(|w| (w[1] - w[0]).abs() > 0.0005).count();
        out(&format!("  Kamera beim {name}: {:.3} mm auf und ab, größter Ruck {:.4} mm je Takt, {oft} von {n} Takten mit über 0,5 mm\n", (hi - lo) * 1000.0, ruck * 1000.0));
    }
}

/// the views asked for
fn blicke() -> Result<Vec<Blick>, String> {
    let v = |a: [f64; 3]| Vec3::new(a[0], a[1], a[2]);
    if let Some(t) = crate::arg("--blick") {
        let mut alle = Vec::new();
        for (k, b) in t.split(';').filter(|b| !b.trim().is_empty()).enumerate() {
            let (name, b) = b.split_once('=').map_or_else(|| (format!("blick{k}"), b), |(n, b)| (String::from(n.trim()), b));
            let z: Vec<f64> = b.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if z.len() != 6 {
                return Err(String::from("--blick: je Blick sechs Zahlen x,y,z,x,y,z, mehrere mit ; getrennt, davor NAME="));
            }
            alle.push(Blick { name, eye: v([z[0], z[1], z[2]]), ziel: v([z[3], z[4], z[5]]), abend: crate::flag("--abend") });
        }
        return Ok(alle);
    }
    let nur = crate::arg("--nur");
    Ok(ORTE.iter().filter(|o| nur.as_deref().is_none_or(|n| n.split(',').any(|x| x == o.0))).map(|o| Blick { name: String::from(o.0), eye: v(o.1), ziel: v(o.2), abend: o.3 }).collect())
}

/// the cells around a view's eye in the picture
fn hin(st: &mut Studio, b: &Blick) -> Result<(), String> {
    st.bild(if b.abend { Tageszeit::Abend } else { Tageszeit::Morgen });
    st.sz.bild.figur = None;
    st.sz.bild.ansicht = schritt(b, 0);
    for _ in 0..4000 {
        st.sz.streamen(b.eye);
        st.zeichnen()?;
        if st.sz.alles_da(b.eye) {
            return Ok(());
        }
    }
    Err(String::from("die Zellen um den Ort kommen nicht"))
}

pub fn run(dir: &str) -> i32 {
    let dir = String::from(dir.trim_end_matches(['/', '\\']));
    let (w, h) = aufloesung();
    let teile = crate::arg("--ruhe-teil").unwrap_or_else(|| String::from("kamera,orte"));
    // (the training area has its own world: not the town first)
    if teile == "belichtung-munster" {
        return match crate::belichtung::munster() {
            Ok(()) => 0,
            Err(e) => {
                out(&format!("game2 --ruhe {teile}: {e}\n"));
                1
            }
        };
    }
    let mut st = match Studio::neu(w, h) {
        Ok(s) => s,
        Err(e) => {
            out(&format!("game2 --ruhe: {e}\n"));
            return 1;
        }
    };
    let mut code = 0;
    for teil in teile.split(',') {
        let r = match teil {
            "kamera" => {
                gang(&mut st);
                Ok(())
            }
            "orte" => orte(&mut st, &dir, w, h),
            "stehen" => stehen(&mut st, &dir, w, h),
            "ursachen" => ursachen(&mut st),
            "streifen" => streifen(&mut st, &dir, w, h),
            "bewegt" => bewegt(&mut st, &dir, w, h),
            "zeit" => zeit(&mut st),
            "ansehen" => ansehen(&mut st, &dir, w, h),
            "fenster" => crate::ruhe_fenster::fenster(&mut st, &dir),
            "figur" => crate::ruhe_fenster::figur(&mut st, &dir),
            "fenster-ursachen" => crate::ruhe_fenster::ursachen(&mut st, &dir),
            "fenster-verlauf" => crate::ruhe_fenster::verlauf(&mut st),
            "fenster-schritte" => crate::ruhe_maus::schritte(&mut st, &crate::ruhe_fenster::raten()),
            "belichtung" => crate::belichtung::run(&mut st),
            x => Err(format!("unbekannter Teil {x}")),
        };
        if let Err(e) = r {
            out(&format!("game2 --ruhe {teil}: {e}\n"));
            code = 1;
        }
    }
    code
}

fn seite() -> u32 {
    crate::arg("--proben").and_then(|p| p.parse().ok()).unwrap_or(6u32).clamp(1, 16)
}

fn orte(st: &mut Studio, dir: &str, w: u32, h: u32) -> Result<(), String> {
    let t = Tafel::neu();
    let n = seite();
    let mut summe = [0.0f64; 2];
    for b in blicke()? {
        hin(st, &b)?;
        let r = gelagert(st, &t, &b, n)?;
        speichern(dir, &format!("{}_referenz", b.name), &r.bild, w, h);
        nah_speichern(dir, &format!("{}_referenz_nah", b.name), &r.bild, w, h);
        out(&format!("  {}: die Referenz mit {} Proben je Pixel; das Maß selbst (sie, nur weicher): {:.3} Stufen; sie selbst auf der Fläche: {:.3}\n", b.name, n * n, mass_selbst(&b, &r, (w as usize, h as usize)),
                     auf_flaechen(&b, &r.grau, &r.tiefe, (w as usize, h as usize))));
        for (k, (wie, name)) in [(VORHER, "vorher"), (jetzt(st), "jetzt")].into_iter().enumerate() {
            let m = messen(st, &b, &wie, &r)?;
            summe[k] += m.mittel();
            out(&format!("  {}, {name}: Flimmern {:.3} Stufen, {:.2} % der Pixel über 4, {:.2} % über 16; auf der Fläche {:.3}; Fehler {:.3}\n", b.name, m.mittel(), m.ueber(4.0), m.ueber(16.0), m.eigen, m.fehler));
            speichern(dir, &format!("{}_{name}", b.name), &m.bild, w, h);
            nah_speichern(dir, &format!("{}_{name}_nah", b.name), &m.bild, w, h);
            let karte: Vec<u8> = m.flimmern.iter().flat_map(|&x| { let v = (x * 16.0).min(255.0) as u8; [v, v, v, 255] }).collect();
            speichern(dir, &format!("{}_{name}_flimmern", b.name), &karte, w, h);
        }
        // (trials: --ruhe-werte "still=24,clamp=1;sharpness=0.8": each set of the anti-aliasing's settings over the same places)
        for (k, werte) in crate::arg("--ruhe-werte").unwrap_or_default().split(';').filter(|w| !w.is_empty()).enumerate() {
            let t = crate::szene::zeitlich_aus(werte);
            let g = |e: gpu::GpuError| format!("{e}");
            st.werte = Some(t);
            let m = messen(st, &b, &jetzt(st), &r);
            st.werte = None;
            let m = m?;
            st.sz.scene_mut().ok_or("keine Szene")?.set_temporal(&crate::szene::zeitlich()).map_err(g)?;
            out(&format!("  {}, {werte}: Flimmern {:.3} Stufen, {:.2} % der Pixel über 4, {:.2} % über 16; auf der Fläche {:.3}; Fehler {:.3}\n", b.name, m.mittel(), m.ueber(4.0), m.ueber(16.0), m.eigen, m.fehler));
            nah_speichern(dir, &format!("{}_wert{k}_nah", b.name), &m.bild, w, h);
        }
    }
    out(&format!("  alle Orte: Flimmern vorher {:.3}, jetzt {:.3}: {:.0} %\n", summe[0], summe[1], summe[1] / summe[0].max(1e-9) * 100.0));
    Ok(())
}

fn ursachen(st: &mut Studio) -> Result<(), String> {
    let t = Tafel::neu();
    let n = seite();
    let j = jetzt(st);
    let wege = [
        ("wie vorher", VORHER),
        ("ohne Kantenglättung", Weise { aa: Antialias::None, ..VORHER }),
        ("ohne Texturen (jede ihre Durchschnittsfarbe)", Weise { stufe: 12.0, ..VORHER }),
        ("anisotrope Filterung", Weise { anisotropie: j.anisotropie, ..VORHER }),
        ("Streuung der Normalen", Weise { streuung: true, ..VORHER }),
        ("ohne Schatten", Weise { schatten: false, ..VORHER }),
        ("ohne Umgebungsverdeckung", Weise { ao: false, ..VORHER }),
        ("ohne Sonne (kein Glanz, keine Schatten)", Weise { glanz: false, schatten: false, ..VORHER }),
        ("zeitliche Kantenglättung allein", Weise { aa: Antialias::Temporal, ..VORHER }),
        ("jetzt", j),
    ];
    for b in blicke()? {
        hin(st, &b)?;
        let alle = gelagert(st, &t, &b, n)?;
        for (name, w) in &wege {
            // (another light or no textures: another reference)
            let eigene = !w.schatten || !w.ao || !w.glanz || w.stufe > 4.0;
            let r = if eigene { Some(proben(st, &t, &b, w, n)?) } else { None };
            let m = messen(st, &b, w, r.as_ref().unwrap_or(&alle))?;
            out(&format!("  {}, {name}: Flimmern {:.3} Stufen, {:.2} % über 4, {:.2} % über 16; auf der Fläche {:.3}; Fehler {:.3}\n", b.name, m.mittel(), m.ueber(4.0), m.ueber(16.0), m.eigen, m.fehler));
        }
    }
    Ok(())
}

/// the eye stands: the pictures of the anti-aliasing over time take turns over the places of a pixel, and what they show must not
fn stehen(st: &mut Studio, dir: &str, w: u32, h: u32) -> Result<(), String> {
    for b in blicke()? {
        hin(st, &b)?;
        stellen(st, &jetzt(st))?;
        for _ in 0..48 {
            st.zeichnen()?;
        }
        let erst = grau_bild(&st.bild_lesen(0)?);
        let (mut lo, mut hi) = (erst.clone(), erst);
        for _ in 0..32 {
            for (k, g) in grau_bild(&st.bild_lesen(0)?).into_iter().enumerate() {
                (lo[k], hi[k]) = (lo[k].min(g), hi[k].max(g));
            }
        }
        let d: Vec<f32> = lo.iter().zip(&hi).map(|(a, b)| b - a).collect();
        let teil = |x: f32| d.iter().filter(|v| **v > x).count() as f64 / d.len() as f64 * 100.0;
        out(&format!("  {}, im Stehen: ein Pixel ändert sich über 32 Bilder um {:.3} Stufen, {:.2} % um mehr als 4, {:.2} % um mehr als 16\n", b.name, d.iter().map(|x| *x as f64).sum::<f64>() / d.len() as f64, teil(4.0), teil(16.0)));
        let karte: Vec<u8> = d.iter().flat_map(|&x| { let v = (x * 16.0).min(255.0) as u8; [v, v, v, 255] }).collect();
        speichern(dir, &format!("{}_stehen", b.name), &karte, w, h);
    }
    Ok(())
}

/// one picture of each view as the game draws it now (after a walk of VORLAUF frames)
fn ansehen(st: &mut Studio, dir: &str, w: u32, h: u32) -> Result<(), String> {
    for b in blicke()? {
        hin(st, &b)?;
        let wie = if crate::flag("--vorher") { VORHER } else { jetzt(st) };
        stellen(st, &wie)?;
        for k in -(VORLAUF as i32)..0 {
            st.sz.bild.ansicht = schritt(&b, k);
            st.zeichnen()?;
        }
        st.sz.bild.ansicht = schritt(&b, 0);
        let img = st.bild_lesen(0)?;
        speichern(dir, &b.name, &img, w, h);
        nah_speichern(dir, &format!("{}_nah", b.name), &img, w, h);
    }
    Ok(())
}

fn streifen(st: &mut Studio, dir: &str, w: u32, h: u32) -> Result<(), String> {
    const N: i32 = 60;
    let (sw, sh, reihe) = (w / 6, h / 6, 6);
    for b in blicke()? {
        hin(st, &b)?;
        for (wie, name) in [(VORHER, "vorher"), (jetzt(st), "jetzt")] {
            stellen(st, &wie)?;
            let (bw, bh) = (sw * reihe, sh * (N as u32).div_ceil(reihe));
            let mut blatt = vec![0u8; (bw * bh * 4) as usize];
            for k in -(VORLAUF as i32)..N {
                st.sz.bild.ansicht = schritt(&b, k);
                if k < 0 {
                    st.zeichnen()?;
                    continue;
                }
                let img = st.bild_lesen(0)?;
                let (x0, y0) = ((w - sw) / 2, (h - sh) / 2 - h / 12);
                let (bx, by) = (k as u32 % reihe * sw, k as u32 / reihe * sh);
                for y in 0..sh {
                    let a = (((y0 + y) * w + x0) * 4) as usize;
                    let z = (((by + y) * bw + bx) * 4) as usize;
                    blatt[z..z + (sw * 4) as usize].copy_from_slice(&img[a..a + (sw * 4) as usize]);
                }
            }
            speichern(dir, &format!("{}_streifen_{name}", b.name), &blatt, bw, bh);
        }
    }
    Ok(())
}

/// what moves by itself: the figure walks across the view, the car rolls across it, the camera stands or follows
fn bewegt(st: &mut Studio, dir: &str, w: u32, h: u32) -> Result<(), String> {
    let b = Blick { name: String::from("markt"), eye: Vec3::new(-262.0, 1.5, -8.0), ziel: Vec3::new(-262.0, 1.2, -20.0), abend: false };
    hin(st, &b)?;
    let takt = st.sz.gang_takt().clone();
    for (wie, name) in [(VORHER, "vorher"), (jetzt(st), "jetzt")] {
        stellen(st, &wie)?;
        // the figure 4 m before the eye, walking to the right at 1.4 m/s; the camera stands
        let mut g = game2_core::gang::Gangwerk::default();
        let mut sehen = |st: &mut Studio, k: i32, mit: bool| {
            g.step(&takt, 1.4, 1.0 / 60.0);
            st.sz.bild.figur = Some(crate::szene::Figurbild { ort: Vec3::new(-262.0 + k as f64 * 1.4 / 60.0, -0.15, -12.0), gier: -core::f64::consts::FRAC_PI_2, gang: g });
            // (and the camera going along)
            let d = if mit { Vec3::new(k as f64 * 1.4 / 60.0, 0.0, 0.0) } else { Vec3::ZERO };
            st.sz.bild.ansicht = ansicht(b.eye + d, b.ziel + d);
        };
        for (mit, was) in [(false, "figur_kamera_steht"), (true, "figur_kamera_geht_mit")] {
            for k in -40..0 {
                sehen(st, k, mit);
                st.zeichnen()?;
            }
            sehen(st, 0, mit);
            let img = st.bild_lesen(0)?;
            speichern(dir, &format!("bewegt_{was}_{name}"), &img, w, h);
            let (t, tw, th) = nah(&img, w, h, w / 2, h / 2);
            speichern(dir, &format!("bewegt_{was}_{name}_nah"), &t, tw, th);
        }
        // the car rolls to the left at 5 m/s, 8 m away
        st.sz.bild.figur = None;
        let alt = (st.sz.bild.auto, st.sz.bild.raeder);
        let sehen = |st: &mut Studio, k: i32| {
            let d = Vec3::new(-k as f64 * 5.0 / 60.0, 0.0, 0.0);
            let o = game2_core::spiel::auto_iso(Vec3::new(-262.0, -0.15, -16.0) + d, core::f64::consts::FRAC_PI_2);
            let um = alt.0.rot.conjugate();
            let zu = o.mul(&physics::Iso::new(um.rotate(alt.0.pos) * -1.0, um));
            st.sz.bild.auto = o;
            for i in 0..4 {
                let r = zu.mul(&alt.1[i]);
                // (the wheels turn)
                let q = physics::Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), k as f64 * 5.0 / 60.0 / game2_core::spiel::RAD_RADIUS);
                st.sz.bild.raeder[i] = physics::Iso::new(r.pos, q.mul(r.rot));
            }
            st.sz.bild.ansicht = ansicht(b.eye, b.ziel);
        };
        for k in -40..0 {
            sehen(st, k);
            st.zeichnen()?;
        }
        sehen(st, 0);
        let img = st.bild_lesen(0)?;
        speichern(dir, &format!("bewegt_auto_{name}"), &img, w, h);
        let (t, tw, th) = nah(&img, w, h, w / 2, h / 2);
        speichern(dir, &format!("bewegt_auto_{name}_nah"), &t, tw, th);
        (st.sz.bild.auto, st.sz.bild.raeder) = alt;
    }
    Ok(())
}

/// the GPU's time of a frame (ms, the median of 140 over a walk and the fastest tenth) in ways that take turns over ten rounds
fn zeit(st: &mut Studio) -> Result<(), String> {
    let j = jetzt(st);
    let wege = [
        ("wie vorher", VORHER),
        ("ohne Kantenglättung", Weise { aa: Antialias::None, ..VORHER }),
        ("dazu anisotrop 4", Weise { aa: Antialias::None, anisotropie: 4, ..VORHER }),
        ("dazu anisotrop 8", Weise { aa: Antialias::None, anisotropie: 8, ..VORHER }),
        ("dazu anisotrop 16", Weise { aa: Antialias::None, anisotropie: 16, ..VORHER }),
        ("dazu die Streuung", Weise { aa: Antialias::None, anisotropie: j.anisotropie, streuung: true, ..VORHER }),
        ("dazu zeitlich (jetzt)", j),
    ];
    for b in blicke()? {
        hin(st, &b)?;
        let mut t: Vec<Vec<f64>> = vec![Vec::new(); wege.len()];
        for _ in 0..10 {
            for (i, (_, w)) in wege.iter().enumerate() {
                stellen(st, w)?;
                st.sz.scene_mut().ok_or("keine Szene")?.set_stats(true);
                for k in 0..20 {
                    st.sz.bild.ansicht = schritt(&b, k);
                    st.zeichnen()?;
                }
                let s = st.sz.scene_mut().ok_or("keine Szene")?;
                s.collect_stats();
                for f in s.take_stats().iter().skip(6) {
                    if let Some(x) = f.stamps {
                        t[i].push(x[3] - x[0]);
                    }
                }
                s.set_stats(false);
            }
        }
        for (i, (name, _)) in wege.iter().enumerate() {
            t[i].sort_by(|a, b| a.total_cmp(b));
            // (the fastest tenth: what other programs do on the card falls on the rest)
            let q = |n: usize| t[i].get(t[i].len() / n).copied().unwrap_or(0.0);
            out(&format!("  {}, {name}: {:.3} ms, das schnellste Zehntel {:.3} ms ({} Bilder)\n", b.name, q(2), q(10), t[i].len()));
        }
    }
    Ok(())
}

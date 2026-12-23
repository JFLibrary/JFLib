// spielerkarte -- (military wave 1) the player's map on the training area: M (a pad: Back) opens it over the middle of the window, about 60 % of
// it, and the game runs on behind it with the pointer free.  A still map drawn from the ground's data, not a view from above as the battle map:
// relief, contour lines, what grows, forest, water, concrete, roads, sandy ways, buildings, the range, a grid of 256 m squares (A to J west to
// east, 1 to 10 north to south).  Only one's own side moves on it, the other side is never drawn, also not after it was seen.  A click sets a
// marker of the kind chosen (1 to 4), a right click takes the nearest away; they stay for the game.  Top right a compass: north, and where the
// player heads.  The wheel and + - zoom, dragging moves it; M or Esc closes.
//
//   Grund        what the drawing takes of the ground once: the roads and ways as segments, the buildings' boxes, the trees by squares
//   malen        a rectangle of the map at one zoom as pixels; the squares of 256 px it is cut in (kacheln) are made on all cores as the view
//                needs them, kept (the oldest go first) and drawn one to one: every zoom has its own, so it is sharp at each of them
//   (the Pegasus) what it found is drawn too (pegasus_hud.rs): that is all the map ever shows of the other side
//   einheiten    what of the game is on it: one's own side's vehicles and the player (game2_core's Gefecht::seite says which side that is)
//   Spielerkarte the map in a game: open, where it looks, how near, the markers, what it drew in the last frame (the tests read it)
//   ecke         the small map in the display's corner (ecken.rs): the same squares about the player, made on a thread beside the game

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::pegasus::Form;
use game2_core::fluss;
use game2_core::munster::{self, Gelaende, BAHN_B, BAHN_ENDE, BAHN_X, BAHN_Z, FURT, GRABEN, HALB, STRASSE_B, ZAUN};
use game2_core::spiel::{Modus, Spiel};
use gfx::{Surface, FMT_XRGB};
use physics::math::{atan2, sincos, sqrt};
use physics::{Quat, Vec3};
use ui::*;

use crate::hud::{Griff, Hud, Lager, Masz, Schrift, GELB, HELL, LEISE, OL, UR};
use crate::texte::{fuell, t};

/// a square of the map (px)
pub const KANTE: usize = 256;
/// the zooms: 6 m a pixel, each a fifth nearer, down to 0.21 m
pub const STUFEN: usize = 16;
/// how far beyond the area's edge the map goes (m)
const RAND: f64 = 240.0;
/// a square of the grid (m): ten a side
pub const NETZ: f64 = 256.0;
/// the coarse whole's edge (px)
const GROB: usize = 760;
/// the squares the map keeps (each 256 KB)
const BEHALTEN: usize = 160;

/// metres a pixel at a zoom
pub fn mpp(stufe: usize) -> f64 {
    let mut m = 6.0;
    for _ in 0..stufe.min(STUFEN - 1) {
        m *= 0.8;
    }
    m
}

fn unten(v: f64) -> f64 {
    let i = v as i64 as f64;
    if i > v { i - 1.0 } else { i }
}

/// the rest of v over whole steps of m (0 .. m)
fn rest(v: f64, m: f64) -> f64 {
    v - unten(v / m) * m
}

fn glatt(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// how far beside the area's square a place is (m; 0: in it)
pub fn daneben(x: f64, z: f64) -> f64 {
    (x.abs().max(z.abs()) - HALB).max(0.0)
}

/// the grid square of a place: "C4"
pub fn planquadrat(x: f64, z: f64) -> String {
    let i = (((x + HALB) / NETZ) as i64).clamp(0, 9);
    let k = (((z + HALB) / NETZ) as i64).clamp(0, 9);
    format!("{}{}", (b'A' + i as u8) as char, k + 1)
}

// ---- the ground as the map draws it

/// a building's box on the ground: its middle, its half sides along its two axes, the axes
#[derive(Clone, Copy, Debug)]
struct Kasten {
    m: [f64; 2],
    halb: [f64; 2],
    u: [f64; 2],
    v: [f64; 2],
}

/// what the drawing takes of the ground, worked out once for a ground
pub struct Grund {
    strassen: Vec<[f64; 4]>,
    wege: Vec<[f64; 4]>,
    kaesten: Vec<Kasten>,
    /// the trees by squares of FELD: x, z, the crown's radius, 1 where it stands alone (outside the forest's colour)
    baeume: Vec<Vec<[f32; 4]>>,
}

const FELD: f64 = 64.0;
const FELDER: usize = ((2.0 * (HALB + RAND)) / FELD) as usize + 1;

fn feld_von(v: f64) -> usize {
    (((v + HALB + RAND) / FELD).max(0.0) as usize).min(FELDER - 1)
}

/// the forest's colour from its density (the trees stand where it is above a quarter)
fn waldig(w: f64) -> f64 {
    glatt(0.24, 0.40, w)
}

impl Grund {
    pub fn neu(g: &Gelaende) -> Grund {
        let teile = |linien: &[Vec<[f64; 2]>]| -> Vec<[f64; 4]> { linien.iter().flat_map(|p| p.windows(2).map(|w| [w[0][0], w[0][1], w[1][0], w[1][1]])).collect() };
        let masse = munster::Kollision::eingebaut().unwrap_or_default();
        let mut kaesten = Vec::new();
        // (what only stands about is no building)
        for b in g.bauten.iter().filter(|b| !b.art.starts_with("drohne") && (!b.art.starts_with("k_") || b.art == "k_huette") && (!b.art.starts_with("fluss") || b.art == "flusswand")) {
            let rot = Quat::from_axis_angle(Vec3::Y, b.gier);
            let (u, v) = (rot.rotate(Vec3::X), rot.rotate(Vec3::Z));
            for &[x0, _, z0, x1, _, z1] in masse.von(b.art) {
                let halb = [0.5 * (x1 - x0), 0.5 * (z1 - z0)];
                // (the lamps' and signs' posts are no buildings on a map)
                if halb[0].max(halb[1]) < 0.35 {
                    continue;
                }
                let m = b.ort + rot.rotate(Vec3::new(0.5 * (x0 + x1), 0.0, 0.5 * (z0 + z1)));
                kaesten.push(Kasten { m: [m.x, m.z], halb, u: [u.x, u.z], v: [v.x, v.z] });
            }
        }
        let mut baeume = alloc::vec![Vec::new(); FELDER * FELDER];
        for b in g.baeume.iter().filter(|b| b.art != ZAUN) {
            let krone = match b.art {
                0 => 2.6,
                1 => 2.2,
                _ => 0.9,
            } * b.gross;
            let allein = waldig(munster::wald(b.ort.x, b.ort.z)) < 0.5;
            baeume[feld_von(b.ort.z) * FELDER + feld_von(b.ort.x)].push([b.ort.x as f32, b.ort.z as f32, krone as f32, f32::from(u8::from(allein))]);
        }
        let mut strassen = teile(&g.beton);
        // (the bridge over the river)
        let [bx, bz, halb] = fluss::BRUECKE;
        strassen.push([bx - halb, bz, bx + halb, bz]);
        Grund { strassen, wege: teile(&g.sand), kaesten, baeume }
    }
}

// ---- the colours (sRGB, 0 .. 1), matt and clear like a printed map

const fn rgb(c: u32) -> [f64; 3] {
    [((c >> 16) & 255) as f64 / 255.0, ((c >> 8) & 255) as f64 / 255.0, (c & 255) as f64 / 255.0]
}
const HEIDE: [f64; 3] = rgb(0xD5C4D0);
const GRAS: [f64; 3] = rgb(0xDDE0BF);
const SAND: [f64; 3] = rgb(0xEFE3BE);
const ERDE: [f64; 3] = rgb(0xD5C7A8);
const WALD: [f64; 3] = rgb(0xB0C793);
const BETON: [f64; 3] = rgb(0xCDCCC4);
const WASSER: [f64; 3] = rgb(0x98C2DE);
const UFER: [f64; 3] = rgb(0x4F86AE);
const LINIE: [f64; 3] = rgb(0x9F7C52);
const STRASSE: [f64; 3] = rgb(0xF4F1E8);
const STRASSE_RAND: [f64; 3] = rgb(0x67625A);
const WEG: [f64; 3] = rgb(0xD8B474);
const WEG_RAND: [f64; 3] = rgb(0x9A7B4A);
const HAUS: [f64; 3] = rgb(0x6A635A);
const HAUS_RAND: [f64; 3] = rgb(0x3E3A35);
const BAUM: [f64; 3] = rgb(0x7A9A5C);
const KRONE: [f64; 3] = rgb(0x95B077);
const NETZLINIE: [f64; 3] = rgb(0x2F4258);
const GRENZE: [f64; 3] = rgb(0x9C3A2C);
const GEFAHR: [f64; 3] = rgb(0xC23B2A);

fn mix(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

/// how much of a pixel a band of half width `halb` covers whose middle is `d` away (px)
fn deckt(d: f64, halb: f64) -> f64 {
    (halb - d + 0.5).clamp(0.0, 1.0)
}

/// the distance of a point from a segment
fn strecke(px: f64, pz: f64, s: &[f64; 4]) -> f64 {
    let (dx, dz) = (s[2] - s[0], s[3] - s[1]);
    let l = dx * dx + dz * dz;
    let t = if l > 0.0 { (((px - s[0]) * dx + (pz - s[1]) * dz) / l).clamp(0.0, 1.0) } else { 0.0 };
    let (ex, ez) = (px - s[0] - t * dx, pz - s[1] - t * dz);
    sqrt(ex * ex + ez * ez)
}

/// a rectangle of the map: `w` x `h` pixels of `mpp` metres from the world's (x0, z0) on (north up), as bytes B G R X
pub fn malen(g: &Gelaende, grund: &Grund, mpp: f64, x0: f64, z0: f64, w: usize, h: usize) -> Vec<u8> {
    let welt = |px: f64, py: f64| (x0 + px * mpp, z0 + py * mpp);
    // ---- on a coarser grid what changes slowly: the forest's density, the relief's light, the slope (every pixel from 2 m a pixel on)
    let je = ((2.0 / mpp) as usize).clamp(1, 8);
    let (gw, gh) = (w / je + 2, h / je + 2);
    let s = mpp.max(1.0);
    let mut grob = alloc::vec![[0.0f64; 3]; gw * gh];
    for b in 0..gh {
        for a in 0..gw {
            let (x, z) = welt((a * je) as f64 + 0.5, (b * je) as f64 + 0.5);
            let gx = (g.hoehe(x + s, z) - g.hoehe(x - s, z)) / (2.0 * s);
            let gz = (g.hoehe(x, z + s) - g.hoehe(x, z - s)) / (2.0 * s);
            // (light from the north-west, 45 degrees up, the relief two and a half times as steep as it is: the heath is gentle)
            const HOCH: f64 = 2.5;
            let (nx, nz) = (-gx * HOCH, -gz * HOCH);
            let licht = (-0.5 * nx + 0.7071 - 0.5 * nz) / sqrt(nx * nx + 1.0 + nz * nz) / 0.7071;
            grob[b * gw + a] = [munster::wald(x, z), (1.0 + 0.55 * (licht - 1.0)).clamp(0.55, 1.18), sqrt(gx * gx + gz * gz)];
        }
    }
    let zwischen = |px: usize, py: usize| -> [f64; 3] {
        let (fa, fb) = (px as f64 / je as f64, py as f64 / je as f64);
        let (a, b) = (fa as usize, fb as usize);
        let (u, v) = (fa - a as f64, fb - b as f64);
        let q = |a: usize, b: usize| grob[b.min(gh - 1) * gw + a.min(gw - 1)];
        let (p00, p10, p01, p11) = (q(a, b), q(a + 1, b), q(a, b + 1), q(a + 1, b + 1));
        [0, 1, 2].map(|i| (p00[i] * (1.0 - u) + p10[i] * u) * (1.0 - v) + (p01[i] * (1.0 - u) + p11[i] * u) * v)
    };
    // a value of the 1 m grid between its samples (near), or the sample (far)
    let fein = mpp < 1.5;
    let zwischen_1m = |x: f64, z: f64, f: &dyn Fn(f64, f64) -> [f64; 4]| -> [f64; 4] {
        if !fein {
            return f(x, z);
        }
        let (u, v) = (x - 0.5, z - 0.5);
        let (i, k) = (unten(u), unten(v));
        let (a, b) = (u - i, v - k);
        let (p00, p10, p01, p11) = (f(i + 0.5, k + 0.5), f(i + 1.5, k + 0.5), f(i + 0.5, k + 1.5), f(i + 1.5, k + 1.5));
        [0, 1, 2, 3].map(|j| (p00[j] * (1.0 - a) + p10[j] * a) * (1.0 - b) + (p01[j] * (1.0 - a) + p11[j] * a) * b)
    };
    let boden = |x: f64, z: f64| g.boden(x, z).map(|v| v as f64 / 255.0);
    let beton = |x: f64, z: f64| [f64::from(u8::from(g.beton_da(x, z))), 0.0, 0.0, 0.0];
    let mut bild = alloc::vec![[0.0f64; 3]; w * h];
    for py in 0..h {
        for px in 0..w {
            let (x, z) = welt(px as f64 + 0.5, py as f64 + 0.5);
            let [wald, licht, steil] = zwischen(px, py);
            let hh = g.hoehe(x, z);
            let b = zwischen_1m(x, z, &boden);
            let mut c = [0, 1, 2].map(|i| (b[0] * HEIDE[i] + b[1] * GRAS[i] + b[2] * SAND[i] + b[3] * ERDE[i]) / (b[0] + b[1] + b[2] + b[3]).max(1e-6));
            c = mix(c, WALD, 0.92 * waldig(wald));
            let platte = glatt(0.3, 0.7, zwischen_1m(x, z, &beton)[0]);
            c = mix(c, BETON, platte);
            // ---- the pool's and the river's water and their edge
            let tief = g.spiegel(x, z).map_or(-9.0, |s| s - hh);
            let quer = |dh: f64| dh.abs() / steil.max(1e-3) / mpp;
            if tief > -0.5 {
                c = mix(c, WASSER, glatt(-0.02, 0.06, tief));
            }
            // ---- the light of the relief (less on concrete and water)
            let k = 1.0 + (licht - 1.0) * (1.0 - 0.6 * platte) * if tief > 0.0 { 0.3 } else { 1.0 };
            c = c.map(|v| (v * k).min(1.0));
            // ---- contour lines every 2.5 m, every 10 m stronger; they fade where they would run together
            if tief <= 0.0 && steil > 1e-3 {
                const ABSTAND: f64 = 2.5;
                let v = hh / ABSTAND;
                let f = v - unten(v);
                let d = quer(f.min(1.0 - f) * ABSTAND);
                let zehn = ((unten(v + 0.5) as i64).rem_euclid(4)) == 0;
                let dicht = ABSTAND * if zehn { 4.0 } else { 1.0 } / steil / mpp;
                let a = deckt(d, if zehn { 0.55 } else { 0.3 }) * if zehn { 0.75 } else { 0.42 } * glatt(2.0, 5.0, dicht) * (1.0 - 0.7 * platte);
                c = mix(c, LINIE, a);
            }
            if tief > -0.5 {
                c = mix(c, UFER, 0.8 * deckt(quer(tief), 0.6));
            }
            // ---- beyond the area: paler
            let aussen = (x.abs() - HALB).max(z.abs() - HALB);
            if aussen > 0.0 {
                c = mix(c, [0.86, 0.86, 0.84], 0.5);
            }
            bild[py * w + px] = c;
        }
    }
    let mut auf = |px: usize, py: usize, farbe: [f64; 3], a: f64| {
        if a > 0.0 {
            let p = &mut bild[py * w + px];
            *p = mix(*p, farbe, a.min(1.0));
        }
    };
    let (x1, z1) = welt(w as f64, h as f64);
    // the pixels of a box of the world [x0, z0, x1, z1] (empty outside)
    let bereich = |a: f64, b: f64, c: f64, d: f64| -> (usize, usize, usize, usize) {
        let i = |v: f64, n: usize| (((v - x0) / mpp).max(0.0) as usize).min(n);
        let k = |v: f64, n: usize| (((v - z0) / mpp).max(0.0) as usize).min(n);
        (i(a, w), k(b, h), i(c, w), k(d, h))
    };
    // ---- the trees: near the single ones, nearer every crown
    if mpp <= 2.0 {
        let (fa, fb) = (feld_von(x0 - 4.0), feld_von(z0 - 4.0));
        let (fc, fd) = (feld_von(x1 + 4.0), feld_von(z1 + 4.0));
        for fk in fb..=fd {
            for fj in fa..=fc {
                for &[bx, bz, r, allein] in &grund.baeume[fk * FELDER + fj] {
                    let (bx, bz, r) = (bx as f64, bz as f64, r as f64);
                    if allein == 0.0 && mpp > 0.6 {
                        continue;
                    }
                    let rp = (r / mpp).max(0.9);
                    let (i0, k0, i1, k1) = bereich(bx - r - 2.0 * mpp, bz - r - 2.0 * mpp, bx + r + 2.0 * mpp, bz + r + 2.0 * mpp);
                    for py in k0..k1 {
                        for px in i0..i1 {
                            let (x, z) = welt(px as f64 + 0.5, py as f64 + 0.5);
                            let d = sqrt((x - bx) * (x - bx) + (z - bz) * (z - bz)) / mpp;
                            auf(px, py, if allein > 0.0 { BAUM } else { KRONE }, deckt(d, rp) * if allein > 0.0 { 0.85 } else { 0.55 });
                        }
                    }
                }
            }
        }
    }
    // ---- the sandy ways, then the roads of concrete: the nearest distance of a pixel from any of their segments
    for (linien, halb_m, rand, innen) in [(&grund.wege, 2.0, WEG_RAND, WEG), (&grund.strassen, STRASSE_B, STRASSE_RAND, STRASSE)] {
        let halb = (halb_m / mpp).max(1.1);
        let mut weit = alloc::vec![f32::MAX; w * h];
        let r = (halb + 2.0) * mpp;
        for s in linien.iter() {
            let (i0, k0, i1, k1) = bereich(s[0].min(s[2]) - r, s[1].min(s[3]) - r, s[0].max(s[2]) + r, s[1].max(s[3]) + r);
            for py in k0..k1 {
                for px in i0..i1 {
                    let (x, z) = welt(px as f64 + 0.5, py as f64 + 0.5);
                    let d = (strecke(x, z, s) / mpp) as f32;
                    let q = &mut weit[py * w + px];
                    *q = q.min(d);
                }
            }
        }
        for (p, &d) in weit.iter().enumerate() {
            if d < f32::MAX {
                let d = d as f64;
                auf(p % w, p / w, rand, deckt(d, halb + 1.0) * if halb > 2.0 { 0.9 } else { 0.55 });
                auf(p % w, p / w, innen, deckt(d, halb));
            }
        }
    }
    // ---- the buildings
    for b in &grund.kaesten {
        let r = b.halb[0].max(b.halb[1]) * 1.42 + 2.0 * mpp;
        let (i0, k0, i1, k1) = bereich(b.m[0] - r, b.m[1] - r, b.m[0] + r, b.m[1] + r);
        let halb = [b.halb[0].max(0.6 * mpp), b.halb[1].max(0.6 * mpp)];
        for py in k0..k1 {
            for px in i0..i1 {
                let (x, z) = welt(px as f64 + 0.5, py as f64 + 0.5);
                let (dx, dz) = (x - b.m[0], z - b.m[1]);
                let (u, v) = (dx * b.u[0] + dz * b.u[1], dx * b.v[0] + dz * b.v[1]);
                let d = ((u.abs() - halb[0]).max(v.abs() - halb[1])) / mpp;
                auf(px, py, HAUS, deckt(d, 0.0));
                auf(px, py, HAUS_RAND, deckt(d.abs(), 0.45) * deckt(d, 0.0));
            }
        }
    }
    // ---- the grid, the area's edge, the range's danger area dashed
    let gefahren = [[BAHN_X - BAHN_B - 12.0, BAHN_ENDE - 24.0, BAHN_X + BAHN_B + 12.0, BAHN_Z + 14.0], game2_core::schiessbahn::PLATZ];
    for py in 0..h {
        for px in 0..w {
            let (x, z) = welt(px as f64 + 0.5, py as f64 + 0.5);
            let zu = |v: f64| {
                let u = (v + HALB) / NETZ;
                (u - unten(u + 0.5)).abs() * NETZ / mpp
            };
            if x.abs() <= HALB && z.abs() <= HALB {
                auf(px, py, NETZLINIE, 0.38 * deckt(zu(x).min(zu(z)), 0.4));
            }
            let (ax, az) = (x.abs() - HALB, z.abs() - HALB);
            let kante = if ax <= 0.0 && az <= 0.0 { -ax.max(az) } else { sqrt(ax.max(0.0) * ax.max(0.0) + az.max(0.0) * az.max(0.0)) };
            auf(px, py, GRENZE, 0.9 * deckt(kante / mpp, 0.9));
            // (the dashes run along the edge, 10 px drawn, 6 px not)
            for gefahr in gefahren {
            let (ax, az) = (((x - gefahr[0]).abs().min((x - gefahr[2]).abs())) / mpp, ((z - gefahr[1]).abs().min((z - gefahr[3]).abs())) / mpp);
            let innen = |v: f64, a: f64, b: f64| v > a - 2.0 * mpp && v < b + 2.0 * mpp;
            let strich = |s: f64| rest(s / mpp, 16.0) < 10.0;
            let a = if innen(z, gefahr[1], gefahr[3]) && strich(z) { deckt(ax, 0.8) } else { 0.0 };
            let b = if innen(x, gefahr[0], gefahr[2]) && strich(x) { deckt(az, 0.8) } else { 0.0 };
            auf(px, py, GEFAHR, 0.85 * a.max(b));
            }
        }
    }
    let mut out = alloc::vec![255u8; w * h * 4];
    for (p, c) in bild.iter().enumerate() {
        let b = |v: f64| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        out[4 * p..4 * p + 3].copy_from_slice(&[b(c[2]), b(c[1]), b(c[0])]);
    }
    out
}

/// pixels as a picture to draw
pub fn bild(px: &[u8], w: usize, h: usize) -> Rc<Surface> {
    let mut s = Surface::new(w as i32, h as i32, FMT_XRGB);
    let stride = s.stride as usize;
    for y in 0..h {
        s.px[y * stride..y * stride + 4 * w].copy_from_slice(&px[y * 4 * w..(y + 1) * 4 * w]);
    }
    Rc::new(s)
}

impl Spielerkarte {
    /// (water) the names at the river; nearer the widths of the test ditch's crossings, the ford's and the deep place's depth
    fn am_fluss(&self, ui: &mut Ui, e: f64) {
        let nah = mpp(self.stufe) < 2.2;
        let mut wort = |x: f64, z: f64, text: &str, px: f64| {
            let p = self.punkt([x, z]);
            hell_schrift(ui, p[0], p[1], text, (px * e) as i32, true, 0xFF1F_3A52, 1);
        };
        wort(fluss::PLATZ[0], fluss::PLATZ[1], &t("Uferplatz"), 13.0);
        wort(fluss::BRUECKE[0], fluss::BRUECKE[1] - 14.0 * mpp(self.stufe), &t("Brücke"), 13.0);
        let furt = fuell(&t("Furt {} m"), &[crate::texte::meter(fluss::FURT_TIEFE)]);
        wort(fluss::FURT[0], fluss::FURT[1] - 14.0 * mpp(self.stufe), &furt, 13.0);
        wort(fluss::DAMM[0] - 34.0, 768.0, &t("Testgraben"), 13.0);
        if nah {
            for u in &fluss::UEBERGAENGE {
                let [x, z] = u.ort(0.0, 0.0);
                wort(x, z, &format!("{:.0} m", u.weite), 12.0);
            }
            let tief = fuell(&t("tief: {} m"), &[crate::texte::meter(fluss::TIEF_TIEFE)]);
            wort(fluss::TIEF[0], fluss::TIEF[1], &tief, 12.0);
        }
    }
}

/// the whole area (and what the map shows beyond it) in a square of `n` px, for the home screen
pub fn uebersicht(g: &Gelaende, grund: &Grund, n: usize) -> Rc<Surface> {
    let m = 2.0 * (HALB + RAND) / n as f64;
    bild(&malen(g, grund, m, -HALB - RAND, -HALB - RAND, n, n), n, n)
}

// ---- what of the game is on the map

/// the symbols of the kinds (after the military signs): what the frame of one's own unit holds
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zeichen {
    Kampfpanzer,
    Schuetzenpanzer,
    Radpanzer,
    Aufklaerung,
    Flugabwehr,
    Panzerabwehr,
    Artillerie,
    Pionier,
    Bergung,
    Versorgung,
    Sanitaet,
    Hubschrauber,
    Flugzeug,
}

/// a kind's symbol (None: a kind the map does not know yet; the group militaer asks that there is none)
pub fn zeichen(a: Art) -> Option<Zeichen> {
    Some(match a.datei() {
        "tiger" | "sherman" | "leopard" | "abrams" | "t_90m" | "t_64bv" | "challenger_2" | "leclerc" => Zeichen::Kampfpanzer,
        "puma" | "bmp_3" | "m2a3_bradley" | "fv510_warrior" | "bmp_2" | "vbci" => Zeichen::Schuetzenpanzer,
        "gtk_boxer" | "btr_4" | "btr_82a" | "acv" | "fuchs" => Zeichen::Radpanzer,
        "jeep" | "hmmwv" | "foxhound" | "viking_hinten" | "viking" | "tigr_m" | "vbl" | "kosak_2" | "fennek" => Zeichen::Aufklaerung,
        "skyranger_35" | "flakpanzer_gepard" | "flak_35_gdf" | "panzir_s1" | "stormer_hvm" | "m_shorad" | "serval_mistral" | "mistral_3" => Zeichen::Flugabwehr,
        "spike_lr2" | "kornet_em" | "stugna_p" | "akeron_mp" => Zeichen::Panzerabwehr,
        "pzh_2000" | "feldhaubitze" | "2s19_msta_s" | "moerser_120" | "as90" | "m109a7_paladin" | "caesar" | "2s22_bohdana" => Zeichen::Artillerie,
        "pionierpanzer_dachs" | "brueckenleger_leguan" | "imr_3" | "mtu_90" | "trojan" | "titan" | "m1150_abv" | "m1074_jab" | "imr_2" | "ebg" | "sprat" | "mtu_20" | "keiler" | "amphibie_m3" | "efa" | "pmm_2m" | "m1977_cbt" | "irb" | "m30_beb" | "kraz_pmp" | "pmp" | "bmk_130" => Zeichen::Pionier,
        "bergepanzer_bueffel" | "brem_1m" | "crarrv" | "m88a2_hercules" | "leclerc_dng" | "brem_1" | "bison" => Zeichen::Bergung,
        "lkw_man_hx" | "stapler" | "versorgungsanhaenger" | "man_sv" | "kamaz_5350" | "fmtv_m1083" | "gbc_180" | "kraz_6322" | "kranwagen" | "kran_mittel" | "kran_leicht" | "slt_mammut" | "slt_tieflader" | "container_lkw" | "containerheber" | "pickup_doppel" | "pickup_einzel" | "pickup_schwer" | "kastenwagen" | "kleinbus" | "gelaendebus" | "lkw_zwei" => Zeichen::Versorgung,
        "lkw_sani" | "sani_gelaende" | "sani_dreiachs" => Zeichen::Sanitaet,
        _ if a.jet().is_some() => Zeichen::Flugzeug,
        _ if a.fliegt() => Zeichen::Hubschrauber,
        _ => return None,
    })
}

/// a unit on the map
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Einheit {
    /// its number in the fight (None: the player on foot)
    pub nr: Option<usize>,
    pub seite: u8,
    pub art: Option<Art>,
    pub ort: [f64; 2],
    /// where it heads (0 north, clockwise, rad), how fast it goes (m/s)
    pub kurs: f64,
    pub tempo: f64,
    pub wrack: bool,
    /// the player is in it, or it is the player
    pub meiner: bool,
}

/// the heading of a direction (0 north, clockwise)
fn kurs_von(v: Vec3) -> f64 {
    atan2(v.x, -v.z)
}

/// the side the player plays
pub fn meine_seite(s: &Spiel) -> u8 {
    s.gefecht.as_ref().map_or(0, |g| g.seite)
}

/// where the player heads: in a vehicle its front, on foot where the figure faces
pub fn mein_kurs(s: &Spiel) -> f64 {
    match (s.modus, s.panzer()) {
        (Modus::ImPanzer, Some(p)) => kurs_von(p.lage(&s.sim).rot.rotate(game2_core::panzer::VORN)),
        _ => kurs_von(game::camera::basis(s.gier, 0.0).0),
    }
}

/// what the map shows of the game: every vehicle of one's own side (wrecks too) and the player; the other side's never, the vehicle the player
/// sits in always
pub fn einheiten(s: &Spiel) -> Vec<Einheit> {
    let seite = meine_seite(s);
    let mut v = Vec::new();
    let drin = s.modus == Modus::ImPanzer;
    if let Some(g) = &s.gefecht {
        for p in &g.panzer {
            let meiner = drin && p.nr == g.mein;
            // (a rear car is where its front one is)
            if p.seite != seite && !meiner || g.vorderer(p.nr) != p.nr {
                continue;
            }
            let l = p.lage(&s.sim);
            let tempo = s.sim.velocity(p.koerper).map_or(0.0, |v| sqrt(v.0.x * v.0.x + v.0.z * v.0.z));
            v.push(Einheit { nr: Some(p.nr), seite: p.seite, art: Some(p.bau.art), ort: [l.pos.x, l.pos.z], kurs: kurs_von(l.rot.rotate(game2_core::panzer::VORN)), tempo, wrack: p.zerstoert(), meiner });
        }
    }
    if !drin {
        let f = s.figur.position;
        v.push(Einheit { nr: None, seite, art: None, ort: [f.x, f.z], kurs: mein_kurs(s), tempo: 0.0, wrack: false, meiner: true });
    }
    v
}

// ---- the markers

/// the kinds of marker: name, colour
pub const MARKEN: [(&str, u32); 4] = [("Ziel", 0xFFD9_4A33), ("Sammelpunkt", 0xFF3E_9A4A), ("Gefahr", 0xFFE0_A526), ("Wegpunkt", 0xFFF4_F2EA)];

/// (the Pegasus) two more kinds while the player is in it: a click lays the autopilot's way about that place
pub const BAHNEN: [(&str, Form, u32); 2] = [("Kreis", Form::Kreis, 0xFF1F_6FB0), ("Rennbahn", Form::Rennbahn, 0xFF1F_6FB0)];
/// a click so near to a find sets the marker on it (px)
const RASTET: f64 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marke {
    pub art: u8,
    pub ort: [f64; 2],
    /// the how-manieth of its kind
    pub nr: u32,
}

/// what the map drew of the game in its last frame: a unit's side, whether it is the player
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gezeichnet {
    pub seite: u8,
    pub meiner: bool,
}

/// a square of the map at a zoom
struct Kachel {
    stufe: usize,
    i: i32,
    k: i32,
    bild: Rc<Surface>,
    ver: u32,
    benutzt: u64,
}

/// the pixels a thread makes, once they are there
type Fach = Arc<rt::sync::SpinLock<Option<Vec<u8>>>>;

/// which square a thread makes for the corner (None: the coarse whole)
struct Unterwegs {
    was: Option<(usize, i32, i32)>,
    grund: Arc<Grund>,
    fach: Fach,
}

/// a press on the map: where it began (px), where the map looked then, whether it moved since
#[derive(Clone, Copy)]
struct Zug {
    von: (i32, i32),
    mitte: [f64; 2],
    bewegt: bool,
}

/// the map in a game
pub struct Spielerkarte {
    pub offen: bool,
    /// where its middle looks (world x, z), its zoom (mpp)
    pub mitte: [f64; 2],
    pub stufe: usize,
    grund: Option<(Arc<Gelaende>, Arc<Grund>)>,
    kacheln: Vec<Kachel>,
    /// the whole map coarse, while the squares of a zoom are not there yet: the picture, its version, its metres a pixel
    grob: Option<(Rc<Surface>, u32, f64)>,
    unterwegs: Option<Unterwegs>,
    uhr: u64,
    ver: u32,
    pub marken: Vec<Marke>,
    /// the kind of marker a click sets
    pub art: u8,
    zug: Option<Zug>,
    pub gezeichnet: Vec<Gezeichnet>,
    /// (the Pegasus) the finds it drew: their numbers and places; the player is in the plane; where he wants the autopilot to fly (app.rs
    /// takes it)
    pub funde: Vec<(u32, [f64; 2])>,
    pub fliegt: bool,
    /// opened from the Pegasus: the whole area, as near as it fits
    ganz: bool,
    pub bahn: Option<([f64; 2], Form)>,
    /// the map's rectangle in the last frame (px), the bar of buttons under it
    pub flaeche: [i32; 4],
    leiste: [i32; 4],
    /// (the region) the corner's map outside the training area
    pub landecke: crate::landkarte::Landecke,
}

impl Default for Spielerkarte {
    fn default() -> Spielerkarte {
        Spielerkarte { offen: false, mitte: [0.0; 2], stufe: 7, grund: None, kacheln: Vec::new(), grob: None, unterwegs: None, uhr: 0, ver: 0, marken: Vec::new(), art: 0, zug: None, gezeichnet: Vec::new(), funde: Vec::new(), fliegt: false, ganz: false, bahn: None, flaeche: [0; 4], leiste: [0; 4], landecke: Default::default() }
    }
}

const ID_ART: u32 = 190;
const ID_ZU: u32 = 196;

impl Spielerkarte {
    /// a new game: no markers, closed; what was drawn of the same ground stays
    pub fn neues_spiel(&mut self) {
        (self.offen, self.zug, self.art) = (false, None, 0);
        self.marken.clear();
        self.gezeichnet.clear();
        self.funde.clear();
        (self.fliegt, self.bahn) = (false, None);
    }

    /// how many kinds a click can set now
    fn arten(&self) -> usize {
        MARKEN.len() + if self.fliegt { BAHNEN.len() } else { 0 }
    }

    /// open over the player
    pub fn oeffnen(&mut self, s: &Spiel) {
        self.offen = true;
        self.zug = None;
        self.fliegt = crate::pegasus_hud::drin(s).is_some();
        self.art = self.art.min(self.arten() as u8 - 1);
        let f = s.fokus();
        self.mitte = [f.x.clamp(-HALB, HALB), f.z.clamp(-HALB, HALB)];
        self.ganz = self.fliegt;
    }

    pub fn grund(&mut self, g: &Arc<Gelaende>) -> Arc<Grund> {
        if let Some((a, b)) = &self.grund {
            if Arc::ptr_eq(a, g) {
                return b.clone();
            }
        }
        let b = Arc::new(Grund::neu(g));
        self.grund = Some((g.clone(), b.clone()));
        self.kacheln.clear();
        self.grob = None;
        b
    }

    /// a key while it is open -> it was the map's (M and Esc close it: app.rs)
    pub fn taste(&mut self, code: u32, ch: u32) -> bool {
        let plus = ch == '+' as u32 || ch == '=' as u32 || code == plat::KC_NUMPAD_ADD;
        let minus = ch == '-' as u32 || code == plat::KC_NUMPAD_SUBTRACT;
        if plus || minus {
            self.zoomen(if plus { 1 } else { -1 }, None);
            return true;
        }
        if (plat::KC_1..plat::KC_1 + self.arten() as u32).contains(&code) {
            self.art = (code - plat::KC_1) as u8;
            return true;
        }
        false
    }

    /// the view kept on the map: where the map is larger than the view it shows nothing beyond the map's margin, where it is smaller it
    /// stands in the middle
    fn begrenzen(&mut self) {
        let f = self.flaeche;
        let m = mpp(self.stufe);
        let e = HALB + RAND;
        for (i, n) in [(0, f[2]), (1, f[3])] {
            let halb = 0.5 * n.max(0) as f64 * m;
            self.mitte[i] = if n <= 0 { self.mitte[i].clamp(-HALB, HALB) } else if halb >= e { 0.0 } else { self.mitte[i].clamp(halb - e, e - halb) };
        }
    }

    /// a zoom nearer (1) or farther (-1), about a point of the map (px; None: its middle); not farther than the whole map about the view's
    /// height
    pub fn zoomen(&mut self, um: i32, bei: Option<(i32, i32)>) {
        let mut neu = (self.stufe as i32 + um).clamp(0, STUFEN as i32 - 1) as usize;
        if um < 0 && self.flaeche[3] > 0 && 2.0 * (HALB + RAND) / mpp(neu) < 0.9 * self.flaeche[3] as f64 {
            neu = self.stufe;
        }
        if let Some((x, y)) = bei {
            let f = self.flaeche;
            let (dx, dy) = ((x - f[0] - f[2] / 2) as f64, (y - f[1] - f[3] / 2) as f64);
            let (a, b) = (mpp(self.stufe), mpp(neu));
            self.mitte = [self.mitte[0] + dx * (a - b), self.mitte[1] + dy * (a - b)];
        }
        self.stufe = neu;
        self.begrenzen();
    }

    /// a point of the window (px) on the ground
    pub fn welt(&self, x: i32, y: i32) -> [f64; 2] {
        let f = self.flaeche;
        let m = mpp(self.stufe);
        [self.mitte[0] + (x - f[0] - f[2] / 2) as f64 * m, self.mitte[1] + (y - f[1] - f[3] / 2) as f64 * m]
    }

    /// a point of the ground in the window (px, fractions)
    pub fn punkt(&self, o: [f64; 2]) -> [f64; 2] {
        let f = self.flaeche;
        let m = mpp(self.stufe);
        [(f[0] + f[2] / 2) as f64 + (o[0] - self.mitte[0]) / m, (f[1] + f[3] / 2) as f64 + (o[1] - self.mitte[1]) / m]
    }

    /// a marker of the chosen kind at a place (on the find that lies there), or the autopilot's way
    pub fn setzen(&mut self, ort: [f64; 2]) {
        if let Some(b) = (self.art as usize).checked_sub(MARKEN.len()).and_then(|k| BAHNEN.get(k)) {
            self.bahn = Some((ort, b.1));
            return;
        }
        let weit = RASTET * mpp(self.stufe);
        let d = |o: &[f64; 2]| (o[0] - ort[0]) * (o[0] - ort[0]) + (o[1] - ort[1]) * (o[1] - ort[1]);
        let ort = self.funde.iter().map(|f| f.1).filter(|o| d(o) < weit * weit).min_by(|a, b| d(a).total_cmp(&d(b))).unwrap_or(ort);
        let nr = self.marken.iter().filter(|m| m.art == self.art).map(|m| m.nr).max().unwrap_or(0) + 1;
        self.marken.push(Marke { art: self.art, ort, nr });
    }

    /// the marker nearest to a point of the window, within `weit` px, away -> whether there was one
    pub fn entfernen(&mut self, x: i32, y: i32, weit: f64) -> bool {
        let nah = self.marken.iter().enumerate().map(|(i, m)| {
            let p = self.punkt(m.ort);
            (i, (p[0] - x as f64) * (p[0] - x as f64) + (p[1] - y as f64) * (p[1] - y as f64))
        }).filter(|x| x.1 < weit * weit).min_by(|a, b| a.1.total_cmp(&b.1));
        match nah {
            Some((i, _)) => {
                self.marken.remove(i);
                true
            }
            None => false,
        }
    }

    /// the pointer and the pad on the map, once a frame (before it is drawn: the rectangles are the last frame's)
    pub fn eingabe(&mut self, inp: &UiInput, pad: (f64, f64), pad_zoom: i8, pad_setzen: bool, pad_art: bool, dt: f64, e: f64) {
        let f = self.flaeche;
        let drin = |x: i32, y: i32| x >= f[0] && y >= f[1] && x < f[0] + f[2] && y < f[1] + f[3];
        let l = self.leiste;
        let auf_leiste = inp.x >= l[0] && inp.y >= l[1] && inp.x < l[0] + l[2] && inp.y < l[1] + l[3];
        let (links, rechts) = (1 << BTN_LEFT, 1 << BTN_RIGHT);
        if inp.wheel_y != 0 && drin(inp.x, inp.y) {
            self.zoomen(inp.wheel_y.signum(), Some((inp.x, inp.y)));
        }
        if inp.pressed & links != 0 && drin(inp.x, inp.y) && !auf_leiste {
            self.zug = Some(Zug { von: (inp.x, inp.y), mitte: self.mitte, bewegt: false });
        }
        if let Some(mut z) = self.zug {
            let (dx, dy) = (inp.x - z.von.0, inp.y - z.von.1);
            if dx * dx + dy * dy > (4.0 * e * 4.0 * e) as i32 {
                z.bewegt = true;
            }
            self.zug = Some(z);
            if z.bewegt {
                let m = mpp(self.stufe);
                self.mitte = [z.mitte[0] - dx as f64 * m, z.mitte[1] - dy as f64 * m];
                self.begrenzen();
            }
            if inp.released & links != 0 || inp.btn & links == 0 {
                self.zug = None;
                if !z.bewegt {
                    let o = self.welt(z.von.0, z.von.1);
                    self.setzen(o);
                }
            }
        }
        if inp.pressed & rechts != 0 && drin(inp.x, inp.y) {
            self.entfernen(inp.x, inp.y, 16.0 * e);
        }
        // the pad: the right stick moves it (the left one still drives), up and down zoom, A sets a marker in the middle, X the next kind
        if pad != (0.0, 0.0) {
            let m = mpp(self.stufe) * 700.0 * e * dt;
            self.mitte = [self.mitte[0] + pad.0 * m, self.mitte[1] + pad.1 * m];
            self.begrenzen();
        }
        if pad_zoom != 0 {
            self.zoomen(i32::from(pad_zoom), None);
        }
        if pad_setzen {
            self.setzen(self.mitte);
        }
        if pad_art {
            self.art = (self.art + 1) % self.arten() as u8;
        }
    }

    /// the squares of the view that are not there yet, made on all cores (at most as many as there are cores a frame), the oldest beyond
    /// BEHALTEN dropped
    fn nachmalen(&mut self, stufe: usize, g: &Arc<Gelaende>, grund: &Arc<Grund>, fehlen: Vec<(i32, i32)>) {
        let m = mpp(stufe);
        let n = fehlen.len().min((plat::cpu_count() as usize).clamp(2, 16));
        let fertig = rt::sync::SpinLock::new(Vec::with_capacity(n));
        let (gg, gr) = (&**g, &**grund);
        let teile = &fehlen[..n];
        let _ = plat::parallel_for(n, &|j, _| {
            let (i, k) = teile[j];
            let o = -HALB - RAND;
            let px = malen(gg, gr, m, o + (i as usize * KANTE) as f64 * m, o + (k as usize * KANTE) as f64 * m, KANTE, KANTE);
            fertig.lock().push((i, k, px));
        });
        for (i, k, px) in core::mem::take(&mut *fertig.lock()) {
            self.ver = self.ver.wrapping_add(1);
            self.kacheln.push(Kachel { stufe, i, k, bild: bild(&px, KANTE, KANTE), ver: self.ver, benutzt: self.uhr });
        }
        if self.kacheln.len() > BEHALTEN {
            self.kacheln.sort_unstable_by_key(|k| core::cmp::Reverse(k.benutzt));
            self.kacheln.truncate(BEHALTEN);
        }
    }

    /// the whole map coarse, at once, on all cores
    fn grob_malen(&mut self, g: &Arc<Gelaende>, grund: &Arc<Grund>) {
        if self.grob.is_some() {
            return;
        }
        let (gm, o) = (2.0 * (HALB + RAND) / GROB as f64, -HALB - RAND);
        let fertig = rt::sync::SpinLock::new(Vec::new());
        let (gg, gr) = (&**g, &**grund);
        let _ = plat::parallel_for(8, &|j, _| {
            let px = malen(gg, gr, gm, o, o + (j * GROB / 8) as f64 * gm, GROB, GROB / 8);
            fertig.lock().push((j, px));
        });
        let mut stuecke = core::mem::take(&mut *fertig.lock());
        stuecke.sort_unstable_by_key(|x| x.0);
        let alle: Vec<u8> = stuecke.into_iter().flat_map(|x| x.1).collect();
        self.ver = self.ver.wrapping_add(1);
        self.grob = Some((bild(&alle, GROB, GROB), self.ver, gm));
    }

    /// what the corner's thread has made; the next one, if something is wanted
    fn nebenher(&mut self, g: &Arc<Gelaende>, grund: &Arc<Grund>, was: Option<Option<(usize, i32, i32)>>) {
        if let Some(u) = &self.unterwegs {
            let Some(px) = u.fach.lock().take() else { return };
            // (not of another ground)
            if Arc::ptr_eq(&u.grund, grund) {
                self.ver = self.ver.wrapping_add(1);
                match u.was {
                    None => self.grob = Some((bild(&px, GROB, GROB), self.ver, 2.0 * (HALB + RAND) / GROB as f64)),
                    Some((stufe, i, k)) => self.kacheln.push(Kachel { stufe, i, k, bild: bild(&px, KANTE, KANTE), ver: self.ver, benutzt: self.uhr }),
                }
            }
            self.unterwegs = None;
            return;
        }
        let Some(was) = was else { return };
        let fach: Fach = Arc::new(rt::sync::SpinLock::new(None));
        let (g, gr, f) = (g.clone(), grund.clone(), fach.clone());
        let arbeit = move || {
            let o = -HALB - RAND;
            let px = match was {
                None => malen(&g, &gr, 2.0 * (HALB + RAND) / GROB as f64, o, o, GROB, GROB),
                Some((stufe, i, k)) => malen(&g, &gr, mpp(stufe), o + (i as usize * KANTE) as f64 * mpp(stufe), o + (k as usize * KANTE) as f64 * mpp(stufe), KANTE, KANTE),
            };
            *f.lock() = Some(px);
        };
        self.unterwegs = Some(Unterwegs { was, grund: grund.clone(), fach });
        if plat::thread_spawn(2 << 20, Box::new(arbeit.clone())).is_none() {
            arbeit();
        }
    }

    /// the ground in a field of the window (px), its middle at `mitte`, about `soll` metres a pixel -> how many it is.  What is missing is
    /// made beside the game, the coarse whole stands in for it; `warten`: at once (a script's run)
    pub fn ecke(&mut self, ui: &mut Ui, f: [i32; 4], mitte: [f64; 2], soll: f64, g: &Arc<Gelaende>, warten: bool) -> f64 {
        self.uhr += 1;
        let grund = self.grund(g);
        let stufe = (0..STUFEN).min_by(|a, b| (mpp(*a) / soll - 1.0).abs().total_cmp(&(mpp(*b) / soll - 1.0).abs())).unwrap_or(0);
        // (from far away the coarse picture is enough, at any scale)
        let fern = soll > 1.2 * mpp(0);
        let (m, o, kante) = (if fern { soll } else { mpp(stufe) }, -HALB - RAND, KANTE as i32);
        let ox = f[0] + f[2] / 2 - ((mitte[0] - o) / m + 0.5) as i32;
        let oy = f[1] + f[3] / 2 - ((mitte[1] - o) / m + 0.5) as i32;
        let n = ((2.0 * (HALB + RAND) / m) as usize).div_ceil(KANTE) as i32;
        let (i0, k0) = (((f[0] - ox).div_euclid(kante)).max(0), ((f[1] - oy).div_euclid(kante)).max(0));
        let (i1, k1) = (((f[0] + f[2] - 1 - ox).div_euclid(kante)).min(n - 1), ((f[1] + f[3] - 1 - oy).div_euclid(kante)).min(n - 1));
        let mut fehlen: Vec<(i32, i32)> = (k0..=k1).flat_map(|k| (i0..=i1).map(move |i| (i, k))).filter(|&(i, k)| !fern && !self.kacheln.iter().any(|q| q.stufe == stufe && q.i == i && q.k == k)).collect();
        if warten {
            self.grob_malen(g, &grund);
            if !fehlen.is_empty() {
                self.nachmalen(stufe, g, &grund, fehlen);
            }
        } else {
            // (the nearest first)
            fehlen.sort_unstable_by_key(|&(i, k)| {
                let (x, y) = (ox + i * kante + kante / 2 - f[0] - f[2] / 2, oy + k * kante + kante / 2 - f[1] - f[3] / 2);
                x * x + y * y
            });
            let was = if self.grob.is_none() { Some(None) } else { fehlen.first().map(|&(i, k)| Some((stufe, i, k))) };
            self.nebenher(g, &grund, was);
            if self.kacheln.len() > BEHALTEN {
                self.kacheln.sort_unstable_by_key(|k| core::cmp::Reverse(k.benutzt));
                self.kacheln.truncate(BEHALTEN);
            }
        }
        ui.draw_clip(f[0], f[1], f[2], f[3]);
        ui.draw_color(0xFFDD_DDD6);
        ui.draw_rect(f[0], f[1], f[2], f[3]);
        if let Some((b, ver, gm)) = &self.grob {
            let k = gm / m;
            ui.draw_image(b, *ver, ox, oy, (b.w as f64 * k) as i32, (b.h as f64 * k) as i32);
        }
        let uhr = self.uhr;
        for q in self.kacheln.iter_mut().filter(|q| !fern && q.stufe == stufe && q.i >= i0 && q.i <= i1 && q.k >= k0 && q.k <= k1) {
            q.benutzt = uhr;
            ui.draw_image(&q.bild, q.ver, ox + q.i * kante, oy + q.k * kante, kante, kante);
        }
        ui.draw_unclip();
        m
    }

    /// the map over the middle of the window: its squares, the place names, the markers, one's own side, the player, the compass, the scale, the
    /// bar with the kinds of marker -> the map is to close (its button)
    #[allow(clippy::too_many_arguments)]
    pub fn zeichnen(&mut self, ui: &mut Ui, lager: &mut Lager, pad: bool, w: i32, h: i32, s: &Spiel, g: &Arc<Gelaende>, scripted: bool) -> bool {
        self.uhr += 1;
        let grund = self.grund(g);
        let masz = Masz::neu(w, h, ui.dp(100) as f64 / 100.0);
        let e = masz.s.max(ui.dp(100) as f64 / 100.0);
        // ---- the panel: about 60 % of the window (each side 77.5 %), what lies behind it darker
        ui.draw_color(0x8C0B_0D08);
        ui.draw_rect(0, 0, w, h);
        let (pw, ph) = (0.775 * masz.w, 0.775 * masz.h);
        let (px, py) = (0.5 * (masz.w - pw), 0.5 * (masz.h - ph));
        const FUSS: f64 = 58.0;
        let ich = einheiten(s).into_iter().find(|u| u.meiner);
        {
            let mut hud = Hud { ui: &mut *ui, m: masz, lager: &mut *lager, pad };
            hud.platte(px, py, pw, ph, OL | UR, 0.95);
            let (x0, y0) = (hud.px(px + 7.0), hud.px(py + 7.0));
            self.flaeche = [x0, y0, hud.px(px + pw - 7.0) - x0, hud.px(py + ph - FUSS) - y0];
            let name = format!("{}  ·  {}", t("Karte"), t("Truppenübungsplatz Munster"));
            let f = self.flaeche;
            hud.sage(f, &name);
        }
        if core::mem::take(&mut self.ganz) {
            self.mitte = [0.0; 2];
            self.stufe = (0..STUFEN).rev().find(|&k| 2.0 * HALB / mpp(k) < f64::from(self.flaeche[3])).unwrap_or(0);
        }
        self.begrenzen();
        let f = self.flaeche;
        // ---- the squares of this zoom; where one is not there yet, the coarse whole
        let m = mpp(self.stufe);
        let o = -HALB - RAND;
        let links = self.mitte[0] - (f[2] / 2) as f64 * m;
        let oben = self.mitte[1] - (f[3] / 2) as f64 * m;
        // (whole pixels of this zoom: every square lands on whole pixels, drawn one to one)
        let ox = f[0] - (((links - o) / m) + 0.5) as i64 as i32;
        let oy = f[1] - (((oben - o) / m) + 0.5) as i64 as i32;
        let n = ((2.0 * (HALB + RAND) / m) as usize).div_ceil(KANTE) as i32;
        let (i0, k0) = (((f[0] - ox) / KANTE as i32).max(0), ((f[1] - oy) / KANTE as i32).max(0));
        let (i1, k1) = (((f[0] + f[2] - ox) / KANTE as i32).min(n - 1), ((f[1] + f[3] - oy) / KANTE as i32).min(n - 1));
        self.grob_malen(g, &grund);
        let mut fehlen = Vec::new();
        for k in k0..=k1 {
            for i in i0..=i1 {
                if !self.kacheln.iter().any(|q| q.stufe == self.stufe && q.i == i && q.k == k) {
                    fehlen.push((i, k));
                }
            }
        }
        if !fehlen.is_empty() {
            // (the middle first)
            let (cx, cy) = (f[0] + f[2] / 2, f[1] + f[3] / 2);
            fehlen.sort_unstable_by_key(|&(i, k)| {
                let (x, y) = (ox + i * KANTE as i32 + KANTE as i32 / 2 - cx, oy + k * KANTE as i32 + KANTE as i32 / 2 - cy);
                x * x + y * y
            });
            self.nachmalen(self.stufe, g, &grund, fehlen);
        }
        ui.draw_clip(f[0], f[1], f[2], f[3]);
        ui.draw_color(0xFFDD_DDD6);
        ui.draw_rect(f[0], f[1], f[2], f[3]);
        if let Some((b, ver, gm)) = &self.grob {
            let k = gm / m;
            let (x, y) = (ox as f64 + 0.0, oy as f64);
            ui.draw_image(b, *ver, x as i32, y as i32, (b.w as f64 * k) as i32, (b.h as f64 * k) as i32);
        }
        let uhr = self.uhr;
        for q in self.kacheln.iter_mut().filter(|q| q.stufe == self.stufe && q.i >= i0 && q.i <= i1 && q.k >= k0 && q.k <= k1) {
            q.benutzt = uhr;
            ui.draw_image(&q.bild, q.ver, ox + q.i * KANTE as i32, oy + q.k * KANTE as i32, KANTE as i32, KANTE as i32);
        }
        // ---- the names of the places
        let namen: [(&str, f64, f64); 13] = [
            ("Kaserne", 0.0, 1004.0),
            ("Werkstatt", 7.0, 929.0),
            ("Containerplatz", 160.0, 953.0),
            ("Heliport", 545.0, 905.0),
            ("Flugplatz", -985.0, 700.0),
            ("Schießbahn 7", BAHN_X, -200.0),
            ("Schießbahn der Infanterie", 0.5 * (game2_core::schiessbahn::PLATZ[0] + game2_core::schiessbahn::PLATZ[2]), 900.0),
            ("Panzergelände", 440.0, 300.0),
            ("Furt", FURT[0], FURT[1] + 30.0),
            ("Panzergraben", 0.5 * (GRABEN[0] + GRABEN[1]), GRABEN[2] + 26.0),
            ("Übungsdorf", 720.0, -680.0),
            ("Höhenzug", -300.0, -880.0),
            ("Räumbahn", game2_core::raeumbahn::X, game2_core::raeumbahn::ZIEL - 14.0),
        ];
        for (name, x, z) in namen {
            let p = self.punkt([x, z]);
            hell_schrift(ui, p[0], p[1], &t(name), (13.0 * e) as i32, true, 0xFF26_2A22, 1);
        }
        self.am_fluss(ui, e);
        // ---- what the Pegasus found
        self.fliegt = crate::pegasus_hud::drin(s).is_some();
        self.art = self.art.min(self.arten() as u8 - 1);
        self.funde = crate::pegasus_hud::karte(ui, self, s, e);
        // ---- one's own side (wrecks under the others), the markers over them, the player over everything
        self.gezeichnet.clear();
        let mut alle = einheiten(s);
        alle.sort_by_key(|u| !u.wrack);
        let (selbst, andere): (Vec<Einheit>, Vec<Einheit>) = alle.into_iter().partition(|u| u.meiner);
        for (schicht, liste) in [andere, selbst].iter().enumerate() {
            if schicht == 1 {
                crate::raeum_hud::karte(ui, &|o| self.punkt(o), s, e);
                crate::abwurf_hud::karte(ui, &|o| self.punkt(o), f, s, e);
                for mk in &self.marken {
                    let p = self.punkt(mk.ort);
                    marke(ui, p, mk.art, e);
                    hell_schrift(ui, p[0] + 13.0 * e, p[1] + 4.0 * e, &format!("{} {}", t(MARKEN[mk.art as usize].0), mk.nr), (12.0 * e) as i32, false, 0xFF20_2420, 0);
                }
            }
            for u in liste {
                let p = self.punkt(u.ort);
                if p[0] < (f[0] - 40) as f64 || p[1] < (f[1] - 40) as f64 || p[0] > (f[0] + f[2] + 40) as f64 || p[1] > (f[1] + f[3] + 40) as f64 {
                    continue;
                }
                einheit(ui, p, u, e);
                if m <= 1.0 && !u.meiner {
                    if let Some(a) = u.art {
                        hell_schrift(ui, p[0], p[1] + 21.0 * e, a.name(), (11.0 * e) as i32, false, 0xFF20_2420, 1);
                    }
                }
                self.gezeichnet.push(Gezeichnet { seite: u.seite, meiner: u.meiner });
            }
        }
        // ---- the grid's letters and numbers at the edges
        for j in 0..10 {
            let c = (j as f64 + 0.5) * NETZ - HALB;
            let p = self.punkt([c, c]);
            let px_ = (12.0 * e) as i32;
            if p[0] > (f[0] + 10) as f64 && p[0] < (f[0] + f[2] - 10) as f64 {
                hell_schrift(ui, p[0], f[1] as f64 + 16.0 * e, &format!("{}", (b'A' + j as u8) as char), px_, true, 0xFF2F_4258, 1);
            }
            if p[1] > (f[1] + 24) as f64 && p[1] < (f[3] + f[1] - 10) as f64 {
                hell_schrift(ui, f[0] as f64 + 8.0 * e, p[1] + 5.0 * e, &format!("{}", j + 1), px_, true, 0xFF2F_4258, 0);
            }
        }
        massstab(ui, f, m, e);
        kompass(ui, f, ich.map_or(0.0, |u| u.kurs), e);
        ui.draw_unclip();
        // ---- the bar: the player's grid square, the kinds of marker, what the mouse does, closing
        let mut zu = false;
        let arten: Vec<(&str, u32)> = MARKEN.into_iter().chain(BAHNEN.into_iter().map(|b| (b.0, b.2))).take(self.arten()).collect();
        let bahn = self.art as usize >= MARKEN.len();
        let mut hud = Hud { ui: &mut *ui, m: masz, lager: &mut *lager, pad };
        let (oben, grund_l) = (py + ph - FUSS + 9.0, py + ph - 22.0);
        let mut x = px + 20.0;
        if let Some(u) = ich {
            let q = planquadrat(u.ort[0], u.ort[1]);
            let (gross, klein) = (Schrift::neu(26.0, HELL).fett(), Schrift::neu(15.0, LEISE));
            let r = hud.stumm(x, grund_l + 2.0, &q, gross);
            hud.sage(r, &fuell(&t("Planquadrat {}"), &[q.clone()]));
            x += hud.breit(&q, gross) + 9.0;
            let wort = t("Planquadrat");
            hud.stumm(x, grund_l + 1.0, &wort, klein);
            x += hud.breit(&wort, klein) + 26.0;
        }
        // (closing at the right end)
        let schliessen = [Griff::neu("M", "B", "schließen")];
        let sf = Schrift::neu(17.0, HELL).fett();
        let sb = hud.griffe_breit(&schliessen, sf) + 22.0;
        let sx = px + pw - 12.0 - sb;
        let feld = [hud.px(sx), hud.px(oben), hud.px(sb), hud.px(FUSS - 18.0)];
        let ev = crate::militaer::platz(hud.ui, ID_ZU, &t("M  Schließen"), feld, false);
        zu |= ev & EV_ACT != 0;
        if ev & (EV_HOVER | EV_HELD) != 0 {
            hud.rechteck(sx, oben, sb, FUSS - 18.0, 0x50FF_FFFF);
        }
        hud.griffe(sx + 11.0, grund_l, &schliessen, sf, None);
        let l0 = hud.px(x);
        const ZIFFER: [&str; 6] = ["1", "2", "3", "4", "5", "6"];
        for (k, (name, farbe)) in arten.iter().enumerate() {
            let an = k as u8 == self.art;
            let wort = t(name);
            let wf = Schrift { fett: an, ..Schrift::neu(17.0, if an { HELL } else { LEISE }) };
            let b = 26.0 + 38.0 + hud.breit(&wort, wf) + 24.0;
            let feld = [hud.px(x), hud.px(oben), hud.px(b), hud.px(FUSS - 18.0)];
            let ev = crate::militaer::platz(hud.ui, ID_ART + k as u32, &format!("{}  {wort}", k + 1), feld, false);
            if ev & EV_ACT != 0 {
                self.art = k as u8;
            }
            if an || ev & (EV_HOVER | EV_HELD) != 0 {
                hud.rechteck(x, oben, b, FUSS - 18.0, if an { 0x38FF_FFFF } else { 0x20FF_FFFF });
            }
            if an {
                hud.rechteck(x, oben, b, 3.0, GELB);
            }
            hud.tasten_von(x + 8.0, grund_l, ZIFFER[k.min(5)], 24.0, false);
            let p = [f64::from(hud.px(x + 53.0)), f64::from(hud.px(grund_l - 4.0))];
            if k < MARKEN.len() {
                marke(hud.ui, p, k as u8, masz.s);
            } else {
                kreis(hud.ui, p, 8.0 * masz.s, 2.4 * masz.s, *farbe);
            }
            hud.stumm(x + 72.0, grund_l, &wort, wf);
            x += b + 4.0;
        }
        self.leiste = [l0, hud.px(oben), hud.px(sx + sb) - l0, hud.px(FUSS - 18.0)];
        // (what the mouse does, as long as it finds room)
        let hilfe = if bahn {
            alloc::vec![Griff::neu("maus-l", "A", "Dort fliegt der Autopilot")]
        } else {
            alloc::vec![Griff::neu("maus-l", "A", "setzen"), Griff::neu("maus-r", "", "entfernen"), Griff::neu("maus", "RS", "ziehen: verschieben"), Griff::neu("maus-rad", "kreuz-v", "Zoom")]
        };
        for n in (1..=hilfe.len()).rev() {
            // (the least needed goes first: how one moves it)
            let l: Vec<Griff> = hilfe.iter().enumerate().filter(|(i, _)| n == hilfe.len() || *i != 2 && *i < n + 1).map(|x| x.1.clone()).collect();
            let hf = Schrift::neu(16.0, LEISE);
            let b = hud.griffe_breit(&l, hf);
            if x + 16.0 + b < sx - 20.0 {
                hud.griffe(sx - 20.0 - b, grund_l, &l, hf, None);
                break;
            }
        }
        // (a script's run only: what the map drew of the game, for tests/munster/karte.uis; not a text of the game, not translated)
        if scripted {
            let fremd = self.gezeichnet.iter().filter(|z| z.seite != meine_seite(s) && !z.meiner).count();
            let eigen = self.gezeichnet.len() - fremd;
            for z in [format!("Karte: fremde {fremd}"), format!("Karte: eigene {eigen}"), format!("Karte: Marken {}", self.marken.len()), format!("Karte: Zoom {}", self.stufe), format!("Karte: Funde {}", self.funde.len())] {
                ui.sem_rect(K_TEXT, 0, f, Some(&z), 0);
            }
        }
        zu
    }
}

/// how wide a text is
fn breite(ui: &mut Ui, s: &str, px: i32, fett: bool) -> i32 {
    ui.text.set_font(if fett { FONT_BOLD } else { FONT_REG }, px << 8);
    ui.text.width(s)
}

/// a text with a light halo, readable on the map; `ax` 0 left, 1 centred
#[allow(clippy::too_many_arguments)]
pub(crate) fn hell_schrift(ui: &mut Ui, x: f64, y: f64, s: &str, px: i32, fett: bool, farbe: u32, ax: u8) {
    let b = if ax == 1 { breite(ui, s, px, fett) / 2 } else { 0 };
    let (x, y) = (x as i32 - b, y as i32);
    let font = ((px as u32) << 16) | if fett { FONT_BOLD } else { FONT_REG };
    ui.draw_color(0xC8F4_F2EA);
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)] {
        ui.draw_text(x + dx, y + dy, s, font);
    }
    ui.draw_color(farbe);
    ui.draw_text(x, y, s, font);
}

fn fx(v: f64) -> i32 {
    (v * 256.0) as i32
}

pub(crate) fn linie(ui: &mut Ui, a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32) {
    ui.draw_color(farbe);
    ui.draw_line(fx(a[0]), fx(a[1]), fx(b[0]), fx(b[1]), fx(breit));
}

pub(crate) fn kreis(ui: &mut Ui, m: [f64; 2], r: f64, dick: f64, farbe: u32) {
    ui.draw_color(farbe);
    ui.draw_circle(fx(m[0]), fx(m[1]), fx(r), fx(dick));
}

/// a marker: a target's cross hairs, a rally point's flag, a danger's triangle, a waypoint's diamond
pub(crate) fn marke(ui: &mut Ui, p: [f64; 2], art: u8, e: f64) {
    let farbe = MARKEN[art as usize % MARKEN.len()].1;
    let dunkel = 0xE018_1A16u32;
    let r = 8.0 * e;
    match art {
        0 => {
            for (d, f) in [(3.6, dunkel), (1.8, farbe)] {
                kreis(ui, p, r, d * e, f);
                for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    linie(ui, [p[0] + x * 0.45 * r, p[1] + y * 0.45 * r], [p[0] + x * 1.5 * r, p[1] + y * 1.5 * r], d * e, f);
                }
            }
        }
        1 => {
            let fuss = [p[0], p[1] + 0.2 * r];
            let kopf = [p[0], p[1] - 1.9 * r];
            linie(ui, fuss, kopf, 3.4 * e, dunkel);
            linie(ui, fuss, kopf, 1.6 * e, 0xFFF0_F0E8);
            ui.draw_color(dunkel);
            ui.draw_rect(kopf[0] as i32, kopf[1] as i32 - 1, (1.5 * r) as i32 + 2, (0.95 * r) as i32 + 2);
            ui.draw_color(farbe);
            ui.draw_rect(kopf[0] as i32 + 1, kopf[1] as i32, (1.5 * r) as i32, (0.95 * r) as i32);
            kreis(ui, fuss, 2.2 * e, 0.0, dunkel);
        }
        2 => {
            let ecken = [[p[0], p[1] - 1.2 * r], [p[0] + 1.1 * r, p[1] + 0.8 * r], [p[0] - 1.1 * r, p[1] + 0.8 * r]];
            for (d, f) in [(4.2, dunkel), (2.2, farbe)] {
                for i in 0..3 {
                    linie(ui, ecken[i], ecken[(i + 1) % 3], d * e, f);
                }
            }
            linie(ui, [p[0], p[1] - 0.5 * r], [p[0], p[1] + 0.15 * r], 1.8 * e, dunkel);
            kreis(ui, [p[0], p[1] + 0.48 * r], 1.1 * e, 0.0, dunkel);
        }
        _ => {
            let ecken = [[p[0], p[1] - r], [p[0] + r, p[1]], [p[0], p[1] + r], [p[0] - r, p[1]]];
            for (d, f) in [(4.0, dunkel), (2.0, farbe)] {
                for i in 0..4 {
                    linie(ui, ecken[i], ecken[(i + 1) % 4], d * e, f);
                }
            }
            kreis(ui, p, 1.8 * e, 0.0, farbe);
        }
    }
}

/// the colours of a side's frame and filling: blue, red
pub(crate) fn farben(seite: u8) -> (u32, u32) {
    if seite == 0 { (0xFF1F_4E8C, 0xF0A9_C8EE) } else { (0xFF8E_2620, 0xF0F0_B4AC) }
}

/// a unit: its side's frame, the kind's sign in it; a wreck grey and crossed; the player's ringed in amber with where it heads; the player on
/// foot an arrow
fn einheit(ui: &mut Ui, p: [f64; 2], u: &Einheit, e: f64) {
    let amber = 0xFFFF_B347u32;
    let dunkel = 0xFF10_141Au32;
    let (sk, sv) = sincos(u.kurs);
    let Some(art) = u.art else {
        // the player on foot: an arrow along his heading
        let dreh = |a: f64, b: f64| [p[0] + a * sv * e + b * sk * e, p[1] - a * sk * e + b * sv * e];
        let (spitze, l, r, hinten) = (dreh(0.0, -13.0), dreh(-8.0, 8.0), dreh(8.0, 8.0), dreh(0.0, 4.0));
        for (d, f) in [(5.0, dunkel), (2.6, amber)] {
            linie(ui, spitze, l, d * e, f);
            linie(ui, l, hinten, d * e, f);
            linie(ui, hinten, r, d * e, f);
            linie(ui, r, spitze, d * e, f);
        }
        kreis(ui, p, 2.6 * e, 0.0, amber);
        return;
    };
    let (bw, bh) = (24.0 * e, 16.0 * e);
    let (x0, y0) = (p[0] - 0.5 * bw, p[1] - 0.5 * bh);
    let (rahmen, fuellung) = if u.wrack { (0xFF6A_6A66, 0xE0B8_B8B2) } else { farben(u.seite) };
    // (where it heads, as the signs do: a staff from its middle; the player's always, the others' while they move)
    if u.meiner || u.tempo > 1.0 {
        let spitze = [p[0] + sk * 22.0 * e, p[1] - sv * 22.0 * e];
        linie(ui, p, spitze, 3.4 * e, dunkel);
        linie(ui, p, spitze, 1.8 * e, if u.meiner { amber } else { rahmen });
    }
    if u.meiner {
        ui.draw_color(amber);
        ui.draw_frame((x0 - 4.0 * e) as i32, (y0 - 4.0 * e) as i32, (bw + 8.0 * e) as i32, (bh + 8.0 * e) as i32, (4.0 * e) as i32, (2.0 * e).max(1.0) as i32);
    }
    ui.draw_color(fuellung);
    ui.draw_rect(x0 as i32, y0 as i32, bw as i32, bh as i32);
    ui.draw_color(rahmen);
    ui.draw_frame(x0 as i32, y0 as i32, bw as i32, bh as i32, 0, (1.6 * e).max(1.0) as i32);
    zeichen_in(ui, p, bw, bh, art, e);
    if u.wrack {
        let (x1, y1) = (x0 + bw, y0 + bh);
        linie(ui, [x0 - 2.0, y0 - 2.0], [x1 + 2.0, y1 + 2.0], 2.0 * e, 0xFF50_504C);
        linie(ui, [x0 - 2.0, y1 + 2.0], [x1 + 2.0, y0 - 2.0], 2.0 * e, 0xFF50_504C);
    }
}

/// a kind's sign in a frame of this size about `p`
pub(crate) fn zeichen_in(ui: &mut Ui, p: [f64; 2], bw: f64, bh: f64, art: Art, e: f64) {
    let dunkel = 0xFF10_141Au32;
    let (x0, y0) = (p[0] - 0.5 * bw, p[1] - 0.5 * bh);
    let (x1, y1) = (x0 + bw, y0 + bh);
    // (a find's frame is smaller: what is in it too)
    let e = e * (bw / (24.0 * e)).min(1.0);
    let d = 1.3 * e;
    let ellipse = |ui: &mut Ui| {
        ui.draw_color(dunkel);
        ui.draw_frame((x0 + 4.5 * e) as i32, (y0 + 4.0 * e) as i32, (bw - 9.0 * e) as i32, (bh - 8.0 * e) as i32, (0.5 * (bh - 8.0 * e)) as i32, d.max(1.0) as i32);
    };
    let kreuz = |ui: &mut Ui| {
        linie(ui, [x0 + 1.5, y0 + 1.5], [x1 - 1.5, y1 - 1.5], d, dunkel);
        linie(ui, [x0 + 1.5, y1 - 1.5], [x1 - 1.5, y0 + 1.5], d, dunkel);
    };
    match zeichen(art) {
        Some(Zeichen::Kampfpanzer) => ellipse(ui),
        Some(Zeichen::Schuetzenpanzer) => {
            ellipse(ui);
            kreuz(ui);
        }
        Some(Zeichen::Radpanzer) => {
            kreuz(ui);
            for k in [-1.0, 1.0] {
                kreis(ui, [p[0] + k * 4.5 * e, y1 + 3.4 * e], 2.0 * e, d, dunkel);
            }
        }
        Some(Zeichen::Aufklaerung) => linie(ui, [x0 + 1.5, y1 - 1.5], [x1 - 1.5, y0 + 1.5], d, dunkel),
        Some(Zeichen::Flugabwehr) => {
            // (a dome over the bottom edge)
            let mut alt = [x0 + 3.0 * e, y1 - 1.0];
            for i in 1..=10 {
                let (s, c) = sincos(core::f64::consts::PI * i as f64 / 10.0);
                let neu = [p[0] - c * (0.5 * bw - 3.0 * e), y1 - 1.0 - s * (bh - 5.0 * e)];
                linie(ui, alt, neu, d, dunkel);
                alt = neu;
            }
        }
        Some(Zeichen::Panzerabwehr) => {
            // (a point up from the two lower corners)
            for k in [-1.0, 1.0] {
                linie(ui, [p[0] + k * (0.5 * bw - 1.5), y1 - 1.5], [p[0], y0 + 1.5], d, dunkel);
            }
        }
        Some(Zeichen::Artillerie) => kreis(ui, p, 2.8 * e, 0.0, dunkel),
        Some(Zeichen::Pionier) => {
            let y = p[1] - 2.0 * e;
            linie(ui, [x0 + 5.0 * e, y], [x1 - 5.0 * e, y], d, dunkel);
            for k in [-1.0, 0.0, 1.0] {
                linie(ui, [p[0] + k * (0.5 * bw - 5.0 * e), y], [p[0] + k * (0.5 * bw - 5.0 * e), y + 5.0 * e], d, dunkel);
            }
        }
        Some(Zeichen::Bergung) => {
            linie(ui, [x0 + 7.0 * e, p[1]], [x1 - 7.0 * e, p[1]], d, dunkel);
            for k in [-1.0, 1.0] {
                kreis(ui, [p[0] + k * (0.5 * bw - 5.0 * e), p[1]], 2.4 * e, d, dunkel);
            }
        }
        Some(Zeichen::Versorgung) => linie(ui, [x0 + 1.5, y1 - 4.0 * e], [x1 - 1.5, y1 - 4.0 * e], d, dunkel),
        Some(Zeichen::Sanitaet) => {
            // (white on green, as on the vehicles: never a red one)
            let r = 0.5 * bh - 1.2 * e;
            ui.draw_color(0xFF17_7A3C);
            ui.draw_rect((p[0] - r) as i32, (p[1] - r) as i32, (2.0 * r) as i32, (2.0 * r) as i32);
            linie(ui, [p[0] - 0.66 * r, p[1]], [p[0] + 0.66 * r, p[1]], 0.42 * r, 0xFFFF_FFFF);
            linie(ui, [p[0], p[1] - 0.66 * r], [p[0], p[1] + 0.66 * r], 0.42 * r, 0xFFFF_FFFF);
        }
        Some(Zeichen::Hubschrauber) => {
            let (a, b) = (7.0 * e, 4.0 * e);
            for k in [-1.0, 1.0] {
                linie(ui, p, [p[0] + k * a, p[1] - b], d, dunkel);
                linie(ui, p, [p[0] + k * a, p[1] + b], d, dunkel);
                linie(ui, [p[0] + k * a, p[1] - b], [p[0] + k * a, p[1] + b], d, dunkel);
            }
        }
        Some(Zeichen::Flugzeug) => {
            linie(ui, [p[0], p[1] - 5.5 * e], [p[0], p[1] + 5.5 * e], d, dunkel);
            linie(ui, [p[0] - 8.0 * e, p[1]], [p[0] + 8.0 * e, p[1]], d, dunkel);
            linie(ui, [p[0] - 3.5 * e, p[1] + 4.5 * e], [p[0] + 3.5 * e, p[1] + 4.5 * e], d, dunkel);
        }
        None => {}
    }
}

/// the scale at the bottom left: a round length about a tenth of the map's width
fn massstab(ui: &mut Ui, f: [i32; 4], m: f64, e: f64) {
    let ziel = 120.0 * e * m;
    let laenge = [25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0].into_iter().min_by(|a: &f64, b: &f64| (a - ziel).abs().total_cmp(&(b - ziel).abs())).unwrap_or(100.0);
    let l = laenge / m;
    let (x, y) = (f[0] as f64 + 14.0 * e, (f[1] + f[3]) as f64 - 16.0 * e);
    ui.draw_color(0xC8F4_F2EA);
    ui.draw_rect((x - 6.0 * e) as i32, (y - 22.0 * e) as i32, (l + 12.0 * e) as i32, (30.0 * e) as i32);
    linie(ui, [x, y], [x + l, y], 3.0 * e, 0xFF20_2420);
    for v in [0.0, 0.5, 1.0] {
        linie(ui, [x + v * l, y - 5.0 * e], [x + v * l, y + 1.0 * e], 1.4 * e, 0xFF20_2420);
    }
    let text = format!("{} m", laenge as i64);
    ui.draw_color(0xFF20_2420);
    ui.draw_text(x as i32, (y - 9.0 * e) as i32, &text, (((11.0 * e) as u32) << 16) | FONT_BOLD);
}

/// the compass at the top right: north up (the map does not turn), the player's heading in amber with its degrees
fn kompass(ui: &mut Ui, f: [i32; 4], kurs: f64, e: f64) {
    let r = 38.0 * e;
    let c = [(f[0] + f[2]) as f64 - r - 14.0 * e, f[1] as f64 + r + 14.0 * e];
    kreis(ui, c, r + 2.0 * e, 0.0, 0xD814_1813);
    kreis(ui, c, r, 1.4 * e, 0xC0C8_CCB4);
    for i in 0..12 {
        let (s, k) = sincos(i as f64 * core::f64::consts::TAU / 12.0);
        let innen = if i % 3 == 0 { 0.70 } else { 0.82 };
        linie(ui, [c[0] + s * r * innen, c[1] - k * r * innen], [c[0] + s * r * 0.95, c[1] - k * r * 0.95], 1.3 * e, 0xC0E8_E8E0);
    }
    let de = ui::i18n::language_code() == "de";
    for (i, n) in ["N", if de { "O" } else { "E" }, "S", "W"].into_iter().enumerate() {
        let (s, k) = sincos(i as f64 * core::f64::consts::FRAC_PI_2);
        let px = (12.0 * e) as i32;
        let w = breite(ui, n, px, true);
        ui.draw_color(if i == 0 { 0xFFFF_6A4A } else { 0xFFF0_F0E8 });
        ui.draw_text((c[0] + s * r * 0.52) as i32 - w / 2, (c[1] - k * r * 0.52 + 4.5 * e) as i32, n, ((px as u32) << 16) | FONT_BOLD);
    }
    // the player's heading
    let (s, k) = sincos(kurs);
    let spitze = [c[0] + s * r * 0.9, c[1] - k * r * 0.9];
    linie(ui, [c[0] - s * r * 0.25, c[1] + k * r * 0.25], spitze, 4.0 * e, 0xFF10_141A);
    linie(ui, [c[0] - s * r * 0.25, c[1] + k * r * 0.25], spitze, 2.2 * e, 0xFFFF_B347);
    kreis(ui, c, 3.0 * e, 0.0, 0xFFFF_B347);
    let grad = (rest(kurs * 180.0 / core::f64::consts::PI, 360.0) + 0.5) as i64 % 360;
    let text = format!("{grad}°");
    let px = (12.0 * e) as i32;
    let w = breite(ui, &text, px, true);
    ui.draw_color(0xD814_1813);
    ui.draw_rrect((c[0] - 0.5 * w as f64 - 6.0 * e) as i32, (c[1] + r + 5.0 * e) as i32, w + (12.0 * e) as i32, (18.0 * e) as i32, (4.0 * e) as i32);
    ui.draw_color(0xFFFF_B347);
    ui.draw_text((c[0] - 0.5 * w as f64) as i32, (c[1] + r + 18.0 * e) as i32, &text, ((px as u32) << 16) | FONT_BOLD);
}

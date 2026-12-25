// bild_land/heide -- what grows on the heath, near by: heather in cushions of a hundred twigs, in bloom with bells along them or green and brown, wavy
// hair-grass with its fine panicles, broom.  Each has the colour the land's map has there (karte/heide.rs paints its islands), its own picture only says what
// is lighter, darker, greener in it: so the heath is one from the boot to the horizon.  Drawn here twig by twig (`bild`: 4 x 4 fields, what is no plant is a hole)

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use render3d::{Material, MaterialDesc, MaterialId, PlantKind, PlantLevel, Renderer, Sampling, TextureRef};

use super::baeume::blatt::{self, hell, lanzett, oval, Farbe, Leinwand};
use super::baeume::Bild;
use super::grund::{W_HEIDE, W_HEIDEGRAS, W_HEIDEGRUEN, W_MOOR};
use super::haeuser::form::{wuerfel, wurzel};
use super::netz_hin;
use crate::bild_weite::Netz;

/// up to here (m) every cushion stands; beyond it they thin out and grow broader.  (2026-12-25: 15 before, and from a vehicle's camera one saw them do it)
const VOLL: f32 = 32.0;

const K_BLUETE: u8 = 0;
const K_BLUETE2: u8 = 1;
const K_GRUEN: u8 = 2;
const K_GRUEN2: u8 = 3;
const K_OBEN: u8 = 4;
const K_OBEN2: u8 = 5;
const K_OBEN_GRUEN: u8 = 6;
const K_GRAS: u8 = 7;
const K_GRAS_WEIT: u8 = 8;
const K_GINSTER: u8 = 9;
const K_GINSTER_OBEN: u8 = 10;
/// the cushions from eight metres on: fuller, with larger tufts and less between light and dark, so that they stay calm where a bell is less than a pixel
const K_WEIT: u8 = 11;
const K_WEIT_GRUEN: u8 = 12;
const K_WEIT_OBEN: u8 = 13;
const K_WEIT_OBEN_GRUEN: u8 = 14;

/// a twig from a to b, a little bent: its scales; `glocken`: from where on (0 .. 1 along it) it has bells, their colours
fn zweig(l: &mut Leinwand, a: (f32, f32), w: f32, lang: f32, k: f32, glocken: Option<(f32, [Farbe; 3])>) {
    let bogen = l.w(-0.30, 0.30);
    let holz: Farbe = [0.30, 0.225, 0.160];
    let gruen: Farbe = [0.345, 0.405, 0.205];
    let mut p = a;
    let n = (lang / 3.0) as i32;
    for i in 0..n {
        let t = i as f32 / n as f32;
        let w = w + bogen * t;
        let e = (p.0 + cos(w) * 3.0, p.1 + sin(w) * 3.0);
        l.strich(p, e, [1.9 - 0.8 * t, 1.8 - 0.8 * t], hell(if t < 0.45 { holz } else { gruen }, k));
        let seite = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        match glocken {
            Some((ab, c)) if t > ab => {
                // (bells close beside each other, hanging a little, the lowest the oldest)
                let q = w + seite * l.w(0.5, 1.25);
                let c = c[(l.w(0.0, 2.99)) as usize];
                let g = 5.4 * (1.15 - 0.55 * t);
                l.blatt(e.0, e.1, q, g + l.w(0.0, 1.6), g * 0.86, hell(c, k * l.w(0.86, 1.14)), &oval);
            }
            _ if t > 0.16 => {
                let q = w + seite * l.w(0.30, 0.65);
                l.blatt(e.0, e.1, q, l.w(3.6, 6.2), 2.2, hell(gruen, k * l.w(0.80, 1.16)), &lanzett);
            }
            _ => {}
        }
        p = e;
    }
}

/// the picture
pub fn bild() -> Vec<u8> {
    let mut l = Leinwand::neu();
    let rosa: [Farbe; 3] = [[0.690, 0.430, 0.590], [0.610, 0.360, 0.520], [0.745, 0.510, 0.650]];
    let braun: [Farbe; 3] = [[0.520, 0.390, 0.285], [0.430, 0.330, 0.235], [0.400, 0.420, 0.235]];
    // ---- cushions from beside: twigs out of one foot, those behind darker
    for (feld, viele, glocken) in [(K_BLUETE, 21, Some((0.42, rosa))), (K_BLUETE2, 25, Some((0.55, rosa))), (K_GRUEN, 23, None), (K_GRUEN2, 22, Some((0.70, braun)))] {
        l.feld(feld);
        for lage in 0..3 {
            let k = [0.68, 0.85, 1.0][lage];
            for i in 0..viele {
                let t = (i as f32 + l.w(0.1, 0.9)) / viele as f32 * 2.0 - 1.0;
                let w = -1.5708 + t * l.w(0.45, 0.85);
                let lang = l.w(0.66, 1.0) * (236.0 - 62.0 * t.abs());
                let (x, k) = (128.0 + 62.0 * t + l.w(-7.0, 7.0), k * l.w(0.90, 1.08));
                zweig(&mut l, (x, 254.0), w, lang, k, glocken);
            }
        }
    }
    // ---- the same from above: the ends of its twigs, all ways, a tuft with a frayed rim
    for (feld, glocken) in [(K_OBEN, Some((0.05, rosa))), (K_OBEN2, Some((0.35, rosa))), (K_OBEN_GRUEN, None)] {
        l.feld(feld);
        for i in 0..250 {
            let (q, r) = (l.w(0.0, 6.2832), 96.0 * wurzel(l.w(0.0, 1.0)));
            let k = 0.46 + 0.56 * i as f32 / 250.0;
            let (w, lang, k) = (q + l.w(-0.9, 0.9), l.w(18.0, 34.0), k * l.w(0.92, 1.08));
            zweig(&mut l, (128.0 + r * cos(q), 128.0 + r * sin(q)), w, lang, k, glocken);
        }
    }
    // ---- the same for farther off
    for (feld, oben, blumig) in [(K_WEIT, false, true), (K_WEIT_GRUEN, false, false), (K_WEIT_OBEN, true, true), (K_WEIT_OBEN_GRUEN, true, false)] {
        l.feld(feld);
        let gruen: Farbe = [0.355, 0.400, 0.225];
        let unten: Farbe = if blumig { [0.420, 0.330, 0.330] } else { [0.340, 0.320, 0.205] };
        // (its body: closed, its rim in lobes; from beside half a round, standing on the lower edge)
        let rand = |q: f32| 1.0 + 0.10 * sin(4.0 * q + 1.3) + 0.08 * sin(9.0 * q + 0.4);
        for y in 0..256 {
            for x in 0..256 {
                let (dx, dy) = ((x - 128) as f32, if oben { (y - 128) as f32 } else { 0.62 * (y - 255) as f32 });
                if wurzel(dx * dx + dy * dy) < 86.0 * rand(landstrich::math::atan2(dy, dx)) {
                    l.punkt(x, y, hell(unten, if oben { 0.92 } else { 0.72 + 0.26 * (255 - y) as f32 / 190.0 }));
                }
            }
        }
        for i in 0..330 {
            let q = if oben { l.w(0.0, 6.2832) } else { l.w(-3.1416, 0.0) };
            let r = 104.0 * wurzel(l.w(0.0, 1.0)) * rand(q);
            let (x, y) = if oben { (128.0 + r * cos(q), 128.0 + r * sin(q)) } else { (128.0 + r * cos(q), 255.0 + 1.62 * r * sin(q)) };
            let w = if oben { q + l.w(-0.8, 0.8) } else { -1.5708 + 0.9 * cos(q) + l.w(-0.4, 0.4) };
            let k = (0.86 + 0.18 * i as f32 / 330.0) * l.w(0.95, 1.05);
            let c = if blumig && i % 7 != 0 { rosa[(l.w(0.0, 2.99)) as usize] } else if !blumig && i % 5 < 2 { braun[(l.w(0.0, 2.99)) as usize] } else { gruen };
            l.blatt(x, y, w, l.w(20.0, 32.0), 12.0, hell(c, k), &oval);
        }
    }
    // ---- wavy hair-grass: a tuft of threads, over it panicles like a red mist
    for (feld, viele) in [(K_GRAS, 60), (K_GRAS_WEIT, 110)] {
        l.feld(feld);
        let breit = if feld == K_GRAS { 30.0 } else { 106.0 };
        for lage in 0..2 {
            let k = [0.72, 1.0][lage];
            for i in 0..viele {
                let t = (i as f32 + l.w(0.0, 1.0)) / viele as f32 * 2.0 - 1.0;
                let (x, w) = (128.0 + breit * t, -1.5708 + if feld == K_GRAS { 0.75 * t } else { l.w(-0.45, 0.45) });
                let halm = i % 4 == 0;
                let lang = if halm { l.w(190.0, 240.0) } else { l.w(80.0, 150.0) };
                let bogen = l.w(-0.5, 0.5) + 0.5 * t;
                let mut p = (x, 254.0);
                let c: Farbe = if halm { [0.70, 0.60, 0.40] } else { [0.62, 0.60, 0.36] };
                for q in 0..12 {
                    let s = q as f32 / 12.0;
                    let w = w + bogen * s * s;
                    let e = (p.0 + cos(w) * lang / 12.0, p.1 + sin(w) * lang / 12.0);
                    l.strich(p, e, [2.0 - 0.9 * s, 1.9 - 0.9 * s], hell(c, k * l.w(0.9, 1.08)));
                    if halm && q > 7 {
                        for _ in 0..4 {
                            let (v, lb) = (w + l.w(-1.1, 1.1), l.w(7.0, 17.0));
                            let z = (e.0 + cos(v) * lb, e.1 + sin(v) * lb);
                            l.strich(e, z, [1.0, 0.9], hell([0.66, 0.50, 0.36], k));
                            l.blatt(z.0, z.1, v, 5.0, 2.8, hell([0.72, 0.54, 0.40], k * l.w(0.9, 1.1)), &oval);
                        }
                    }
                    p = e;
                }
            }
        }
    }
    // ---- broom: rods, green the whole year, a late flower here and there
    for feld in [K_GINSTER, K_GINSTER_OBEN] {
        l.feld(feld);
        for i in 0..if feld == K_GINSTER { 96 } else { 230 } {
            let k = 0.52 + 0.52 * i as f32 / if feld == K_GINSTER { 96.0 } else { 230.0 };
            let (mut p, w, lang) = if feld == K_GINSTER {
                let t = l.w(-1.0, 1.0);
                ((128.0 + 26.0 * t, 255.0), -1.5708 + 0.80 * t + l.w(-0.12, 0.12), l.w(150.0, 236.0))
            } else {
                let (q, r) = (l.w(0.0, 6.2832), 84.0 * wurzel(l.w(0.0, 1.0)));
                ((128.0 + r * cos(q), 128.0 + r * sin(q)), q + l.w(-0.8, 0.8), l.w(26.0, 48.0))
            };
            let bogen = l.w(-0.25, 0.25);
            for q in 0..10 {
                let s = q as f32 / 10.0;
                let w = w + bogen * s;
                let e = (p.0 + cos(w) * lang / 10.0, p.1 + sin(w) * lang / 10.0);
                l.strich(p, e, [3.0 - 1.6 * s, 2.8 - 1.6 * s], hell([0.255, 0.345, 0.150], k * l.w(0.9, 1.1)));
                if q > 2 && l.w(0.0, 1.0) < 0.75 {
                    l.blatt(e.0, e.1, w + l.w(-0.9, 0.9), l.w(7.0, 13.0), 3.2, hell([0.29, 0.39, 0.17], k * l.w(0.85, 1.15)), &lanzett);
                }
                if q > 5 && l.w(0.0, 1.0) < 0.035 {
                    l.blatt(e.0, e.1, w + l.w(-1.2, 1.2), 9.0, 7.0, [0.80, 0.68, 0.16], &oval);
                }
                p = e;
            }
        }
    }
    l.fertig()
}

struct Zeichner {
    m: Netz,
    z: u32,
}

impl Zeichner {
    fn w(&mut self, a: f32, b: f32) -> f32 {
        self.z += 1;
        a + (b - a) * wuerfel(self.z, 1213)
    }

    fn viereck(&mut self, p: [[f32; 3]; 4], n: [[f32; 3]; 2], feld: u8, u: [f32; 2]) {
        let k = self.m.0.len() as u32;
        let e = |x: f32, y: f32| [(feld % 4) as f32 * 0.25 + 0.25 * (0.01 + 0.98 * x), (feld / 4) as f32 * 0.25 + 0.25 * (0.01 + 0.98 * y)];
        self.m.0.extend(p);
        self.m.1.extend([n[0], n[0], n[1], n[1]]);
        self.m.2.extend([e(u[0], 1.0), e(u[1], 1.0), e(u[1], 0.0), e(u[0], 0.0)]);
        self.m.3.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    /// a card from its foot, `aus` from the middle along `w`, leaning outwards; so broad to each side, so long
    fn faecher(&mut self, w: f32, aus: f32, neigt: f32, halb: f32, lang: f32, feld: u8) {
        let (c, s) = (cos(w), sin(w));
        let (x, z) = (aus * c, aus * s);
        let (sn, cs) = (sin(neigt) * lang, cos(neigt) * lang);
        let (qx, qz) = (-s * halb, c * halb);
        let spiegel = if self.w(0.0, 1.0) < 0.5 { [0.0, 1.0] } else { [1.0, 0.0] };
        self.viereck([[x - qx, -0.03, z - qz], [x + qx, -0.03, z + qz], [x + 1.15 * qx + c * sn, cs, z + 1.15 * qz + s * sn], [x - 1.15 * qx + c * sn, cs, z - 1.15 * qz + s * sn]], [[0.45 * c, 0.80, 0.45 * s], [0.30 * c, 0.92, 0.30 * s]], feld, spiegel);
    }

    /// what one sees from above: a patch, leaning a little.  `lage`: its turn and which way it leans, the same in every level of a plant: from above one
    /// sees little else of it, and a patch that lies another way at the next level is another plant
    fn hut(&mut self, halb: f32, y: f32, neigt: f32, feld: u8, lage: u32) {
        let (w, r) = (6.2832 * wuerfel(lage, 1217), 6.2832 * wuerfel(lage, 1223));
        let (c, s) = (cos(w) * halb, sin(w) * halb);
        let (nx, nz) = (cos(r) * neigt, sin(r) * neigt);
        let p = |a: f32, b: f32| { let (x, z) = (a * c - b * s, a * s + b * c); [x, y - nx * x - nz * z, z] };
        self.viereck([p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], [[0.12 * nx, 1.0, 0.12 * nz]; 2], feld, [0.0, 1.0]);
    }
}

/// a cushion: twigs to all sides, those outside lean over, its top; far off broad cards through its middle (`weit`: what these show, their top)
fn polster(felder: [u8; 2], oben: u8, weit: [u8; 2], hoch: f32, halb: f32, grob: usize, salz: u32, lage: u32) -> Netz {
    let (felder, oben) = if grob == 0 { (felder, oben) } else { ([weit[0]; 2], weit[1]) };
    let mut z = Zeichner { m: Netz::default(), z: salz * 4001 };
    match grob {
        0 => {
            for k in 0..5 {
                let w = 1.2566 * k as f32 + z.w(-0.35, 0.35);
                let (n, l) = (z.w(0.42, 0.75), hoch * z.w(0.88, 1.08));
                z.faecher(w, 0.30 * halb, n, 0.62 * halb, l, felder[k % 2]);
            }
            for k in 0..3 {
                let w = 2.0944 * k as f32 + z.w(-0.4, 0.4);
                let (n, l) = (z.w(0.05, 0.25), hoch * z.w(0.96, 1.12));
                z.faecher(w, 0.05 * halb, n, 0.62 * halb, l, felder[(k + 1) % 2]);
            }
            z.hut(0.86 * halb, 0.70 * hoch, 0.28, oben, lage);
        }
        1 => {
            for k in 0..3 {
                let w = 2.0944 * k as f32 + z.w(-0.3, 0.3);
                let n = z.w(0.15, 0.45);
                z.faecher(w, 0.12 * halb, n, 0.92 * halb, 1.02 * hoch, felder[k % 2]);
            }
            z.hut(0.92 * halb, 0.71 * hoch, 0.28, oben, lage);
        }
        _ => {
            for k in 0..2 {
                let w = 1.5708 * k as f32 + 0.3;
                z.faecher(w, 0.0, 0.0, 1.0 * halb, hoch, felder[k % 2]);
            }
            z.hut(0.98 * halb, 0.72 * hoch, 0.28, oben, lage);
        }
    }
    z.m
}

/// a tuft of grass, a bush of broom: cards through each other (and its top)
fn busch(feld: [u8; 3], oben: Option<u8>, hoch: f32, halb: f32, grob: usize, salz: u32) -> Netz {
    let mut z = Zeichner { m: Netz::default(), z: salz * 4001 };
    let zahl = [4, 3, 2][grob];
    for k in 0..zahl {
        let w = 3.1416 * k as f32 / zahl as f32 + z.w(-0.25, 0.25);
        let l = hoch * z.w(0.90, 1.08);
        let n = if grob == 0 { z.w(-0.20, 0.20) } else { 0.0 };
        z.faecher(w, 0.0, n, halb, l, feld[grob]);
    }
    if let Some(o) = oben {
        z.hut([0.70, 0.90, 1.0][grob] * halb, [0.80, 0.80, 0.84][grob] * hoch, 0.25, o, salz / 10);
    }
    z.m
}

/// the mean colour (linear) of some fields of the picture
fn mittel(p: &[u8], felder: &[u8]) -> [f32; 3] {
    let (mut s, mut n) = ([0.0f32; 3], 0.0f32);
    for f in felder {
        let (x0, y0) = ((f % 4) as usize * 256, (f / 4) as usize * 256);
        for y in (0..256).step_by(3) {
            for x in (0..256).step_by(3) {
                let o = 4 * ((y0 + y) * blatt::N + x0 + x);
                if p[o + 3] > 127 {
                    let c = super::karte::pinsel::lin([p[o], p[o + 1], p[o + 2]].map(|v| v as f64 / 255.0));
                    for k in 0..3 {
                        s[k] += c[k];
                    }
                    n += 1.0;
                }
            }
        }
    }
    s.map(|s| s / n.max(1.0))
}

/// the heath's kinds; `platz`: those for the airfields' own ground, which has no map's kinds but the terrain's layers
pub fn arten(r: &mut Renderer) -> gpu::Result<Vec<PlantKind>> {
    let bc7 = r.compressed_textures();
    let texel = bild();
    let atlas = Bild::neu(blatt::N, true, bc7, blatt::stufen(blatt::N, 4, texel.clone()), 2);
    let t = TextureRef { texture: atlas.mit(|l| r.add_texture_levels(l))?, sampling: Sampling::LINEAR };
    // (as a whole each has the map's colour: what it is lighter for is that its twigs shade each other; measured: game2 --felder farben --art heide)
    let stoff = |r: &mut Renderer, felder: &[u8], licht: [f32; 3]| -> gpu::Result<MaterialId> {
        let ist = mittel(&texel, felder);
        let mut m = Material::textured(t);
        m.base_color = [licht[0] / ist[0], licht[1] / ist[1], licht[2] / ist[2], 1.0];
        (m.roughness, m.alpha_cutoff) = (0.95, Some(0.5));
        let mut d = MaterialDesc::new(m);
        d.double_sided = true;
        r.add_material_desc(&d)
    };
    let auf = |v: &[u8]| v.iter().fold(0u32, |s, k| s | 1 << k);
    let mut out = Vec::new();
    // ---- heather: in bloom; green, faded, old
    for (k, (felder, oben, weit, on, hoch, licht)) in [([K_BLUETE, K_BLUETE2], [K_OBEN, K_OBEN2], [K_WEIT, K_WEIT_OBEN], &[W_HEIDE][..], 0.44f32, [[1.75, 2.02, 1.95], [1.55, 1.75, 1.70]]), ([K_GRUEN, K_GRUEN2], [K_OBEN_GRUEN, K_OBEN_GRUEN], [K_WEIT_GRUEN, K_WEIT_OBEN_GRUEN], &[W_HEIDEGRUEN, W_MOOR][..], 0.38, [[2.00, 2.15, 2.30], [1.86, 1.86, 2.00]])].into_iter().enumerate() {
        let s = [stoff(r, &[felder[0], felder[1], oben[0], oben[1]], licht[0])?, stoff(r, &weit, licht[1])?];
        let mut stufen = Vec::new();
        for (g, bis) in [8.0f32, 28.0, 0.0].into_iter().enumerate() {
            let m = polster(felder, oben[0], weit, hoch, 0.34, g, 11 + 3 * k as u32 + g as u32, 1 + k as u32);
            stufen.push(PlantLevel::new(&[(netz_hin(r, &m)?, s[g.min(1)])], bis));
        }
        let mut a = PlantKind::new(stufen, hoch);
        (a.spacing, a.density, a.full, a.reach, a.grow, a.broad) = (0.40, 0.98, VOLL, 290.0, 1.0, 0.34);
        (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.5);
        (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.66, 1.20], 0.035, 0.55, 0.45, 0.35);
        (a.toned, a.tints, a.through, a.ground) = (1.0, [[0.88, 0.90, 0.92], [1.12, 1.10, 1.08]], 0.55, 0.9);
        (a.falls, a.lies, a.seed) = (0.0, 0.88, 471 + 10 * k as u32);
        a.on = auf(on);
        out.push(a);
    }
    // ---- hair-grass: in swathes, and a tuft here and there in the heather
    let s = stoff(r, &[K_GRAS, K_GRAS_WEIT], [1.10, 1.12, 1.15])?;
    let mut stufen = Vec::new();
    for (g, bis) in [9.0f32, 30.0, 0.0].into_iter().enumerate() {
        stufen.push(PlantLevel::new(&[(netz_hin(r, &busch([K_GRAS, K_GRAS_WEIT, K_GRAS_WEIT], None, 0.62, [0.30, 0.30, 0.34][g], g, 31 + g as u32))?, s)], bis));
    }
    let mut a = PlantKind::new(stufen, 0.62);
    (a.spacing, a.density, a.full, a.reach, a.grow, a.broad) = (0.38, 0.95, VOLL, 260.0, 1.0, 0.30);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.5);
    (a.size, a.sway, a.foot, a.soft) = ([0.55, 1.12], 0.26, 0.45, 0.72);
    (a.toned, a.tints, a.through, a.ground, a.falls, a.seed) = (0.6, [[0.38, 0.35, 0.175], [0.50, 0.44, 0.225]], 0.45, 0.92, 0.8, 491);
    a.on = auf(&[W_HEIDEGRAS]);
    out.push(a.clone());
    (a.spacing, a.density, a.full, a.reach, a.seed) = (1.10, 0.42, 34.0, 150.0, 492);
    (a.toned, a.tints) = (0.55, [[0.36, 0.36, 0.20], [0.52, 0.47, 0.27]]);
    (a.patch, a.patches) = (22.0, 0.75);
    a.on = auf(&[W_HEIDE, W_HEIDEGRUEN]);
    out.push(a);
    // ---- broom, taller than the heather, in groups
    let s = stoff(r, &[K_GINSTER, K_GINSTER_OBEN], [0.085, 0.125, 0.038])?;
    let mut stufen = Vec::new();
    for (g, bis) in [22.0f32, 75.0, 0.0].into_iter().enumerate() {
        stufen.push(PlantLevel::new(&[(netz_hin(r, &busch([K_GINSTER; 3], Some(K_GINSTER_OBEN), 1.35, 0.80, g, 41 + g as u32))?, s)], bis));
    }
    let mut a = PlantKind::new(stufen, 1.35);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (2.9, 0.46, 130.0, 520.0, 1.6);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.5);
    (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.45, 1.25], 0.06, 0.50, 0.40, 0.8);
    (a.tints, a.through, a.ground, a.shadow, a.falls, a.lies, a.seed) = ([[0.85, 0.90, 0.85], [1.20, 1.15, 1.05]], 0.30, 0.55, Some(2), 0.55, 0.8, 501);
    (a.patch, a.patches) = (64.0, 0.28);
    a.on = auf(&[W_HEIDE, W_HEIDEGRUEN, W_HEIDEGRAS]);
    out.push(a);
    Ok(out)
}

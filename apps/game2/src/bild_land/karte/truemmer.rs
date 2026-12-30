// bild_land/karte/truemmer -- what the war left on the land's map: rubble, the dust about it, craters with the earth they threw out, roofs that are gone
//
//   schutt    over the ground, the streets and squares, under the roofs; nothing grows there any more
//   dach      a building by what stands of it (Klasse), as one sees it from above
//   kahl      no tree's crown is painted there
//
// From the game's own layer, a value a metre, so it needs no tiles about the eye: a city is as grey from nine kilometres as from one.

use alloc::vec;
use alloc::vec::Vec;

use game2_core::zerstoerung::auflage::{Auflage, Schuttart, SEITE};
use game2_core::zerstoerung::{Belag, Klasse, Krater, Schaden};
use landstrich::noise::{floor_i, grad, smooth, sqrt_fast};

use super::malen::{S_ERDE, S_FELS, S_KIES};
use super::pinsel::{lin, mal, misch, Blatt, Farbe, Was, N};
use crate::bild_land::erde::WURF;
use crate::bild_land::grund::{W_ACKER, W_BRUCH, W_NADELN};
use crate::bild_land::Welt;

/// so far from rubble its dust lies (m)
const STAUB: f32 = 6.0;
/// the same on the maps that are seen from far above
const STAUB_FERN: f32 = 13.0;

/// rubble as a whole by what it is of (sRGB): what ../haeuser/schutt.rs has in the mean, a little darker for the shadows between its pieces
pub fn farbe(a: Schuttart) -> [f64; 3] {
    match a {
        Schuttart::Ziegel => [0.525, 0.468, 0.415],
        Schuttart::Stein => [0.530, 0.505, 0.467],
        Schuttart::Beton => [0.455, 0.447, 0.430],
        Schuttart::Holz => [0.450, 0.403, 0.345],
        Schuttart::Blech => [0.500, 0.490, 0.480],
        Schuttart::Erde => [0.430, 0.370, 0.292],
    }
}

pub const PUTZSTAUB: [f64; 3] = [0.600, 0.565, 0.505];
pub const STRASSENSTAUB: [f64; 3] = [0.500, 0.470, 0.425];
/// a crater's floor, what it threw out
pub const KRATERGRUND: [f64; 3] = [0.395, 0.350, 0.290];
pub const AUSWURF: [f64; 3] = [0.455, 0.405, 0.335];

const LEER: Was = Was { stoff: S_KIES, kraut: W_ACKER, dicht: 0, reihe: 0 };

/// does no crown stand there any more
pub fn kahl(a: &Auflage, x: f32, z: f32) -> bool {
    if a.leer() {
        return false;
    }
    let q = a.zelle(floor_i(x + 0.5), floor_i(z + 0.5));
    q.schutt >= 4 || q.hoch < -15
}

/// the layer on a raster of `je` m from (ox, oz) on (in its own steps), n x n: how much of a place rubble covers, how much dust lies there, how deep a crater
/// is, the rubble's colours times that cover (the fourth: their sum)
pub struct Raster {
    pub deckt: Vec<f32>,
    pub staub: Vec<f32>,
    pub tief: Vec<f32>,
    ton: Vec<[f32; 4]>,
    ort: (i32, i32),
    n: usize,
    je: f32,
}

impl Raster {
    pub fn neu(a: &Auflage, (ox, oz): (i32, i32), n: usize, je: f32) -> Raster {
        let s = SEITE as i32;
        let mut deckt = vec![0.0f32; n * n];
        let mut tief = vec![0.0f32; n * n];
        let mut ton: Vec<[f32; 4]> = vec![[0.0; 4]; n * n];
        let toene: [Farbe; 6] = [Schuttart::Erde, Schuttart::Ziegel, Schuttart::Stein, Schuttart::Beton, Schuttart::Holz, Schuttart::Blech].map(|a| lin(farbe(a)));
        let teil = 1.0 / (je * je);
        let k = [ox, oz, ox + n as i32, oz + n as i32].map(|v| floor_i(v as f32 * je / s as f32));
        for (ti, tk) in (k[1]..=k[3]).flat_map(|q| (k[0]..=k[2]).map(move |i| (i, q))) {
            let Some(t) = a.tafel(ti, tk) else { continue };
            for (q, c) in t.iter().enumerate().filter(|(_, c)| c.hoch != 0 || c.schutt != 0) {
                let (x, z) = (ti * s + q as i32 % s, tk * s + q as i32 / s);
                let (i, k) = (if je > 1.0 { floor_i((x as f32 + 0.5) / je) } else { x } - ox, if je > 1.0 { floor_i((z as f32 + 0.5) / je) } else { z } - oz);
                if i < 0 || k < 0 || i >= n as i32 || k >= n as i32 {
                    continue;
                }
                let o = k as usize * n + i as usize;
                if c.schutt > 0 && c.hoch > 0 {
                    let g = (c.hoch as f32 * 0.07).min(1.0) * teil;
                    deckt[o] += g;
                    let f = toene[c.art as usize % 6];
                    for m in 0..3 {
                        ton[o][m] += f[m] * g;
                    }
                    ton[o][3] += g;
                } else if c.hoch < 0 {
                    tief[o] += -0.01 * c.hoch as f32 * teil;
                }
            }
        }
        // ---- its dust: spread over what lies about it
        let mut staub = deckt.clone();
        let r = ((0.5 * if je > 1.9 { STAUB_FERN } else { STAUB } / je) as usize).max(1);
        for _ in 0..2 {
            for quer in [false, true] {
                let alt = staub.clone();
                let p = |i: usize, k: usize| if quer { k * n + i } else { i * n + k };
                for k in 0..n {
                    let mut summe: f32 = (0..r.min(n)).map(|i| alt[p(i, k)]).sum();
                    for i in 0..n {
                        if i + r < n {
                            summe += alt[p(i + r, k)];
                        }
                        if i > r {
                            summe -= alt[p(i - r - 1, k)];
                        }
                        staub[p(i, k)] = summe / (2 * r + 1) as f32;
                    }
                }
            }
        }
        Raster { deckt, staub, tief, ton, ort: (ox, oz), n, je }
    }

    /// (a raster of metres) cover and dust between its places
    pub fn an(&self, x: f32, z: f32) -> [f32; 2] {
        let (u, v) = (x / self.je - self.ort.0 as f32, z / self.je - self.ort.1 as f32);
        let (c, d) = (floor_i(u).clamp(0, self.n as i32 - 2) as usize, floor_i(v).clamp(0, self.n as i32 - 2) as usize);
        let (p, q) = ((u - c as f32).clamp(0.0, 1.0), (v - d as f32).clamp(0.0, 1.0));
        let o = d * self.n + c;
        [&self.deckt, &self.staub].map(|w| (w[o] * (1.0 - p) + w[o + 1] * p) * (1.0 - q) + (w[o + self.n] * (1.0 - p) + w[o + self.n + 1] * p) * q)
    }
}

/// how much of the earth a crater threw out covers a place (0 .. 1), before the grain of it: thick at the rim, in rays, some long, some short
pub fn auswurf(c: &Krater, salz: u32, x: f32, z: f32) -> f32 {
    let (dx, dz) = (x - c.ort.x as f32, z - c.ort.z as f32);
    let l = sqrt_fast(dx * dx + dz * dz).max(1e-3);
    let q = l / c.r;
    if q > WURF as f32 {
        return 0.0;
    }
    let (hx, hz) = (dx / l, dz / l);
    let strahl = grad(3.1 * hx + 0.37 * c.nr as f32, 3.1 * hz, salz ^ c.nr ^ 0x7B0) + 0.7 * grad(7.3 * hx, 7.3 * hz + 0.71 * c.nr as f32, salz ^ c.nr ^ 0x7B1);
    let weit = (1.9 + 1.5 * strahl).clamp(1.25, WURF as f32);
    (1.0 - smooth(1.0, weit, q)) * if c.belag == Belag::Erde { 1.0 } else { 0.75 }
}

pub fn schutt(w: &Welt, b: &mut Blatt) {
    let e = w.erde();
    let a = &e.schicht;
    if a.leer() {
        return;
    }
    let salz = w.l.salz;
    let weit = if b.je > 1.9 { STAUB_FERN } else { STAUB };
    let k = b.kasten(weit + 2.0);
    let s = SEITE as i32;
    let (i0, i1, k0, k1) = (floor_i(k[0] / s as f32), floor_i(k[2] / s as f32), floor_i(k[1] / s as f32), floor_i(k[3] / s as f32));
    let craters = e.krater_in([k[0] as f64, k[1] as f64, k[2] as f64, k[3] as f64]);
    if !(k0..=k1).any(|q| (i0..=i1).any(|i| a.da(i, q))) && craters.is_empty() {
        return;
    }
    // ---- its values on a raster of a metre, or of the map's own texels
    let je = b.je.max(1.0);
    let rand = (weit / je) as i32 + 2;
    let (ox, oz) = (floor_i(b.ecke[0] as f32 / je) - rand, floor_i(b.ecke[1] as f32 / je) - rand);
    let n = (N as f32 * b.je / je) as usize + 3 + 2 * rand as usize;
    let Raster { deckt, staub, tief, ton, .. } = Raster::neu(a, (ox, oz), n, je);
    let (putz, strasse, grund, wurf) = (lin(PUTZSTAUB), lin(STRASSENSTAUB), lin(KRATERGRUND), lin(AUSWURF));
    let fein = b.je < 1.0;
    // (seen from kilometres away what lies there is one light grey between the black houses)
    let fern = b.je > 1.9;
    let strasse = if fern { misch(strasse, lin([0.640, 0.615, 0.570]), 0.75) } else { strasse };
    // (waves finer than a texel are left out)
    let texel = b.je;
    let welle = |x: f32, z: f32, weit: f32, s: u32| if weit < 1.6 * texel { 0.0 } else { grad(x / weit, z / weit, salz ^ s) };
    for i in 0..N * N {
        let (x, z) = b.ort(i);
        let (mut u, mut v) = (x / je - ox as f32, z / je - oz as f32);
        if fein {
            // (its edge frays)
            u += 0.55 * welle(x, z, 0.9, 0x7A1) + 0.25 * welle(x, z, 0.31, 0x7A2);
            v += 0.55 * welle(x, z, 0.9, 0x7A3) + 0.25 * welle(x, z, 0.31, 0x7A4);
        } else {
            (u, v) = (u - 0.5, v - 0.5);
        }
        let (c, d) = (floor_i(u).clamp(0, n as i32 - 2) as usize, floor_i(v).clamp(0, n as i32 - 2) as usize);
        let (p, q) = ((u - c as f32).clamp(0.0, 1.0), (v - d as f32).clamp(0.0, 1.0));
        let o = d * n + c;
        let g = [(o, (1.0 - p) * (1.0 - q)), (o + 1, p * (1.0 - q)), (o + n, (1.0 - p) * q), (o + n + 1, p * q)];
        let an = |v: &Vec<f32>| g.iter().map(|g| v[g.0] * g.1).sum::<f32>();
        let (deck, st, t) = (an(&deckt), an(&staub), an(&tief));
        if st > 0.004 {
            // (from afar a shot-up quarter is one grey: the dust in its streets, on its yards)
            let a = if fein { 0.72 } else { 0.86 } * smooth(0.0, if fein { 0.5 } else { 0.24 }, st + 0.10 * st.min(0.3) * welle(x, z, 3.7, 0x7A5)) * (0.86 + 0.5 * welle(x, z, 1.7, 0x7A6)).clamp(0.4, 1.0);
            b.mische(i, mal(strasse, 1.0 + 0.10 * (b.korn(i, 0x7A7) - 0.5)), a);
            if a > 0.35 {
                b.was[i].dicht = (b.was[i].dicht as f32 * (1.0 - a)) as u8;
            }
        }
        if deck > 0.02 {
            let summe = g.iter().fold([0.0f32; 4], |s, g| { let t = ton[g.0]; [s[0] + t[0] * g.1, s[1] + t[1] * g.1, s[2] + t[2] * g.1, s[3] + t[3] * g.1] });
            let c = [summe[0] / summe[3].max(1e-6), summe[1] / summe[3].max(1e-6), summe[2] / summe[3].max(1e-6)];
            // (plaster's dust lies over it in patches; single lumps, light and dark)
            let m = smooth(-0.25, 0.55, welle(x, z, 4.3, 0x7A8) + 0.6 * welle(x, z, 1.3, 0x7A9));
            let korn = b.korn(i, 0x7AA) - 0.5;
            let c = mal(misch(c, putz, if fern { 0.55 + 0.35 * m } else { 0.55 * m }), 1.0 + 0.30 * welle(x, z, 0.62, 0x7AB) + if fein { 0.42 } else { 0.24 } * korn);
            let a = if fein { smooth(0.18, 0.52, deck + 0.25 * welle(x, z, 0.5, 0x7AC)) } else { (1.25 * deck).min(1.0) };
            b.mische(i, c, a);
            if a > 0.5 {
                (b.was[i], b.hoch[i], b.nass[i]) = (LEER, 0.0, 0.0);
            }
        }
        if t > 0.004 {
            let a = if fein { smooth(0.02, 0.09, t + 0.03 * welle(x, z, 0.6, 0x7AD)) } else { smooth(0.0, 0.22, t) };
            let nass = b.nass[i];
            b.mische(i, mal(grund, 1.12 - 0.30 * smooth(0.1, 1.2, t) + 0.22 * welle(x, z, 0.8, 0x7AE) + 0.22 * (b.korn(i, 0x7AF) - 0.5)), a * (1.0 - nass));
            if a > 0.5 && nass < 0.5 {
                (b.was[i], b.hoch[i]) = (Was { stoff: S_ERDE, ..LEER }, 0.0);
            }
        }
    }
    // ---- what craters threw out: thick at their rims, in rays
    for c in craters {
        let r = c.r;
        let m = b.an(c.ort.x as f32, c.ort.z as f32);
        let mut v: Vec<(usize, f32)> = Vec::new();
        b.scheibe(m, WURF as f32 * r, &mut |i, a, _, _| v.push((i, a)));
        for (i, a) in v {
            if b.nass[i] > 0.5 {
                continue;
            }
            let (x, z) = b.ort(i);
            // (what grows on a wood's floor is torn off farther than earth covers it: ferns, bilberries, grass thin out towards the hole)
            if (W_NADELN..=W_BRUCH).contains(&b.was[i].kraut) {
                let (e, f) = (x - c.ort.x as f32, z - c.ort.z as f32);
                let q = sqrt_fast(e * e + f * f) / (WURF as f32 * r);
                b.was[i].dicht = (b.was[i].dicht as f32 * (1.0 - 0.92 * a * (1.0 - smooth(0.45, 1.0, q + 0.12 * welle(x, z, 1.3, 0x7B5))))) as u8;
            }
            let d = auswurf(&c, salz, x, z) * (0.88 + 0.35 * welle(x, z, 0.7, 0x7B2));
            let d = d.clamp(0.0, 0.94) * a;
            if d < 0.02 {
                continue;
            }
            b.mische(i, mal(wurf, (if c.belag == Belag::Erde { 1.0 } else { 0.92 }) + 0.24 * (b.korn(i, 0x7B3) - 0.5) + 0.12 * welle(x, z, 1.9, 0x7B4)), d);
            if d > 0.45 {
                b.was[i] = Was { stoff: if c.belag == Belag::Beton { S_FELS } else { S_ERDE }, ..LEER };
            } else if d > 0.2 {
                b.was[i].dicht /= 2;
            }
        }
    }
}

/// a wing from above by what stands of it: its colour and its height at (u, v) from its middle (`halb` its half sides, `voll`: as it was built)
pub fn dach(s: &Schaden, salz: u32, (u, v): (f32, f32), halb: (f32, f32), (farbe_voll, hoch_voll, traufe): (Farbe, f32, f32), je: f32) -> (Farbe, f32) {
    let brand = s.brand.is_some();
    let l = |weit: f32, z: u32| if weit < 1.6 * je { 0.0 } else { grad(u / weit + 13.7, v / weit + 5.3, salz ^ z) };
    // (a wall's top about it)
    let rand = (halb.0 - u.abs()).min(halb.1 - v.abs());
    let mauer = (1.0 - rand / (0.45f32).max(0.7 * je)).clamp(0.0, 1.0) * if je > 0.9 { 0.45 } else { 0.9 };
    let q = usize::from(v < 0.0) * 2 + usize::from(u < 0.0);
    let steht = s.hoch[q].min(hoch_voll).max(0.3);
    // (from afar one looks into the dark: black where it burnt, else brown with what broke)
    let fern = je > 1.9;
    let innen = if brand { lin(if fern { [0.095, 0.088, 0.083] } else { [0.150, 0.138, 0.130] }) } else if fern { lin([0.235, 0.212, 0.188]) } else { lin([0.300, 0.265, 0.230]) };
    let innen = mal(innen, 1.0 + 0.55 * l(2.3, 0x7C1) + 0.35 * l(0.9, 0x7C2));
    let krone = lin(if brand { [0.40, 0.37, 0.34] } else { [0.56, 0.515, 0.46] });
    // (what broke lies grey in it)
    let innen = misch(innen, lin([0.47, 0.435, 0.385]), 0.55 * smooth(0.0, 0.5, l(3.4, 0x7C3) + 0.2) * match (brand, fern) { (true, true) => 0.2, (true, false) => 0.5, (false, true) => 0.6, _ => 1.0 });
    match s.klasse {
        Klasse::Heil => (farbe_voll, hoch_voll),
        // (holes in it)
        Klasse::Loecher => {
            let loch = smooth(0.26, 0.42, l(3.1, 0x7C4) + 0.4 * l(1.2, 0x7C5)) + if fern { 0.22 } else { 0.0 };
            (misch(farbe_voll, innen, loch.min(1.0)), hoch_voll - 1.5 * loch)
        }
        // (some of it still hangs there)
        Klasse::DachWeg => {
            let rest = smooth(0.10, 0.24, l(4.6, 0x7C6) + 0.35 * l(1.4, 0x7C7) - 0.05) * (if brand { 0.0 } else { 0.8 });
            (misch(misch(innen, krone, mauer), farbe_voll, rest), (0.62 * traufe).min(steht) + (hoch_voll - 0.62 * traufe).max(0.0) * rest + mauer * (0.35 * traufe))
        }
        Klasse::Ausgebrannt => (misch(innen, krone, mauer), 0.4 + (mauer * steht).max(0.12 * traufe)),
        Klasse::Stumpf => {
            let c = misch(lin(if brand { [0.33, 0.305, 0.28] } else { [0.515, 0.455, 0.40] }), lin(PUTZSTAUB), 0.4 * smooth(-0.2, 0.5, l(3.7, 0x7C8)));
            (mal(c, 1.0 + 0.35 * l(1.1, 0x7C9)), (0.35 * steht).clamp(0.3, 2.5) * (1.0 + 0.6 * l(2.9, 0x7CA)))
        }
    }
}

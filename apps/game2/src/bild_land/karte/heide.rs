// bild_land/karte/heide -- the heath on the land's map: not a violet carpet but islands of many tones, as they come from the heather's age and from what
// the ground holds: in bloom, faded, green, old and grey; dry grass in swathes between them, open sand, sandy paths worn by feet and sheep.  Every
// level has the same islands: a wave that is finer than a level's texels does not vanish there, it only makes the border between two tones softer, so that
// the mean stays what it is

use landstrich::noise::{grad, smooth, sqrt_fast};

use super::malen::{S_ERDE, S_NADELN, S_SAND, S_WIESE};
use super::pinsel::{lin, linie, mal, misch, Farbe, Was};
use crate::bild_land::grund::{W_ACKER, W_FELS, W_HEIDE, W_HEIDEGRAS, W_HEIDEGRUEN};

/// how strongly a wave of render3d's kind swings on the whole (its mean square's root)
const HUB: f32 = 0.27;

/// what the heath is painted with: one for a tile
pub struct Heide {
    salz: u32,
    je: f32,
    bluete: [Farbe; 2],
    rost: Farbe,
    gruen: Farbe,
    grau: Farbe,
    gras: Farbe,
    sand: Farbe,
    weg: Farbe,
    humus: Farbe,
}

/// a sum of waves at a place, and what of it is too fine for the texels (its swing)
struct Welle {
    v: f32,
    fehlt: f32,
}

impl Welle {
    /// how far it is over `ab`, going over within `rand` to both sides (0 .. 1)
    fn ueber(&self, ab: f32, rand: f32) -> f32 {
        let r = rand + 1.7 * HUB * sqrt_fast(self.fehlt);
        smooth(ab - r, ab + r, self.v)
    }
}

impl Heide {
    pub fn neu(salz: u32, je: f32) -> Heide {
        Heide {
            salz, je,
            bluete: [lin([0.540, 0.395, 0.462]), lin([0.462, 0.352, 0.400])],
            rost: lin([0.425, 0.355, 0.270]),
            gruen: lin([0.365, 0.390, 0.235]),
            grau: lin([0.470, 0.445, 0.385]),
            gras: lin([0.555, 0.520, 0.350]),
            sand: lin([0.665, 0.590, 0.455]),
            weg: lin([0.640, 0.560, 0.425]),
            humus: lin([0.300, 0.250, 0.190]),
        }
    }

    /// waves so long (m), so strong
    fn welle(&self, x: f32, z: f32, teile: &[(f32, f32)], nr: u32) -> Welle {
        let mut w = Welle { v: 0.0, fehlt: 0.0 };
        for (i, &(lang, stark)) in teile.iter().enumerate() {
            // (between 2 and 3.5 texels a wave goes)
            let da = smooth(2.0 * self.je, 3.5 * self.je, lang);
            if da > 0.0 {
                w.v += da * stark * grad(x / lang, z / lang, self.salz ^ (0x7C0 + 16 * nr + i as u32));
            }
            w.fehlt += (1.0 - da * da) * stark * stark;
        }
        w
    }

    /// how much of a texel lies on one of the paths, how far its middle is from the path's (m)
    fn pfad(&self, x: f32, z: f32) -> (f32, f32) {
        // (a path runs where a wide wave goes through nothing)
        let n = |x: f32, z: f32| grad(x / 310.0, z / 310.0, self.salz ^ 0x7B1) + 0.30 * grad(x / 95.0, z / 95.0, self.salz ^ 0x7B2) + 0.05 * grad(x / 27.0, z / 27.0, self.salz ^ 0x7B3);
        let v = n(x, z);
        // (no steeper than 1 in 60 m: beyond that no path is within ten metres)
        if v.abs() > 0.16 + 0.03 * self.je {
            return (0.0, f32::MAX);
        }
        let (dx, dz) = (0.5 * (n(x + 1.0, z) - n(x - 1.0, z)), 0.5 * (n(x, z + 1.0) - n(x, z - 1.0)));
        let d = v / sqrt_fast(dx * dx + dz * dz).max(0.0012);
        let breit = 2.0 + 0.8 * grad(x / 19.0, z / 19.0, self.salz ^ 0x7B4);
        (linie(d, breit, self.je), d.abs())
    }

    /// the heath at a place: its colour, what grows there, how wet it is.  r3, r8: the tile's own waves of 3 and 8 m, `korn` a throw of the texel (-0.5 .. 0.5)
    pub fn an(&self, x: f32, z: f32, r3: f32, r8: f32, korn: f32) -> (Farbe, Was) {
        // ---- what grows where: age and bloom, grass, what the sheep left bare
        let alter = self.welle(x, z, &[(230.0, 0.75), (70.0, 0.55), (21.0, 0.36), (6.5, 0.24), (2.4, 0.20), (0.9, 0.16)], 0);
        let gras = self.welle(x, z, &[(170.0, 0.60), (44.0, 0.52), (13.0, 0.40), (4.1, 0.30), (1.7, 0.24), (0.7, 0.16)], 1);
        let sorte = self.welle(x, z, &[(105.0, 0.70), (31.0, 0.45), (9.0, 0.28), (3.0, 0.22), (1.1, 0.16)], 2);
        let alt = self.welle(x, z, &[(26.0, 0.55), (8.0, 0.50), (3.2, 0.30)], 3);
        let offen = self.welle(x, z, &[(120.0, 0.45), (24.0, 0.75), (7.0, 0.30), (2.6, 0.14)], 4);
        let bl = alter.ueber(-0.02, 0.20);
        let gr = sorte.ueber(0.02, 0.18);
        let ton = self.welle(x, z, &[(58.0, 0.8), (15.0, 0.5)], 5);
        let mut c = misch(misch(self.rost, self.gruen, gr), misch(self.bluete[1], self.bluete[0], ton.ueber(0.0, 0.35)), bl);
        let grau = 0.8 * alt.ueber(0.52, 0.10) * (1.0 - 0.6 * bl);
        c = misch(c, self.grau, grau);
        let g = gras.ueber(0.31, 0.15);
        c = misch(c, self.gras, g);
        let s = offen.ueber(0.68, 0.07);
        // (what lies about bare sand is black humus)
        let rand = (offen.ueber(0.56, 0.08) - s).max(0.0);
        c = misch(misch(c, self.humus, 0.45 * rand), self.sand, s);
        let (p, d) = self.pfad(x, z);
        // (it is trodden here and there only, grass grows into it)
        let p = p * (0.80 + 0.5 * r3 + 0.35 * r8).clamp(0.25, 1.0);
        if d < 2.4 {
            c = misch(c, self.gras, 0.35 * (1.0 - s) * smooth(2.4, 1.2, d));
        }
        c = misch(c, self.weg, p);
        let hell = 1.0 + 0.10 * r8 + 0.09 * r3 + 0.09 * korn;
        // (right before one's feet the ground between the cushions is its material's: GroundMap::own)
        // ---- what stands there
        let was = if p > 0.5 {
            Was { stoff: S_SAND, kraut: W_ACKER, dicht: 0, reihe: 0 }
        } else if s > 0.5 {
            Was { stoff: S_SAND, kraut: W_FELS, dicht: 34, reihe: 0 }
        } else if g > 0.5 || d < 1.6 {
            Was { stoff: S_WIESE, kraut: W_HEIDEGRAS, dicht: 240, reihe: 0 }
        } else {
            Was { stoff: if rand > 0.25 { S_ERDE } else { S_NADELN }, kraut: if bl > 0.5 { W_HEIDE } else { W_HEIDEGRUEN }, dicht: (255.0 * (1.0 - 0.5 * rand)) as u8, reihe: 0 }
        };
        (mal(c, hell), was)
    }
}

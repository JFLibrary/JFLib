// bild_land/karte/farben -- the colours of the land as one sees them from above, once for everything: the map (malen.rs) takes them for each texel, the
// trees' models and pictures for their leaves, so that a crown has one colour whether it is a tree, a picture of one, or a spot on the map
//
//   Toene          what the near meshes are made of, as one colour each: the means of their own textures (roads, grounds, crops)
//   krone          a kind of tree from above (linear)
//   bestandsfarbe  a stand of wood as a whole: crowns, what one sees between them

use alloc::vec::Vec;

use landstrich::baeume::{Alter, Bestand, Wuchs};
use landstrich::typen::Baumart;

use super::pinsel::{lin, mal, misch, Farbe};
use crate::bild_land::haeuser::baeume::gestalt;
use crate::bild_land::{Stoff, Stoffbild};

/// the mean colour (linear) of every material of a module's list
pub struct Toene {
    v: Vec<Vec<Farbe>>,
}

impl Toene {
    pub fn neu(module: &[Vec<Stoffbild>]) -> Toene {
        let tafel: Vec<f32> = (0..256).map(|i| lin([i as f64 / 255.0; 3])[0]).collect();
        let v = module.iter().map(|liste| {
            let mut out: Vec<Farbe> = Vec::with_capacity(liste.len());
            for s in liste {
                let c = match s.gleich {
                    Some(k) => out[k],
                    None if s.n > 0 => {
                        let (mut c, mut n) = ([0.0f64; 3], 0.0f64);
                        // (each seventh texel says enough)
                        for p in s.rgba.chunks_exact(4).step_by(7).filter(|p| p[3] > 127) {
                            for k in 0..3 {
                                c[k] += tafel[p[k] as usize] as f64;
                            }
                            n += 1.0;
                        }
                        c.map(|c| (c / n.max(1.0)) as f32)
                    }
                    None => [1.0; 3],
                };
                out.push(core::array::from_fn(|k| c[k] * s.farbe[k]));
            }
            out
        }).collect();
        Toene { v }
    }

    #[inline]
    pub fn an(&self, s: Stoff) -> Farbe {
        self.v[s.0 as usize][s.1 as usize]
    }
}

/// a crown of a kind from above, in the sun or not: what its leaves are together, with the small shadows between them (linear)
pub fn krone(a: Baumart) -> Farbe {
    use Baumart as B;
    // (how much lighter the wood's own trees are from 2.7 km with the sun behind one: t_wald_bilder.rs --farben)
    let k: Farbe = match a {
        B::Fichte | B::Tanne | B::Eibe | B::Latsche | B::Wacholder => [1.05, 1.92, 1.00],
        B::Kiefer => [1.20, 1.45, 1.05],
        B::Laerche | B::Birke => [1.15, 1.30, 1.00],
        B::Buche => [1.33, 1.50, 1.00],
        B::Eiche => [2.00, 2.35, 1.00],
        _ => [1.62, 1.86, 1.00],
    };
    let f = lin(gestalt(a).fern);
    core::array::from_fn(|q| f[q] * k[q])
}

/// no two trees are of one green: the same four tones as their models have (../baeume)
pub const TOENE: [Farbe; 4] = [[1.0, 1.0, 1.0], [0.84, 0.88, 0.90], [1.14, 1.09, 0.92], [0.93, 0.97, 0.82]];

/// half as wide as a tree's crown is (m)
pub fn kronenradius(a: Baumart, w: Wuchs, hoch: f32) -> f32 {
    use Baumart as B;
    let g = gestalt(a).breit;
    hoch * match w {
        Wuchs::Bestand => match a {
            B::Fichte => 0.092,
            B::Tanne => 0.100,
            B::Laerche => 0.108,
            B::Kiefer => 0.135,
            B::Buche => 0.145,
            B::Eiche => 0.187,
            B::Erle => 0.165,
            _ => 0.150,
        },
        Wuchs::Frei => 0.96 * g,
        Wuchs::Jung => g.clamp(0.26, 0.62),
        Wuchs::Tot => 0.05,
    }
}

/// what one sees between the crowns: undergrowth and dead leaves in deep shade
pub const DUNKEL: Farbe = [0.030, 0.034, 0.016];

/// how much sun the ground between the crowns has (0 ..= 1) when they cover so much of it: in a closed wood none, among the lone pines of a moor and at the
/// tree line nearly all
pub fn lichte(deckt: f32) -> f32 {
    ((0.52 - deckt) / 0.34).clamp(0.0, 1.0)
}

/// a stand from above as one colour, how much of its ground is under crowns
pub fn bestandsfarbe(b: &Bestand) -> (Farbe, f32) {
    let mut c = [0.0f32; 3];
    for (a, teil) in b.arten {
        let k = krone(a);
        for q in 0..3 {
            c[q] += teil * k[q];
        }
    }
    let r = kronenradius(b.arten[0].0, if b.alter <= Alter::Dickung { Wuchs::Jung } else { Wuchs::Bestand }, b.hoch);
    // (crowns push each other aside: they overlap less than thrown ones would)
    let dicht = 3.1416 * r * r / (b.je * b.quer).max(1.0) * (1.0 - b.luecken) * if b.gasse > 1 { 1.0 - 1.0 / b.gasse as f32 } else { 1.0 };
    let deckt = (1.0 - landstrich::math::exp(-1.25 * dicht)).clamp(0.12, 0.97);
    let unten = misch(DUNKEL, [0.115, 0.135, 0.050], if b.alter == Alter::Kultur { 1.0 } else { lichte(deckt) });
    // (among crowns each lies in another's shade a little)
    // (a thicket's crowns are small and close: they shade each other more)
    let hell = if b.alter <= Alter::Dickung { 0.62 } else { 0.86 };
    (misch(unten, mal(c, hell), deckt), deckt)
}

/// crowns throw their shadows on each other; where a texel is wider than a crown the map cannot throw them any more, and has them in its colour
/// (measured by the light on the same square level by level: probe.rs --seite)
pub const KRONENSCHATTEN: f32 = 0.74;

/// the airfields' own pine woods as a whole, from the air
pub fn platzwald() -> Farbe {
    mal(misch(DUNKEL, mal(krone(landstrich::typen::Baumart::Kiefer), 0.86), 0.90), KRONENSCHATTEN)
}

/// a wood's edge from beside: leaves down to the ground, in their own shade
pub fn waldrand() -> Farbe {
    mal(misch(DUNKEL, krone(landstrich::typen::Baumart::Buche), 0.55), KRONENSCHATTEN)
}

//! The face of a town: what its kind makes of its walls and roofs, its storeys, its blocks, of what stands in which ring round its centre, of its
//! edge.  All that a kind of town looks like stands here side by side, so that no two of them come out alike; the plan (plan.rs), the quarters
//! (stadt.rs, viertel.rs) and the houses (haus.rs) ask.

use super::viertel::Viertel;
use crate::rng::Rng;
use crate::typen::*;

/// some of a palette's sixteen colours, a bit each
pub type Toene = u16;

const fn t(v: &[u8]) -> Toene {
    let (mut m, mut i) = (0u16, 0);
    while i < v.len() {
        m |= 1 << v[i];
        i += 1;
    }
    m
}

/// a wall: what it is made of, in which colours, how often
pub type Wand = (Fassade, Toene, f32);

/// what a town is painted with.  One tone rules in each of them: seen from afar a town has one colour
#[derive(Clone, Copy, Debug)]
pub struct Farbwelt {
    /// houses of the old centre, of the closed blocks round it, of the estates
    pub alt: &'static [Wand],
    pub block: &'static [Wand],
    pub neu: &'static [Wand],
    /// roofs: the first is the town's own
    pub dach: &'static [(Toene, f32)],
    /// the roofs of the closed blocks
    pub form: &'static [(Dachform, f32)],
}

use Dachform as D;
use Fassade as F;

/// white fields between dark beams under red tiles
const FACHWERK: Farbwelt = Farbwelt {
    alt: &[(F::Fachwerk, t(&[0, 1, 4, 5, 12, 13]), 0.66), (F::Putz, t(&[0, 1, 2]), 0.26), (F::Bruchstein, t(&[0, 4]), 0.08)],
    block: &[(F::Putz, t(&[0, 1, 2]), 0.7), (F::Fachwerk, t(&[0, 1, 4]), 0.3)],
    neu: &[(F::Putz, t(&[0, 1, 2]), 1.0)],
    dach: &[(t(&[0, 1, 2]), 0.93), (t(&[4, 6]), 0.07)],
    form: &[(D::Sattel, 1.0)],
};
/// brick, dark red roofs
const BACKSTEIN: Farbwelt = Farbwelt {
    alt: &[(F::Backstein, t(&[0, 1, 2, 3, 6, 7, 10, 11]), 0.86), (F::Putz, t(&[2]), 0.14)],
    block: &[(F::Backstein, t(&[0, 1, 2, 3, 8, 9]), 0.88), (F::Putz, t(&[2]), 0.12)],
    neu: &[(F::Klinker, t(&[0, 1, 6, 7, 8, 9]), 0.82), (F::Putz, t(&[2]), 0.18)],
    dach: &[(t(&[4, 6]), 0.78), (t(&[8, 11]), 0.22)],
    form: &[(D::Sattel, 0.8), (D::Walm, 0.2)],
};
/// a court's pale yellow under slate
const GELB: Farbwelt = Farbwelt {
    alt: &[(F::Putz, t(&[12, 4]), 0.86), (F::Sandstein, t(&[0, 8]), 0.14)],
    block: &[(F::Putz, t(&[12, 4]), 0.86), (F::Sandstein, t(&[0, 8]), 0.14)],
    neu: &[(F::Putz, t(&[12, 1]), 1.0)],
    dach: &[(t(&[8, 13]), 0.86), (t(&[15]), 0.14)],
    form: &[(D::Mansarde, 0.75), (D::Walm, 0.25)],
};
/// white under slate: a spa
const WEISS: Farbwelt = Farbwelt {
    alt: &[(F::Putz, t(&[2, 0]), 0.92), (F::Schindeln, t(&[8, 0]), 0.08)],
    block: &[(F::Putz, t(&[2, 0]), 1.0)],
    neu: &[(F::Putz, t(&[2, 0]), 0.9), (F::Holz, t(&[4]), 0.1)],
    dach: &[(t(&[12, 13]), 0.8), (t(&[15]), 0.2)],
    form: &[(D::Mansarde, 0.7), (D::Walm, 0.3)],
};
/// clinker the smoke has blackened
const RUSS: Farbwelt = Farbwelt {
    alt: &[(F::Klinker, t(&[0, 2, 4, 14]), 0.75), (F::Backstein, t(&[4, 8]), 0.25)],
    block: &[(F::Klinker, t(&[2, 4, 5, 14]), 0.72), (F::Backstein, t(&[4, 8]), 0.28)],
    neu: &[(F::Klinker, t(&[0, 2, 4, 5]), 0.78), (F::Putz, t(&[13, 3]), 0.22)],
    dach: &[(t(&[11, 14]), 0.9), (t(&[6, 7]), 0.1)],
    form: &[(D::Sattel, 0.85), (D::Flach, 0.15)],
};
/// sandstone, brown roofs
const SANDSTEIN: Farbwelt = Farbwelt {
    alt: &[(F::Sandstein, t(&[0, 1, 8, 9]), 0.74), (F::Putz, t(&[1, 13]), 0.18), (F::Bruchstein, t(&[4, 0]), 0.08)],
    block: &[(F::Sandstein, t(&[0, 8, 9]), 0.8), (F::Putz, t(&[1, 13]), 0.2)],
    neu: &[(F::Putz, t(&[1, 13]), 0.8), (F::Sandstein, t(&[0]), 0.2)],
    dach: &[(t(&[7, 6]), 0.9), (t(&[13]), 0.1)],
    form: &[(D::Sattel, 0.6), (D::Walm, 0.4)],
};
/// every house another colour, bright red roofs: a trading town
const BUNT: Farbwelt = Farbwelt {
    alt: &[(F::Putz, t(&[4, 5, 6, 8, 9, 10, 11, 14, 2]), 1.0)],
    block: &[(F::Putz, t(&[4, 5, 6, 8, 9, 10, 14]), 1.0)],
    neu: &[(F::Putz, t(&[1, 4, 6, 9, 10]), 1.0)],
    dach: &[(t(&[1, 3]), 0.95), (t(&[0]), 0.05)],
    form: &[(D::Sattel, 0.9), (D::Mansarde, 0.1)],
};
/// boards and shingles on white stone, grey roofs: a town in the mountains
const HOLZ: Farbwelt = Farbwelt {
    alt: &[(F::Schindeln, t(&[4, 8, 9]), 0.42), (F::Holz, t(&[2, 3, 10]), 0.28), (F::Putz, t(&[2]), 0.30)],
    block: &[(F::Schindeln, t(&[4, 8]), 0.45), (F::Putz, t(&[2]), 0.55)],
    neu: &[(F::Holz, t(&[0, 1, 10]), 0.45), (F::Putz, t(&[2]), 0.55)],
    dach: &[(t(&[11, 9]), 0.93), (t(&[14]), 0.07)],
    form: &[(D::Sattel, 0.9), (D::Krueppelwalm, 0.1)],
};
/// ochre and terracotta under orange tiles
const OCKER: Farbwelt = Farbwelt {
    alt: &[(F::Putz, t(&[5, 8, 6]), 0.92), (F::Bruchstein, t(&[4]), 0.08)],
    block: &[(F::Putz, t(&[5, 6]), 1.0)],
    neu: &[(F::Putz, t(&[4, 5, 6]), 1.0)],
    dach: &[(t(&[3]), 0.9), (t(&[1]), 0.1)],
    form: &[(D::Walm, 0.55), (D::Sattel, 0.45)],
};
/// concrete, glass, white plaster, flat roofs
const MODERN: Farbwelt = Farbwelt {
    alt: &[(F::Beton, t(&[0, 8]), 0.35), (F::Glas, t(&[0, 4, 12]), 0.25), (F::Putz, t(&[2, 3]), 0.4)],
    block: &[(F::Putz, t(&[2, 3]), 0.55), (F::Beton, t(&[0, 8]), 0.25), (F::Glas, t(&[0, 8]), 0.2)],
    neu: &[(F::Putz, t(&[2, 3]), 0.8), (F::Beton, t(&[8]), 0.2)],
    dach: &[(t(&[10, 12]), 0.94), (t(&[9]), 0.06)],
    form: &[(D::Flach, 0.92), (D::Walm, 0.08)],
};
/// panels in white and bright bands
const PLATTE: Farbwelt = Farbwelt {
    alt: &[(F::Platte, t(&[0, 4, 12]), 0.7), (F::Putz, t(&[2]), 0.3)],
    block: &[(F::Platte, t(&[0, 4, 12]), 0.7), (F::Putz, t(&[2]), 0.3)],
    neu: &[(F::Putz, t(&[2]), 0.6), (F::Platte, t(&[0, 4]), 0.4)],
    dach: &[(t(&[10]), 0.9), (t(&[12]), 0.1)],
    form: &[(D::Flach, 1.0)],
};
/// plain grey plaster, brown roofs: laid out by an officer
const GRAU: Farbwelt = Farbwelt {
    alt: &[(F::Putz, t(&[3, 13]), 0.95), (F::Klinker, t(&[4]), 0.05)],
    block: &[(F::Putz, t(&[3, 13, 15]), 1.0)],
    neu: &[(F::Putz, t(&[3, 13]), 1.0)],
    dach: &[(t(&[5, 7]), 0.92), (t(&[14]), 0.08)],
    form: &[(D::Walm, 0.8), (D::Sattel, 0.2)],
};
/// white houses under red hipped roofs: a garden city
const LAUBE: Farbwelt = Farbwelt {
    alt: &[(F::Putz, t(&[2, 0]), 1.0)],
    block: &[(F::Putz, t(&[2, 0]), 1.0)],
    neu: &[(F::Putz, t(&[2, 0]), 1.0)],
    dach: &[(t(&[0, 2]), 1.0)],
    form: &[(D::Walm, 1.0)],
};
/// tall stone houses, uniform, dark red roofs behind their cornices
const STEIN: Farbwelt = Farbwelt {
    alt: &[(F::Sandstein, t(&[0, 8]), 0.3), (F::Putz, t(&[1, 4, 13]), 0.7)],
    block: &[(F::Putz, t(&[1, 4, 13]), 0.72), (F::Sandstein, t(&[0, 8]), 0.28)],
    neu: &[(F::Putz, t(&[1, 13]), 1.0)],
    dach: &[(t(&[2, 4]), 0.9), (t(&[13]), 0.1)],
    form: &[(D::Mansarde, 0.55), (D::Sattel, 0.45)],
};

/// cream stone under zinc: a city of one great plan
const ZINK: Farbwelt = Farbwelt {
    alt: &[(F::Putz, t(&[1, 12]), 0.6), (F::Sandstein, t(&[0]), 0.4)],
    block: &[(F::Putz, t(&[1, 12]), 0.6), (F::Sandstein, t(&[0, 8]), 0.4)],
    neu: &[(F::Putz, t(&[1, 0]), 1.0)],
    dach: &[(t(&[12, 13]), 0.95), (t(&[8]), 0.05)],
    form: &[(D::Mansarde, 0.9), (D::Walm, 0.1)],
};

/// how far a town reaches in each direction
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Umriss {
    /// further along its roads, its edge frayed
    Frei,
    /// close about its centre: fields begin where the last house stands
    Dicht,
    /// so many times longer than broad: along its great road, a river's bank
    Band(f32),
    /// a square, its sides those of the grid
    Eckig,
    /// fingers along its roads, open land between them
    Finger,
    /// round each of its villages
    Doerfer,
}

/// what stands in a ring round the centre: as far as so much of the town's radius, by weights
pub type Ring = (f32, &'static [(Viertel, f32)]);

#[derive(Clone, Copy, Debug)]
pub struct Gesicht {
    pub farben: Farbwelt,
    /// storeys: old houses, closed blocks
    pub alt: (u8, u8),
    pub block: (u8, u8),
    /// one line of eaves along every street
    pub gleich: bool,
    /// the old centre's radius (of what the size of the town would give)
    pub kern: f32,
    /// the blocks where people live: so many times as large
    pub korn: f32,
    pub umriss: Umriss,
    /// how far out it is built (of its radius)
    pub weit: f32,
    pub ringe: &'static [Ring],
    /// what there is only so much of (shares of the town's ground)
    pub quoten: &'static [(Viertel, f32)],
    /// straight streets (0 .. 1), trees in them
    pub plan: f32,
    pub gruen: f32,
    /// at its edge lie estates of the last decades
    pub neu: bool,
}

use Viertel as V;

const KLEIN: Gesicht = Gesicht {
    farben: FACHWERK, alt: (2, 3), block: (2, 3), gleich: false, kern: 1.0, korn: 1.0, umriss: Umriss::Frei, weit: 1.0,
    ringe: &[(0.5, &[(V::Vorstadt, 1.0)]), (1.0, &[(V::Eigen20, 1.0), (V::Eigen50, 1.0)])], quoten: &[], plan: 0.3, gruen: 0.4, neu: false,
};

/// one of the worlds: two towns of a kind do not wear the same
fn welt(nte: u8, v: &[Farbwelt]) -> Farbwelt {
    v[nte as usize % v.len()]
}

/// `nte`: the how manyth of its kind in the land; `wurf`: a city's own number (there is one of a kind in a land: over all lands it is not always dressed alike)
pub fn gesicht(typ: Ortstyp, gross: bool, nte: u8, wurf: u8, r: &mut Rng) -> Gesicht {
    let mut g = roh(typ, gross, if gross { wurf } else { nte });
    // ---- how it has grown: a smaller old centre and streets of today at its edge, or the other way round
    g.kern *= if nte & 1 == 0 { r.range_f32(0.97, 1.1) } else { r.range_f32(0.8, 0.92) };
    g.neu = !matches!(typ, Ortstyp::Gartenstadt | Ortstyp::Festungsstadt | Ortstyp::Wiederaufbau | Ortstyp::Metropole) && (nte & 1 == 1 || r.chance(0.3));
    g
}

fn roh(typ: Ortstyp, gross: bool, r: u8) -> Gesicht {
    use Ortstyp as O;
    if gross { stadt_gross(typ, r) } else {
        match typ {
            // ---- inside a wall, hardly anything before it
            O::Mauerstadt => Gesicht { farben: welt(r, &[FACHWERK, FACHWERK, OCKER]), alt: (2, 3), kern: 1.65, korn: 0.9, umriss: Umriss::Dicht, weit: 0.74, plan: 0.05, gruen: 0.15,
                ringe: &[(0.66, &[(V::Gruen, 2.0), (V::Vorstadt, 1.0)]), (1.0, &[(V::Gruen, 2.2), (V::Eigen20, 1.0)])], quoten: &[(V::Gewerbe, 0.03)], ..KLEIN },
            // ---- one broad street, deep yards behind its gables
            O::Marktstrasse => Gesicht { farben: welt(r, &[BUNT, BACKSTEIN]), alt: (2, 3), block: (2, 2), kern: 1.3, umriss: Umriss::Band(2.6), weit: 0.98, plan: 0.2, gruen: 0.3,
                ringe: &[(0.8, &[(V::Vorstadt, 3.0), (V::Gruen, 0.5)]), (1.0, &[(V::Vorstadt, 1.0), (V::Eigen20, 2.0)])], quoten: &[(V::Gewerbe, 0.04)], ..KLEIN },
            O::Doppelstadt => Gesicht { farben: welt(r, &[OCKER, SANDSTEIN]), alt: (3, 4), block: (3, 3), kern: 0.95, umriss: Umriss::Doerfer, weit: 1.0, plan: 0.2, gruen: 0.6,
                ringe: &[(0.6, &[(V::Vorstadt, 1.5), (V::Gruenderzeit, 1.0)]), (1.0, &[(V::Villen, 0.6), (V::Eigen20, 1.0), (V::Gruen, 0.6)])], quoten: &[(V::Gewerbe, 0.04), (V::Stadtpark, 0.03)], ..KLEIN },
            O::Burgstadt => Gesicht { farben: welt(r, &[SANDSTEIN, FACHWERK]), alt: (2, 3), block: (2, 3), kern: 1.1, korn: 0.95, umriss: Umriss::Finger, weit: 0.85, plan: 0.1, gruen: 0.3,
                ringe: &[(0.55, &[(V::Vorstadt, 1.0)]), (1.0, &[(V::Eigen20, 1.0), (V::Gruen, 1.0), (V::Villen, 0.5)])], quoten: &[(V::Gewerbe, 0.03)], ..KLEIN },
            O::Bergstadt => Gesicht { farben: welt(r, &[HOLZ, GRAU]), alt: (2, 3), block: (2, 2), kern: 1.0, korn: 0.9, umriss: Umriss::Finger, weit: 0.95, plan: 0.0, gruen: 0.1,
                ringe: &[(0.6, &[(V::Vorstadt, 1.4), (V::Eigen20, 1.0)]), (1.0, &[(V::Eigen20, 1.2), (V::Gruen, 1.0), (V::Wald, 0.8)])], quoten: &[(V::Gewerbe, 0.03)], ..KLEIN },
            // ---- avenues before a palace, villas along its park
            O::Residenz => Gesicht { farben: welt(r, &[GELB, OCKER]), alt: (3, 3), block: (3, 3), gleich: true, kern: 0.95, korn: 1.1, umriss: Umriss::Frei, weit: 0.95, plan: 0.95, gruen: 1.0,
                ringe: &[(0.62, &[(V::Block, 1.0)]), (1.0, &[(V::Villen, 2.0), (V::Gruen, 0.8), (V::Gartenstadt, 0.8)])], quoten: &[(V::Stadtpark, 0.05), (V::Gewerbe, 0.02)], ..KLEIN },
            // ---- a square of squares
            O::Planstadt => Gesicht { farben: welt(r, &[GRAU, LAUBE]), alt: (2, 2), block: (2, 2), gleich: true, kern: 1.75, umriss: Umriss::Eckig, weit: 0.78, plan: 1.0, gruen: 0.8,
                ringe: &[(1.0, &[(V::Gruen, 1.0), (V::Eigen20, 1.0)])], quoten: &[(V::Gewerbe, 0.04)], ..KLEIN },
            O::Festungsstadt => Gesicht { farben: welt(r, &[GELB, GRAU, OCKER]), alt: (2, 3), block: (2, 3), gleich: true, kern: 1.15, umriss: Umriss::Dicht, weit: 0.86, plan: 0.95, gruen: 0.4,
                ringe: &[(0.86, &[(V::Gruen, 1.0)]), (1.0, &[(V::Eigen20, 1.0), (V::Gruen, 1.0)])], quoten: &[(V::Gewerbe, 0.05)], ..KLEIN },
            // ---- warehouses along the quay, brick
            O::Hafenstadt => Gesicht { farben: welt(r, &[BACKSTEIN, BUNT]), alt: (3, 4), block: (3, 3), kern: 0.9, korn: 0.95, umriss: Umriss::Band(1.9), weit: 0.95, plan: 0.4, gruen: 0.15,
                ringe: &[(0.55, &[(V::Gruenderzeit, 1.0), (V::Arbeiter, 0.8)]), (1.0, &[(V::Arbeiter, 1.4), (V::Reihen, 0.8), (V::Eigen20, 0.6)])], quoten: &[(V::Speicher, 0.10), (V::Hafen, 0.14), (V::Gewerbe, 0.05)], ..KLEIN },
            // ---- a mine and the rows of those who work in it
            O::Zechenstadt => Gesicht { farben: welt(r, &[RUSS, BACKSTEIN]), alt: (2, 2), block: (3, 3), kern: 0.6, umriss: Umriss::Frei, weit: 1.0, plan: 0.6, gruen: 0.1,
                ringe: &[(0.42, &[(V::Arbeiter, 1.6), (V::Gruenderzeit, 0.8)]), (1.0, &[(V::Arbeiter, 1.6), (V::Kolonie, 1.6), (V::Gruen, 0.5)])], quoten: &[(V::Industrie, 0.10), (V::Gewerbe, 0.05)], ..KLEIN },
            // ---- a works and the estate it built, every house from one drawing
            O::Werkstadt => Gesicht { farben: welt(r, &[BACKSTEIN, RUSS]), alt: (3, 3), block: (3, 3), gleich: true, kern: 0.55, umriss: Umriss::Eckig, weit: 0.9, plan: 1.0, gruen: 0.5,
                ringe: &[(1.0, &[(V::Kolonie, 2.4), (V::Reihen, 1.0), (V::Gruen, 0.3)])], quoten: &[(V::Industrie, 0.08), (V::Zeilen, 0.08)], ..KLEIN },
            O::Eisenbahnstadt => Gesicht { farben: welt(r, &[RUSS, BACKSTEIN, GRAU]), alt: (2, 3), block: (3, 4), kern: 0.75, umriss: Umriss::Band(1.7), weit: 0.98, plan: 0.7, gruen: 0.2,
                ringe: &[(0.55, &[(V::Gruenderzeit, 1.4), (V::Arbeiter, 1.0)]), (1.0, &[(V::Arbeiter, 1.6), (V::Zeilen, 0.5), (V::Reihen, 0.8)])], quoten: &[(V::Gewerbe, 0.10), (V::Industrie, 0.08)], ..KLEIN },
            // ---- white hotels, villas among trees
            O::Kurort => Gesicht { farben: welt(r, &[WEISS, LAUBE]), alt: (3, 4), block: (4, 4), kern: 0.6, korn: 1.1, umriss: Umriss::Frei, weit: 0.92, plan: 0.2, gruen: 1.0,
                ringe: &[(0.42, &[(V::Hotels, 1.0), (V::Villen, 0.6)]), (1.0, &[(V::Villen, 2.4), (V::Wald, 0.9), (V::Stadtpark, 0.4)])], quoten: &[(V::Hotels, 0.09), (V::Stadtpark, 0.08)], ..KLEIN },
            // ---- colleges round their lawns
            O::Universitaetsstadt => Gesicht { farben: welt(r, &[SANDSTEIN, BACKSTEIN]), alt: (2, 3), block: (3, 3), kern: 0.95, umriss: Umriss::Dicht, weit: 0.9, plan: 0.3, gruen: 0.9,
                ringe: &[(0.6, &[(V::Hoefe, 0.8), (V::Vorstadt, 1.4)]), (1.0, &[(V::Villen, 0.9), (V::Eigen20, 1.0), (V::Gruen, 0.7)])], quoten: &[(V::Hoefe, 0.12), (V::Campus, 0.08), (V::Stadtpark, 0.05)], ..KLEIN },
            // ---- built at once after a war: bars and towers in the green
            O::Wiederaufbau => Gesicht { farben: PLATTE, alt: (3, 4), block: (4, 4), gleich: true, kern: 0.7, korn: 1.2, umriss: Umriss::Eckig, weit: 0.95, plan: 0.9, gruen: 0.7,
                ringe: &[(0.6, &[(V::Riegel, 1.0)]), (1.0, &[(V::Riegel, 3.0), (V::Gruen, 0.5)])], quoten: &[(V::Hochhaus, 0.10), (V::Einkauf, 0.03), (V::Gewerbe, 0.05)], ..KLEIN },
            O::Garnisonsstadt => Gesicht { farben: welt(r, &[GRAU, BACKSTEIN]), alt: (2, 3), block: (2, 3), kern: 0.8, umriss: Umriss::Frei, weit: 0.95, plan: 0.6, gruen: 0.4,
                ringe: &[(0.5, &[(V::Vorstadt, 1.0), (V::Gruenderzeit, 0.6)]), (1.0, &[(V::Eigen50, 1.0), (V::Zeilen, 1.0), (V::Reihen, 0.6)])], quoten: &[(V::Kasernen, 0.26), (V::Gewerbe, 0.03)], ..KLEIN },
            // ---- a cathedral, cloisters, their gardens
            O::Bischofsstadt => Gesicht { farben: welt(r, &[SANDSTEIN, OCKER]), alt: (2, 3), block: (2, 3), kern: 1.35, korn: 1.05, umriss: Umriss::Dicht, weit: 0.82, plan: 0.1, gruen: 0.6,
                ringe: &[(0.62, &[(V::Vorstadt, 1.0), (V::Gruen, 1.2)]), (1.0, &[(V::Villen, 0.6), (V::Eigen20, 0.8), (V::Gruen, 1.0)])], quoten: &[(V::Gewerbe, 0.02)], ..KLEIN },
            // ---- some villages, what has grown between them
            O::Doerferstadt => Gesicht { farben: welt(r, &[FACHWERK, BACKSTEIN]), alt: (2, 2), block: (2, 2), kern: 0.8, umriss: Umriss::Doerfer, weit: 1.0, plan: 0.0, gruen: 0.2,
                ringe: &[(0.5, &[(V::Eigen50, 1.0), (V::Eigen70, 1.0), (V::Eigen20, 0.6)]), (1.0, &[(V::Gruen, 2.0), (V::Eigen90, 0.8)])], quoten: &[(V::Gewerbe, 0.05)], ..KLEIN },
            // ---- circles round a green
            O::Gartenstadt => Gesicht { farben: LAUBE, alt: (2, 2), block: (2, 2), gleich: true, kern: 0.6, umriss: Umriss::Dicht, weit: 0.9, plan: 0.9, gruen: 1.0,
                ringe: &[(1.0, &[(V::Gartenstadt, 1.0)])], quoten: &[(V::Gewerbe, 0.05), (V::Gruen, 0.06)], ..KLEIN },
            _ => KLEIN,
        }
    }
}

const GROSS: Gesicht = Gesicht {
    farben: STEIN, alt: (3, 4), block: (4, 5), gleich: false, kern: 1.0, korn: 1.0, umriss: Umriss::Frei, weit: 1.0,
    ringe: &[(0.45, &[(V::Gruenderzeit, 1.0)]), (1.0, &[(V::Eigen20, 1.0), (V::Zeilen, 1.0), (V::Reihen, 1.0)])], quoten: &[], plan: 0.3, gruen: 0.5, neu: false,
};

fn stadt_gross(typ: Ortstyp, r: u8) -> Gesicht {
    use Ortstyp as O;
    match typ {
        // ---- towers of glass over broad streets
        O::Metropole => Gesicht { farben: MODERN, alt: (6, 8), block: (5, 6), gleich: true, kern: 1.45, korn: 1.1, plan: 0.9, gruen: 0.5,
            ringe: &[(0.24, &[(V::City, 1.0)]), (0.5, &[(V::Block, 1.0)]), (0.72, &[(V::Riegel, 1.0), (V::Zeilen, 1.0), (V::Gruenderzeit, 0.5)]), (1.0, &[(V::Reihen, 1.0), (V::Eigen90, 1.0), (V::Eigen70, 1.0), (V::Gruen, 0.4)])],
            quoten: &[(V::City, 0.05), (V::Hochhaus, 0.06), (V::Gewerbe, 0.06), (V::Einkauf, 0.02), (V::Campus, 0.03), (V::Stadtpark, 0.05), (V::Klinik, 0.012), (V::Industrie, 0.03)], ..GROSS },
        // ---- one great grid of equal blocks with cut corners, avenues across it
        O::Blockstadt => Gesicht { farben: welt(r, &[ZINK, STEIN, ZINK, OCKER]), alt: (4, 5), block: (5, 5), gleich: true, kern: 0.55, korn: 1.0, umriss: Umriss::Eckig, weit: 0.92, plan: 1.0, gruen: 1.0,
            ringe: &[(0.74, &[(V::Block, 1.0)]), (1.0, &[(V::Reihen, 1.0), (V::Villen, 0.6), (V::Gartenstadt, 0.7), (V::Zeilen, 0.6)])],
            quoten: &[(V::Stadtpark, 0.05), (V::Gewerbe, 0.05), (V::Industrie, 0.04), (V::Klinik, 0.012), (V::Campus, 0.02)], ..GROSS },
        O::Residenz => Gesicht { farben: GELB, alt: (3, 4), block: (4, 4), gleich: true, kern: 1.25, korn: 1.15, plan: 0.95, gruen: 1.0,
            ringe: &[(0.46, &[(V::Block, 1.0)]), (0.72, &[(V::Villen, 1.4), (V::Gruenderzeit, 1.0)]), (1.0, &[(V::Villen, 1.0), (V::Gartenstadt, 1.0), (V::Eigen20, 1.0), (V::Gruen, 0.7)])],
            quoten: &[(V::Stadtpark, 0.10), (V::Gewerbe, 0.03), (V::Campus, 0.03), (V::Klinik, 0.012)], ..GROSS },
        // ---- works on both sides of the tracks, rows of brick
        O::Werkstadt | O::Zechenstadt | O::Eisenbahnstadt => Gesicht { farben: RUSS, alt: (3, 3), block: (4, 4), kern: 0.6, plan: 0.6, gruen: 0.1,
            ringe: &[(0.3, &[(V::Gruenderzeit, 1.0), (V::Arbeiter, 0.4)]), (0.7, &[(V::Arbeiter, 1.8), (V::Kolonie, 0.9), (V::Gruenderzeit, 0.4)]), (1.0, &[(V::Kolonie, 1.6), (V::Arbeiter, 0.8), (V::Zeilen, 0.6), (V::Gruen, 0.5)])],
            quoten: &[(V::Industrie, 0.17), (V::Gewerbe, 0.08), (V::Klinik, 0.01), (V::Gruen, 0.05)], ..GROSS },
        O::Hafenstadt => Gesicht { farben: BACKSTEIN, alt: (4, 5), block: (4, 4), kern: 0.9, plan: 0.5, gruen: 0.3, umriss: Umriss::Band(1.5),
            ringe: &[(0.42, &[(V::Gruenderzeit, 1.0)]), (0.75, &[(V::Gruenderzeit, 0.8), (V::Arbeiter, 1.2), (V::Reihen, 0.5)]), (1.0, &[(V::Reihen, 1.0), (V::Zeilen, 0.8), (V::Eigen20, 1.0)])],
            quoten: &[(V::Speicher, 0.045), (V::Hafen, 0.13), (V::Industrie, 0.04), (V::Gewerbe, 0.06), (V::Klinik, 0.01), (V::Stadtpark, 0.03)], ..GROSS },
        // ---- an old free city: its centre is half of it, gardens round about
        O::Mauerstadt | O::Bischofsstadt | O::Marktstrasse | O::Burgstadt | O::Bergstadt | O::Universitaetsstadt => Gesicht {
            farben: match typ { O::Bischofsstadt => welt(r, &[SANDSTEIN, OCKER]), O::Universitaetsstadt | O::Burgstadt => SANDSTEIN, O::Bergstadt => HOLZ, O::Marktstrasse => BUNT, _ => welt(r, &[FACHWERK, FACHWERK, BUNT]) },
            alt: (3, 4), block: (3, 4), kern: 1.85, korn: 0.95, umriss: Umriss::Finger, weit: 0.96, plan: 0.1, gruen: 0.4,
            ringe: &[(0.34, &[(V::Vorstadt, 1.4), (V::Gruen, 0.4)]), (0.6, &[(V::Vorstadt, 0.4), (V::Eigen20, 0.8), (V::Villen, 1.2), (V::Gruen, 0.8)]), (1.0, &[(V::Eigen20, 0.9), (V::Villen, 1.0), (V::Gruen, 1.4), (V::Gartenstadt, 0.4)])],
            quoten: if typ == O::Universitaetsstadt { &[(V::Hoefe, 0.09), (V::Campus, 0.07), (V::Stadtpark, 0.05), (V::Gewerbe, 0.03)] } else { &[(V::Stadtpark, 0.03), (V::Gewerbe, 0.05), (V::Klinik, 0.01)] }, ..GROSS },
        // ---- bars and towers in the green, all looking the same way
        O::Wiederaufbau => Gesicht { farben: PLATTE, alt: (4, 6), block: (5, 5), gleich: true, kern: 0.8, korn: 1.25, umriss: Umriss::Eckig, weit: 0.95, plan: 0.95, gruen: 0.8,
            ringe: &[(0.7, &[(V::Riegel, 1.0)]), (1.0, &[(V::Riegel, 2.2), (V::Reihen, 0.8), (V::Gruen, 0.5)])],
            quoten: &[(V::Hochhaus, 0.12), (V::Platten, 0.08), (V::Einkauf, 0.025), (V::Gewerbe, 0.07), (V::Industrie, 0.04), (V::Klinik, 0.015), (V::Stadtpark, 0.05), (V::Campus, 0.03)], ..GROSS },
        O::Doppelstadt => Gesicht { farben: welt(r, &[OCKER, BUNT]), alt: (3, 4), block: (4, 4), kern: 1.0, umriss: Umriss::Doerfer, plan: 0.3, gruen: 0.7,
            ringe: &[(0.45, &[(V::Gruenderzeit, 1.0)]), (0.75, &[(V::Gruenderzeit, 0.5), (V::Vorstadt, 0.8), (V::Eigen20, 0.8)]), (1.0, &[(V::Eigen20, 1.0), (V::Villen, 0.9), (V::Gruen, 0.6)])],
            quoten: &[(V::Stadtpark, 0.05), (V::Gewerbe, 0.05), (V::Industrie, 0.03), (V::Klinik, 0.01)], ..GROSS },
        O::Festungsstadt | O::Planstadt => Gesicht { farben: welt(r, &[GRAU, OCKER]), alt: (3, 4), block: (4, 4), gleich: true, kern: 1.5, plan: 0.95, gruen: 0.7,
            umriss: if typ == O::Planstadt { Umriss::Eckig } else { Umriss::Dicht }, weit: 0.94,
            ringe: &[(0.5, &[(V::Block, 1.0)]), (1.0, &[(V::Block, 0.5), (V::Reihen, 0.8), (V::Eigen20, 1.0), (V::Gruen, 0.6)])],
            quoten: &[(V::Stadtpark, 0.04), (V::Gewerbe, 0.05), (V::Industrie, 0.03), (V::Klinik, 0.01)], ..GROSS },
        // ---- many villages that have become one city
        O::Doerferstadt | O::Gartenstadt | O::Kurort => Gesicht { farben: if typ == O::Kurort { WEISS } else { LAUBE }, alt: (2, 3), block: (3, 3), kern: 0.6, umriss: Umriss::Doerfer, plan: 0.0, gruen: 0.6,
            ringe: &[(0.45, &[(V::Eigen20, 1.0), (V::Gartenstadt, 1.0), (V::Reihen, 0.7)]), (0.8, &[(V::Eigen50, 1.0), (V::Eigen70, 1.0), (V::Gruen, 0.7)]), (1.0, &[(V::Gruen, 1.6), (V::Wald, 0.6), (V::Eigen90, 0.8)])],
            quoten: &[(V::Gewerbe, 0.05), (V::Industrie, 0.03), (V::Stadtpark, 0.03), (V::Klinik, 0.01), (V::Einkauf, 0.015)], ..GROSS },
        _ => GROSS,
    }
}

/// one colour of some, by chance
pub fn einer(m: Toene, r: &mut Rng) -> u8 {
    let n = m.count_ones().max(1);
    let k = (r.next_u64() >> 24) as u32 % n;
    (0..16u8).filter(|i| m >> i & 1 == 1).nth(k as usize).unwrap_or(0)
}

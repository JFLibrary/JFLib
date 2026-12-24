// gemeinsam -- (L3, B1; docs/LEISTUNG_PLAN.md) materials that share their relief and their roughness (modeltool DATEI.jfs --gemeinsam)
//
// Every material of a script asks the generator for three pictures of its own: colour, normals, and occlusion with roughness and metal.
// Of a vehicle's surfaces (paint, steel, rubber, canvas, ...) the last two say nothing about the colour: they come from the kind of
// surface, a seed, and from numbers that only stretch them.  With --gemeinsam a material keeps its colour picture for itself and takes
// the other two from a few that all vehicles share:
//
//   normals     per kind and one of a few seeds (Regel::samen), all as steep as the flat materials of that kind come (Regel::steil; a steeper one keeps its
//               own steepness).  The metres of the tile and the script's `relief` only tilt the slopes: they become the material's normal scale
//               (glTF: scale), always at most 1, so a flat relief comes from a picture that uses more of its eight bits than its own did.
//               Three kinds show the wear in the relief too (paint burnt off, plaster flaked off, how deep a crack goes), softly: in quarters
//   roughness   the same seed; the wear here is an amount (how much rougher dust makes a place, not where it lies): in quarters too; what
//               the script says about the roughness becomes the material's factor over the next step above it; the tile in steps of two
//               (it only sets how wide the occlusion of a hollow reaches)
//   colour      its own, with its own wear, as before, but what the relief and the roughness show too (the grain of the steel, dust, a
//               crack in the wood) lies where the shared pictures have it (TexSpec::korn).  A camouflage's patches, soot, ash, the dirt
//               on cloth keep the script's seed: they stay where they were
//
// The same demand gives the same bytes, so the bake keeps one file (teilen.rs) and the game one texture.  Kinds that are not in REGELN
// (plants, cut-outs, ground, masonry, sheet metal whose ribs are measured in metres), and tiles that are not square, stay as they are; and
// without --gemeinsam everything does.

use alloc::format;
use alloc::string::String;

use crate::host::Model;
use crate::texgen::TexSpec;

/// how many seeds the shared pictures of a kind have; of burnt steel, whose seed one sees most (where paint is left on it), and whose first
/// four leave more of it than the wrecks' own seeds do, on average (0.51 against 0.44 of the surface; the first eight 0.44)
const SAMEN: u64 = 4;
const SAMEN_BRAND: u64 = 8;
/// the steps of the tile and of the roughness: each this many times the one below it; of the wear
const KACHEL: f64 = 2.0;
const RAUHEIT: f64 = 1.25;
const AB: f64 = 0.25;

/// what the wear does to a kind's relief and roughness
#[derive(Clone, Copy, PartialEq)]
enum Ab {
    /// nothing
    Nichts,
    /// it says how much of the roughness comes from dust, rust or tarnish
    Rauheit,
    /// the relief shows it
    Relief,
}

pub(crate) struct Regel {
    pub(crate) kind: &'static str,
    /// the kind whose relief and roughness it has
    wie: &'static str,
    ab: Ab,
    pub(crate) samen: u64,
    /// the relief over the metres of the tile the shared normals have (a steeper material keeps its own: teilen)
    steil: f64,
    /// the roughness in the middle (texgen: Px::r)
    rau: f64,
}

const fn regel(kind: &'static str, wie: &'static str, ab: Ab, steil: f64, rau: f64) -> Regel {
    Regel { kind, wie, ab, samen: SAMEN, steil, rau }
}

/// the kinds that share, and what their relief and their roughness hang on (texgen.rs, texgen_munster.rs; the check in
/// selftest_gemeinsam.rs measures it)
pub(crate) const REGELN: &[Regel] = &[
    regel("paint", "paint", Ab::Rauheit, 16.0, 0.53),
    regel("armor_paint", "armor_paint", Ab::Rauheit, 4.0, 0.68),
    regel("camo_nato", "armor_paint", Ab::Rauheit, 4.0, 0.68),
    regel("cast_iron", "cast_iron", Ab::Rauheit, 8.0, 0.61),
    regel("zinc", "zinc", Ab::Rauheit, 16.0, 0.58),
    regel("brass", "brass", Ab::Rauheit, 16.0, 0.32),
    regel("leather", "leather", Ab::Rauheit, 2.0, 0.59),
    Regel { samen: SAMEN_BRAND, ..regel("burnt", "burnt", Ab::Relief, 2.0, 0.93) },
    regel("plaster", "plaster", Ab::Relief, 4.0, 0.90),
    regel("oak", "oak", Ab::Relief, 2.0, 0.82),
    regel("linen", "linen", Ab::Nichts, 4.0, 0.90),
    regel("rubber", "rubber", Ab::Nichts, 1.0, 0.85),
];

/// what a material that shares asks the generator for: a demand per picture, and what the material makes of them
#[derive(Clone, Debug, PartialEq)]
pub struct Geteilt {
    pub farbe: TexSpec,
    pub relief: TexSpec,
    pub rau: TexSpec,
    pub normal_scale: f64,
    pub roughness: f64,
}

/// the smallest power of `f` that is not below x (only * and /: the same on every target)
fn stufe(x: f64, f: f64) -> f64 {
    let mut k = 1.0;
    while k < x * (1.0 - 1e-9) {
        k *= f;
    }
    while k / f >= x * (1.0 - 1e-9) {
        k /= f;
    }
    k
}

/// how a material shares its relief and its roughness (None: it does not, its pictures are its own)
pub fn teilen(t: &TexSpec) -> Option<Geteilt> {
    let r = REGELN.iter().find(|r| r.kind == t.kind)?;
    let steil = t.relief / t.tile[0];
    if t.tile[0] != t.tile[1] || !(steil > 0.0) || t.korn.is_some() {
        return None;
    }
    // (far enough apart that a noise of one of them is never another noise of the next: the generator tells them apart by the lower bits)
    let same = 64 * (1 + t.seed % r.samen);
    let ab = (geom::math::floor(t.wear / AB + 0.5) * AB).clamp(0.0, 1.0);
    let farbe = TexSpec { korn: Some(same), ..t.clone() };
    let leer = TexSpec { seed: same, wear: if r.ab == Ab::Relief { ab } else { 0.0 }, tile: [1.0; 2], count: if r.kind == "linen" { t.count } else { 0 }, ..TexSpec::new(r.wie) };
    // (a picture much steeper than the material it stands for is not the same one far away: its small levels average unit vectors, a slope of
    // 0.6 comes out a quarter too flat.  So the shared ones stay below about 0.2, and what is steeper is as steep as it is)
    let s = if steil <= r.steil { r.steil } else { steil };
    let relief = TexSpec { relief: s, ..leer.clone() };
    // (texgen::generate_at: what a script says about the roughness, and a little of the kind's own unevenness)
    let mitte = |x: f64| x + 0.3 * (r.rau - 0.5);
    // (a step that would run into 1 loses its unevenness there and no factor brings it back: so rough a material keeps its own number)
    let rau0 = t.roughness.map(|x| {
        let o = stufe(x.max(0.01), RAUHEIT);
        if mitte(o) > 0.95 { x } else { o }
    });
    let rau = TexSpec { wear: if r.ab == Ab::Nichts { 0.0 } else { ab }, tile: [stufe(t.tile[0], KACHEL); 2], roughness: rau0, ..leer };
    let roughness = match (t.roughness, rau0) {
        (Some(x), Some(o)) => (mitte(x) / mitte(o)).clamp(0.0, 1.0),
        _ => 1.0,
    };
    Some(Geteilt { farbe, relief, rau, normal_scale: steil / s, roughness })
}

/// modeltool DATEI.jfs --werkstoffe [--gemeinsam]: a line per material with a generated texture: its name, the generator's key; where it
/// shares, the keys of its three pictures, the normal scale and the roughness factor
pub fn liste(m: &Model, gemeinsam: bool) -> String {
    let mut s = String::new();
    for (name, t) in m.materials.iter().filter_map(|m| m.texture.as_ref().map(|t| (&m.name, t))) {
        s.push_str(&match teilen(t).filter(|_| gemeinsam) {
            Some(g) => format!("{name}\t{}\t{}\t{}\t{}\t{}\n", g.farbe.key(), g.relief.key(), g.rau.key(), geom::fnum(g.normal_scale), geom::fnum(g.roughness)),
            None => format!("{name}\t{}\n", t.key()),
        });
    }
    s
}

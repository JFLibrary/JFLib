// bild_land/grund -- what grows on the open ground by itself: the numbers the land's map has for it (karte/malen.rs says what grows where), and the
// plants (render3d's plants: grass, tall grass, flowers, ferns, bilberries, fallen leaves, heather, reeds)

use alloc::vec;
use alloc::vec::Vec;

use render3d::{Material, MaterialDesc, MaterialId, MeshData, MeshId, PlantKind, PlantLevel, Renderer};

use super::baeume::blatt;
use super::haeuser;
use crate::kraut;

/// (nothing of its own: an airfield, a place's grounds)
pub const W_KEINES: u8 = 0;
pub const W_WIESE: u8 = 1;
pub const W_WEIDE: u8 = 2;
pub const W_RAIN: u8 = 3;
pub const W_NADELN: u8 = 4;
pub const W_LAUB: u8 = 5;
pub const W_FARN: u8 = 6;
pub const W_BEEREN: u8 = 7;
pub const W_WALDGRAS: u8 = 8;
pub const W_BRUCH: u8 = 9;
pub const W_HEIDE: u8 = 10;
pub const W_MOOR: u8 = 11;
pub const W_ACKER: u8 = 12;
pub const W_BRACHE: u8 = 13;
pub const W_ALM: u8 = 14;
pub const W_FELS: u8 = 15;
pub const W_SCHILF: u8 = 16;
pub const W_WOLLGRAS: u8 = 17;
/// a field's crop (felder/pflanzen.rs: which one says the field)
pub const W_FRUCHT: u8 = 18;
/// heather that is not in bloom; dry grass on the heath
pub const W_HEIDEGRUEN: u8 = 19;
pub const W_HEIDEGRAS: u8 = 20;
/// low shrubs with flowers over them: a garden's bed
pub const W_BEET: u8 = 21;

// ---- what grows by itself

/// fallen leaves: `zahl` of them within `weit` of the middle, each so long, bent along its rib, a little off the ground
fn streu(r: &mut Renderer, zahl: usize, weit: f32, lang: f32, salz: u32) -> gpu::Result<MeshId> {
    use landstrich::math::{cos, sin};
    let mut m = crate::bild_weite::Netz::default();
    for i in 0..zahl as u32 {
        let w = |k: u32| haeuser::form::wuerfel(salz * 977 + i, 830 + k);
        let (d, q, dreh, lb) = (weit * landstrich::math::sqrt(w(0)), core::f32::consts::TAU * w(1), core::f32::consts::TAU * w(2), lang * (0.75 + 0.5 * w(3)));
        let (x, z, y) = (d * cos(q), d * sin(q), 0.006 + 0.028 * w(4));
        let (c, s, auf) = (cos(dreh), sin(dreh), 0.6 * (w(5) - 0.4));
        let (bx, bz) = (-s * 0.52 * lb, c * 0.52 * lb);
        let k = m.0.len() as u32;
        // (its two ends, its two sides, which stand up a little)
        m.0.extend([[x - c * lb, y, z - s * lb], [x + c * lb, y + auf * lb, z + s * lb], [x + bx, y + 0.30 * lb, z + bz], [x - bx, y + 0.22 * lb, z - bz]]);
        m.1.extend([[0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.35 * s, 0.9, -0.35 * c], [-0.35 * s, 0.9, 0.35 * c]]);
        m.2.extend([[0.5, 0.5]; 4]);
        m.3.extend([k, k + 2, k + 1, k, k + 1, k + 3]);
    }
    super::netz_hin(r, &m)
}

/// cards with a field of the twigs' picture on them, each from its foot outwards: (its turn, how far it leans, length, breadth)
fn faecher(r: &mut Renderer, feld: u8, zahl: usize, laenge: f32, breite: f32, neigt: [f32; 2], stuecke: usize, salz: u32) -> gpu::Result<MeshId> {
    use landstrich::math::{cos, sin};
    let w = |k: usize, q: u32| haeuser::form::wuerfel(salz * 97 + k as u32, 60 + q);
    let (mut p, mut n, mut uv, mut ix): (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) = Default::default();
    for k in 0..zahl {
        let a = (k as f32 + 0.6 * w(k, 0)) / zahl as f32 * core::f32::consts::TAU;
        let l = laenge * (0.75 + 0.45 * w(k, 1));
        let auf = neigt[0] + (neigt[1] - neigt[0]) * w(k, 2);
        let o = p.len() as u32;
        for s in 0..=stuecke {
            let t = s as f32 / stuecke as f32;
            // (it arches: steep at its foot, level or hanging at its end)
            let (weg, y) = (l * (0.35 * t + 0.65 * t * t) * cos(auf), l * (sin(auf) + 0.35) * (t - 0.62 * t * t));
            let (c, si) = (cos(a), sin(a));
            for q in [-0.5f32, 0.5] {
                let b = q * breite * l / laenge;
                p.push([c * weg - si * b, y - 0.10 * b.abs() * t, si * weg + c * b]);
                n.push([0.35 * c, 0.9, 0.35 * si]);
                uv.push([(feld % 4) as f32 * 0.25 + 0.25 * (0.02 + 0.96 * (q + 0.5)), (feld / 4) as f32 * 0.25 + 0.25 * (0.98 - 0.96 * t)]);
            }
        }
        for s in 0..stuecke as u32 {
            let i = o + 2 * s;
            ix.extend([i, i + 1, i + 3, i, i + 3, i + 2]);
        }
    }
    r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix })
}

/// the kinds of plants of the region; `blaetter`: a material with the twigs' picture
pub fn kraut_arten(r: &mut Renderer, blaetter: MaterialId) -> gpu::Result<Vec<PlantKind>> {
    let stoff = |r: &mut Renderer, c: [f32; 3]| -> gpu::Result<MaterialId> {
        let mut d = MaterialDesc::new(Material { roughness: 0.95, ..Material::color(c[0], c[1], c[2]) });
        d.double_sided = true;
        r.add_material_desc(&d)
    };
    let auf = |v: &[u8]| v.iter().fold(0u32, |s, k| s | 1 << k);
    let (weiss, stiele) = (stoff(r, [1.0; 3])?, stoff(r, [0.12, 0.17, 0.05])?);
    let mut out = Vec::new();
    // ---- grass: short and close; on pastures, verges, in the light of a wood
    let (nah, mitte, weit) = (kraut::halme(r, 16, 0.17, 0.26, 0.010, 3, 301)?, kraut::halme(r, 8, 0.18, 0.26, 0.020, 2, 302)?, kraut::halme(r, 5, 0.20, 0.27, 0.040, 1, 303)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 8.0), PlantLevel::new(&[(mitte, weiss)], 26.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.27);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.26, 0.97, 13.0, 120.0, 2.7);
    // (what grows where says the land's map alone, on the airfields too)
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], -1.0, 0.0, 1.3);
    (a.size, a.sway, a.foot, a.soft) = ([0.55, 1.25], 0.12, 0.55, 0.65);
    (a.toned, a.tints, a.through, a.ground, a.seed) = (0.8, [[0.40, 0.52, 0.21], [0.68, 0.71, 0.385]], 0.5, 0.92, 401);
    a.on = auf(&[W_KEINES, W_WEIDE, W_RAIN, W_WIESE, W_BRACHE, W_ALM, W_WALDGRAS]);
    out.push(a);
    // ---- tall grass with its ears: meadows before they are mown, clearings
    let (nah, mitte, weit) = (kraut::halme(r, 13, 0.20, 0.62, 0.012, 4, 311)?, kraut::halme(r, 7, 0.22, 0.62, 0.026, 2, 312)?, kraut::halme(r, 5, 0.26, 0.60, 0.050, 1, 313)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 9.0), PlantLevel::new(&[(mitte, weiss)], 32.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.62);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.36, 0.96, 20.0, 190.0, 2.6);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], -1.0, 0.0, 1.3);
    (a.size, a.sway, a.foot, a.soft) = ([0.50, 1.15], 0.28, 0.55, 0.6);
    (a.toned, a.tints, a.through, a.ground, a.shadow, a.seed) = (0.8, [[0.47, 0.59, 0.27], [1.02, 0.86, 0.58]], 0.5, 0.92, Some(2), 411);
    (a.patch, a.patches) = (15.0, 0.92);
    // (and the pale moor grass, the sedges of a carr, the grass of light woods)
    a.on = auf(&[W_WIESE, W_RAIN, W_BRACHE, W_WALDGRAS, W_BRUCH, W_FELS, W_WOLLGRAS]);
    out.push(a);
    // ---- flowers: daisies, buttercups, yarrow
    let (kopf, stiel) = kraut::blueten(r, 6, 0.16, 0.44, 0.045, 6, 321)?;
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(kopf, weiss), (stiel, stiele)], 0.0)], 0.44);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.75, 0.75, 20.0, 80.0, 1.9);
    (a.layers, a.from, a.to) = ([1.0; 4], -1.0, 0.0);
    (a.size, a.sway, a.foot, a.soft, a.patch, a.patches, a.seed) = ([0.6, 1.2], 0.20, 0.3, 0.7, 9.0, 0.62, 421);
    (a.tints, a.through, a.ground) = ([[0.78, 0.76, 0.66], [0.80, 0.52, 0.05]], 0.4, 0.75);
    a.on = auf(&[W_WIESE, W_ALM, W_BRACHE, W_RAIN, W_WOLLGRAS, W_BEET]);
    out.push(a);
    // ---- ferns: a funnel of fronds
    let (nah, weit) = (faecher(r, blatt::F_FARN, 9, 0.85, 0.34, [0.55, 1.05], 4, 331)?, faecher(r, blatt::F_FARN, 5, 0.90, 0.46, [0.5, 0.95], 2, 332)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, blaetter)], 16.0), PlantLevel::new(&[(weit, blaetter)], 0.0)], 0.6);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.95, 0.85, 26.0, 130.0, 1.8);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.4);
    (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.55, 1.15], 0.05, 0.30, 0.75, 0.6);
    (a.tints, a.through, a.ground, a.shadow, a.seed) = ([[0.80, 0.86, 0.76], [1.12, 1.10, 0.90]], 0.45, 0.8, Some(1), 431);
    (a.patch, a.patches) = (13.0, 0.80);
    a.on = auf(&[W_FARN]);
    out.push(a);
    // ---- bilberries and what else stays low and dark under trees
    let (nah, weit) = (faecher(r, blatt::F_BUSCH, 9, 0.36, 0.34, [0.75, 1.35], 2, 341)?, faecher(r, blatt::F_BUSCH, 4, 0.40, 0.48, [0.7, 1.2], 1, 342)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, blaetter)], 14.0), PlantLevel::new(&[(weit, blaetter)], 0.0)], 0.32);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.42, 0.95, 19.0, 110.0, 2.2);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.4);
    (a.size, a.sway, a.foot, a.soft) = ([0.55, 1.15], 0.03, 0.35, 0.75);
    (a.tints, a.through, a.ground, a.seed) = ([[0.66, 0.74, 0.62], [0.95, 0.95, 0.80]], 0.3, 0.85, 441);
    (a.patch, a.patches) = (9.0, 0.85);
    a.on = auf(&[W_BEEREN, W_BEET]);
    out.push(a);
    // ---- last year's leaves under beeches and oaks, right before the eye
    let (nah, weit) = (streu(r, 26, 0.36, 0.040, 351)?, streu(r, 9, 0.36, 0.062, 352)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 9.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 0.06);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.42, 1.0, 13.0, 48.0, 1.7);
    (a.layers, a.from, a.to, a.steepest) = ([1.0; 4], 0.0, 0.1, 1.4);
    (a.size, a.sway, a.foot, a.soft, a.upright) = ([0.7, 1.3], 0.0, 0.0, 0.5, 0.0);
    (a.tints, a.through, a.ground, a.seed) = ([[0.105, 0.058, 0.028], [0.300, 0.180, 0.085]], 0.15, 0.9, 451);
    a.on = auf(&[W_LAUB]);
    out.push(a);
    // ---- the heath's
    out.extend(super::heide::arten(r)?);
    // ---- reeds along still water
    let (nah, weit) = (kraut::schilf(r, 9, 0.30, 2.1, true, 3)?, kraut::schilf(r, 5, 0.32, 2.1, false, 4)?);
    let mut a = PlantKind::new(vec![PlantLevel::new(&[(nah, weiss)], 24.0), PlantLevel::new(&[(weit, weiss)], 0.0)], 2.2);
    (a.spacing, a.density, a.full, a.reach, a.grow) = (0.42, 0.95, 60.0, 420.0, 2.4);
    (a.layers, a.from, a.to, a.steepest, a.near) = ([1.0; 4], -1.0, 0.0, 0.9, 1.3);
    (a.size, a.sway, a.foot, a.soft, a.upright, a.lies) = ([0.62, 1.1], 0.55, 0.55, 0.25, 1.0, 0.9);
    (a.patch, a.patches, a.through, a.ground, a.shadow, a.seed) = (26.0, 0.80, 0.45, 0.35, Some(1), 471);
    a.tints = [[0.100, 0.150, 0.045], [0.235, 0.225, 0.095]];
    a.on = auf(&[W_SCHILF]);
    out.push(a);
    Ok(out)
}

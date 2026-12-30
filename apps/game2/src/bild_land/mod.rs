// bild_land -- the region of 100 x 60 km as one sees it (the crate landstrich says what lies where)
//
//   karte      the ground, from the wheel to the horizon: one terrain with one map from above on it, eleven levels about the eye
//   schlange   whatever has to be made is made in one order: what one would miss most first
//   mod        the land's heights (Quelle, render3d's terrain); squares of 1 km with what stands out from it from afar; the second airfield
//              (verdoppeln)
//   haeuser    the buildings, fences, things and trees of a place (haeuser/mod.rs: with squares of its own near by)
//   grund      what grows on the ground by itself
//   heide      what grows on the heath
//   erde       rubble and craters: what the ground's parts below have to know of them; schuttnetz their own surface near by and what lies on it
//              (schuttstoffe: of what), krater_land holes in what is paved, stuempfe trees that lost their crowns to it
//   umbau      when a square far away is made anew after its buildings were hit
//   feines     what is there only near by: squares of 250 m of their own
//   wege       streets, roads, tracks, railways, bridges (wege/mod.rs): near by meshes on the ground, beyond them the map shows them
//   felder     the crops' colours; near by their plants
//   wald       the woods' trees about the eye (wald/mod.rs); beyond them the ground itself is as high as their crowns; baeume the trees' models
//   wasser     rivers, streams, lakes: their surface; ufer: banks, shores, reeds, dams, locks, jetties
//
// The modules with meshes have their materials (`stoffe`) and put their part of a square into a Bau (`bauen`).  A mesh is there always, only near by, or
// as long as something finer is not (Wann).

pub mod baeume;
pub mod erde;
pub mod feines;
pub mod felder;
pub mod grund;
pub mod autos;
pub mod haeuser;
pub mod heide;
pub mod karte;
pub mod krater_land;
pub mod schlange;
pub mod brueckenmale;
pub mod schuttnetz;
pub mod schuttstoffe;
pub mod stuempfe;
pub mod ufer;
pub mod umbau;
pub mod vorwald;
pub mod wald;
pub mod wasser;
pub mod wege;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::flugplatz::{self, Land, OST};
use game2_core::zerstoerung::auflage::Auflage;
use game2_core::zerstoerung::Krater;
use game2_core::fluss;
use game2_core::munster::{self, stufe, Gelaende, HALB};
use landstrich::Landstrich;
use physics::math::{clamp, sqrt};
use physics::Vec3;
use render3d::{Detail, Instance, InstanceId, Material, MaterialDesc, MaterialId, MeshData, MeshId, MeshViews, PlantKind, Renderer, Sampling, Scene, TerrainHole, TerrainSource, TextureData, TextureRef, Transform};
use rt::sync::SpinLock;

use crate::bild_weite::{self as weite, Netz};
use schlange::{Art, Blick, Schlange, Strom, Zeitmass};

pub const KACHEL: f64 = 1000.0;
/// what stands out from the land within so far of the eye (the houses of a place: 10 m are a pixel there), gone beyond
const WEIT: f64 = 9500.0;
const FORT: f64 = 10_900.0;
/// the ways as meshes on the ground: there before one is so near, shown nearer than the second, gone beyond the third
const NAH: [f64; 3] = [700.0, 480.0, 950.0];
/// how long putting things up may take in a picture, right after a jump (µs)
const MASS: [u64; 2] = [2000, 9000];

pub(crate) const X0: f64 = (landstrich::X0 - landstrich::RAND) as f64;
pub(crate) const X1: f64 = (landstrich::X1 + landstrich::RAND) as f64;
pub(crate) const Z0: f64 = (landstrich::Z0 - landstrich::RAND) as f64;
pub(crate) const Z1: f64 = (landstrich::Z1 + landstrich::RAND) as f64;

/// a material: its module's number, its own in the module's list
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Stoff(pub u8, pub u8);

/// what a material is made of
pub struct Stoffbild {
    /// a square texture's side and its texels (RGBA, sRGB); 0: only the colour
    pub n: usize,
    pub rgba: Vec<u8>,
    /// linear, times the texture
    pub farbe: [f32; 3],
    pub rau: f32,
    pub beidseitig: bool,
    /// texels whose alpha is below a half are holes
    pub maske: bool,
    /// its alpha lets through what lies behind it (it is drawn after everything else, without a shadow)
    pub misch: bool,
    pub metall: f32,
    /// it takes the texture of this one of its module's list, which comes before it
    pub gleich: Option<usize>,
    /// a finer pattern on it near by
    pub fein: Option<Fein>,
    /// how rough (g) and how much metal (b) each place is, linear: a side, its texels
    pub glanz: Option<(usize, Vec<u8>)>,
    /// what of it shines in the evening (sRGB)
    pub licht: Option<(usize, Vec<u8>)>,
    /// it shines at any time (linear, before the exposure)
    pub leuchtet: [f32; 3],
    /// its normals (a side, its texels, linear)
    pub relief: Option<(usize, Vec<u8>)>,
    /// windows with rooms behind them: how many cells across and down (render3d's Rooms; the rooms' sheet: haeuser/raeume.rs)
    pub raeume: Option<[u32; 2]>,
}

/// a finer pattern over a texture (render3d's Detail): n x n texels of colour (linear, a half changes nothing) and of normals
pub struct Fein {
    pub n: usize,
    pub farbe: Vec<u8>,
    pub normal: Vec<u8>,
    /// how many times it goes into the texture
    pub mal: f32,
    pub stark: f32,
    /// from here to there it fades (m)
    pub bis: [f32; 2],
}

impl Stoffbild {
    pub fn bild(n: usize, rgba: Vec<u8>) -> Stoffbild {
        Stoffbild { n, rgba, ..Stoffbild::farbe([1.0; 3], 0.95) }
    }

    pub fn farbe(farbe: [f32; 3], rau: f32) -> Stoffbild {
        Stoffbild { n: 0, rgba: Vec::new(), farbe, rau, beidseitig: false, maske: false, misch: false, metall: 0.0, gleich: None, fein: None, glanz: None, licht: None, leuchtet: [0.0; 3], relief: None, raeume: None }
    }

    /// with the texture of number `nr` of its list
    pub fn wie(nr: usize) -> Stoffbild {
        Stoffbild { gleich: Some(nr), ..Stoffbild::farbe([1.0; 3], 0.9) }
    }

    /// n x n texels from a colour (sRGB 0 .. 1) at (u, v), v upwards
    pub fn malen(n: usize, f: impl Fn(f64, f64, usize, usize) -> [f64; 3]) -> Stoffbild {
        let mut p = vec![255u8; n * n * 4];
        for y in 0..n {
            for x in 0..n {
                let c = f((x as f64 + 0.5) / n as f64, 1.0 - (y as f64 + 0.5) / n as f64, x, y);
                for (q, c) in c.into_iter().enumerate() {
                    p[(y * n + x) * 4 + q] = (clamp(c, 0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            }
        }
        Stoffbild::bild(n, p)
    }
}

/// the modules' materials, in the order of their numbers
pub(crate) const STOFFE: [fn() -> Vec<Stoffbild>; 10] = [haeuser::stoffe, wege::stoffe, autos::stoffe::stoffe, haeuser::fensterstoffe, wasser::stoffe, haeuser::fassaden_a, haeuser::fassaden_b, haeuser::gruende, haeuser::stoffe_anlagen::stoffe, schuttstoffe::stoffe];

/// when a mesh of a square is shown
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wann {
    Immer,
    /// only near by, on the ground itself: from afar the map shows it
    Nah,
    /// as long as the buildings of its kilometre are not there in the nearer stage (haeuser/zellen.rs)
    Weit,
}

pub type Teil = (Stoff, Wann, Netz);

/// the open ground, near an airfield its map's
pub fn offen(l: &'static Landstrich, x: f64, z: f64) -> f64 {
    let u = x - flugplatz::platz(x);
    if u.abs().max(z.abs()) < 2500.0 { munster::fern(Some(Land(l)), x, z) } else { l.offen(x as f32, z as f32) as f64 }
}

/// how far beyond the region's edge (m; less than 0: inside)
pub(crate) fn hinaus(x: f64, z: f64) -> f64 {
    (X0 - x).max(x - X1).max(Z0 - z).max(z - Z1)
}

/// so far beyond the edge the ground is what it is at the edge (nobody comes farther: the game turns one round), from there on there are hills
const DRAUSSEN: [f64; 2] = [4300.0, 11_000.0];

/// beyond the region's edge the land goes on as it is at its edge: the nearest place inside; far out not along straight lines any more
pub(crate) fn im_land(x: f64, z: f64) -> [f64; 2] {
    let d = hinaus(x, z);
    let (mut x, mut z) = (x, z);
    if d > DRAUSSEN[0] {
        let k = 2600.0 * stufe(DRAUSSEN[0], 3.0 * DRAUSSEN[1], d);
        let (a, b) = ((x / 9000.0) as f32, (z / 9000.0) as f32);
        x += k * (landstrich::noise::grad(a, b, 0x51A1) + 0.4 * landstrich::noise::grad(3.1 * a, 3.1 * b, 0x51A2)) as f64;
        z += k * (landstrich::noise::grad(a, b, 0x51A3) + 0.4 * landstrich::noise::grad(3.1 * a, 3.1 * b, 0x51A4)) as f64;
    }
    [clamp(x, X0, X1 - 0.5), clamp(z, Z0, Z1 - 0.5)]
}

/// far beyond the edge a range of hills stands before the sky, with gaps: how high it is (m), 0 on the first 13 km
pub(crate) fn kamm(salz: u32, x: f64, z: f64) -> f32 {
    let d = hinaus(x, z);
    if d < 13_000.0 {
        return 0.0;
    }
    let n = |je: f64, s: u32| landstrich::noise::grad((x / je) as f32, (z / je) as f32, salz ^ s);
    let grat = |v: f32| { let v = (1.0 - 1.7 * v.abs()).max(0.0); v * v };
    let da = stufe(-0.30, 0.25, n(31_000.0, 0x7E1) as f64 + 0.15) * stufe(13_000.0, 27_000.0, d);
    da as f32 * (150.0 + 430.0 * grat(n(11_000.0, 0x7E2)) + 210.0 * grat(n(4300.0, 0x7E3)) + 60.0 * n(1700.0, 0x7E4))
}

/// the ground out there: `rand`: at the nearest place inside (`innen`)
fn draussen(l: &Landstrich, x: f64, z: f64, innen: [f64; 2], rand: f64) -> f64 {
    let d = hinaus(x, z);
    if d <= DRAUSSEN[0] {
        return rand;
    }
    // (the sea stays the sea)
    let meer = l.wasser.see_nr(innen[0] as f32, innen[1] as f32).filter(|s| l.wasser.seen[s.1 as usize].art == landstrich::seen::Seeart::Meer).map_or(1.0, |s| stufe(0.0, 1500.0, s.0 as f64));
    let n = |je: f64, s: u32| landstrich::noise::grad((x / je) as f32, (z / je) as f32, l.salz ^ s) as f64;
    let huegel = 55.0 + 38.0 * n(5200.0, 0x7D1) + 17.0 * n(1900.0, 0x7D2) + 6.0 * n(700.0, 0x7D3) + kamm(l.salz, x, z) as f64;
    rand + (huegel - rand) * meer * stufe(DRAUSSEN[0], DRAUSSEN[1], d)
}

/// the ground as it is, with beds and banks
pub fn boden(l: &'static Landstrich, x: f64, z: f64) -> f64 {
    munster::fern(Some(Land(l)), x, z)
}

// ---- the ground's heights

/// (public to bild_munster.rs) the ground as the renderer asks for it: both airfields' maps, the region between
pub struct Quelle {
    pub g: Arc<Gelaende>,
    pub erde: Arc<munster::Erde>,
    pub land: Land,
    /// the region's rubble and craters (Teile::getroffen)
    pub getroffen: Arc<SpinLock<Arc<erde::Stand>>>,
}

/// on what level the ground is as high as the woods on it are (16 m from point to point: one is a kilometre away; there the last trees end)
const KRONEN_AB: u32 = 4;

/// how high the woods' roof lies over the ground at a place for points `je` m apart: nothing where a clearing, a road, a field is that near
fn dachhoehe(l: &'static Landstrich, x: f64, z: f64, je: f64) -> f64 {
    let (fx, fz) = (x as f32, z as f32);
    if am_platz(x, z) {
        return platzdach(x - flugplatz::platz(x), z);
    }
    if let Some((wald, _)) = karte::malen::aussen(l.salz, fx, fz) {
        return 19.0 * wald as f64;
    }
    let d = l.fluren.decke(fx, fz);
    if !d.wald() {
        return 0.0;
    }
    let r = 0.36 * je.min(48.0) as f32;
    if [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)].iter().any(|q| !l.fluren.decke(fx + q.0, fz + q.1).wald()) || l.netz.nah(fx, fz, 0.0) < 3.0 + 0.2 * je.min(20.0) as f32 {
        return 0.0;
    }
    0.90 * landstrich::baeume::bestand(l, fx, fz, d).dach() as f64
}

/// the ground of a coarse level beside and in water: under its surface, or the straight faces between two banks would stand out of the river
fn unter_wasser(l: &'static Landstrich, x: f64, z: f64, je: f64, h: f64) -> f64 {
    let (fx, fz) = (x as f32, z as f32);
    let r = 0.75 * je.min(60.0) as f32;
    let mut h = h;
    if let Some([d, y, halb]) = l.wasser.fluss(fx, fz) && d < r && halb > 1.5 {
        h = h.min(y as f64 - 0.5 - 0.02 * je);
    }
    if let Some((d, y)) = l.wasser.see(fx, fz) && d < r {
        h = h.min(y as f64 - 0.5 - 0.03 * je);
    }
    h
}

impl Quelle {
    fn punkt(&self, treffer: Option<&erde::Stand>, level: u32, x: f64, z: f64) -> (f32, [u8; 4]) {
        let (wx, wz) = (x, z);
        let [x, z] = im_land(x, z);
        let u = x - flugplatz::platz(x);
        let r = u.abs().max(z.abs());
        let je = (1u64 << level) as f64;
        if r <= HALB {
            let (i, k) = (u as i64, z as i64);
            let (mut h, mut w) = self.g.bild(i, k);
            let m = (munster::N as i64 - 1) / 2;
            if self.erde.stand > 0 && u == x {
                let d = self.erde.an((i + m) as usize, (k + m) as usize);
                if d != 0.0 {
                    h += d;
                    let s = (d.abs() * 6.0).min(1.0);
                    for (a, b) in w.iter_mut().zip([0.0, 0.0, 110.0, 145.0]) {
                        *a = (*a as f32 + (b - *a as f32) * s) as u8;
                    }
                }
            }
            if level >= KRONEN_AB {
                h += platzdach(u, z) as f32;
            }
            // (its river: the same as for the region's)
            if level >= 2 && fluss::ufer(u, z, 0.75 * je).is_some_and(|q| !q.bach && q.d < 0.75 * je) {
                h = h.min((fluss::SPIEGEL - 0.5 - 0.02 * je) as f32);
            }
            return (h, w);
        }
        let l = self.land.0;
        let mut h = if level > KRONEN_AB && r > 3000.0 { l.feld.spline(x as f32, z as f32) as f64 } else { munster::fern(Some(self.land), x, z) };
        if [wx, wz] != [x, z] {
            h = draussen(l, wx, wz, [x, z], h);
        }
        if let Some(t) = treffer.filter(|_| level < erde::STUFEN) {
            h = t.boden(level, x, z, h);
        }
        if level >= 2 {
            h = unter_wasser(l, x, z, je, h);
            if r < 2000.0 && fluss::draussen(u, z).is_some_and(|q| q.d < 0.75 * je) {
                h = h.min(fluss::SPIEGEL - 0.5 - 0.02 * je);
            }
        }
        if level >= KRONEN_AB {
            h += dachhoehe(l, wx, wz, je);
        }
        // (what it is made of says the map; the layers are the airfields' own)
        (h as f32, if r < 2000.0 { self.g.boden(x, z) } else { [0, 255, 0, 0] })
    }
}

impl TerrainSource for Quelle {
    fn samples(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, heights: &mut [f32], weights: &mut [[u8; 4]]) {
        let s = 1i64 << level;
        let (w, h) = (w as usize, h as usize);
        let t = self.getroffen.lock().clone();
        let (a, b) = (((x0 * s) as f64, (z0 * s) as f64), (((x0 + w as i64) * s) as f64, ((z0 + h as i64) * s) as f64));
        let t = (level < erde::STUFEN && t.trifft([a.0, a.1, b.0, b.1], 9.0)).then_some(&*t);
        let eins = |n: usize| self.punkt(t, level, ((x0 + (n % w) as i64) * s) as f64, ((z0 + (n / w) as i64) * s) as f64);
        // (shelled ground takes some times as long: a jet over a destroyed town asks for a thousand such places in every picture)
        let (ab, stueck) = if t.is_some() { (400, 192) } else { (1500, 512) };
        if w * h < ab {
            for n in 0..w * h {
                (heights[n], weights[n]) = eins(n);
            }
            return;
        }
        // (many: on every core, in pieces)
        let fertig = SpinLock::new(Vec::new());
        let _ = plat::parallel_for((w * h).div_ceil(stueck), &|p, _| {
            let v: Vec<(f32, [u8; 4])> = (p * stueck..((p + 1) * stueck).min(w * h)).map(eins).collect();
            fertig.lock().push((p, v));
        });
        for (p, v) in fertig.lock().drain(..) {
            for (q, (a, b)) in v.into_iter().enumerate() {
                (heights[p * stueck + q], weights[p * stueck + q]) = (a, b);
            }
        }
    }
}

// ---- meshes

/// room in the meshes' pools for what comes and goes while one plays (vertices, 16-bit, 32-bit indices: what the largest town of the region with the
/// land round it took, 6.7 million vertices, and a third more: game2 --messen laden, the pools' most; a jump from one great city to another holds both for a moment: 6.4 million 32-bit indices).  A full pool doubles: twice as much memory as it needs, and copying it holds a picture up
const PLATZ: [u32; 3] = [9_500_000, 26_000_000, 7_000_000];

/// the largest pieces of the land are about so large (vertices, 16-bit, 32-bit indices): while the pools have no room for one, nothing new goes up
const STUECK: [u32; 3] = [300_000, 900_000, 900_000];
/// ... in a town under fire: damaged houses, rubble and holes in streets together brought more than that in a single picture.  Then add_mesh doubled the
/// indices' pool to a gigabyte, the vertices' one found no room to grow any more, and most of the houses about him stayed whole for minutes
const STUECK_KAPUTT: [u32; 3] = [900_000, 2_700_000, 900_000];

/// what the vehicles, the area and the weapons take of the pools before the region comes (measured: game2 --speicher, "im Netzbecken")
/// Too little and a pool doubles while it loads: 2 GB beside 4; too much is not there for the rest meanwhile (2026-12-25: 31.3, 212.9 and 7.8 million with boats,
/// lorries and machines, a compact vertex (fuhrpark.rs) counting half; `--speicher` and every start print them, "Netzbecken vor dem Spiel")
const VORHER: [u32; 3] = [33_000_000, 215_000_000, 8_200_000];

/// before anything is loaded: the pools at once as large as they will be.  Growing by doubling needs the old buffer beside the new one: with the
/// region that no longer went into a card of 8 GB
pub fn platz_vorab(r: &mut Renderer) -> gpu::Result<()> {
    // (--leicht, for pictures: three vehicles instead of all of them)
    let v = if crate::flag("--leicht") { VORHER.map(|v| v / 6) } else { VORHER };
    r.reserve_meshes(v[0] + PLATZ[0], v[1] + PLATZ[1], v[2] + PLATZ[2])
}

/// the picture's threads share jobs (render3d Scene::set_hands: a new origin sends every instance anew, at a jet's speed every nine seconds)
fn haende(jobs: Vec<alloc::boxed::Box<dyn FnOnce() + Send + '_>>) {
    let v: Vec<rt::sync::SpinLock<Option<alloc::boxed::Box<dyn FnOnce() + Send + '_>>>> = jobs.into_iter().map(|f| rt::sync::SpinLock::new(Some(f))).collect();
    let _ = plat::parallel_for(v.len(), &|i, _| {
        let f = v[i].lock().take();
        if let Some(f) = f {
            f()
        }
    });
}

/// room for so many instances from the beginning
const INSTANZEN: u32 = 1_300_000;

/// after loading: the texture arrays cut to size, the pools as well, but with their room for the region (made now where VORHER was too little)
pub fn platz(r: &mut Renderer) -> gpu::Result<u64> {
    let frei = r.trim_to(PLATZ[0], PLATZ[1], PLATZ[2])?;
    let [(v, ..), (a, ..), (b, ..)] = r.pool_use();
    crate::out(&format!("  Netzbecken vor dem Spiel: {v}, {a}, {b}; dazu Platz für {PLATZ:?}\n"));
    r.reserve_meshes(v + PLATZ[0], a + PLATZ[1], b + PLATZ[2])?;
    Ok(frei)
}

/// a square's meshes while they are being made, about its middle
pub struct Bau {
    pub um: [f64; 2],
    pub teile: Vec<Teil>,
}

impl Bau {
    pub fn netz(&mut self, stoff: Stoff, wann: Wann) -> &mut Netz {
        let i = match self.teile.iter().position(|t| t.0 == stoff && t.1 == wann) {
            Some(i) => i,
            None => {
                self.teile.push((stoff, wann, Netz::default()));
                self.teile.len() - 1
            }
        };
        &mut self.teile[i].2
    }

    /// four corners in turn, their normal, their places in the texture
    pub fn viereck(&mut self, stoff: Stoff, wann: Wann, e: [Vec3; 4], n: Vec3, t: [[f64; 2]; 4]) {
        let um = self.um;
        let m = self.netz(stoff, wann);
        let k = m.0.len() as u32;
        for (p, t) in e.into_iter().zip(t) {
            m.0.push([(p.x - um[0]) as f32, p.y as f32, (p.z - um[1]) as f32]);
            m.1.push([n.x as f32, n.y as f32, n.z as f32]);
            m.2.push([t[0] as f32, t[1] as f32]);
        }
        m.3.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }
}

/// at each point of a line the way across it (a unit), so that pieces of it meet
pub fn quer(p: &[(f32, f32)], i: usize) -> [f64; 2] {
    let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
    let (x, z) = ((b.0 - a.0) as f64, (b.1 - a.1) as f64);
    let l = sqrt(x * x + z * z).max(1e-6);
    [z / l, -x / l]
}

/// the piece of a line from point i - 1 to i as a band: `y(place, share, side)`; in steps of at most `je` m, `felder` across
#[allow(clippy::too_many_arguments)]
pub fn band(b: &mut Bau, stoff: Stoff, wann: Wann, p: &[(f32, f32)], i: usize, halb: [f64; 2], je: f64, v0: f64, vm: f64, y: &dyn Fn(f64, f64, f64) -> f64) {
    let (a, e) = (p[i - 1], p[i]);
    let (qa, qe) = (quer(p, i - 1), quer(p, i));
    let (a, e) = ([a.0 as f64, a.1 as f64], [e.0 as f64, e.1 as f64]);
    let l = sqrt((e[0] - a[0]) * (e[0] - a[0]) + (e[1] - a[1]) * (e[1] - a[1]));
    let n = ((l / je) as usize + 1).min(64);
    let mut alt: Option<[Vec3; 2]> = None;
    for s in 0..=n {
        let t = s as f64 / n as f64;
        let mi = |u: f64, v: f64| u + (v - u) * t;
        let (q, h) = ([mi(qa[0], qe[0]), mi(qa[1], qe[1])], mi(halb[0], halb[1]));
        let m = [mi(a[0], e[0]), mi(a[1], e[1])];
        let neu = [-1.0, 1.0].map(|k| { let (x, z) = (m[0] + q[0] * h * k, m[1] + q[1] * h * k); Vec3::new(x, y(x, z, t), z) });
        if let Some(o) = alt {
            let (va, vb) = ((v0 + l * (s - 1) as f64 / n as f64) / vm, (v0 + l * t) / vm);
            b.viereck(stoff, wann, [o[0], o[1], neu[1], neu[0]], Vec3::Y, [[0.0, va], [1.0, va], [1.0, vb], [0.0, vb]]);
        }
        alt = Some(neu);
    }
}

/// what lies in each square of 1 km
#[derive(Default)]
pub struct Inhalt {
    /// (place, house), (place, ground), (place, tree), (place, fence), (place, thing)
    pub haeuser: Vec<(u32, u32)>,
    pub flaechen: Vec<(u32, u32)>,
    pub baeume: Vec<(u32, u32)>,
    pub zaeune: Vec<(u32, u32)>,
    pub dinge: Vec<(u32, u32)>,
    /// (edge, point) of Landstrich::wege: roads and streets; where they meet; where slip roads part from motorways; (track, point), bridges, tunnels (by their middles), level crossings
    pub wege: Vec<(u32, u32)>,
    pub knoten: Vec<u32>,
    pub zwickel: Vec<u32>,
    pub pfade: Vec<(u32, u32)>,
    pub bruecken: Vec<u32>,
    pub tunnel: Vec<u32>,
    /// (place, ramp)
    pub rampen: Vec<(u32, u32)>,
    /// bridges of the places' streets (Welt::plan)
    pub ortsbruecken: Vec<u32>,
    pub uebergaenge: Vec<u32>,
    pub felder: Vec<u32>,
    /// (river, point), (stream, point)
    pub stroeme: Vec<(u32, u32)>,
    pub baeche: Vec<(u32, u32)>,
    pub seen: Vec<u32>,
    /// places whose outline reaches in here
    pub umrisse: Vec<u32>,
}

impl Inhalt {
    /// nothing of a place stands here
    pub fn leer(&self) -> bool {
        self.haeuser.is_empty() && self.baeume.is_empty() && self.zaeune.is_empty() && self.dinge.is_empty()
    }
}

pub struct Welt {
    pub l: &'static Landstrich,
    /// the airfields' own ground (None, in tools: it is left out of the map)
    pub platz: Option<Arc<Gelaende>>,
    pub nx: i32,
    pub nz: i32,
    pub inhalt: Vec<Inhalt>,
    /// what the picture adds to the net of roads and streets (Landstrich::wege)
    pub plan: wege::linien::Netzplan,
    /// every track, the region's lines and the places' own
    pub schienen: wege::schienen::Schienen,
    /// banks and shores in pieces, pipes under roads, jetties
    pub ufer: ufer::Uferplan,
    /// boxes in which the ground is left out for tunnels
    pub tunnelloecher: Vec<render3d::TerrainHole>,
    /// by squares of feines.rs the bridges in them (number, one of a place's streets)
    pub feinbruecken: BTreeMap<(i32, i32), Vec<(u32, bool)>>,
    /// the boards with names on them
    pub tafeln: wege::tafeln::Tafeln,
    /// for each place what the picture has to know of it
    pub ortsbild: Vec<haeuser::Ortsbild>,
    /// the places by where their grounds reach (the crate's own index goes by their radius)
    pub orte: landstrich::Verzeichnis,
    /// the walls that were run over: place, wall, its piece (they change while one plays; whoever builds takes them as they are then)
    pub platt: SpinLock<Arc<alloc::collections::BTreeSet<(u16, u32, u32)>>>,
    /// what was knocked over beside the region's roads
    pub rand: SpinLock<Arc<game2_core::land_boden::Rand>>,
    /// the buildings that took damage (haeuser/kaputt.rs)
    pub schaden: SpinLock<Arc<haeuser::kaputt::Karte>>,
    /// trees that are not whole any more, as the map knows them
    pub kahl: SpinLock<Arc<stuempfe::Entkront>>,
    /// rubble and craters about the eye (shared with the terrain's Quelle)
    pub erde: Arc<SpinLock<Arc<erde::Stand>>>,
    /// what of a building lies on the ground before its walls (karte/garten.rs), as far as somebody asked
    pub platten: SpinLock<BTreeMap<game2_core::zerstoerung::HausNr, Arc<Vec<[(f32, f32); 4]>>>>,
    /// goes up after each change of `erde` or `schaden` that the map shows
    pub stempel: core::sync::atomic::AtomicU32,
}

impl Welt {
    pub fn neu(l: &'static Landstrich) -> Welt {
        let (nx, nz) = (((X1 - X0) / KACHEL) as i32, ((Z1 - Z0) / KACHEL) as i32);
        let mut w = Welt { l, platz: None, nx, nz, inhalt: (0..nx * nz).map(|_| Inhalt::default()).collect(), plan: wege::linien::Netzplan::neu(l), schienen: wege::schienen::Schienen::neu(l), ufer: ufer::Uferplan::default(), tunnelloecher: wege::tunnel::alle_loecher(l), feinbruecken: BTreeMap::new(), tafeln: wege::tafeln::Tafeln::neu(l), ortsbild: Vec::new(), orte: Default::default(), platt: SpinLock::new(Arc::default()), rand: SpinLock::new(Arc::default()), schaden: SpinLock::new(Arc::default()), kahl: SpinLock::new(Arc::default()), erde: Arc::new(SpinLock::new(Arc::default())), platten: SpinLock::new(BTreeMap::new()), stempel: core::sync::atomic::AtomicU32::new(0) };
        w.feinbruecken = wege::feinbruecken(l, &w.plan);
        w.ufer = ufer::Uferplan::neu(l, &w.plan);
        let nr = |x: f32, z: f32| {
            let (i, k) = (((x as f64 - X0) / KACHEL) as i32, ((z as f64 - Z0) / KACHEL) as i32);
            (k.clamp(0, nz - 1) * nx + i.clamp(0, nx - 1)) as usize
        };
        for (o, ort) in l.orte.iter().enumerate() {
            let o = o as u32;
            for (i, h) in ort.bestand.haeuser.iter().enumerate() {
                w.inhalt[nr(ort.x + h.x, ort.z + h.z)].haeuser.push((o, i as u32));
            }
            // (a ground, an outline: in every square it reaches into)
            let quadrate = |p: &[(f32, f32)]| {
                let k = landstrich::geo::kasten(p);
                let (a, b) = (nr(ort.x + k[0], ort.z + k[1]), nr(ort.x + k[2], ort.z + k[3]));
                let nx = nx as usize;
                (a / nx..=b / nx).flat_map(move |z| (a % nx..=b % nx).map(move |x| z * nx + x))
            };
            for (i, g) in ort.bestand.flaechen.iter().enumerate().filter(|g| g.1.ecken.len() > 2) {
                for q in quadrate(&g.ecken) {
                    w.inhalt[q].flaechen.push((o, i as u32));
                }
            }
            if ort.bestand.umriss.len() > 2 {
                for q in quadrate(&ort.bestand.umriss) {
                    w.inhalt[q].umrisse.push(o);
                }
            }
            for (i, b) in ort.bestand.baeume.iter().enumerate() {
                w.inhalt[nr(ort.x + b.x, ort.z + b.z)].baeume.push((o, i as u32));
            }
        }
        for (o, ort) in l.orte.iter().enumerate() {
            for (i, z) in ort.bestand.zaeune.iter().enumerate() {
                if let Some(p) = z.punkte.first() {
                    w.inhalt[nr(ort.x + p.0, ort.z + p.1)].zaeune.push((o as u32, i as u32));
                }
            }
            for (i, d) in ort.bestand.dinge.iter().enumerate() {
                w.inhalt[nr(ort.x + d.x, ort.z + d.z)].dinge.push((o as u32, i as u32));
            }
        }
        for (i, f) in l.fluren.felder.iter().enumerate() {
            let m = landstrich::geo::mitte(l.fluren.ecken(f));
            w.inhalt[nr(m.0, m.1)].felder.push(i as u32);
        }
        for (s, p) in l.fluren.pfade.iter().enumerate() {
            for (q, p) in p.punkte.windows(2).enumerate() {
                w.inhalt[nr(0.5 * (p[0].0 + p[1].0), 0.5 * (p[0].1 + p[1].1))].pfade.push((s as u32, q as u32 + 1));
            }
        }
        for (i, b) in l.netz.bruecken.iter().enumerate() {
            let m = b.linie[b.linie.len() / 2].0;
            w.inhalt[nr(m.0, m.1)].bruecken.push(i as u32);
        }
        for (o, ort) in l.orte.iter().enumerate() {
            for (i, r) in ort.bestand.rampen.iter().enumerate() {
                w.inhalt[nr(ort.x + r.x, ort.z + r.z)].rampen.push((o as u32, i as u32));
            }
        }
        for (i, t) in l.netz.tunnel.iter().enumerate() {
            let m = t.linie[t.linie.len() / 2].0;
            w.inhalt[nr(m.0, m.1)].tunnel.push(i as u32);
        }
        for (i, b) in w.plan.ortsbruecken.iter().enumerate() {
            let m = b.linie[b.linie.len() / 2].0;
            w.inhalt[nr(m.0, m.1)].ortsbruecken.push(i as u32);
        }
        for (i, u) in l.netz.uebergaenge.iter().enumerate() {
            w.inhalt[nr(u.ort.0, u.ort.1)].uebergaenge.push(i as u32);
        }
        for (n, k) in l.wege.kanten.iter().enumerate() {
            for (q, p) in k.punkte.windows(2).enumerate() {
                w.inhalt[nr(k.um.0 + 0.5 * (p[0].0 + p[1].0), k.um.1 + 0.5 * (p[0].1 + p[1].1))].wege.push((n as u32, q as u32 + 1));
            }
        }
        for (n, k) in l.wege.knoten.iter().enumerate().filter(|k| k.1.r > 0.0) {
            w.inhalt[nr(k.um.0 + k.p.0, k.um.1 + k.p.1)].knoten.push(n as u32);
        }
        for (n, z) in l.wege.zwickel.iter().enumerate() {
            let m = z[z.len() / 2][0].0;
            w.inhalt[nr(m.0, m.1)].zwickel.push(n as u32);
        }
        for (s, st) in l.wasser.stroeme.iter().enumerate() {
            for (q, p) in st.punkte.windows(2).enumerate() {
                w.inhalt[nr(0.5 * (p[0].0 + p[1].0), 0.5 * (p[0].1 + p[1].1))].stroeme.push((s as u32, q as u32 + 1));
            }
        }
        for (s, st) in l.wasser.baeche.iter().enumerate() {
            for (q, p) in st.punkte.windows(2).enumerate() {
                w.inhalt[nr(0.5 * (p[0].0 + p[1].0), 0.5 * (p[0].1 + p[1].1))].baeche.push((s as u32, q as u32 + 1));
            }
        }
        for (i, s) in l.wasser.seen.iter().enumerate() {
            w.inhalt[nr(s.x, s.z)].seen.push(i as u32);
        }
        let bilder = SpinLock::new(Vec::new());
        let _ = plat::parallel_for(l.orte.len(), &|n, _| {
            let b = haeuser::Ortsbild::neu(l, &l.orte[n]);
            bilder.lock().push((n, b));
        });
        let mut bilder = core::mem::take(&mut *bilder.lock());
        bilder.sort_unstable_by_key(|b| b.0);
        w.ortsbild = bilder.into_iter().map(|b| b.1).collect();
        w.orte = landstrich::Verzeichnis::neu(&l.orte.iter().map(|o| {
            let k = o.bestand.flaechen.iter().map(|f| &f.ecken).chain([&o.bestand.umriss]).flatten().fold([0.0f32; 4], |k, p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]);
            [o.x + k[0], o.z + k[1], o.x + k[2], o.z + k[3]]
        }).collect::<Vec<_>>());
        w
    }

    /// a square's corner
    pub fn ecke(&self, i: i32, k: i32) -> [f64; 2] {
        [X0 + i as f64 * KACHEL, Z0 + k as f64 * KACHEL]
    }

    pub fn rand(&self) -> Arc<game2_core::land_boden::Rand> {
        self.rand.lock().clone()
    }

    pub fn erde(&self) -> Arc<erde::Stand> {
        self.erde.lock().clone()
    }

    /// the ground under what spills out of a ruin: far lower where a crater is, so that the heap ends at its wall and nothing hangs over it
    pub fn boden_jetzt(&self, x: f64, z: f64) -> f64 {
        let e = self.erde();
        boden(self.l, x, z) + if e.leer() { 0.0 } else { 2.5 * (e.hub(x, z) as f64).min(0.0) }
    }

    pub fn an(&self, i: i32, k: i32) -> &Inhalt {
        &self.inhalt[(k * self.nx + i) as usize]
    }

    /// the meshes of a square: what stands out from the land, or (`nah`) the ways as they lie on it
    pub(crate) fn bauen(&self, i: i32, k: i32, nah: bool) -> ([f64; 2], Vec<Teil>) {
        let e = self.ecke(i, k);
        let mut b = Bau { um: [e[0] + 0.5 * KACHEL, e[1] + 0.5 * KACHEL], teile: Vec::new() };
        if !nah {
            haeuser::bauen(self, &mut b, i, k);
        }
        wege::bauen(self, &mut b, i, k);
        ufer::grob(self, &mut b, i, k);
        let um = b.um;
        let mut teile = b.teile;
        teile.retain(|t| !t.2.3.is_empty() && (t.1 == Wann::Nah) == nah);
        for t in &mut teile {
            // (faces without area, as at a gable's top, are nothing to turn)
            weite::richten(&mut t.2);
            if nah {
                krater_land::paarweise(&mut t.2);
            }
        }
        (um, teile)
    }
}

/// a place on one of the airfields' own maps: they draw themselves
pub fn am_platz(x: f64, z: f64) -> bool {
    (x - flugplatz::platz(x)).abs().max(z.abs()) < flugplatz::FLUR_AB
}

/// how high the crowns of an airfield's own woods are over the ground, from afar (`u`: from its middle)
fn platzdach(u: f64, z: f64) -> f64 {
    10.5 * stufe(0.45, 0.70, munster::wald(u, z))
}

/// a place on such a map itself, not in the wood round it: through that the region's road goes to the barracks
pub fn auf_karte(x: f64, z: f64) -> bool {
    (x - flugplatz::platz(x)).abs().max(z.abs()) < HALB
}

// ---- the squares in the scene

struct Kachel {
    /// its meshes: when each is shown, where it stands now
    teile: Vec<(MeshId, Stoff, Wann, Option<InstanceId>)>,
    um: [f64; 2],
}

impl Kachel {
    fn weg(self, r: &mut Renderer, s: &mut Scene) -> gpu::Result<()> {
        for (mesh, _, _, da) in self.teile {
            if let Some(id) = da {
                s.remove(id)?;
            }
            r.remove_mesh(mesh)?;
        }
        Ok(())
    }
}

/// squares of 1 km in the scene: those of what stands out from the land, those of the ways near by
struct Kacheln {
    da: BTreeMap<(i32, i32), Kachel>,
    strom: Strom<(u64, ([f64; 2], Vec<Teil>))>,
    /// squares that are no longer as they are to be, since when (µs): made anew, the old ones stay until then
    alt: BTreeMap<(i32, i32), u64>,
    /// the one that is going up: which, its meshes still to come, those that are up
    gerade: Option<((i32, i32), Vec<Teil>, Kachel)>,
    nah: bool,
}

pub struct Teile {
    welt: Arc<Welt>,
    stoffe: Vec<Vec<MaterialId>>,
    schlange: Schlange,
    karte: karte::Bodenkarte,
    kacheln: [Kacheln; 2],
    haeuser: haeuser::zellen::Zellen,
    fallen: haeuser::fallen::Fallen,
    autos: autos::Autos,
    /// rubble and craters: what the game says they are, what follows from it
    boden_jetzt: (Arc<Auflage>, Arc<Vec<Krater>>),
    schaden_jetzt: (u32, Arc<haeuser::kaputt::Karte>),
    erdwerk: erde::Erdwerk,
    umbau: umbau::Umbau,
    schuttnetz: schuttnetz::Schuttnetz,
    male: brueckenmale::Male,
    /// (for the measurements: --ohne-schutt) the ground's damage stays out of the picture
    ohne_schutt: bool,
    stuempfe: stuempfe::Stuempfe,
    loecher: krater_land::Loecher,
    waldung: wald::waldung::Waldung,
    /// all that grows in the region, the fields about the eye
    kraut: Vec<PlantKind>,
    beete: felder::beete::Beete,
    kleinkram: wald::kleines::Kleinkram,
    /// the young trees round the airfields' clearings (bild_munster.rs)
    pub vorwald: Option<vorwald::Vorwald>,
    /// (for the measurements) what the last picture's parts took (µs): map, squares, town, near things, waters, trees, crops and small things, waking
    /// the queue, what is shown, the rest
    pub zeiten: [u64; 10],

    /// the light's own exposure, what it is under trees (their product as it was set last)
    belichtung: [f32; 3],
    /// the materials with windows that shine in the evening, how much they do
    leuchten: Leuchten,
    /// (for the measurements) the longest a square's meshes took to be put up (µs)
    haelt: u64,
    /// the meshes' pools: elements, room (vertices, short and long indices)
    becken: [(u32, u32, u32); 3],
    /// the most of each pool there was in use
    becken_hoch: [u32; 3],
    /// (2026-12-24) the pools are full and could not grow: when that is tried again (µs), since when it is so (0: they have room)
    voll: [u64; 2],
    abend: f32,
    wasser: wasser::Karten,
    feines: feines::Feines,
    /// the tunnels' mouths where the ground is open now
    tunnelloecher: Vec<TerrainHole>,
    /// for the measurements: triangles in the squares that are there
    pub dreiecke: usize,
    /// the eye of the last picture, when that was, whether it jumped a little while ago (pictures)
    blick: Option<(Blick, u64)>,
    sprung: u32,
}

/// (for the measurements) counts what is missing: `da(n)` of the squares of `seite` m that reach within `weit` of the eye; how many within 1 km, 3 km, at all
pub(crate) fn zaehlen(auge: Vec3, seite: f64, weit: f64, hoch: f64, da: &dyn Fn((i32, i32)) -> bool) -> [usize; 3] {
    let mut out = [0; 3];
    for n in ringe(auge, weit, seite) {
        let (x, z) = (X0 + n.0 as f64 * seite, Z0 + n.1 as f64 * seite);
        let (p, q) = ((x - auge.x).max(auge.x - x - seite).max(0.0), (z - auge.z).max(auge.z - z - seite).max(0.0));
        let d = sqrt(p * p + q * q);
        if sqrt(d * d + hoch * hoch) < weit && !da(n) {
            out[2] += 1;
            out[1] += usize::from(d < 3000.0);
            out[0] += usize::from(d < 1000.0);
        }
    }
    out
}

/// the squares of `seite` m that may reach within `weit` of a place
pub(crate) fn ringe(auge: Vec3, weit: f64, seite: f64) -> impl Iterator<Item = (i32, i32)> {
    let n = (weit / seite) as i32 + 1;
    let (a, b) = (((auge.x - X0) / seite) as i32, ((auge.z - Z0) / seite) as i32);
    let (nx, nz) = (((X1 - X0) / seite) as i32, ((Z1 - Z0) / seite) as i32);
    ((b - n).max(0)..=(b + n).min(nz - 1)).flat_map(move |k| ((a - n).max(0)..=(a + n).min(nx - 1)).map(move |i| (i, k)))
}

/// room in the pools for a mesh, before it goes up: a full pool gets an eighth more and not, as add_mesh would have it, as much again (all of a city at once,
/// as a picture has it, made 3.7 GB of 1.9).  While one plays Teile::platz_da has seen to it before
pub(crate) fn raum(r: &mut Renderer, punkte: usize, ecken: usize) -> gpu::Result<()> {
    let (n, i) = (punkte as u32, ecken as u32);
    let braucht = if punkte > 0xFFFF { [n, 0, i] } else { [n, i, 0] };
    if !r.meshes_fit(braucht[0], braucht[1], braucht[2]) {
        let p = r.pool_use();
        let soll: [u32; 3] = core::array::from_fn(|k| if p[k].1 - p[k].0 < braucht[k] { p[k].1 + (p[k].1 / 8).max(braucht[k]).max(STUECK[k]) } else { p[k].1 });
        // (one that is refused: add_mesh says so itself)
        let _ = r.reserve_meshes(soll[0], soll[1], soll[2]);
        // (the old one goes before the next is made)
        let dev = r.device().clone();
        dev.queue().flush()?;
        let _ = dev.wait_idle();
    }
    Ok(())
}

pub(crate) fn netz_hin(r: &mut Renderer, m: &Netz) -> gpu::Result<MeshId> {
    raum(r, m.0.len(), m.3.len())?;
    r.add_mesh(&MeshData { positions: &m.0, normals: &m.1, uvs: &m.2, indices: &m.3 })
}

impl Kacheln {
    fn neu(nah: bool) -> Kacheln {
        Kacheln { da: BTreeMap::new(), strom: Strom::neu(if nah { Art::Wege } else { Art::Quadrat }, 0), alt: BTreeMap::new(), gerade: None, nah }
    }

    /// squares come and go -> triangles that came
    #[allow(clippy::too_many_arguments)]
    fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Arc<Welt>, sch: &Schlange, b: &Blick, sofort: bool, zeit: &Zeitmass, haelt: &mut u64) -> gpu::Result<usize> {
        let (weit, fort) = if self.nah { (NAH[0], NAH[2]) } else { (WEIT, FORT) };
        let weg = |n: (i32, i32)| b.weg(X0 + n.0 as f64 * KACHEL, Z0 + n.1 as f64 * KACHEL, KACHEL);
        // ---- what is too far goes
        let alt: Vec<(i32, i32)> = self.da.keys().copied().filter(|&n| weg(n) > fort).collect();
        for q in alt {
            let Some(t) = self.da.remove(&q) else { continue };
            t.weg(r, s)?;
        }
        // ---- what comes
        let gross = if self.nah { 1.0 } else { 9.0 };
        let gerade = self.gerade.as_ref().map(|g| g.0);
        let soll: Vec<((i32, i32), f32)> = ringe(b.auge, weit + 1500.0, KACHEL).filter(|n| (!self.da.contains_key(n) || self.alt.contains_key(n)) && Some(*n) != gerade).filter_map(|n| {
            let (x, z) = (X0 + n.0 as f64 * KACHEL, Z0 + n.1 as f64 * KACHEL);
            (b.weg_bald(x, z, KACHEL, 6.0) < weit).then(|| (n, b.fehlt(x, z, KACHEL, gross)))
        }).collect();
        let (w, nah) = (w.clone(), self.nah);
        self.strom.weiter(sch, soll, sofort, move |n| (plat::time_us(), w.bauen(n.0, n.1, nah)));
        // (the nearest first)
        self.strom.warten.sort_unstable_by(|a, b| weg(b.0).total_cmp(&weg(a.0)));
        let mut neu = 0;
        while zeit.frei() {
            if self.gerade.is_none() {
                self.gerade = self.strom.warten.pop().map(|(n, (t, (um, teile)))| {
                    if self.alt.get(&n).is_some_and(|a| *a < t) {
                        self.alt.remove(&n);
                    }
                    (n, teile, Kachel { teile: Vec::new(), um })
                });
            }
            let Some((n, teile, k)) = &mut self.gerade else { break };
            let Some((stoff, wann, m)) = teile.pop() else {
                let n = *n;
                if let Some((_, _, k)) = self.gerade.take() && let Some(alt) = self.da.insert(n, k) {
                    alt.weg(r, s)?;
                }
                continue;
            };
            let t = plat::time_us();
            let mesh = netz_hin(r, &m)?;
            if wann == Wann::Weit {
                r.set_far_caster(mesh, true)?;
            }
            if wann == Wann::Nah {
                // (it lies on the ground: the shadow of its frayed edge was a row of black holes beside it)
                r.set_mesh_views(mesh, MeshViews { camera: true, cascades: [false; 4] })?;
            }
            k.teile.push((mesh, stoff, wann, None));
            neu += m.3.len() / 3;
            *haelt = (*haelt).max(plat::time_us() - t);
        }
        Ok(neu)
    }

    /// which of their meshes are shown
    fn zeigen(&mut self, s: &mut Scene, stoffe: &[Vec<MaterialId>], b: &Blick, ort: &dyn Fn((i32, i32)) -> bool) -> gpu::Result<()> {
        for (&n, t) in &mut self.da {
            let nah = b.weg(X0 + n.0 as f64 * KACHEL, Z0 + n.1 as f64 * KACHEL, KACHEL) < NAH[1];
            for (mesh, stoff, wann, da) in &mut t.teile {
                let soll = match wann { Wann::Immer => true, Wann::Nah => nah, Wann::Weit => !ort(n) };
                if soll && da.is_none() {
                    *da = Some(s.add(Instance { mesh: *mesh, material: stoffe[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([t.um[0], 0.0, t.um[1]]) })?);
                } else if let (false, Some(id)) = (soll, *da) {
                    s.remove(id)?;
                    *da = None;
                }
            }
        }
        Ok(())
    }
}

/// the materials with windows that shine in the evening, as they are made
type Leuchten = Vec<(MaterialId, MaterialDesc)>;

/// how much a material that is lit from within shines when the lamps behind windows shine `an` (0: by day)
pub(crate) fn abendlicht(d: &MaterialDesc, an: f32) -> [f32; 3] {
    // (a room has what comes in from outside: by day most, at night next to nothing)
    let raum = d.material.roughness == haeuser::stoffe::RAUMRAU && d.rooms.is_none();
    let k = if an == 0.0 { 1.0 } else if an > 0.09 { 0.20 } else if an > 0.07 { 0.0007 } else { 0.0065 };
    if raum { haeuser::stoffe::RAUMLICHT.map(|c| c * k) } else { [an; 3] }
}

/// a module's materials onto the card; those that shine in the evening into `leuchten`
pub(crate) fn stoffe_hin(r: &mut Renderer, liste: &[Stoffbild], leuchten: &mut Leuchten) -> gpu::Result<Vec<MaterialId>> {
    Ok(stoffe_mit(r, liste, None, leuchten)?.0)
}

/// the same with the sheet of the rooms behind windows, and what each was made of
fn stoffe_mit(r: &mut Renderer, liste: &[Stoffbild], innen: Option<TextureRef>, leuchten: &mut Leuchten) -> gpu::Result<(Vec<MaterialId>, Vec<MaterialDesc>)> {
    let mut v: Vec<MaterialId> = Vec::new();
    let mut wie: Vec<MaterialDesc> = Vec::new();
    let mut da: Vec<Option<TextureRef>> = Vec::new();
    for t in liste {
        let mut bild = |n: usize, rgba: &[u8], srgb: bool| -> gpu::Result<TextureRef> { Ok(TextureRef { texture: r.add_texture(&TextureData { width: n as u32, height: n as u32, rgba, srgb, nearest: false })?, sampling: Sampling::LINEAR }) };
        let textur = match t.gleich {
            Some(k) => da[k],
            // (the rooms' sheet is there already)
            None if t.n > 0 && t.raeume != Some([0; 2]) => Some(bild(t.n, &t.rgba, true)?),
            None => None,
        };
        da.push(textur);
        let mut m = Material::color(t.farbe[0], t.farbe[1], t.farbe[2]);
        (m.base_color_texture, m.roughness, m.metallic, m.emissive) = (textur, t.rau, t.metall, t.leuchtet);
        if let Some((n, g)) = &t.glanz {
            (m.metallic_roughness_texture, m.metallic) = (Some(bild(*n, g, false)?), 1.0);
        }
        if let Some((n, g)) = &t.licht {
            m.emissive_texture = Some(bild(*n, g, true)?);
        } else if t.leuchtet != [0.0; 3] {
            // (what shines has its own picture in its light: a tunnel's walls)
            m.emissive_texture = textur;
        }
        if t.maske {
            m.alpha_cutoff = Some(0.5);
        }
        if let Some((n, g)) = &t.relief {
            m.normal_texture = Some(bild(*n, g, false)?);
        }
        let mut d = MaterialDesc::new(m);
        (d.double_sided, d.blend) = (t.beidseitig, t.misch);
        d.rooms = innen.zip(t.raeume.filter(|c| c[0] > 0)).map(|(inside, cells)| render3d::Rooms { inside, cells, storeys: cells[0] as usize == haeuser::stoffe::FELDER, weather: None });
        if let Some(f) = &t.fein {
            let mut q = Detail::new(f.mal);
            (q.albedo, q.normal, q.strength, q.fade) = (Some(bild(f.n, &f.farbe, false)?), Some(bild(f.n, &f.normal, false)?), f.stark, f.bis);
            d.detail = Some(q);
        }
        let id = r.add_material_desc(&d)?;
        if t.licht.is_some() || d.rooms.is_some() || t.leuchtet == haeuser::stoffe::RAUMLICHT {
            leuchten.push((id, d));
        }
        v.push(id);
        wie.push(d);
    }
    Ok((v, wie))
}

/// the modules' materials on the card
pub(crate) fn werkstoffe(r: &mut Renderer, texturen: &[Vec<Stoffbild>]) -> gpu::Result<(Vec<Vec<MaterialId>>, Leuchten)> {
    let mut leuchten = Vec::new();
    // (the sheet of the rooms behind all windows)
    let innen = &texturen[haeuser::stoffe::INNEN.0 as usize][haeuser::stoffe::INNEN.1 as usize];
    let innen = TextureRef { texture: r.add_texture(&TextureData { width: innen.n as u32, height: innen.n as u32, rgba: &innen.rgba, srgb: true, nearest: false })?, sampling: Sampling::LINEAR };
    let (mut stoffe, mut wie) = (Vec::new(), Vec::new());
    for liste in texturen {
        let (v, w) = stoffe_mit(r, liste, Some(innen), &mut leuchten)?;
        stoffe.push(v);
        wie.push(w);
    }
    // ---- those that walls and roofs are made of once more in a row: one mesh may be of all of them (haeuser/stoffe.rs FAMILIE)
    let (n, jahre) = haeuser::stoffe::jahre();
    let jahre = TextureRef { texture: r.add_texture(&TextureData { width: n as u32, height: n as u32, rgba: &jahre, srgb: false, nearest: false })?, sampling: Sampling::LINEAR };
    let familie: Vec<MaterialDesc> = haeuser::stoffe::FAMILIE.iter().map(|s| {
        let mut d = wie[s.0 as usize][s.1 as usize];
        // (what the weather does to them)
        let weather = Some(render3d::Weather { texture: jahre, strength: haeuser::stoffe::verwittert(*s) });
        if let Some(k) = &mut d.rooms {
            k.weather = weather;
        } else {
            let mut q = d.detail.unwrap_or(Detail::new(1.0));
            q.weather = weather;
            d.detail = Some(q);
        }
        d
    }).collect();
    let ids = r.add_material_family(&familie)?;
    let bau = haeuser::stoffe::BAU;
    stoffe[bau.0 as usize][bau.1 as usize] = ids[0];
    debug_assert_eq!(stoffe.len(), haeuser::stoffe::EINZELN as usize);
    stoffe.push(ids.clone());
    for (s, (id, d)) in haeuser::stoffe::FAMILIE.iter().zip(ids.iter().zip(&familie)) {
        if texturen[s.0 as usize][s.1 as usize].licht.is_some() {
            leuchten.push((*id, *d));
        }
    }
    Ok((stoffe, leuchten))
}

impl Teile {
    /// everything that is always there: the map of the whole land, the materials
    pub fn neu(r: &mut Renderer, s: &mut Scene, g: &Arc<Gelaende>, land: Land, klasse: render3d::GpuClass, baeume: Arc<baeume::Baeume>) -> gpu::Result<Teile> {
        let l = land.0;
        let t0 = plat::time_us();
        let mut welt = Welt::neu(l);
        welt.platz = Some(g.clone());
        // (what the war hit before the game is there from the first picture on)
        let mut umbau = umbau::Umbau::default();
        let mut erdwerk = erde::Erdwerk::default();
        if let Some(v) = &g.vorher {
            let bild = v.zerstoerung.bild();
            *welt.schaden.lock() = bild.1.clone();
            umbau.von(&bild);
            *welt.erde.lock() = Arc::new(erdwerk.von(v.zerstoerung.boden_bild()));
        }
        let welt = Arc::new(welt);
        let texturen = SpinLock::new(Vec::new());
        let _ = plat::parallel_for(STOFFE.len(), &|n, _| {
            let t = STOFFE[n]();
            texturen.lock().push((n, t));
        });
        let mut texturen = core::mem::take(&mut *texturen.lock());
        texturen.sort_unstable_by_key(|b| b.0);
        let texturen: Vec<Vec<Stoffbild>> = texturen.into_iter().map(|t| t.1).collect();
        crate::out(&format!("  der Landstrich im Bild: {:.1} s, was wo liegt und woraus\n", (plat::time_us() - t0) as f64 / 1e6));
        let vorher = r.texture_bytes();
        let karte = karte::Bodenkarte::neu(r, s, &welt, karte::farben::Toene::neu(&texturen))?;
        let (stoffe, leuchten) = werkstoffe(r, &texturen)?;
        // (the most there were, in a pine wood: 1.2 million)
        s.reserve_instances(INSTANZEN);
        s.set_hands(Some(&haende));
        let waldung = wald::waldung::Waldung::neu(r, baeume)?;
        let mut haeuser = haeuser::zellen::Zellen::default();
        haeuser.laden(r, waldung.baeume.clone())?;
        let kleinkram = wald::kleines::Kleinkram::neu(r, waldung.baeume.blaetter, wald::kleines::RINDEN.map(|n| waldung.baeume.rinden[n as usize]))?;
        crate::out(&format!("  Texturen des Landstrichs: {:.0} MB auf der Karte\n", (r.texture_bytes() - vorher) as f64 / 1e6));
        Ok(Teile { boden_jetzt: Default::default(), schaden_jetzt: Default::default(), erdwerk, umbau, schuttnetz: Default::default(), male: Default::default(), ohne_schutt: crate::flag("--ohne-schutt"), stuempfe: Default::default(), loecher: Default::default(), autos: autos::Autos::default(), fallen: haeuser::fallen::Fallen::default(), welt, stoffe, schlange: Schlange::neu(), karte, kacheln: [Kacheln::neu(false), Kacheln::neu(true)], haeuser, waldung, kraut: Vec::new(), beete: Default::default(), kleinkram, vorwald: None, zeiten: [0; 10], belichtung: [0.0, 1.0, 0.0], leuchten, haelt: 0, becken: Default::default(), becken_hoch: [0; 3], voll: [0; 2], abend: 0.0, wasser: wasser::Karten::neu(g, klasse, wege::im_strom(l)), feines: feines::Feines::default(), tunnelloecher: Vec::new(), dreiecke: 0, blick: None, sprung: 0 })
    }

    /// (for the measurements)
    pub fn autos_zeigen(&self, r: &mut Renderer, wie: f32) -> gpu::Result<()> {
        self.haeuser.autos_zeigen(r, wie)
    }

    /// (for the measurements)
    pub fn autos_stand(&self) -> String {
        self.autos.stand()
    }

    /// what fell and what was run over in the places (game2_core land_boden.rs)
    pub fn gefallen(&mut self, s: &mut Scene, faelle: &[game2_core::land_boden::Landfall], liegt: &Arc<game2_core::land_boden::Liste>, faellt: &[(u16, u32, [f64; 2], f64)]) -> gpu::Result<()> {
        self.haeuser.gefallen(s, &self.welt, faelle, liegt, faellt)
    }

    /// trees whose crowns falling rubble took (game2_core LandBoden::entkront); after `gefallen`
    pub fn entkront(&mut self, r: &mut Renderer, s: &mut Scene, neu: &Arc<stuempfe::Entkront>, faelle: &[game2_core::land_boden::Landfall]) -> gpu::Result<()> {
        self.haeuser.entkront(s, &self.welt, neu)?;
        self.waldung.entkront(s, neu)?;
        *self.welt.kahl.lock() = neu.clone();
        self.stuempfe.setzen(r, s, &self.welt, &self.stoffe, &self.waldung.baeume, neu, faelle)
    }

    /// what the game has of damage to buildings (zerstoerung::Zerstoerung::bild)
    pub fn truemmer(&mut self, stand: &(u32, Arc<haeuser::kaputt::Karte>), betreten: &haeuser::kaputt::Betreten, boden: &(Arc<Auflage>, Arc<Vec<Krater>>)) {
        if !self.ohne_schutt {
            (self.boden_jetzt, self.schaden_jetzt) = (boden.clone(), stand.clone());
        }
        self.haeuser.truemmer(&self.welt, stand);
        self.haeuser.kaputt.betreten(&self.welt, betreten);
    }

    /// the region's rubble and craters as the terrain asks for them
    pub fn getroffen(&self) -> Arc<SpinLock<Arc<erde::Stand>>> {
        self.welt.erde.clone()
    }

    /// what the game's rubble, craters, ruins change of the ground, its map, the squares far away.  Nothing without damage
    fn schaden(&mut self, r: &mut Renderer, s: &mut Scene, b: &Blick, sofort: bool) -> gpu::Result<()> {
        if self.boden_jetzt.0.leer() && self.schaden_jetzt.1.is_empty() && self.welt.erde.lock().leer() && self.umbau.wartet() == 0 && self.erdwerk.wartet() == 0 {
            return Ok(());
        }
        let neues = self.erdwerk.setzen(s, &self.welt, &self.schlange, b, &self.boden_jetzt, sofort);
        if neues.alles {
            for n in self.loecher.leeren(r, s)? {
                self.kacheln[1].alt.insert(n, plat::time_us());
            }
        }
        self.haeuser.grund_neu(s, &self.welt, &neues.felder)?;
        self.stuempfe.grund_neu(s, &self.welt, &neues.felder)?;
        let haeuser = self.umbau.neues(&self.welt, &self.schaden_jetzt, &neues.karte);
        let km = self.umbau.dran(sofort);
        if neues.karte.is_empty() && haeuser.is_empty() && km.is_empty() {
            return Ok(());
        }
        let nr = self.welt.stempel.fetch_add(1, core::sync::atomic::Ordering::AcqRel) + 1;
        for f in neues.karte.iter().map(|f| [f[0] - 8, f[1] - 8, f[2] + 8, f[3] + 8]).chain(haeuser) {
            self.karte.anders(f, nr, 0, karte::GROB);
        }
        for (i, k) in km {
            let e = self.welt.ecke(i, k).map(|v| v as i32);
            // (dust from rubble at its edge lies beyond that as well)
            const R: i32 = 16;
            let (a, [x0, z0], [x1, z1]) = (&self.boden_jetzt.0, e, e.map(|v| v + KACHEL as i32));
            let da = |f: [i32; 4]| i32::from((f[1]..f[3]).step_by(R as usize).any(|z| (f[0]..f[2]).step_by(R as usize).any(|x| a.da(x.div_euclid(64), z.div_euclid(64)))));
            let f = [x0 - R * da([x0, z0, x0 + R, z1]), z0 - R * da([x0, z0, x1, z0 + R]), x1 + R * da([x1 - R, z0, x1, z1]), z1 + R * da([x0, z1 - R, x1, z1])];
            self.karte.anders(f, nr, karte::GROB, usize::MAX);
            if (0..self.welt.nx).contains(&i) && (0..self.welt.nz).contains(&k) && !self.welt.an(i, k).haeuser.is_empty() {
                self.kacheln[0].alt.insert((i, k), plat::time_us());
            }
        }
        Ok(())
    }

    /// rubble's own surface, holes in streets: after the streets are up
    fn truemmer_setzen(&mut self, r: &mut Renderer, s: &mut Scene, b: &Blick, sofort: bool, zeit: &Zeitmass) -> gpu::Result<()> {
        self.schuttnetz.setzen(r, s, &self.welt, &self.stoffe, &self.schlange, b, sofort, zeit)?;
        self.male.setzen(r, s, &self.welt, &self.stoffe, b)?;
        let strassen = &self.kacheln[1].da;
        self.loecher.setzen(r, s, &self.welt, &self.stoffe, &self.schlange, b, &|n| strassen.get(&n).map(|k| k.teile.iter().map(|t| (t.1, t.0)).collect()), sofort, zeit)
    }

    /// what falls off buildings at a moment (zerstoerung::Fallstueck)
    pub fn fallen(&mut self, r: &mut Renderer, s: &mut Scene, (stuecke, takt): &(Vec<game2_core::zerstoerung::Fallstueck>, f64), auge: Vec3) -> gpu::Result<()> {
        self.fallen.setzen(r, s, &self.welt, &self.stoffe, stuecke, *takt, auge)
    }

    /// (in the evening) where lamps burn in buildings with rooms
    pub fn lampen(&self, auge: Vec3) -> Vec<[f64; 3]> {
        self.haeuser.kaputt.lampen(auge.to_array(), 45.0, 10)
    }

    /// the boats that lie about the eye, rocking (t: seconds)
    pub fn schaukeln(&self, s: &mut Scene, auge: Vec3, t: f64) -> gpu::Result<()> {
        self.haeuser.schaukeln(s, &self.welt, auge, t)
    }

    /// what was knocked over beside the roads: the squares it stands in are made anew
    pub fn rand(&mut self, r: &Arc<game2_core::land_boden::Rand>) {
        let alt = self.welt.rand();
        if Arc::ptr_eq(&alt, r) || *alt == **r {
            return;
        }
        *self.welt.rand.lock() = r.clone();
        self.feines.anders(&self.welt, &alt, r);
    }

    /// the cars that were touched, as they are now (game2_core autos.rs)
    pub fn autos(&mut self, r: &mut Renderer, s: &mut Scene, st: &[autos::Lage], auge: Vec3, sofort: bool) -> gpu::Result<()> {
        match self.haeuser.autonetze() {
            Some(n) => self.autos.setzen(r, s, n, &self.stoffe[autos::stoffe::M as usize], st, auge, sofort),
            None => Ok(()),
        }
    }

    /// the lamps of those somebody drives (autos/fahren.rs), a little light in the cabin he sits in
    pub fn autolichter(&mut self, st: &[autos::Lage], auge: Vec3, dunkel: f32) -> Vec<render3d::Light> {
        self.autos.fahrende.dunkel = dunkel > 0.5;
        autos::fahren::lichter(st, &self.autos.fahrende, auge, dunkel)
    }

    /// the eye as the queue needs it: where, which way it looks, how fast it goes (over some pictures)
    fn sehen(&mut self, auge: Vec3, hin: Vec3, pixel: f64) -> Blick {
        let jetzt = plat::time_us();
        let hoch = auge.y - boden(self.welt.l, auge.x, auge.z);
        let mut b = Blick { auge, hin, tempo: Vec3::ZERO, hoch, pixel };
        match &self.blick {
            Some((alt, t)) if (auge - alt.auge).length() < 400.0 => {
                let dt = clamp((jetzt - t) as f64 / 1e6, 0.004, 0.25);
                let v = (auge - alt.auge) * (1.0 / dt);
                // (a camera that jerks does not send the queue about)
                b.tempo = alt.tempo + (v - alt.tempo) * clamp(3.0 * dt, 0.0, 1.0);
                self.sprung = self.sprung.saturating_sub(1);
            }
            _ => self.sprung = 180,
        }
        self.blick = Some((b, jetzt));
        b
    }

    /// what is to be seen from there: things come and go; `sofort`: all at once.  `hin`: which way the eye looks, `pixel`: how wide a pixel is at a distance
    /// of one
    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, auge: Vec3, hin: Vec3, pixel: f64, sofort: bool, gefallen: &[game2_core::land_boden::Landfall]) -> gpu::Result<()> {
        let mut t = plat::time_us();
        let mut zeiten = [0u64; 10];
        let mut lap = |n: usize| { let j = plat::time_us(); zeiten[n] = j - t; t = j; };
        let b = self.sehen(auge, hin, pixel);
        let hoch = b.hoch;
        let zeit = if sofort || self.platz_da(r)? { Zeitmass::neu(MASS[usize::from(self.sprung > 0)], sofort) } else { Zeitmass::halt() };
        self.schaden(r, s, &b, sofort)?;
        // ---- the ground's map
        self.karte.setzen(s, &self.welt, &self.schlange, &b, sofort, &zeit)?;
        lap(0);
        // ---- the squares: what stands out, the ways
        for k in &mut self.kacheln {
            self.dreiecke += k.setzen(r, s, &self.welt, &self.schlange, &b, sofort, &zeit, &mut self.haelt)?;
        }
        self.truemmer_setzen(r, s, &b, sofort, &zeit)?;
        lap(1);
        // ---- the nearer town
        self.haeuser.setzen(r, s, &self.welt, &self.stoffe, &self.schlange, &b, sofort, &zeit)?;
        self.becken = r.pool_use();
        for (h, b) in self.becken_hoch.iter_mut().zip(self.becken) {
            *h = (*h).max(b.0);
        }
        lap(2);
        // ---- what is seen only near by
        self.feines.setzen(r, s, &self.welt, &self.stoffe, &self.schlange, &b, sofort, &zeit)?;
        lap(3);
        // ---- the waters
        self.wasser.setzen(s, &self.welt, &self.schlange, &b, sofort)?;
        lap(4);
        // ---- the trees
        let haeuser = &self.haeuser;
        // (--ohne-baeume: the land's map alone, to hold it against the trees)
        if !crate::flag("--ohne-baeume") {
            self.waldung.setzen(r, s, &self.welt, &self.schlange, &b, sofort, &zeit, gefallen, &|n| haeuser.ganz_da(n))?;
            self.stuempfe.weiter(s, &self.welt, &b, sofort)?;
        }
        lap(5);
        if !self.kraut.is_empty() {
            self.beete.setzen(s, &self.welt, &self.kraut, auge, hoch)?;
        }
        self.kleinkram.setzen(s, &self.welt, &self.schlange, &b, sofort, &zeit)?;
        lap(6);
        self.schlange.los();
        lap(7);
        self.unten(s, auge, hoch, sofort)?;
        let haeuser = &self.haeuser;
        for k in &mut self.kacheln {
            k.zeigen(s, &self.stoffe, &b, &|n| haeuser.da(n))?;
        }
        lap(8);
        // ---- before a tunnel's mouth the ground is open
        let l = wege::tunnel::loecher(&self.welt, auge);
        if l != self.tunnelloecher {
            s.set_terrain_holes(&l)?;
            self.tunnelloecher = l;
        }
        lap(9);
        self.zeiten = zeiten;
        Ok(())
    }

    /// what grows in the region, on its airfields too (which of it is in the scene: felder/beete.rs)
    pub fn krauten(&mut self, r: &mut Renderer) -> gpu::Result<()> {
        self.kraut = grund::kraut_arten(r, self.waldung.baeume.blaetter)?;
        self.kraut.extend(felder::pflanzen::arten(r)?);
        Ok(())
    }

    /// what grows on the ground, the eye that grows used to the dark under trees
    fn unten(&mut self, s: &mut Scene, auge: Vec3, hoch: f64, sofort: bool) -> gpu::Result<()> {

        // ---- how much of the sky the crowns about the eye take
        let l = self.welt.l;
        let mut zu = 0.0;
        if hoch < 14.0 && !am_platz(auge.x, auge.z) {
            for (dx, dz) in [(0.0, 0.0), (9.0, 0.0), (-9.0, 0.0), (0.0, 9.0), (0.0, -9.0)] {
                let (x, z) = ((auge.x + dx) as f32, (auge.z + dz) as f32);
                let d = l.fluren.decke(x, z);
                if d.wald() && landstrich::baeume::bestand(l, x, z, d).hoch > 7.0 {
                    zu += 0.2;
                }
            }
        }
        let soll = 1.0 + 0.95 * zu as f32 * stufe(14.0, 8.0, hoch) as f32;
        let [grund, ist, gesetzt] = &mut self.belichtung;
        if s.exposure() != *gesetzt {
            *grund = s.exposure();
        }
        *ist += (soll - *ist) * if sofort { 1.0 } else { 0.02 };
        *gesetzt = *grund * *ist;
        s.set_exposure(*gesetzt);
        Ok(())
    }

    /// a vehicle went over a place: fences, scarecrows, high seats fall (wald/kleines.rs)
    pub fn ueberfahren(&mut self, s: &mut Scene, x: f64, z: f64, r: f64, hin: [f64; 2]) -> gpu::Result<()> {
        if let Some(v) = &mut self.vorwald {
            v.ueberfahren(s, x, z, r, hin)?;
        }
        self.kleinkram.ueberfahren(s, x, z, r, hin)
    }

    /// (a new game) they stand again
    pub fn aufrichten(&mut self, s: &mut Scene) -> gpu::Result<()> {
        if let Some(v) = &mut self.vorwald {
            v.aufrichten(s)?;
        }
        self.kleinkram.aufrichten(s)
    }

    /// how much the windows shine (0: day)
    pub fn abend(&mut self, r: &mut Renderer, an: f32) -> gpu::Result<()> {
        if an != self.abend {
            self.abend = an;
            for (id, d) in &mut self.leuchten {
                d.material.emissive = abendlicht(d, an);
                r.set_material_desc(*id, d)?;
            }
        }
        Ok(())
    }

    /// (for the measurements) vertices put up so far
    pub fn hinauf(&self) -> usize {
        self.dreiecke + self.haeuser.hinauf
    }

    /// (for the measurements) what is missing about the eye
    pub fn fehlt(&self) -> crate::t_laden::Fehlt {
        let Some((b, _)) = &self.blick else { return Vec::new() };
        let (auge, hoch) = (b.auge, b.hoch);
        let mut v = vec![("Boden: Karte in Bildschärfe", self.karte.fehlt(b)), ("ferne Häuser, Brücken (1 km)", zaehlen(auge, KACHEL, WEIT, 0.0, &|n| self.kacheln[0].da.contains_key(&n))), ("Wege als Netze", zaehlen(auge, KACHEL, NAH[1], hoch, &|n| self.kacheln[1].da.contains_key(&n)))];
        self.haeuser.fehlt(&self.welt, auge, hoch, &mut v);
        v.push(("Feines an Wegen und Wasser", self.feines.fehlt(auge, hoch)));
        self.waldung.fehlt(self.welt.l, auge, hoch, &mut v);
        v.push(("Kleines im Wald", self.kleinkram.fehlt(auge, hoch)));
        v.push(("Wasserblätter", [self.wasser.fehlt(auge, hoch); 3]));
        v
    }

    /// (2026-12-24) the meshes' pools have room for what comes next.  A full one gets an eighth more where the card has room for the new one
    /// beside the old one.  Else nothing new goes up until something far away has gone: add_mesh would double the pool, which a full card
    /// refuses, and with that picture the window loses its device and everything on it
    fn platz_da(&mut self, r: &mut Renderer) -> gpu::Result<bool> {
        let stueck = if self.haeuser.kaputt.leer() { STUECK } else { STUECK_KAPUTT };
        if r.meshes_fit(stueck[0], stueck[1], stueck[2]) || crate::flag("--ohne-vorrat") {
            self.voll = [0; 2];
            return Ok(true);
        }
        let jetzt = plat::time_us();
        if self.voll[1] == 0 {
            self.voll[1] = jetzt;
        }
        if jetzt < self.voll[0] {
            return Ok(false);
        }
        let p = r.pool_use();
        let soll: [u32; 3] = core::array::from_fn(|k| if p[k].1 - p[k].0 < stueck[k] { p[k].1 + (p[k].1 / 8).max(2 * stueck[k]) } else { p[k].1 });
        let neu = (0..3).filter(|&k| soll[k] > p[k].1).map(|k| soll[k] as u64 * [32, 2, 4][k]).sum::<u64>();
        let frei = r.device().memory_budget().is_none_or(|b| b.budget.saturating_sub(b.usage) > neu + (256 << 20));
        let gut = frei && match r.reserve_meshes(soll[0], soll[1], soll[2]) {
            Ok(()) => r.meshes_fit(stueck[0], stueck[1], stueck[2]),
            Err(gpu::GpuError::OutOfMemory) => false,
            Err(e) => return Err(e),
        };
        plat::log_info("speicher", &format!("die Netzbecken sind voll ({p:?}): {}", if gut { "sie wachsen" } else { "kein Platz auf der Karte, neues Land wartet" }));
        self.voll = if gut { [0; 2] } else { [jetzt + 3_000_000, self.voll[1]] };
        Ok(gut)
    }

    /// things that are not there yet
    pub fn wartet(&self) -> usize {
        self.schlange.wartet() + self.karte.wartet() + self.kacheln.iter().map(|k| k.strom.warten.len() + usize::from(k.gerade.is_some())).sum::<usize>() + self.haeuser.wartet() + self.feines.wartet() + self.waldung.wartet() + self.kleinkram.wartet() + self.erdwerk.wartet() + self.schuttnetz.wartet() + self.loecher.wartet()
    }

    /// (a battle for a town begins) in how many squares so near an eye the damaged houses do not all stand yet instead of the whole ones: they come
    /// nearest first
    pub fn kaputte_fehlen(&self, auge: Vec3, umkreis: f64) -> usize {
        let (seite, e) = (haeuser::zellen::SEITE, self.welt.ecke(0, 0));
        // (a square's nearest place: those at the corners of the ring are farther than houses are made for)
        let weg = |v: f64, a: f64| (a - v).max(v - a - seite).max(0.0);
        let nah = |z: &(i32, i32)| {
            let (x, y) = (weg(auge.x, e[0] + z.0 as f64 * seite), weg(auge.z, e[1] + z.1 as f64 * seite));
            x * x + y * y < umkreis * umkreis
        };
        ringe(auge, umkreis, seite).filter(nah).filter(|z| !self.haeuser.kaputt.bereit(z)).count()
    }

    /// for the measurements: squares, those that wait
    pub fn stand(&self) -> String {
        let schaden = if self.welt.erde.lock().leer() { String::new() } else { format!("; {}; {}", self.schuttnetz.stand(), self.loecher.stand()) };
        format!("{} Quadrate, {} mit Wegen, {:.1} Mio. Dreiecke gebaut, ein Quadrat hielt höchstens {:.1} ms auf; {}; gebaut: {}; Netzbecken {:?}, höchstens {:?} belegt; {}; {}; Wasser: {} Blätter, längster Bau {:.0} ms; {}; {}; {} Kleinteile{schaden}", self.kacheln[0].da.len(), self.kacheln[1].da.len(), self.dreiecke as f64 / 1e6, self.haelt as f64 / 1000.0, self.karte.stand(), self.schlange.stand(), self.becken, self.becken_hoch, self.haeuser.stand(), self.feines.stand(), self.wasser.zahl, self.wasser.laengste as f64 / 1000.0, self.waldung.stand(), self.beete.stand(), self.kleinkram.zahl())
    }
}

/// what came into the scene since `vorher` once more, 88 km further east
pub fn verdoppeln(s: &mut Scene, vorher: &alloc::collections::BTreeSet<u32>) -> gpu::Result<usize> {
    let neu: Vec<Instance> = s.instances().filter(|(id, i)| !vorher.contains(&id.slot) && i.transform.pos[1] > -100.0).map(|x| x.1).collect();
    for mut i in neu.iter().copied() {
        i.transform.pos[0] += OST;
        s.add(i)?;
    }
    Ok(neu.len())
}

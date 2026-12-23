// bild_land -- the region of 100 x 60 km as one sees it (the crate landstrich says what lies where)
//
//   mod        the squares: far ones of 2 km that are always there (one picture of the whole land over them, 22 m a texel, beyond the region's
//              edge the same land mirrored), detail squares of 1 km within WEIT of the eye, made on the pool's threads while one moves, a few put
//              into the scene with each picture; the ground near by (Quelle, render3d's terrain); the second airfield (verdoppeln)
//   haeuser    the buildings, the grounds, fences, things and trees of a place (haeuser/mod.rs: with squares of its own near by)
//   grund      the ground's colours beyond its four layers, what grows on it by itself
//   feines     what is there only near by: squares of 250 m of their own
//   wege       streets, roads, tracks, railways, bridges (wege/mod.rs)
//   untergrund the far view's sheets made to fit banks, cuttings, river beds
//   felder     the open land: fields with their rows, meadows, heath
//   wald       the woods: single trees about the eye, a roof of crowns beyond (wald/mod.rs); baeume the trees' models
//   wasser     rivers, streams, lakes: their surface; ufer: banks, shores, reeds, dams, locks, jetties
//
// Each of these modules has its materials (`stoffe`) and puts its part of a square into a Bau (`bauen`).  A mesh is shown always, only from
// afar (Wann::Fern: it lies a little over the ground, whose coarse faces must not come through) or only near by where the eye is low
// (Wann::Nah: at its true height on the terrain itself).

pub mod baeume;
pub mod feines;
pub mod felder;
pub mod grund;
pub mod haeuser;
pub mod ufer;
pub mod untergrund;
pub mod wald;
pub mod wasser;
pub mod wege;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::flugplatz::{self, Land, KRONEN, OST};
use game2_core::munster::{self, stufe, Gelaende, HALB};
use landstrich::typen::{Decke, Frucht};
use landstrich::Landstrich;
use physics::math::{clamp, sqrt};
use physics::Vec3;
use render3d::{Detail, Instance, InstanceId, Material, MaterialDesc, MaterialId, MeshData, MeshId, PlantKind, Renderer, Sampling, Scene, TerrainCut, TerrainSource, TextureData, TextureRef, Transform};
use rt::sync::SpinLock;

use crate::bild_weite::{self as weite, Netz};

pub const KACHEL: f64 = 1000.0;
/// detail within so far of the eye, gone beyond
const WEIT: f64 = 9500.0;
const FORT: f64 = 10_900.0;
/// the ground itself where a square is nearer than this and the eye lower over the ground
const NAH: f64 = 450.0;
const NAH_HOCH: f64 = 60.0;
/// so much higher the fields lie that are seen from afar.  (It was 1.5 m, so that the coarse ground stayed under them; now the ground itself is
/// left out where they lie: Teile::zuschnitt)
pub const HUB: f64 = 0.0;
/// the far squares, the picture's pieces (m), its texels a side
const BLOCK: f64 = 2000.0;
const BILD_M: f64 = 22_000.0;
const BILD_N: usize = 1024;
/// the land mirrored so far beyond the region's edge, its squares
const SPIEGEL: f64 = 32_000.0;
const RAHMEN: f64 = 8000.0;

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
        Stoffbild { n: 0, rgba: Vec::new(), farbe, rau, beidseitig: false, maske: false, metall: 0.0, gleich: None, fein: None, glanz: None, licht: None, leuchtet: [0.0; 3] }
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
const STOFFE: [fn() -> Vec<Stoffbild>; 8] = [haeuser::stoffe, wege::stoffe, felder::stoffe, wald::stoffe, wasser::stoffe, haeuser::fassaden_a, haeuser::fassaden_b, haeuser::gruende];

/// when a mesh of a square is shown
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wann {
    Immer,
    Fern,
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

/// the ground as it is, with beds and banks
pub fn boden(l: &'static Landstrich, x: f64, z: f64) -> f64 {
    munster::fern(Some(Land(l)), x, z)
}

// ---- the ground near by

/// what grows and what lies bare there: heather, grass, sand, earth
fn gewichte(w: &Welt, x: f64, z: f64) -> [u8; 4] {
    let l = w.l;
    let (fx, fz) = (x as f32, z as f32);
    // (nothing grows through a road or a pavement: all small, the ground looks the same)
    if w.plan.nah(x, z) < 0.15 || l.netz.nah(fx, fz, 0.0) < 0.3 {
        return [0, 0, 14, 44];
    }
    // (the way on a dyke's crest; a wall of concrete)
    if l.wasser.wallfuss(fx, fz).is_some_and(|q| match q.0 { landstrich::wasser::Wallart::Deich => q.1 < 1.35, landstrich::wasser::Wallart::Staumauer => q.1 < 14.0, _ => false }) {
        return [0, 0, 14, 44];
    }
    if let Some(g) = haeuser::bewuchs(w, x, z) {
        return g;
    }
    let d = l.fluren.decke(fx, fz);
    let mut g: [f32; 4] = match d {
        Decke::Nadelwald => [40.0, 70.0, 0.0, 145.0],
        Decke::Mischwald => [25.0, 85.0, 0.0, 145.0],
        Decke::Laubwald => [15.0, 95.0, 0.0, 145.0],
        Decke::Kahlschlag => [40.0, 120.0, 40.0, 55.0],
        Decke::Ort => [0.0, 215.0, 25.0, 15.0],
        Decke::Wasser => [0.0, 0.0, 120.0, 135.0],
        Decke::Fels => [0.0, 40.0, 150.0, 65.0],
        _ => match l.fluren.feld(fx, fz).map(|f| f.frucht) {
            Some(Frucht::Stoppel) => [0.0, 65.0, 185.0, 5.0],
            Some(Frucht::Acker | Frucht::Kartoffeln | Frucht::Rueben | Frucht::Spargel | Frucht::Kohl) => [0.0, 15.0, 125.0, 115.0],
            Some(Frucht::Mais | Frucht::Sonnenblumen) => [0.0, 120.0, 65.0, 70.0],
            Some(Frucht::Weizen | Frucht::Gerste | Frucht::Roggen | Frucht::Hafer | Frucht::Raps) => [0.0, 105.0, 110.0, 40.0],
            Some(Frucht::Heide) => [200.0, 45.0, 10.0, 0.0],
            Some(Frucht::Moor) => [70.0, 110.0, 0.0, 75.0],
            Some(Frucht::Heu | Frucht::Brache) => [15.0, 190.0, 45.0, 5.0],
            _ => [10.0, 245.0, 0.0, 0.0],
        },
    };
    // (at a shore what it is made of)
    if let Some((art, d, _)) = l.wasser.ufer(fx, fz) {
        use landstrich::wasser::Ufer;
        let meer = l.wasser.see_nr(fx, fz).is_some_and(|s| s.1 == 0 && s.0 < 40.0 && l.wasser.seen[0].art == landstrich::seen::Seeart::Meer);
        let (breit, was) = match art {
            Ufer::Sand => (if meer { 24.0 } else { 6.0 }, [0.0, 0.0, 225.0, 10.0]),
            Ufer::Kies => (4.5, [0.0, 0.0, 130.0, 60.0]),
            Ufer::Fels => (3.5, [0.0, 0.0, 60.0, 80.0]),
            Ufer::Schilf => (2.4, [0.0, 40.0, 20.0, 150.0]),
            _ => (1.8, [0.0, 45.0, 60.0, 120.0]),
        };
        let k = (1.0 - (d - 0.45 * breit) / (0.55 * breit)).clamp(0.0, 1.0);
        for (a, b) in g.iter_mut().zip(was) {
            *a += (b - *a) * k;
        }
    }
    // (a track is two ruts)
    let p = l.fluren.pfad(fx, fz);
    if p < 0.0 {
        g = if p > -0.75 || p < -1.35 { [0.0, 60.0, 14.0, 6.0] } else { [0.0, 5.0, 40.0, 18.0] };
    }
    g.map(|v| v as u8)
}

/// (public to bild_munster.rs) the ground as the renderer asks for it: both airfields' maps, the region between
pub struct Quelle {
    pub g: Arc<Gelaende>,
    pub erde: Arc<munster::Erde>,
    pub land: Land,
    pub welt: Arc<Welt>,
}

impl Quelle {
    fn punkt(&self, level: u32, x: f64, z: f64) -> (f32, [u8; 4]) {
        let u = x - flugplatz::platz(x);
        let r = u.abs().max(z.abs());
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
            return (h, w);
        }
        // (the coarse levels lie deeper: over them are the parcels)
        let tief = [0.0, 0.0, 0.0, 0.0, 0.0, 5.0, 14.0, 34.0][level.min(7) as usize] * stufe(1740.0, 1900.0, r);
        let h = munster::fern(Some(self.land), x, z) - tief;
        let w = if r < 2000.0 { self.g.boden(x, z) } else { gewichte(&self.welt, x, z) };
        (h as f32, w)
    }
}

impl TerrainSource for Quelle {
    fn samples(&self, level: u32, x0: i64, z0: i64, w: u32, h: u32, heights: &mut [f32], weights: &mut [[u8; 4]]) {
        let s = 1i64 << level;
        let (w, h) = (w as usize, h as usize);
        let eins = |n: usize| self.punkt(level, ((x0 + (n % w) as i64) * s) as f64, ((z0 + (n / w) as i64) * s) as f64);
        if w * h < 1500 {
            for n in 0..w * h {
                (heights[n], weights[n]) = eins(n);
            }
            return;
        }
        // (many: on every core, in pieces)
        const STUECK: usize = 512;
        let fertig = SpinLock::new(Vec::new());
        let _ = plat::parallel_for((w * h).div_ceil(STUECK), &|p, _| {
            let v: Vec<(f32, [u8; 4])> = (p * STUECK..((p + 1) * STUECK).min(w * h)).map(eins).collect();
            fertig.lock().push((p, v));
        });
        for (p, v) in fertig.lock().drain(..) {
            for (q, (a, b)) in v.into_iter().enumerate() {
                (heights[p * STUECK + q], weights[p * STUECK + q]) = (a, b);
            }
        }
    }
}

// ---- meshes

/// room in the meshes' pools for what comes and goes while one plays (vertices, 16-bit, 32-bit indices: what the largest town of the region with the
/// land round it took, and an eighth more).  A full pool doubles: twice as much memory as it needs, and copying it holds a picture up
const PLATZ: [u32; 3] = [17_000_000, 36_000_000, 6_000_000];

/// what the vehicles, the area and the weapons take of the pools before the region comes (measured: game2 --speicher, "im Netzbecken")
const VORHER: [u32; 3] = [46_000_000, 178_000_000, 7_000_000];

/// before anything is loaded: the pools at once as large as they will be.  Growing by doubling needs the old buffer beside the new one: with the
/// region that no longer went into a card of 8 GB
pub fn platz_vorab(r: &mut Renderer) -> gpu::Result<()> {
    r.reserve_meshes(VORHER[0] + PLATZ[0], VORHER[1] + PLATZ[1], VORHER[2] + PLATZ[2])
}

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
    /// (line, point) of Welt::plan: roads and streets; where they meet; (track, point), bridges, tunnels (by their middles), level crossings
    pub wege: Vec<(u32, u32)>,
    pub knoten: Vec<u32>,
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
    pub nx: i32,
    pub nz: i32,
    pub inhalt: Vec<Inhalt>,
    /// every road and street as a line, and where they meet
    pub plan: wege::linien::Netzplan,
    /// every track, the region's lines and the places' own
    pub schienen: wege::schienen::Schienen,
    /// banks and shores in pieces, pipes under roads, jetties
    pub ufer: ufer::Uferplan,
    /// boxes in which the ground is left out for tunnels
    pub tunnelloecher: Vec<render3d::TerrainHole>,
    /// where bridges begin and end, tunnels open: by squares of 100 m
    pub bauwerke: BTreeMap<(i32, i32), Vec<[f64; 2]>>,
    /// by squares of feines.rs the bridges in them (number, one of a place's streets)
    pub feinbruecken: BTreeMap<(i32, i32), Vec<(u32, bool)>>,
    /// for each place what the picture has to know of it
    pub ortsbild: Vec<haeuser::Ortsbild>,
    /// the places by where their grounds reach (the crate's own index goes by their radius)
    pub orte: landstrich::Verzeichnis,
    /// the walls that were run over: place, wall, its piece (they change while one plays; whoever builds takes them as they are then)
    pub platt: SpinLock<Arc<alloc::collections::BTreeSet<(u16, u32, u32)>>>,
}

impl Welt {
    pub fn neu(l: &'static Landstrich) -> Welt {
        let (nx, nz) = (((X1 - X0) / KACHEL) as i32, ((Z1 - Z0) / KACHEL) as i32);
        let mut w = Welt { l, nx, nz, inhalt: (0..nx * nz).map(|_| Inhalt::default()).collect(), plan: wege::linien::Netzplan::neu(l), schienen: wege::schienen::Schienen::neu(l), ufer: ufer::Uferplan::default(), tunnelloecher: wege::tunnel::alle_loecher(l), bauwerke: wege::bauwerke(l), feinbruecken: BTreeMap::new(), ortsbild: Vec::new(), orte: Default::default(), platt: SpinLock::new(Arc::default()) };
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
        for (n, li) in w.plan.linien.iter().enumerate() {
            for (q, p) in li.p.windows(2).enumerate() {
                w.inhalt[nr(0.5 * (p[0][0] + p[1][0]) as f32, 0.5 * (p[0][1] + p[1][1]) as f32)].wege.push((n as u32, q as u32 + 1));
            }
        }
        for (n, k) in w.plan.knoten.iter().enumerate().filter(|k| k.1.arme.len() > 2) {
            w.inhalt[nr(k.ort[0] as f32, k.ort[1] as f32)].knoten.push(n as u32);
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

    pub fn an(&self, i: i32, k: i32) -> &Inhalt {
        &self.inhalt[(k * self.nx + i) as usize]
    }

    /// the meshes of a square
    fn bauen(&self, i: i32, k: i32) -> ([f64; 2], Vec<Teil>) {
        let e = self.ecke(i, k);
        let mut b = Bau { um: [e[0] + 0.5 * KACHEL, e[1] + 0.5 * KACHEL], teile: Vec::new() };
        felder::bauen(self, &mut b, i, k);
        haeuser::bauen(self, &mut b, i, k);
        untergrund::einpassen(self, &mut b, i, k);
        wege::bauen(self, &mut b, i, k);
        wasser::bauen(self, &mut b, i, k);
        let um = b.um;
        let mut teile = b.teile;
        teile.retain(|t| !t.2.3.is_empty());
        for t in &mut teile {
            // (faces without area, as at a gable's top, are nothing to turn)
            weite::richten(&mut t.2);
        }
        (um, teile)
    }
}

/// a place on one of the airfields' own maps: they draw themselves
pub fn am_platz(x: f64, z: f64) -> bool {
    (x - flugplatz::platz(x)).abs().max(z.abs()) < flugplatz::FLUR_AB
}

/// a place on such a map itself, not in the wood round it: through that the region's road goes to the barracks
pub fn auf_karte(x: f64, z: f64) -> bool {
    (x - flugplatz::platz(x)).abs().max(z.abs()) < HALB
}

// ---- the far land

/// a place beyond the edge as the place inside it mirrors
pub(crate) fn gespiegelt(v: f64, a: f64, b: f64) -> f64 {
    if v < a { 2.0 * a - v } else if v > b { 2.0 * b - v } else { v }
}

/// a far square: its corner, its side, faces a side
fn fernnetz(l: &'static Landstrich, x0: f64, z0: f64, seite: f64, n: usize) -> ([f64; 2], usize, Netz) {
    let um = [x0 + 0.5 * seite, z0 + 0.5 * seite];
    let (mx, mz) = (gespiegelt(um[0], X0, X1), gespiegelt(um[1], Z0, Z1));
    let (bi, bk) = (((mx - X0) / BILD_M) as usize, ((mz - Z0) / BILD_M) as usize);
    let innen = um[0] == mx && um[1] == mz;
    let h = |x: f64, z: f64| {
        let (gx, gz) = (gespiegelt(x, X0, X1), gespiegelt(z, Z0, Z1));
        let r = (gx - flugplatz::platz(gx)).abs().max(gz.abs());
        let wald = if l.fluren.decke(gx as f32, gz as f32).wald() { 0.8 * KRONEN } else { 0.0 };
        // (under the airfields' maps it hides)
        l.feld.spline(gx as f32, gz as f32) as f64 + wald - 3.0 - if innen { 60.0 * stufe(2300.0, 1900.0, r) } else { 0.0 }
    };
    let mut m = Netz::default();
    let je = seite / n as f64;
    let reihe = n as u32 + 3;
    // (one row more on each side, straight down: no gap to a neighbour)
    for b in 0..n + 3 {
        for a in 0..n + 3 {
            let rand = a == 0 || b == 0 || a == n + 2 || b == n + 2;
            let (i, k) = (a.clamp(1, n + 1) - 1, b.clamp(1, n + 1) - 1);
            let (x, z) = (x0 + i as f64 * je, z0 + k as f64 * je);
            let y = h(x, z) - if rand { 0.12 * je + 12.0 } else { 0.0 };
            let d = 0.6 * je;
            let v = Vec3::new(h(x - d, z) - h(x + d, z), 2.0 * d, h(x, z - d) - h(x, z + d)).normalize_or_zero();
            m.0.push([(x - um[0]) as f32, y as f32, (z - um[1]) as f32]);
            m.1.push([v.x as f32, v.y as f32, v.z as f32]);
            let (u, w) = ((gespiegelt(x, X0, X1) - X0) / BILD_M - bi as f64, (gespiegelt(z, Z0, Z1) - Z0) / BILD_M - bk as f64);
            m.2.push([clamp(u, 0.0005, 0.9995) as f32, clamp(w, 0.0005, 0.9995) as f32]);
        }
    }
    for b in 0..reihe - 1 {
        for a in 0..reihe - 1 {
            let o = b * reihe + a;
            m.3.extend([o, o + reihe, o + 1, o + 1, o + reihe, o + reihe + 1]);
        }
    }
    (um, bk * BILDER_X + bi, m)
}

const BILDER_X: usize = ((X1 - X0) / BILD_M + 0.999) as usize;
const BILDER_Z: usize = ((Z1 - Z0) / BILD_M + 0.999) as usize;

// ---- the squares in the scene

struct Kachel {
    /// its meshes: when each is shown, where it stands now
    teile: Vec<(MeshId, Stoff, Wann, Option<InstanceId>)>,
    um: [f64; 2],
}

struct Fern {
    mesh: MeshId,
    bild: usize,
    um: [f64; 2],
    da: Option<InstanceId>,
}

type Fertig = Arc<SpinLock<Vec<((i32, i32), [f64; 2], Vec<Teil>)>>>;

pub struct Teile {
    welt: Arc<Welt>,
    stoffe: Vec<Vec<MaterialId>>,
    bilder: Vec<MaterialId>,
    fern: Vec<Fern>,
    bx: i32,
    kacheln: BTreeMap<(i32, i32), Kachel>,
    arbeit: plat::Job,
    im_bau: Vec<(i32, i32)>,
    fertig: Fertig,
    warten: Vec<((i32, i32), [f64; 2], Vec<Teil>)>,
    tief: bool,
    dach: [InstanceId; 2],
    dach_da: f64,
    haeuser: haeuser::zellen::Zellen,
    waldung: wald::waldung::Waldung,
    farbgrund: grund::Farbgrund,
    bestellung: felder::nah::Bestellung,
    kleinkram: wald::kleines::Kleinkram,
    /// (for the measurements) what the last picture's parts took (µs): squares, town, near things, waters, trees, crops, small things, ground
    pub zeiten: [u64; 8],
    /// what grows at the airfields and in the region, whether the scene has the region's
    kraut: [Vec<PlantKind>; 2],
    kraut_land: bool,
    /// the light's own exposure, what it is under trees (their product as it was set last)
    belichtung: [f32; 3],
    /// the materials with windows that shine in the evening, how much they do
    leuchten: Vec<(MaterialId, MaterialDesc)>,
    /// (for the measurements) the longest a square's meshes took to be put up (µs)
    haelt: u64,
    /// the meshes' pools: elements, room (vertices, short and long indices)
    becken: [(u32, u32, u32); 3],
    /// the most of each pool there was in use
    becken_hoch: [u32; 3],
    abend: f32,
    wasser: wasser::Karten,
    feines: feines::Feines,
    /// where the ground itself is not drawn now
    zuschnitt: Option<TerrainCut>,
    /// for the measurements: triangles in the squares that are there
    pub dreiecke: usize,
}

pub(crate) fn netz_hin(r: &mut Renderer, m: &Netz) -> gpu::Result<MeshId> {
    r.add_mesh(&MeshData { positions: &m.0, normals: &m.1, uvs: &m.2, indices: &m.3 })
}

impl Teile {
    /// everything that is always there: the far land, its picture, the materials
    /// (`fertig`: the training area's own pines, birches, junipers)
    pub fn neu(r: &mut Renderer, s: &mut Scene, g: &Gelaende, land: Land, klasse: render3d::GpuClass, fertig: [Vec<baeume::Fertig>; 3]) -> gpu::Result<Teile> {
        let l = land.0;
        let t0 = plat::time_us();
        let welt = Arc::new(Welt::neu(l));
        // ---- the far squares: inside the region in 2 km, beyond it in 8 km (each of squares of 2 km again, coarser)
        let mut auftrag: Vec<(f64, f64, bool)> = Vec::new();
        let (bx, bz) = (((X1 - X0) / BLOCK) as i32, ((Z1 - Z0) / BLOCK) as i32);
        for k in 0..bz {
            for i in 0..bx {
                auftrag.push((X0 + i as f64 * BLOCK, Z0 + k as f64 * BLOCK, false));
            }
        }
        let innen = auftrag.len();
        let mut z = Z0 - SPIEGEL;
        while z < Z1 + SPIEGEL {
            let mut x = X0 - SPIEGEL;
            while x < X1 + SPIEGEL {
                auftrag.push((x, z, true));
                x += RAHMEN;
            }
            z += RAHMEN;
        }
        let (netze, bilder, texturen) = (SpinLock::new(Vec::new()), SpinLock::new(Vec::new()), SpinLock::new(Vec::new()));
        let (nb, na) = (BILDER_X * BILDER_Z, auftrag.len());
        let _ = plat::parallel_for(nb + na + STOFFE.len(), &|n, _| {
            if n < nb {
                let (x, z) = (X0 + (n % BILDER_X) as f64 * BILD_M, Z0 + (n / BILDER_X) as f64 * BILD_M);
                let b = landstrich::karte::malen_so(l, [x as f32, z as f32, (x + BILD_M) as f32, (z + BILD_M) as f32], BILD_N, true);
                bilder.lock().push((n, b.px));
            } else if n < nb + na {
                let a = auftrag[n - nb];
                if a.2 {
                    // (each picture a mesh)
                    let mut v: Vec<([f64; 2], usize, Netz)> = Vec::new();
                    let um = [a.0 + 0.5 * RAHMEN, a.1 + 0.5 * RAHMEN];
                    let je = (RAHMEN / BLOCK) as usize;
                    for q in 0..je * je {
                        let (x, z) = (a.0 + (q % je) as f64 * BLOCK, a.1 + (q / je) as f64 * BLOCK);
                        if x >= X0 && x < X1 && z >= Z0 && z < Z1 || x >= X1 + SPIEGEL || z >= Z1 + SPIEGEL {
                            continue;
                        }
                        let (o, bild, m) = fernnetz(l, x, z, BLOCK, 4);
                        let i = v.iter().position(|e| e.1 == bild).unwrap_or_else(|| { v.push((um, bild, Netz::default())); v.len() - 1 });
                        let e = &mut v[i].2;
                        let k = e.0.len() as u32;
                        e.0.extend(m.0.iter().map(|p| [p[0] + (o[0] - um[0]) as f32, p[1], p[2] + (o[1] - um[1]) as f32]));
                        e.1.extend(m.1);
                        e.2.extend(m.2);
                        e.3.extend(m.3.iter().map(|i| i + k));
                    }
                    netze.lock().extend(v.into_iter().map(|m| (n - nb, m)));
                } else {
                    let m = fernnetz(l, a.0, a.1, BLOCK, 16);
                    netze.lock().push((n - nb, m));
                }
            } else {
                let n = n - nb - na;
                let t = STOFFE[n]();
                texturen.lock().push((n, t));
            }
        });
        let mut bilder = core::mem::take(&mut *bilder.lock());
        bilder.sort_unstable_by_key(|b| b.0);
        let mut netze = core::mem::take(&mut *netze.lock());
        netze.sort_unstable_by_key(|b| b.0);
        let mut texturen = core::mem::take(&mut *texturen.lock());
        texturen.sort_unstable_by_key(|b| b.0);
        let t1 = plat::time_us();
        let vorher = r.texture_bytes();
        let mut bild_stoffe = Vec::new();
        for (_, px) in &bilder {
            let t = r.add_texture(&TextureData { width: BILD_N as u32, height: BILD_N as u32, rgba: px, srgb: true, nearest: false })?;
            let mut m = Material::textured(TextureRef { texture: t, sampling: Sampling::LINEAR });
            m.roughness = 1.0;
            bild_stoffe.push(r.add_material(&m)?);
        }
        let mut stoffe = Vec::new();
        let mut leuchten = Vec::new();
        for (_, liste) in &texturen {
            let mut v: Vec<MaterialId> = Vec::new();
            let mut da: Vec<Option<TextureRef>> = Vec::new();
            for t in liste {
                let mut bild = |n: usize, rgba: &[u8], srgb: bool| -> gpu::Result<TextureRef> { Ok(TextureRef { texture: r.add_texture(&TextureData { width: n as u32, height: n as u32, rgba, srgb, nearest: false })?, sampling: Sampling::LINEAR }) };
                let textur = match t.gleich {
                    Some(k) => da[k],
                    None if t.n > 0 => Some(bild(t.n, &t.rgba, true)?),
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
                let mut d = MaterialDesc::new(m);
                d.double_sided = t.beidseitig;
                if let Some(f) = &t.fein {
                    let mut q = Detail::new(f.mal);
                    (q.albedo, q.normal, q.strength, q.fade) = (Some(bild(f.n, &f.farbe, false)?), Some(bild(f.n, &f.normal, false)?), f.stark, f.bis);
                    d.detail = Some(q);
                }
                let id = r.add_material_desc(&d)?;
                if t.licht.is_some() {
                    leuchten.push((id, d));
                }
                v.push(id);
            }
            stoffe.push(v);
        }
        let mut fern = Vec::with_capacity(innen);
        let mut dreiecke = 0;
        for (n, (um, bild, m)) in netze {
            let mesh = netz_hin(r, &m)?;
            dreiecke += m.3.len() / 3;
            let da = s.add(Instance { mesh, material: bild_stoffe[bild], transform: Transform::at([um[0], 0.0, um[1]]) })?;
            if n < innen {
                fern.push(Fern { mesh, bild, um, da: Some(da) });
            }
        }
        // ---- the airfields' own woods from above
        let m = weite::kronendach(g);
        let mesh = netz_hin(r, &m)?;
        let mut dach = |x: f64| s.add(Instance { mesh, material: stoffe[wald::DACH.0 as usize][wald::DACH.1 as usize], transform: Transform::at([x, -900.0, 0.0]) });
        let dach = [dach(0.0)?, dach(OST)?];
        crate::out(&format!("  der Landstrich von fern: {dreiecke} Dreiecke, {nb} Bilder; {:.1} s gerechnet, {:.1} s zur Karte\n", (t1 - t0) as f64 / 1e6, (plat::time_us() - t1) as f64 / 1e6));
        let waldung = wald::waldung::Waldung::neu(r, fertig)?;
        let mut haeuser = haeuser::zellen::Zellen::default();
        haeuser.laden(r, waldung.baeume.clone())?;
        let bestellung = felder::nah::Bestellung::neu(r)?;
        let kleinkram = wald::kleines::Kleinkram::neu(r, waldung.baeume.blaetter, wald::kleines::RINDEN.map(|n| waldung.baeume.rinden[n as usize]))?;
        crate::out(&format!("  Texturen des Landstrichs: {:.0} MB auf der Karte\n", (r.texture_bytes() - vorher) as f64 / 1e6));
        Ok(Teile { welt, stoffe, bilder: bild_stoffe, fern, bx, kacheln: BTreeMap::new(), arbeit: plat::Job::new(), im_bau: Vec::new(), fertig: Arc::new(SpinLock::new(Vec::new())), warten: Vec::new(), tief: false, dach, dach_da: 0.0, haeuser, waldung, farbgrund: Default::default(), bestellung, kleinkram, zeiten: [0; 8], kraut: Default::default(), kraut_land: false, belichtung: [0.0, 1.0, 0.0], leuchten, haelt: 0, becken: Default::default(), becken_hoch: [0; 3], abend: 0.0, wasser: wasser::Karten::neu(g, klasse, wege::im_strom(l)), feines: feines::Feines::default(), zuschnitt: None, dreiecke: 0 })
    }

    fn hinein(&mut self, r: &mut Renderer, s: &mut Scene, ((i, k), um, teile): ((i32, i32), [f64; 2], Vec<Teil>)) -> gpu::Result<()> {
        let mut v = Vec::with_capacity(teile.len());
        for (stoff, wann, m) in &teile {
            let mesh = netz_hin(r, m)?;
            if *wann == Wann::Weit {
                r.set_far_caster(mesh, true)?;
            }
            v.push((mesh, *stoff, *wann, None));
            self.dreiecke += m.3.len() / 3;
        }
        let _ = s;
        self.kacheln.insert((i, k), Kachel { teile: v, um });
        Ok(())
    }

    /// what is to be seen from there: squares come and go; `sofort`: all at once
    /// what fell and what was run over in the places (game2_core land_boden.rs)
    pub fn gefallen(&mut self, s: &mut Scene, faelle: &[game2_core::land_boden::Landfall], platt: &[(u16, bool, u32, u32)]) -> gpu::Result<()> {
        self.haeuser.gefallen(s, &self.welt, faelle, platt)
    }

    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, auge: Vec3, sofort: bool, gefallen: &[game2_core::land_boden::Landfall]) -> gpu::Result<()> {
        let mut t = plat::time_us();
        let mut zeiten = [0u64; 8];
        let mut lap = |n: usize| { let j = plat::time_us(); zeiten[n] = j - t; t = j; };
        let l = self.welt.l;
        // ---- how low the eye is
        let hoch = auge.y - boden(l, auge.x, auge.z);
        self.tief = hoch < if self.tief { NAH_HOCH + 15.0 } else { NAH_HOCH };
        let weg = |i: i32, k: i32| {
            // (from the eye to the square's nearest point)
            let (x, z) = (X0 + i as f64 * KACHEL, Z0 + k as f64 * KACHEL);
            let (a, b) = ((x - auge.x).max(auge.x - x - KACHEL).max(0.0), (z - auge.z).max(auge.z - z - KACHEL).max(0.0));
            sqrt(a * a + b * b)
        };
        // ---- what is too far goes
        let fort: Vec<(i32, i32)> = self.kacheln.keys().copied().filter(|&(i, k)| weg(i, k) > FORT).collect();
        for q in fort {
            let Some(t) = self.kacheln.remove(&q) else { continue };
            for (mesh, _, _, da) in t.teile {
                if let Some(id) = da {
                    s.remove(id)?;
                }
                r.remove_mesh(mesh)?;
            }
        }
        // ---- what comes
        let (ei, ek) = (((auge.x - X0) / KACHEL) as i32, ((auge.z - Z0) / KACHEL) as i32);
        let n = (WEIT / KACHEL) as i32 + 2;
        let mut soll: Vec<((i32, i32), f64)> = Vec::new();
        for k in (ek - n).max(0)..=(ek + n).min(self.welt.nz - 1) {
            for i in (ei - n).max(0)..=(ei + n).min(self.welt.nx - 1) {
                let d = weg(i, k);
                if d < WEIT && !self.kacheln.contains_key(&(i, k)) && !self.im_bau.contains(&(i, k)) && !self.warten.iter().any(|w| w.0 == (i, k)) {
                    soll.push(((i, k), d));
                }
            }
        }
        soll.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        if sofort && !soll.is_empty() {
            let fertig = SpinLock::new(Vec::new());
            let _ = plat::parallel_for(soll.len(), &|n, _| {
                let (i, k) = soll[n].0;
                let (um, t) = self.welt.bauen(i, k);
                fertig.lock().push(((i, k), um, t));
            });
            let v = core::mem::take(&mut *fertig.lock());
            for q in v {
                self.hinein(r, s, q)?;
            }
        } else if self.arbeit.done() || self.im_bau.is_empty() {
            self.im_bau.clear();
            self.warten.append(&mut self.fertig.lock());
            if !soll.is_empty() {
                let v: Vec<(i32, i32)> = soll.iter().take(12).map(|q| q.0).collect();
                let (w, f, a) = (self.welt.clone(), self.fertig.clone(), v.clone());
                self.arbeit.set(v.len() as u64, move |n, _| {
                    let (i, k) = a[n];
                    let (um, t) = w.bauen(i, k);
                    f.lock().push(((i, k), um, t));
                });
                if self.arbeit.start() {
                    self.im_bau = v;
                }
            }
        }
        // (one a picture, when many wait two)
        for _ in 0..if self.warten.len() > 6 { 2 } else { 1 } {
            if let Some(q) = self.warten.pop() {
                let t = plat::time_us();
                self.hinein(r, s, q)?;
                self.haelt = self.haelt.max(plat::time_us() - t);
            }
        }
        lap(0);
        // ---- the nearer town
        let tief = self.tief;
        self.haeuser.setzen(r, s, &self.welt, &self.stoffe, auge, hoch, sofort, &|(i, k)| tief && weg(i, k) < NAH)?;
        self.becken = r.pool_use();
        for (h, b) in self.becken_hoch.iter_mut().zip(self.becken) {
            *h = (*h).max(b.0);
        }
        lap(1);
        // ---- what is seen only near by
        self.feines.setzen(r, s, &self.welt, &self.stoffe, auge, hoch, sofort)?;
        lap(2);
        // ---- the waters
        self.wasser.setzen(s, &self.welt, auge, hoch, sofort)?;
        lap(3);
        // ---- the trees, the roof of the woods
        self.waldung.setzen(r, s, &self.welt, auge, hoch, sofort, gefallen)?;
        lap(4);
        self.bestellung.setzen(s, &self.welt, auge, hoch, sofort)?;
        lap(5);
        self.kleinkram.setzen(s, &self.welt, auge, hoch, sofort)?;
        lap(6);
        self.unten(s, auge, hoch, sofort)?;
        lap(7);
        self.zeiten = zeiten;
        // ---- which of their meshes are shown
        for (&(i, k), t) in &mut self.kacheln {
            let nah = self.tief && weg(i, k) < NAH && !self.haeuser.boden_fehlt(&self.welt, (i, k));
            let ort = self.haeuser.da((i, k));
            for (mesh, stoff, wann, da) in &mut t.teile {
                let soll = match wann { Wann::Immer => true, Wann::Fern => !nah, Wann::Nah => nah, Wann::Weit => !ort };
                if soll && da.is_none() {
                    *da = Some(s.add(Instance { mesh: *mesh, material: self.stoffe[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([t.um[0], if *wann == Wann::Fern { HUB } else { 0.0 }, t.um[1]]) })?);
                } else if let (false, Some(id)) = (soll, *da) {
                    s.remove(id)?;
                    *da = None;
                }
            }
        }
        // ---- the far squares where not all four of the others are
        for (n, f) in self.fern.iter_mut().enumerate() {
            let (i, k) = (2 * (n as i32 % self.bx), 2 * (n as i32 / self.bx));
            let voll = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|(a, b)| self.kacheln.contains_key(&(i + a, k + b)));
            if voll {
                if let Some(id) = f.da.take() {
                    s.remove(id)?;
                }
            } else if f.da.is_none() {
                f.da = Some(s.add(Instance { mesh: f.mesh, material: self.bilder[f.bild], transform: Transform::at([f.um[0], 0.0, f.um[1]]) })?);
            }
        }
        self.zuschneiden(s, auge, &weg)?;
        // ---- the roof of crowns over the airfields' woods (bild_weite.rs)
        let da = clamp((auge.y - weite::DACH_AB[0]) / (weite::DACH_AB[1] - weite::DACH_AB[0]), 0.0, 1.0);
        if (da - self.dach_da).abs() > 0.004 || (da != self.dach_da && (da == 0.0 || da == 1.0)) {
            self.dach_da = da;
            for (id, x) in self.dach.iter().zip([0.0, OST]) {
                s.set_transform(*id, &Transform::at([x, if da > 0.0 { (da - 1.0) * (weite::DACH + 2.0) } else { -900.0 }, 0.0]))?;
            }
        }
        Ok(())
    }

    /// (after the airfields' plants are made) what grows in the region
    pub fn krauten(&mut self, r: &mut Renderer, platz: &[PlantKind]) -> gpu::Result<()> {
        self.kraut = [platz.to_vec(), grund::kraut_arten(r, platz, self.waldung.baeume.blaetter)?];
        Ok(())
    }

    /// the ground's colours, its plants, the eye that grows used to the dark under trees
    fn unten(&mut self, s: &mut Scene, auge: Vec3, hoch: f64, sofort: bool) -> gpu::Result<()> {
        self.farbgrund.setzen(s, &self.welt, auge, self.tief || hoch < NAH_HOCH + 20.0, sofort)?;
        // (the airfields' heath goes on a little into the wood round them)
        let weit = (auge.x - flugplatz::platz(auge.x)).abs().max(auge.z.abs());
        let land = weit > if self.kraut_land { 1950.0 } else { 2050.0 };
        if land != self.kraut_land && !s.plants().is_empty() && !self.kraut[1].is_empty() {
            self.kraut_land = land;
            s.set_plants(&self.kraut[usize::from(land)])?;
        }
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

    /// a vehicle rolled over a place out in the land; `neu`: a new game, everything stands again
    pub fn walzen(&mut self, s: &mut Scene, x: f64, z: f64, r: f64) -> gpu::Result<()> {
        self.bestellung.walzen(s, x, z, r)
    }

    pub fn aufrichten(&mut self, s: &mut Scene) -> gpu::Result<()> {
        self.bestellung.aufrichten(s)
    }

    /// how much the windows shine (0: day)
    pub fn abend(&mut self, r: &mut Renderer, an: f32) -> gpu::Result<()> {
        if an != self.abend {
            self.abend = an;
            for (id, d) in &mut self.leuchten {
                d.material.emissive = [an; 3];
                r.set_material_desc(*id, d)?;
            }
        }
        Ok(())
    }

    /// the ground itself is drawn only where one stands on it (Wann::Nah) and on the airfields' own maps: everywhere else sheets lie in its place
    fn zuschneiden(&mut self, s: &mut Scene, auge: Vec3, weg: &dyn Fn(i32, i32) -> f64) -> gpu::Result<()> {
        // (as far as the ground's coarsest level goes)
        const N: i32 = 40;
        let (i0, k0) = (((auge.x - X0) / KACHEL) as i32 - N / 2, ((auge.z - Z0) / KACHEL) as i32 - N / 2);
        let mut hidden = vec![true; (N * N) as usize];
        if self.tief {
            for (n, h) in hidden.iter_mut().enumerate() {
                let (i, k) = (i0 + n as i32 % N, k0 + n as i32 / N);
                *h = !(self.kacheln.contains_key(&(i, k)) && weg(i, k) < NAH && !self.haeuser.boden_fehlt(&self.welt, (i, k)));
            }
        }
        // (their edges a little out: the sheets there end in steps of 50 m)
        let platz = |o: f64| { let r = flugplatz::FLUR_AB + 26.0; [o - r, -r, o + r, r] };
        let c = TerrainCut { corner: [X0 + i0 as f64 * KACHEL, Z0 + k0 as f64 * KACHEL], edge: KACHEL, size: [N as u32; 2], hidden, keep: vec![platz(0.0), platz(OST)], holes: wege::tunnel::loecher(&self.welt, auge) };
        if self.zuschnitt.as_ref() != Some(&c) {
            s.set_terrain_cut(Some(&c))?;
            self.zuschnitt = Some(c);
        }
        Ok(())
    }

    pub fn welt(&self) -> Arc<Welt> {
        self.welt.clone()
    }

    /// (for the measurements) vertices put up so far
    pub fn hinauf(&self) -> usize {
        self.dreiecke + self.haeuser.hinauf
    }

    /// squares that are not there yet
    pub fn wartet(&self) -> usize {
        self.im_bau.len() + self.warten.len() + self.haeuser.wartet() + self.feines.wartet() + self.waldung.wartet() + self.bestellung.wartet() + self.kleinkram.wartet()
    }

    /// for the measurements: squares, those that wait
    pub fn stand(&self) -> String {
        format!("{} Quadrate, {} warten, {:.1} Mio. Dreiecke gebaut, ein Quadrat hielt höchstens {:.1} ms auf; Netzbecken {:?}, höchstens {:?} belegt; {}; {}; Wasser: {} Blätter, längster Bau {:.0} ms; {}; {}; {} Kleinteile", self.kacheln.len(), self.im_bau.len() + self.warten.len(), self.dreiecke as f64 / 1e6, self.haelt as f64 / 1000.0, self.becken, self.becken_hoch, self.haeuser.stand(), self.feines.stand(), self.wasser.zahl, self.wasser.laengste as f64 / 1000.0, self.waldung.stand(), self.bestellung.stand(), self.kleinkram.zahl())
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

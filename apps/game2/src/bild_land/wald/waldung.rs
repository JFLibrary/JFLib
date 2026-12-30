// bild_land/wald/waldung -- the trees of the land about the eye
//
//   Kachel     a square of 100 m with all its trees: near by whole models (each falls back to its picture by its own size), then the pictures of all of
//              them, then of the tall ones alone
//   Block      a square of 500 m, from there on out: the trees that stand by themselves, along roads and streams, at a wood's edge, in the gardens of the
//              places as long as the nearer town is not there (haeuser/zellen.rs); of the woods pieces of some thirty trees as one picture
//              (../baeume/horste.rs)
//   Dach       a square of 500 m of the woods' roof as a mesh: nobody sees it (from a kilometre on the ground itself is as high as their crowns:
//              ../mod.rs Quelle), it throws the far shadows about the eye: under the crowns it is dark
//   Fallen     what lies: it turns about its foot, then stays down
//
// A tree's picture is the same in a square and in a block; where both have it nothing is seen of that.  What goes and comes fades by its size on the
// screen (../baeume/mod.rs FERN_BIS, horste.rs): squares and blocks are there before that begins, and nothing appears when they come.
// What changes in a picture is counted: a square's trees come and go some hundred at a time, the nearest first.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::land_boden::{Baumrest, Landfall};
use landstrich::baeume::Wuchs;
use landstrich::Landstrich;
use physics::math::clamp;
use physics::{Quat, Vec3};
use render3d::{Instance, InstanceId, Material, MaterialId, MeshId, MeshViews, Renderer, Scene, Transform};

use super::super::baeume::horste::{self, Kronen};
use super::super::baeume::{Baeume, Tafel, Vorrat, Wahl, FERN_BIS};
use super::super::schlange::{Art, Blick, Nr, Schlange, Strom, Zeitmass};
use super::super::{am_platz, boden, netz_hin, ringe, Welt, KACHEL, X0, Z0};
use super::dach::{self, Dachbau};

const SEITE: f64 = 100.0;
/// how far whole models, all the pictures, the tall ones' reach (m, from the eye to the square); beyond the last they go
const NAH: f64 = 250.0;
pub const ALLE: f64 = 900.0;
pub const WEIT: f64 = 1.20 * FERN_BIS[0] as f64;
const FORT: f64 = 1.32 * FERN_BIS[0] as f64;
/// so tall a tree is seen from beyond ALLE (m)
pub const HOCH: f32 = 5.0;
/// through a glass one sees whole models as much farther out as it magnifies, at most so many times
const GLAS: f64 = 7.0;
/// instances put in and taken out in a picture
const JE_BILD: usize = 1400;
/// the blocks: their side, how far they reach
const BLOCK: f64 = 500.0;
const BLOCK_WEIT: f64 = horste::BIS as f64;
const BLOCK_FORT: f64 = 1.08 * BLOCK_WEIT;
/// the trees by themselves in them
pub const EINZELN: f64 = 1.02 * FERN_BIS[1] as f64;
/// as far as the far shadows' maps go
const DACH_WEIT: f64 = 2100.0;
const DACH_FORT: f64 = 2700.0;
/// from so high above the ground on there are none: the last pieces of the woods are about to go
const DACH_HOCH: f64 = 4900.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stufe {
    Keine,
    Hohe,
    Alle,
    Nah,
}

struct Stelle {
    wahl: Wahl,
    ort: [f64; 3],
    /// its turn, a little out of the vertical
    rot: [f32; 4],
    hoch: f32,
    /// it stands by itself or at a wood's edge: it is seen from far away
    allein: bool,
}

#[derive(Default)]
struct Kachel {
    stellen: Vec<Stelle>,
    /// the ground's height in its middle
    y: f64,
    stufe: Option<Stufe>,
    ids: Vec<InstanceId>,
    /// (near) where each tree's instances begin
    ab: Vec<u32>,
}

/// a piece of a wood
struct Horst {
    kronen: Kronen,
    ton: usize,
    wurf: u32,
    t: Transform,
}

/// what of a block can be shown by itself: its trees, its woods, what of a place's kilometre lies in it
#[derive(Clone, Copy, PartialEq, Eq)]
enum Teil {
    Allein,
    Horste,
    Ort,
}
const TEILE: [Teil; 3] = [Teil::Allein, Teil::Horste, Teil::Ort];

#[derive(Default)]
struct Block {
    allein: Vec<Stelle>,
    horste: Vec<Horst>,
    ort: Vec<Stelle>,
    /// for each part its instances, how many of its things are in
    drin: [(Vec<InstanceId>, usize); 3],
    /// where each tree's instances begin (Allein, Ort)
    ab: [Vec<u32>; 3],
}

impl Block {
    fn zahl(&self, t: Teil) -> usize {
        match t { Teil::Allein => self.allein.len(), Teil::Horste => self.horste.len(), Teil::Ort => self.ort.len() }
    }
}

type Dach = (MeshId, InstanceId);

/// (for the measurements, t_wald_bilder.rs --farben) no trees: what the map makes of the woods by itself
pub static OHNE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

pub struct Waldung {
    pub baeume: Arc<Baeume>,
    dachstoff: MaterialId,
    strom: Strom<Kachel>,
    kacheln: BTreeMap<Nr, Kachel>,
    blockstrom: Strom<Block>,
    bloecke: BTreeMap<Nr, Block>,
    dachstrom: Strom<Dachbau>,
    daecher: BTreeMap<Nr, Option<Dach>>,
    /// what lies, by its place (tenths of a metre); those that still fall
    liegt: BTreeMap<Nr, Landfall>,
    /// trees without their crowns: ../stuempfe.rs has what is left
    kahl: Arc<super::super::stuempfe::Entkront>,
    zahl_gefallen: usize,
    /// how high the land goes
    gipfel: Option<f64>,
    /// (for the measurements) the most a picture took (µs)
    pub laengste: u64,
}

fn stelle(x: f32, z: f32) -> Nr {
    (landstrich::noise::floor_i(x * 10.0 + 0.5), landstrich::noise::floor_i(z * 10.0 + 0.5))
}

/// how far over a tree has gone after `t` seconds (rad)
fn kippt(t: f64) -> f64 {
    let u = clamp(t / 1.5, 0.0, 1.0);
    let w = if t < 1.5 { 86.0 * u * u * u } else { 86.0 - 5.0 * physics::math::sin(clamp((t - 1.5) / 0.45, 0.0, 1.0) * core::f64::consts::PI) };
    w.to_radians()
}

/// how a tree of the land stands
fn stellen(w: &Welt, tafel: &Tafel, b: &landstrich::baeume::Baum) -> Stelle {
    let l = w.l;
    let gier = (b.wurf & 0xFFF) as f32 / 4096.0 * core::f32::consts::TAU;
    let neigt = [((b.wurf >> 12 & 0xFF) as f32 / 255.0 - 0.5) * 0.050, ((b.wurf >> 20 & 0xFF) as f32 / 255.0 - 0.5) * 0.050];
    let (s, c) = (landstrich::math::sin(0.5 * gier), landstrich::math::cos(0.5 * gier));
    // (turned about its axis, then leaned a little)
    let rot = [neigt[0] * c + neigt[1] * s, s, neigt[1] * c - neigt[0] * s, c];
    let n = landstrich::math::sqrt(rot.iter().map(|v| v * v).sum::<f32>());
    Stelle { wahl: tafel.wahl(b.art, b.wuchs, b.hoch, b.wurf), ort: [b.x as f64, boden(l, b.x as f64, b.z as f64) - 0.04, b.z as f64], rot: rot.map(|v| v / n), hoch: b.hoch, allein: b.wuchs == Wuchs::Frei }
}

/// a tree of the land as it stands in the picture (../stuempfe.rs: what fire left of one): its model, where it is, whether it stands by itself
pub fn gestalt(w: &Welt, tafel: &Tafel, b: &landstrich::baeume::Baum) -> (Wahl, Transform, bool) {
    let s = stellen(w, tafel, b);
    (s.wahl, Transform { pos: s.ort, rot: s.rot, scale: [s.wahl.gross; 3] }, s.allein)
}

/// ... of a place: the `n`th one of the place `o`
pub fn gestalt_ort(w: &Welt, tafel: &Tafel, o: u32, n: u32) -> (Wahl, Transform) {
    let ort = &w.l.orte[o as usize];
    let t = &ort.bestand.baeume[n as usize];
    let (px, pz) = ((ort.x + t.x) as f64, (ort.z + t.z) as f64);
    // (as haeuser/modelle.rs has them)
    let q = 0.5 * super::super::haeuser::form::wuerfel(n ^ o << 16, 3) * core::f32::consts::TAU;
    let wahl = super::super::haeuser::modelle::baumwahl(tafel, t.art, t.hoch, super::super::haeuser::zellen::stelle((ort.x + t.x, ort.z + t.z)));
    (wahl, Transform { pos: [px, boden(w.l, px, pz), pz], rot: [0.0, landstrich::math::sin(q), 0.0, landstrich::math::cos(q)], scale: [wahl.gross; 3] })
}

/// how far the eye is over or under the crowns of a square whose ground is at `y`
fn ueber(auge: f64, y: f64) -> f64 {
    ((auge - y).abs() - 28.0).max(0.0)
}

fn rechnen(w: &Welt, tafel: &Tafel, (i, k): Nr) -> Kachel {
    let l = w.l;
    let (x, z) = (X0 + i as f64 * SEITE, Z0 + k as f64 * SEITE);
    let mut out = Kachel { y: boden(l, x + 0.5 * SEITE, z + 0.5 * SEITE), ..Kachel::default() };
    let mut roh = Vec::new();
    landstrich::baeume::im_kasten(l, [x as f32, z as f32, (x + SEITE) as f32, (z + SEITE) as f32], &mut |b| roh.push(b));
    out.stellen.extend(roh.iter().map(|b| stellen(w, tafel, b)));
    // (the tall ones first)
    out.stellen.sort_by(|a, b| b.hoch.total_cmp(&a.hoch));
    out
}

fn block_rechnen(w: &Welt, tafel: &Tafel, (i, k): Nr) -> Block {
    let l = w.l;
    let (x, z) = (X0 + i as f64 * BLOCK, Z0 + k as f64 * BLOCK);
    let kasten = [x as f32, z as f32, (x + BLOCK) as f32, (z + BLOCK) as f32];
    let mut out = Block::default();
    // ---- the trees that stand by themselves, at a wood's edge
    landstrich::baeume::einzelne(l, kasten, &mut |b| if b.hoch > HOCH { out.allein.push(stellen(w, tafel, &b)) });
    // ---- those of the places: as haeuser/modelle.rs has them
    let km = ((x - X0) / KACHEL, (z - Z0) / KACHEL);
    for &(o, n) in &w.an(km.0 as i32, km.1 as i32).baeume {
        let ort = &l.orte[o as usize];
        let t = &ort.bestand.baeume[n as usize];
        let (px, pz) = ((ort.x + t.x) as f64, (ort.z + t.z) as f64);
        if px < x || px >= x + BLOCK || pz < z || pz >= z + BLOCK || t.hoch < 3.0 || w.ortsbild[o as usize].fehlt(n) {
            continue;
        }
        let (wahl, t0) = gestalt_ort(w, tafel, o, n);
        out.ort.push(Stelle { wahl, ort: t0.pos, rot: t0.rot, hoch: t.hoch, allein: true });
    }
    // ---- the woods, piece by piece: each stand's pieces lie along its rows
    let mut da = landstrich::baeume::Bestaende::neu(l, kasten);
    da.stuecke(l, kasten, &|b| { let (kr, _) = dach::art(b); 0.88 * horste::seite(kr) * dach::gross(b) }, &mut |b, px, pz, h| {
        if am_platz(px as f64, pz as f64) {
            return;
        }
        let (kronen, ton) = dach::art(b);
        let gross = dach::gross(b);
        // (turned as it comes: they overlap a little)
        let q = (h & 0xFF) as f64 / 256.0 * core::f64::consts::PI;
        let (s, c) = physics::math::sincos(q);
        let (px, pz) = (px as f64, pz as f64);
        // (a slope under it: it stands as high as the ground is on the mean)
        let r = 0.3 * horste::seite(kronen) as f64 * gross as f64;
        let y = 0.25 * (boden(l, px + r, pz) + boden(l, px - r, pz) + boden(l, px, pz + r) + boden(l, px, pz - r));
        out.horste.push(Horst { kronen, ton, wurf: h >> 8, t: Transform { pos: [px, y, pz], rot: [0.0, s as f32, 0.0, c as f32], scale: [gross; 3] } });
    });
    out
}

/// the trees' models, worked out and on the GPU (bild_munster.rs asks for them first: the airfields' own trees are among them)
pub fn baeume(r: &mut Renderer) -> gpu::Result<Arc<Baeume>> {
    let t0 = plat::time_us();
    let vorrat = Vorrat::neu(r.compressed_textures());
    let t1 = plat::time_us();
    let baeume = Arc::new(Baeume::neu(r, vorrat)?);
    crate::out(&format!("  die Bäume: {} Dreiecke, {:.0} MB Texturen; {:.1} s gerechnet, {:.1} s zur Karte\n", baeume.dreiecke, baeume.bytes as f64 / 1e6, (t1 - t0) as f64 / 1e6, (plat::time_us() - t1) as f64 / 1e6));
    Ok(baeume)
}

impl Waldung {
    pub fn neu(r: &mut Renderer, baeume: Arc<Baeume>) -> gpu::Result<Waldung> {
        let dachstoff = r.add_material(&Material::color(0.05, 0.08, 0.03))?;
        Ok(Waldung { baeume, dachstoff, strom: Strom::neu(Art::Baeume, 0), kacheln: BTreeMap::new(), blockstrom: Strom::neu(Art::Horste, 0), bloecke: BTreeMap::new(), dachstrom: Strom::neu(Art::Dach, 0), daecher: BTreeMap::new(), liegt: BTreeMap::new(), kahl: Arc::default(), zahl_gefallen: 0, gipfel: None, laengste: 0 })
    }

    /// (for the measurements)
    pub fn fehlt(&self, l: &'static Landstrich, auge: Vec3, hoch: f64, v: &mut crate::t_laden::Fehlt) {
        use super::super::zaehlen;
        let h = (hoch - 28.0).max(0.0);
        // (in the mountains a square lies a good deal higher or lower than the ground under the eye: each counts from where it is, as `setzen` has it)
        let zaehlen_baum = |weit: f64, s: Stufe| zaehlen(auge, SEITE, weit, 0.0, &|n| {
            let k = self.kacheln.get(&n);
            let y = k.map_or_else(|| l.offen((X0 + (n.0 as f64 + 0.5) * SEITE) as f32, (Z0 + (n.1 as f64 + 0.5) * SEITE) as f32) as f64, |k| k.y);
            let hoch = ueber(auge.y, y);
            let (x, z) = (X0 + n.0 as f64 * SEITE, Z0 + n.1 as f64 * SEITE);
            let (p, q) = ((x - auge.x).max(auge.x - x - SEITE).max(0.0), (z - auge.z).max(auge.z - z - SEITE).max(0.0));
            p * p + q * q + hoch * hoch >= weit * weit || k.is_some_and(|k| k.stufe.is_some_and(|q| q >= s))
        });
        v.push(("Bäume, ganze Modelle", zaehlen_baum(NAH, Stufe::Nah)));
        v.push(("Bäume, alle als Bild", zaehlen_baum(ALLE, Stufe::Alle)));
        v.push(("Bäume, die hohen", zaehlen_baum(WEIT, Stufe::Hohe)));
        v.push(("Wälder in Stücken", zaehlen(auge, BLOCK, BLOCK_WEIT, h, &|n| self.bloecke.contains_key(&n))));
        v.push(("Kronendach", zaehlen(auge, dach::SEITE, DACH_WEIT, 0.0, &|n| self.daecher.contains_key(&n))));
    }

    pub fn wartet(&self) -> usize {
        self.strom.warten.len() + self.blockstrom.warten.len() + self.dachstrom.warten.len()
    }

    pub fn stand(&self) -> String {
        let z = |s: Stufe| self.kacheln.values().filter(|k| k.stufe == Some(s)).map(|k| k.ids.len()).sum::<usize>();
        let b = |n: usize| self.bloecke.values().map(|b| b.drin[n].0.len()).sum::<usize>();
        format!("Bäume: {} nah, {} als Bild, {} nur hohe; in {} Blöcken {} einzelne, {} Waldstücke, {} der Orte; {} Dachstücke; längstes Bild {:.1} ms", z(Stufe::Nah), z(Stufe::Alle), z(Stufe::Hohe), self.bloecke.len(), b(0), b(1), b(2), self.daecher.values().flatten().count(), self.laengste as f64 / 1000.0)
    }

    /// how a tree of a square stands or lies
    fn lage(&self, st: &Stelle) -> Transform {
        if !self.kahl.is_empty() && self.kahl.contains_key(&stelle(st.ort[0] as f32, st.ort[2] as f32)) {
            return super::super::autos::FORT;
        }
        let mut t = Transform { pos: st.ort, rot: st.rot, scale: [st.wahl.gross; 3] };
        if let Some(f) = self.liegt.get(&stelle(st.ort[0] as f32, st.ort[2] as f32)) {
            legen(&mut t, f);
        }
        t
    }

    /// a square's trees into the scene as `stufe` has them -> how many instances changed
    fn zeigen(&mut self, s: &mut Scene, nr: Nr, stufe: Stufe) -> gpu::Result<usize> {
        let Some(mut k) = self.kacheln.remove(&nr) else { return Ok(0) };
        let mut n = k.ids.len();
        for id in k.ids.drain(..) {
            s.remove(id)?;
        }
        k.ab.clear();
        for st in &k.stellen {
            if stufe == Stufe::Keine || stufe == Stufe::Hohe && st.hoch < HOCH {
                break;
            }
            let t = self.lage(st);
            if stufe == Stufe::Nah {
                k.ab.push(k.ids.len() as u32);
                self.baeume.nah(s, &st.wahl, st.allein, &t, &mut k.ids)?;
            } else {
                self.baeume.fern(s, &st.wahl, st.allein, &t, &mut k.ids)?;
            }
        }
        n += k.ids.len();
        k.stufe = Some(stufe);
        self.kacheln.insert(nr, k);
        Ok(n)
    }

    /// a piece's tone: that of its stand, or half its trees have no leaves any more
    fn ton(&self, h: &Horst) -> usize {
        if self.kahl.is_empty() {
            return h.ton;
        }
        let r = 0.5 * horste::seite(h.kronen) * h.t.scale[0];
        let (x, z) = (h.t.pos[0] as f32, h.t.pos[2] as f32);
        let (a, b) = (stelle(x - r, z - r), stelle(x + r, z + r));
        let n = self.kahl.range((a.0, i32::MIN)..(b.0, i32::MIN)).filter(|t| (a.1..b.1).contains(&t.0.1) && t.1.2 != Baumrest::Braun).count();
        // (as many trees as its picture has are where they stand as far from each other as in it)
        if n as i32 >= horste::N * horste::N * 2 / 5 { horste::ZERSCHOSSEN } else { h.ton }
    }

    /// trees that have no crown any more
    pub fn entkront(&mut self, s: &mut Scene, neu: &Arc<super::super::stuempfe::Entkront>) -> gpu::Result<()> {
        if Arc::ptr_eq(&self.kahl, neu) || self.kahl.is_empty() && neu.is_empty() {
            return Ok(());
        }
        let alt = core::mem::replace(&mut self.kahl, neu.clone());
        let mut nrn: Vec<Nr> = Vec::new();
        let mut um: BTreeMap<Nr, [f32; 4]> = BTreeMap::new();
        for (_, (t, ..)) in alt.iter().filter(|n| !neu.contains_key(n.0)).chain(neu.iter().filter(|n| alt.get(n.0).is_none_or(|a| a.2 != n.1.2))) {
            nrn.push((((t.x as f64 - X0) / SEITE) as i32, ((t.z as f64 - Z0) / SEITE) as i32));
            // (the pieces of woods it may be in)
            for (dx, dz) in [(-25.0, -25.0), (25.0, -25.0), (-25.0, 25.0), (25.0, 25.0)] {
                let nr = (((t.x as f64 + dx - X0) / BLOCK) as i32, ((t.z as f64 + dz - Z0) / BLOCK) as i32);
                let u = um.entry(nr).or_insert([t.x, t.z, t.x, t.z]);
                *u = [u[0].min(t.x), u[1].min(t.z), u[2].max(t.x), u[3].max(t.z)];
            }
            // ---- far away it stands in a block
            let (ort, nr) = (stelle(t.x, t.z), (((t.x as f64 - X0) / BLOCK) as i32, ((t.z as f64 - Z0) / BLOCK) as i32));
            let Some(k) = self.bloecke.get(&nr) else { continue };
            for (teil, liste) in [(Teil::Allein, &k.allein), (Teil::Ort, &k.ort)] {
                let ((ids, drin), ab) = (&k.drin[teil as usize], &k.ab[teil as usize]);
                let Some(n) = liste.iter().take(*drin).position(|st| stelle(st.ort[0] as f32, st.ort[2] as f32) == ort) else { continue };
                let t = self.lage(&liste[n]);
                for &id in &ids[ab[n] as usize..ab.get(n + 1).map_or(ids.len(), |v| *v as usize)] {
                    s.set_transform(id, &t)?;
                }
            }
        }
        for (nr, u) in um {
            let Some(k) = self.bloecke.get(&nr) else { continue };
            for (h, id) in k.horste.iter().zip(&k.drin[Teil::Horste as usize].0) {
                let (x, z) = (h.t.pos[0] as f32, h.t.pos[2] as f32);
                if x > u[0] - 50.0 && x < u[2] + 50.0 && z > u[1] - 50.0 && z < u[3] + 50.0 {
                    self.baeume.horste.faerben(s, *id, self.ton(h))?;
                }
            }
        }
        nrn.sort_unstable();
        nrn.dedup();
        for nr in nrn {
            if let Some(st) = self.kacheln.get(&nr).and_then(|k| k.stufe) {
                self.zeigen(s, nr, st)?;
            }
        }
        Ok(())
    }

    /// what fell since the last picture, what is falling
    fn fallen(&mut self, s: &mut Scene, liste: &[Landfall]) -> gpu::Result<()> {
        if liste.is_empty() && !self.liegt.is_empty() {
            // (a new game: they stand again)
            let da: Vec<Nr> = self.liegt.keys().map(|n| ((((n.0 as f64 * 0.1) - X0) / SEITE) as i32, (((n.1 as f64 * 0.1) - Z0) / SEITE) as i32)).collect();
            self.liegt.clear();
            for nr in da {
                if let Some(st) = self.kacheln.get(&nr).and_then(|k| k.stufe) {
                    self.zeigen(s, nr, st)?;
                }
            }
        }
        for f in liste {
            let ort = stelle(f.stamm.x, f.stamm.z);
            let neu = !self.liegt.contains_key(&ort);
            if !neu && f.seit > 3.0 {
                continue;
            }
            self.liegt.insert(ort, *f);
            let nr = (((f.stamm.x as f64 - X0) / SEITE) as i32, ((f.stamm.z as f64 - Z0) / SEITE) as i32);
            let Some(k) = self.kacheln.get(&nr) else { continue };
            if k.stufe != Some(Stufe::Nah) {
                continue;
            }
            let Some(n) = k.stellen.iter().position(|st| stelle(st.ort[0] as f32, st.ort[2] as f32) == ort) else { continue };
            let t = self.lage(&k.stellen[n]);
            let ende = k.ab.get(n + 1).map_or(k.ids.len(), |v| *v as usize);
            for &id in &k.ids[k.ab[n] as usize..ende] {
                s.set_transform(id, &t)?;
            }
        }
        self.zahl_gefallen = liste.len();
        Ok(())
    }

    /// `ort_da`: the nearer town of this kilometre is there with its trees
    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Arc<Welt>, sch: &Schlange, b: &Blick, sofort: bool, zeit: &Zeitmass, gefallen: &[Landfall], ort_da: &dyn Fn(Nr) -> bool) -> gpu::Result<()> {
        let t0 = plat::time_us();
        self.fallen(s, gefallen)?;
        let (auge, hoch) = (b.auge, b.hoch);
        // (a tree is as high as a house: one is nearer to its crown than to its foot)
        let von = |(i, k): Nr, seite: f64, y: Option<f64>| Blick { hoch: y.map_or((hoch - 28.0).max(0.0), |y| ueber(auge.y, y)), ..*b }.weg(X0 + i as f64 * seite, Z0 + k as f64 * seite, seite);
        // ---- the trees: what is too far goes, what is missing comes, each square in its step
        let mut frei = if sofort { usize::MAX } else if zeit.frei() { JE_BILD } else { JE_BILD / 4 };
        let mut soll: Vec<(Nr, f32)> = Vec::new();
        // (over a valley the ridge beside one may be far nearer than the ground below)
        let l = w.l;
        let gipfel = *self.gipfel.get_or_insert_with(|| l.feld.v.iter().fold(0.0f32, |a, h| a.max(*h)) as f64);
        if auge.y - gipfel + b.tempo.y.min(0.0) * 6.0 < WEIT + 400.0 {
            let flach = Blick { hoch: 0.0, tempo: Vec3::new(b.tempo.x, 0.0, b.tempo.z), ..*b };
            soll.extend(ringe(auge, WEIT + 1500.0, SEITE).filter(|n| !self.kacheln.contains_key(n)).filter_map(|n| {
                let (x, z) = (X0 + n.0 as f64 * SEITE, Z0 + n.1 as f64 * SEITE);
                if flach.weg_bald(x, z, SEITE, 5.0) >= WEIT + 60.0 {
                    return None;
                }
                let c = Blick { hoch: ueber(auge.y, l.offen((x + 0.5 * SEITE) as f32, (z + 0.5 * SEITE) as f32) as f64), ..*b };
                (c.weg_bald(x, z, SEITE, 5.0) < WEIT + 60.0).then(|| (n, c.fehlt(x, z, SEITE, 6.0)))
            }));
        }
        {
            let (w, t) = (w.clone(), self.baeume.tafel.clone());
            self.strom.weiter(sch, soll, sofort, move |n| rechnen(&w, &t, n));
        }
        for (n, k) in self.strom.warten.drain(..) {
            self.kacheln.insert(n, k);
        }
        // (how much a glass magnifies: a pixel of a view of 60 degrees on 1080 lines is 0.00107 wide at a distance of one)
        let glas = clamp(0.00107 / b.pixel.max(1e-6), 1.0, GLAS);
        let ohne = OHNE.load(core::sync::atomic::Ordering::Relaxed);
        let mut wechsel: Vec<(f64, Nr, Stufe)> = Vec::new();
        let mut fort: Vec<Nr> = Vec::new();
        for (&n, k) in &self.kacheln {
            let d = von(n, SEITE, Some(k.y));
            let ist = k.stufe.unwrap_or(Stufe::Keine);
            // (a little farther before it steps back)
            let grenze = |g: f64, st: Stufe| d < if ist >= st { 1.12 * g } else { g };
            let mut nah = NAH;
            if glas > 1.3 && d < NAH * glas {
                // (only what the glass looks at)
                let (x, z) = (X0 + (n.0 as f64 + 0.5) * SEITE - auge.x, Z0 + (n.1 as f64 + 0.5) * SEITE - auge.z);
                let quer = (x * b.hin.z - z * b.hin.x).abs();
                if x * b.hin.x + z * b.hin.z > 0.0 && quer < SEITE + 1.1 / glas * d {
                    nah = NAH * glas;
                }
            }
            let st = if ohne { Stufe::Keine } else if grenze(nah, Stufe::Nah) { Stufe::Nah } else if grenze(ALLE, Stufe::Alle) { Stufe::Alle } else if grenze(WEIT, Stufe::Hohe) { Stufe::Hohe } else { Stufe::Keine };
            if k.stufe != Some(st) {
                wechsel.push((if st > ist { d } else { d + 4000.0 }, n, st));
            }
            if d > FORT {
                fort.push(n);
            }
        }
        wechsel.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, n, st) in wechsel {
            if frei == 0 {
                break;
            }
            let z = self.zeigen(s, n, st)?;
            frei = frei.saturating_sub(z.max(1));
        }
        for n in fort {
            if self.kacheln.get(&n).is_some_and(|k| k.ids.is_empty()) {
                self.kacheln.remove(&n);
            }
        }
        self.weiter_weg(s, w, sch, b, sofort, zeit, &mut frei, ort_da)?;
        // ---- the roof, for the shadows
        let weg = |n: Nr| Blick { hoch: 0.0, ..*b }.weg(X0 + n.0 as f64 * dach::SEITE, Z0 + n.1 as f64 * dach::SEITE, dach::SEITE);
        let soll: Vec<(Nr, f32)> = if ohne || hoch > DACH_HOCH { Vec::new() } else { ringe(auge, DACH_WEIT, dach::SEITE).filter(|n| !self.daecher.contains_key(n) && weg(*n) < DACH_WEIT).map(|n| (n, b.fehlt(X0 + n.0 as f64 * dach::SEITE, Z0 + n.1 as f64 * dach::SEITE, dach::SEITE, 5.0))).collect() };
        {
            let w = w.clone();
            self.dachstrom.weiter(sch, soll, sofort, move |(i, k)| dach::bauen(&w, i, k));
        }
        while zeit.frei() && let Some((n, b)) = self.dachstrom.warten.pop() {
            let d = self.decken(r, s, b)?;
            self.daecher.insert(n, d);
        }
        let fort: Vec<Nr> = self.daecher.keys().copied().filter(|n| ohne || hoch > 1.06 * DACH_HOCH || weg(*n) > DACH_FORT).collect();
        for n in fort {
            if let Some((mesh, id)) = self.daecher.remove(&n).flatten() {
                s.remove(id)?;
                r.remove_mesh(mesh)?;
            }
        }
        if !sofort {
            self.laengste = self.laengste.max(plat::time_us() - t0);
        }
        Ok(())
    }

    /// the blocks
    #[allow(clippy::too_many_arguments)]
    fn weiter_weg(&mut self, s: &mut Scene, w: &Arc<Welt>, sch: &Schlange, b: &Blick, sofort: bool, zeit: &Zeitmass, frei: &mut usize, ort_da: &dyn Fn(Nr) -> bool) -> gpu::Result<()> {
        let c = Blick { hoch: (b.hoch - 28.0).max(0.0), ..*b };
        let soll: Vec<(Nr, f32)> = ringe(b.auge, BLOCK_WEIT + 1500.0, BLOCK).filter(|n| !self.bloecke.contains_key(n)).filter_map(|n| {
            let (x, z) = (X0 + n.0 as f64 * BLOCK, Z0 + n.1 as f64 * BLOCK);
            (c.weg_bald(x, z, BLOCK, 5.0) < BLOCK_WEIT).then(|| (n, c.fehlt(x, z, BLOCK, 8.0)))
        }).collect();
        {
            let (w, t) = (w.clone(), self.baeume.tafel.clone());
            self.blockstrom.weiter(sch, soll, sofort, move |n| block_rechnen(&w, &t, n));
        }
        self.bloecke.extend(self.blockstrom.warten.drain(..));
        let je = (BLOCK / SEITE) as i32;
        let mut fort: Vec<Nr> = Vec::new();
        let ohne = OHNE.load(core::sync::atomic::Ordering::Relaxed);
        let mut wechsel: Vec<(f64, Nr, Teil, bool)> = Vec::new();
        for (&n, k) in &self.bloecke {
            let d = c.weg(X0 + n.0 as f64 * BLOCK, Z0 + n.1 as f64 * BLOCK, BLOCK);
            for t in TEILE {
                let (ids, drin) = &k.drin[t as usize];
                if k.zahl(t) == 0 {
                    continue;
                }
                let soll = !ohne && d < BLOCK_FORT && match t {
                    // (as long as not every one of its squares has them)
                    Teil::Allein => d < if *drin > 0 { 1.06 * EINZELN } else { EINZELN } && !(d < WEIT && (0..je * je).all(|q| self.kacheln.get(&(n.0 * je + q % je, n.1 * je + q / je)).is_some_and(|k| k.stufe.is_some_and(|s| s >= Stufe::Hohe)))),
                    // (they come in from a good way before the trees go)
                    Teil::Horste => d < BLOCK_WEIT || *drin > 0,
                    Teil::Ort => d < if *drin > 0 { 1.06 * EINZELN } else { EINZELN } && !ort_da((n.0.div_euclid((KACHEL / BLOCK) as i32), n.1.div_euclid((KACHEL / BLOCK) as i32))),
                };
                if soll && *drin < k.zahl(t) || !soll && !ids.is_empty() {
                    wechsel.push((if soll { d } else { d + 20_000.0 }, n, t, soll));
                }
            }
            if d > BLOCK_FORT && k.drin.iter().all(|d| d.0.is_empty()) {
                fort.push(n);
            }
        }
        for n in fort {
            self.bloecke.remove(&n);
        }
        wechsel.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, n, t, soll) in wechsel {
            if *frei == 0 || !zeit.frei() && *frei < JE_BILD / 4 {
                break;
            }
            let Some(mut k) = self.bloecke.remove(&n) else { continue };
            let (mut ids, mut drin) = core::mem::take(&mut k.drin[t as usize]);
            let mut ab = core::mem::take(&mut k.ab[t as usize]);
            if soll {
                while drin < k.zahl(t) && *frei > 0 {
                    match t {
                        Teil::Horste => { let h = &k.horste[drin]; self.baeume.horste.setzen(s, h.kronen, self.ton(h), h.wurf, &h.t, &mut ids)? }
                        _ => { let st = &if t == Teil::Ort { &k.ort } else { &k.allein }[drin]; ab.push(ids.len() as u32); self.baeume.fern(s, &st.wahl, true, &self.lage(st), &mut ids)? }
                    }
                    drin += 1;
                    *frei -= 1;
                }
            } else {
                *frei = frei.saturating_sub(ids.len());
                for id in ids.drain(..) {
                    s.remove(id)?;
                }
                (drin, ab) = (0, Vec::new());
            }
            (k.drin[t as usize], k.ab[t as usize]) = ((ids, drin), ab);
            self.bloecke.insert(n, k);
        }
        Ok(())
    }

    fn decken(&self, r: &mut Renderer, s: &mut Scene, b: Dachbau) -> gpu::Result<Option<Dach>> {
        if b.netz.3.is_empty() {
            return Ok(None);
        }
        let mesh = netz_hin(r, &b.netz)?;
        r.set_far_caster(mesh, true)?;
        r.set_mesh_views(mesh, MeshViews { camera: false, cascades: [false; 4] })?;
        Ok(Some((mesh, s.add(Instance { mesh, material: self.dachstoff, transform: Transform::at([b.um[0], 0.0, b.um[1]]) })?)))
    }
}

/// a tree on its way down, or down
pub fn legen(t: &mut Transform, f: &Landfall) {
    let w = kippt(f.seit);
    let achse = Vec3::Y.cross(Vec3::new(f.hin[0], 0.0, f.hin[1])).normalize_or_zero();
    let q = Quat::from_axis_angle(achse, w);
    let r = t.rot;
    let q = q.mul(Quat { x: r[0] as f64, y: r[1] as f64, z: r[2] as f64, w: r[3] as f64 });
    t.rot = [q.x as f32, q.y as f32, q.z as f32, q.w as f32];
    // (what lies rests on its trunk's side)
    t.pos[1] += 0.12 * clamp(w, 0.0, 1.0);
}

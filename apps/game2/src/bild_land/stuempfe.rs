// bild_land/stuempfe -- trees that stand and are not whole any more: splintered trunks (their crowns gone to shells or falling rubble), bare ones, ones with
// scorched leaves (game2_core land_boden/schaden.rs: which is what).  Everywhere else in the picture they are left out meanwhile (haeuser/zellen.rs,
// wald/waldung.rs: `entkront`; the land's map: karte/malen.rs), here they stand in fields: near by with all their steps, from NAH on as the pictures the
// same models have, as far as any tree by itself is seen.  So a bare one is bare from everywhere.  Without damage there is nothing here

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::land_boden::{Baumrest, Landfall};
use landstrich::baeume::Wuchs;
use landstrich::typen::Stamm;
use physics::{Quat, Vec3};
use render3d::{Instance, InstanceId, Lod, MaterialId, MeshId, MeshViews, Renderer, Scene, Transform};

use super::baeume::{Baeume, Wahl};
use super::haeuser::farben;
use super::haeuser::form::{wuerfel, Bauplatz};
use super::haeuser::stoffe as hs;
use super::haeuser::zellen::{stelle, LOCH};
use super::schlange::Blick;
use super::wald::waldung::{self, EINZELN};
use super::{autos, netz_hin, Welt};

/// by its place (tenths of a metre) the tree, the ground at its foot, what is left of it (game2_core LandBoden::entkront)
pub type Entkront = game2_core::land_boden::Kahle;
type Nr = (i32, i32);

/// the fields' side (m); so far from the eye their trees are there with all their steps (beyond it is their pictures alone anyway: baeume::bild_ab)
const FELD: f64 = 64.0;
const NAH: f64 = 300.0;
/// instances put in and taken out in a picture
const JE_BILD: usize = 500;
const JE: u32 = 4;
/// so thick is a model's trunk (its tree is 1 high)
const DICK: f32 = 0.018;
/// from so far off nobody sees the trunks (m)
const WEIT: f64 = 420.0;

/// a tree 1 high without its crown: what has bark on it, where it broke
fn modell(nr: u32) -> (super::Netz, (super::Stoff, super::Netz)) {
    let r = |k: u32| wuerfel(0x57A9 ^ nr.wrapping_mul(0x9E37_79B9), k);
    let mut bp = Bauplatz::neu([0.0; 2]);
    let hoch = 0.36 + 0.16 * r(1);
    // (not quite straight)
    let ort = |t: f32| [0.020 * t * t * (r(2) - 0.5), hoch * t - 0.02 * (1.0 - t), 0.020 * t * (r(3) - 0.5)];
    let dick = |t: f32| DICK * (1.12 - 0.42 * t);
    // (in metres of a tree of 10: a bark's picture is made for that)
    const M: f32 = 10.0;
    let mal = |p: [f32; 3]| p.map(|v| v * M);
    let mut rohre = alloc::vec![((0..=5).map(|i| { let t = i as f32 / 5.0; (mal(ort(t)), M * dick(t) * if i == 0 { 1.35 } else { 1.0 }) }).collect::<Vec<_>>(), 9)];
    // ---- where it broke: long splinters, light ones and some that are grey already, longer on one side
    let o = ort(1.0);
    let farbe = |i: u32| if i.is_multiple_of(3) { farben::HOLZ_GRAU } else if i % 3 == 1 { farben::VERBLICHEN } else { farben::HOLZ };
    for i in 0..12 {
        let w = 2.4 * i as f32 + 0.5 * r(10 + i);
        let (s, c) = landstrich::math::sin_cos(w);
        let d = dick(1.0) * if i < 8 { 0.74 } else { 0.30 };
        let l = 0.006 + 0.020 * r(20 + i) + 0.034 * r(20 + i) * (0.5 + 0.5 * landstrich::math::cos(w - 6.283 * r(9)));
        bp.rohr(hs::BALKEN, farbe(i), [o[0] + c * d, o[1] - 0.006, o[2] + s * d], [o[0] + 1.12 * c * d, o[1] + l, o[2] + 1.12 * s * d], [0.0040, 0.0006], 3);
    }
    // ---- stubs of branches
    for i in 0..6 {
        let t = 0.48 + 0.48 * r(30 + i);
        let (s, c) = landstrich::math::sin_cos(6.283 * (i as f32 / 6.0 + 0.12 * r(40 + i)));
        let l = 0.022 + 0.075 * r(50 + i) * r(60 + i);
        let (a, k) = (ort(t), 0.25 + 0.6 * r(70 + i));
        let ende = [a[0] + c * l, a[1] + k * l, a[2] + s * l];
        let rr = 0.0042 + 0.0030 * r(80 + i);
        rohre.push((alloc::vec![(mal(a), M * rr), (mal(ende), 0.8 * M * rr)], 5));
        for q in 0..2 {
            let (l, u) = (0.004 + 0.010 * r(90 + 2 * i + q), 0.4 * rr * (q as f32 - 0.5));
            bp.rohr(hs::BALKEN, farbe(i + q), [ende[0] - s * u, ende[1], ende[2] + c * u], [ende[0] - s * u + l * c, ende[1] + k * l, ende[2] + c * u + l * s], [0.55 * rr, 0.0006], 3);
        }
    }
    let mut stamm = super::baeume::wuchs::rohre(&rohre);
    stamm.0.iter_mut().for_each(|p| *p = p.map(|v| v / M));
    // (its material by itself, not as one of FAMILIE: that one is told by how long a normal is, and a tree thinner than its model is high stretches them:
    // half the trunks were of blue sheet metal)
    let (stoff, mut n) = hs::aufteilen(bp.teile, 0).swap_remove(0);
    crate::bild_weite::richten(&mut n);
    (stamm, (stoff, n))
}

/// how far a field's trees are in the scene: not at all, as pictures, the trunks too, with all their steps
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stufe {
    Keine,
    Fern,
    Staemme,
    Nah,
}

struct Baum {
    nr: Nr,
    stamm: Stamm,
    /// the ground at its foot, before anything dug there
    y: f32,
    rest: Baumrest,
    /// as the whole one stood; what stands for it now, whether it is seen from far away
    steht: Transform,
    wahl: Wahl,
    allein: bool,
}

struct Feld {
    baeume: Vec<Baum>,
    stufe: Stufe,
    ids: Vec<InstanceId>,
    /// where each tree's instances begin
    ab: Vec<u32>,
}

#[derive(Default)]
pub struct Stuempfe {
    /// the trunks; what of each is broken wood
    modelle: Vec<(MeshId, (MeshId, MaterialId))>,
    baeume: Option<Arc<Baeume>>,
    da: Arc<Entkront>,
    felder: BTreeMap<Nr, Feld>,
    /// those of them that lie, or fall just now; how many fell so far
    liegt: BTreeMap<Nr, Landfall>,
    gefallen: usize,
}

fn feld(x: f64, z: f64) -> Nr {
    (super::haeuser::zellen::ab(x / FELD), super::haeuser::zellen::ab(z / FELD))
}

/// `w`: the ground as it is now
fn lage(w: &Welt, b: &Baum, fall: Option<&Landfall>) -> Transform {
    let t = &b.stamm;
    let hub = w.erde().hub(t.x as f64, t.z as f64);
    // (torn out with its roots)
    if hub < LOCH {
        return autos::FORT;
    }
    if b.rest != Baumrest::Stumpf {
        let mut l = b.steht;
        l.pos[1] += hub.min(0.0) as f64;
        if let Some(f) = fall {
            waldung::legen(&mut l, f);
        }
        return l;
    }
    let dreh = Quat::from_axis_angle(Vec3::Y, 6.283 * wuerfel(b.nr.0 as u32, b.nr.1 as u32) as f64);
    let (q, hoch) = match fall {
        None => (dreh, 0.0),
        Some(f) => {
            let u = physics::math::clamp(f.seit / 1.5, 0.0, 1.0);
            let achse = Vec3::Y.cross(Vec3::new(f.hin[0], 0.0, f.hin[1])).normalize_or_zero();
            (Quat::from_axis_angle(achse, 1.5 * u * u * u).mul(dreh), 0.12 * u)
        }
    };
    let mut l = Transform::at([t.x as f64, (b.y + hub.min(0.0)) as f64 + hoch, t.z as f64]);
    l.rot = [q.x as f32, q.y as f32, q.z as f32, q.w as f32];
    let breit = (t.r / DICK).clamp(0.6 * t.hoch, 1.8 * t.hoch);
    l.scale = [breit, t.hoch, breit];
    l
}

/// what stands where these did: the trees as the rest of the picture has them
fn finden(w: &Welt, b: &Baeume, neu: &[(Nr, (Stamm, f32, Baumrest))]) -> Vec<Baum> {
    let l = w.l;
    let tafel = &b.tafel;
    // ---- by places, by squares of the fields: each is looked through once
    let mut orte: BTreeMap<u32, BTreeMap<Nr, u32>> = BTreeMap::new();
    let mut wald: BTreeMap<Nr, BTreeMap<Nr, landstrich::baeume::Baum>> = BTreeMap::new();
    neu.iter().map(|&(nr, (stamm, y, rest))| {
        let vom_ort = l.ortskorb.an(stamm.x, stamm.z).iter().find_map(|&o| {
            let ort = &l.orte[o as usize];
            let da = orte.entry(o as u32).or_insert_with(|| ort.bestand.baeume.iter().enumerate().map(|(n, t)| (stelle((ort.x + t.x, ort.z + t.z)), n as u32)).collect());
            da.get(&nr).map(|n| waldung::gestalt_ort(w, tafel, o as u32, *n))
        });
        let (mut wahl, mut steht, allein) = match vom_ort {
            Some((wahl, t)) => (wahl, t, true),
            None => {
                let (i, k) = feld(stamm.x as f64, stamm.z as f64);
                let da = wald.entry((i, k)).or_insert_with(|| {
                    let mut v = BTreeMap::new();
                    let s = FELD as f32;
                    landstrich::baeume::im_kasten(l, [i as f32 * s - 0.1, k as f32 * s - 0.1, (i + 1) as f32 * s + 0.1, (k + 1) as f32 * s + 0.1], &mut |b| { v.insert(stelle((b.x, b.z)), b); });
                    v
                });
                match da.get(&nr) {
                    Some(b) => waldung::gestalt(w, tafel, b),
                    // (one a test planted)
                    None => { let wahl = tafel.wahl(stamm.art, Wuchs::Frei, stamm.hoch, landstrich::noise::hash2(nr.0, nr.1, 0x6E1)); (wahl, Transform { scale: [wahl.gross; 3], ..Transform::at([stamm.x as f64, y as f64, stamm.z as f64]) }, true) }
                }
            }
        };
        match rest {
            Baumrest::Braun => wahl = wahl.versengt(),
            // (its leaves and thin twigs are gone, its top broke off)
            Baumrest::Kahl => {
                let h = landstrich::noise::hash2(nr.0, nr.1, 0x6E2);
                wahl = tafel.kahl(&wahl, stamm.art, stamm.hoch * (0.80 + 0.16 * (h >> 24) as f32 / 255.0), h);
                steht.scale = [wahl.gross; 3];
            }
            Baumrest::Stumpf => {}
        }
        // (a town's bushes are seen no farther than whole ones: waldung.rs)
        Baum { nr, stamm, y, rest, steht, wahl, allein: allein && stamm.hoch >= 3.0 }
    }).collect()
}

impl Stuempfe {
    /// one field's trees into the scene as `stufe` has them -> how many instances changed
    fn zeigen(&mut self, s: &mut Scene, w: &Welt, f: Nr, stufe: Stufe) -> gpu::Result<usize> {
        let (Some(q), Some(b)) = (self.felder.get_mut(&f), &self.baeume) else { return Ok(0) };
        let mut n = q.ids.len();
        for id in q.ids.drain(..) {
            s.remove(id)?;
        }
        q.ab.clear();
        q.stufe = stufe;
        for t in &q.baeume {
            q.ab.push(q.ids.len() as u32);
            let l = lage(w, t, self.liegt.get(&t.nr));
            match (t.rest, stufe) {
                (_, Stufe::Keine) | (Baumrest::Stumpf, Stufe::Fern) => {}
                (Baumrest::Stumpf, _) => {
                    let (stamm, (mesh, material)) = self.modelle[(wuerfel(t.nr.1 as u32, t.nr.0 as u32) * JE as f32) as usize % JE as usize];
                    q.ids.push(s.add(Instance { mesh: stamm, material: b.rinden[super::baeume::rinde_von(t.stamm.art)], transform: l })?);
                    q.ids.push(s.add(Instance { mesh, material, transform: l })?);
                }
                (_, Stufe::Nah) => b.nah(s, &t.wahl, t.allein, &l, &mut q.ids)?,
                _ => b.fern(s, &t.wahl, t.allein, &l, &mut q.ids)?,
            }
        }
        n += q.ids.len();
        Ok(n)
    }

    /// one of them moves
    fn stellen(&self, s: &mut Scene, w: &Welt, nr: Nr, stamm: &Stamm) -> gpu::Result<()> {
        let Some(q) = self.felder.get(&feld(stamm.x as f64, stamm.z as f64)) else { return Ok(()) };
        let Some(n) = q.baeume.iter().position(|b| b.nr == nr).filter(|n| *n < q.ab.len()) else { return Ok(()) };
        let l = lage(w, &q.baeume[n], self.liegt.get(&nr));
        for &id in &q.ids[q.ab[n] as usize..q.ab.get(n + 1).map_or(q.ids.len(), |v| *v as usize)] {
            s.set_transform(id, &l)?;
        }
        Ok(())
    }

    /// the ground changed there (erde.rs)
    pub fn grund_neu(&mut self, s: &mut Scene, w: &Welt, felder: &[super::erde::Feld]) -> gpu::Result<()> {
        if self.felder.is_empty() {
            return Ok(());
        }
        for f in felder {
            for (nr, (stamm, ..)) in self.da.range((f[0] * 10, i32::MIN)..(f[2] * 10, i32::MIN)).filter(|n| (f[1] * 10..f[3] * 10).contains(&n.0.1)) {
                self.stellen(s, w, *nr, stamm)?;
            }
        }
        Ok(())
    }

    /// which trees these are now, which of them fall
    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Welt, stoffe: &[Vec<MaterialId>], baeume: &Arc<Baeume>, neu: &Arc<Entkront>, faelle: &[Landfall]) -> gpu::Result<()> {
        if neu.is_empty() && self.da.is_empty() {
            return Ok(());
        }
        if self.modelle.is_empty() {
            self.baeume = Some(baeume.clone());
            for nr in 0..JE {
                let (stamm, (stoff, bruch)) = modell(nr);
                let mut hin = |n: &super::Netz, weit: f32, nah: bool| -> gpu::Result<MeshId> {
                    let mesh = netz_hin(r, n)?;
                    let halb = r.mesh_info(mesh).map_or(0.3, |i| i.radius as f32);
                    // (a tree is some 12 m high)
                    r.set_lods(mesh, &[Lod { mesh: None, below: 2.0 * 12.0 * halb / (2.0 * weit * 0.577) }])?;
                    r.set_mesh_views(mesh, MeshViews { camera: true, cascades: [true, !nah, false, false] })?;
                    Ok(mesh)
                };
                let (stamm, bruch) = (hin(&stamm, WEIT as f32, false)?, hin(&bruch, 140.0, true)?);
                self.modelle.push((stamm, (bruch, stoffe[stoff.0 as usize][stoff.1 as usize])));
            }
        }
        let anders = !Arc::ptr_eq(&self.da, neu);
        let mut felder: Vec<Nr> = Vec::new();
        if anders {
            // ---- (another game: they are whole again)
            let fort: Vec<(Nr, Stamm)> = self.da.iter().filter(|n| neu.get(n.0).is_none_or(|t| t.2 != n.1.2)).map(|n| (*n.0, n.1.0)).collect();
            for (nr, t) in &fort {
                let f = feld(t.x as f64, t.z as f64);
                if let Some(q) = self.felder.get_mut(&f) {
                    q.baeume.retain(|b| b.nr != *nr);
                    felder.push(f);
                }
                if !neu.contains_key(nr) {
                    self.liegt.remove(nr);
                }
            }
            let dazu: Vec<(Nr, (Stamm, f32, Baumrest))> = neu.iter().filter(|n| self.da.get(n.0).is_none_or(|t| t.2 != n.1.2)).map(|n| (*n.0, *n.1)).collect();
            for b in finden(w, baeume, &dazu) {
                let f = feld(b.stamm.x as f64, b.stamm.z as f64);
                self.felder.entry(f).or_insert_with(|| Feld { baeume: Vec::new(), stufe: Stufe::Keine, ids: Vec::new(), ab: Vec::new() }).baeume.push(b);
                felder.push(f);
            }
            self.da = neu.clone();
        }
        // ---- they can still fall
        if anders || self.gefallen != faelle.len() || faelle.last().is_some_and(|f| f.seit < 3.0) {
            self.gefallen = faelle.len();
            for f in faelle {
                let nr = stelle((f.stamm.x, f.stamm.z));
                if self.da.contains_key(&nr) && (f.seit < 3.0 || !self.liegt.contains_key(&nr)) {
                    self.liegt.insert(nr, *f);
                    self.stellen(s, w, nr, &f.stamm)?;
                }
            }
        }
        felder.sort_unstable();
        felder.dedup();
        for f in felder {
            let Some(q) = self.felder.get(&f) else { continue };
            let (leer, stufe) = (q.baeume.is_empty(), q.stufe);
            self.zeigen(s, w, f, if leer { Stufe::Keine } else { stufe })?;
            if leer {
                self.felder.remove(&f);
            }
        }
        Ok(())
    }

    /// each field by how far it is
    pub fn weiter(&mut self, s: &mut Scene, w: &Welt, b: &Blick, sofort: bool) -> gpu::Result<()> {
        if self.felder.is_empty() {
            return Ok(());
        }
        let mut wechsel: Vec<(f64, Nr, Stufe)> = Vec::new();
        for (n, q) in &self.felder {
            let d = b.weg(n.0 as f64 * FELD, n.1 as f64 * FELD, FELD);
            // (a little farther before it steps back)
            let soll = [(NAH, Stufe::Nah), (WEIT, Stufe::Staemme), (EINZELN, Stufe::Fern)].iter().find(|g| d < if q.stufe >= g.1 { 1.08 * g.0 } else { g.0 }).map_or(Stufe::Keine, |g| g.1);
            if soll != q.stufe {
                wechsel.push((if soll > q.stufe { d } else { d + 4000.0 }, *n, soll));
            }
        }
        wechsel.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut frei = if sofort { usize::MAX } else { JE_BILD };
        for (_, n, soll) in wechsel {
            if frei == 0 {
                break;
            }
            let z = self.zeigen(s, w, n, soll)?;
            frei = frei.saturating_sub(z.max(1));
        }
        Ok(())
    }
}

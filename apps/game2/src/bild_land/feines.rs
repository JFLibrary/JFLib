// bild_land/feines -- what one sees of ways and waters only near by: rails, sleepers, posts, signs, reeds, stones
//
// Squares of 250 m about the eye that come within WEIT of it and go beyond FORT, made on the queue's threads (schlange.rs); what is in them
// say wege::fein and wasser::fein.  They hide nothing: the coarser things of the kilometre stay as they are.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::Vec3;
use render3d::{Instance, InstanceId, Lod, MaterialId, MeshId, Renderer, Scene, Transform};
use rt::sync::SpinLock;

use game2_core::land_boden::Rand;

use super::schlange::{Art, Blick, Schlange, Strom, Zeitmass};
use super::{netz_hin, ringe, wasser, wege, weite, Bau, Teil, Welt, X0, Z0};
use crate::bild_weite::Netz;

pub const SEITE: f64 = 250.0;
const WEIT: f64 = 620.0;
const FORT: f64 = 760.0;

/// a square of the land (x0, z0, its number)
#[derive(Clone, Copy, Debug)]
pub struct Zelle {
    pub nr: (i32, i32),
    pub ecke: [f64; 2],
}

impl Zelle {
    pub fn neu(nr: (i32, i32)) -> Zelle {
        Zelle { nr, ecke: [X0 + nr.0 as f64 * SEITE, Z0 + nr.1 as f64 * SEITE] }
    }

    pub fn hat(&self, x: f64, z: f64) -> bool {
        x >= self.ecke[0] && z >= self.ecke[1] && x < self.ecke[0] + SEITE && z < self.ecke[1] + SEITE
    }

    /// the kilometre it lies in
    pub fn kachel(&self) -> (i32, i32) {
        (self.nr.0.div_euclid(4), self.nr.1.div_euclid(4))
    }
}

/// the square a place lies in
pub fn zelle(x: f64, z: f64) -> (i32, i32) {
    let f = |v: f64| { let i = v as i32; if (i as f64) > v { i - 1 } else { i } };
    (f((x - X0) / SEITE), f((z - Z0) / SEITE))
}

/// the wires over the railway, by pieces of some forty metres.  A wire is thinner than a pixel a few steps away, and what is left of it in the picture are
/// rows of short dark strokes over the fields behind it: so each piece is a little thicker from the first of these distances on and gone from the second (m)
const DRAHT: [f64; 2] = [30.0, 62.0];
const DRAHT_JE: f32 = 40.0;
const DRAHT_DICKER: f32 = 0.010;

fn draehte_teilen(teile: Vec<Teil>) -> Vec<Teil> {
    let mut out = Vec::with_capacity(teile.len());
    for (stoff, wann, m) in teile {
        if stoff != wege::stoffe::DRAHT {
            out.push((stoff, wann, m));
            continue;
        }
        // (a triangle belongs where its first corner is)
        let mut stuecke: BTreeMap<(i32, i32), (Netz, BTreeMap<u32, u32>)> = BTreeMap::new();
        for d in m.3.chunks_exact(3) {
            let p = m.0[d[0] as usize];
            let (n, da) = stuecke.entry([p[0], p[2]].map(|v| landstrich::noise::floor_i(v / DRAHT_JE)).into()).or_default();
            for &i in d {
                let k = *da.entry(i).or_insert_with(|| {
                    let i = i as usize;
                    n.0.push(m.0[i]);
                    n.1.push(m.1[i]);
                    n.2.push(m.2[i]);
                    n.0.len() as u32 - 1
                });
                n.3.push(k);
            }
        }
        out.extend(stuecke.into_values().map(|(n, _)| (stoff, wann, n)));
    }
    out
}

/// a piece's levels -> the thicker one
fn draht_stufen(r: &mut Renderer, mesh: MeshId, m: &Netz) -> gpu::Result<MeshId> {
    let mut dick = m.clone();
    for (p, n) in dick.0.iter_mut().zip(&dick.1) {
        *p = core::array::from_fn(|k| p[k] + DRAHT_DICKER * n[k]);
    }
    let dick = netz_hin(r, &dick)?;
    let breit = (2.0 * r.cull_sphere(mesh).map_or(20.0, |k| k.1)).max(1.0);
    // (seen through an angle of 60 degrees)
    let [nah, fern] = DRAHT.map(|d| (breit / (1.1547 * d)) as f32);
    r.set_lods(mesh, &[Lod { mesh: Some(dick), below: nah }, Lod { mesh: None, below: fern }])?;
    r.set_lod_band(mesh, 0.5)?;
    Ok(dick)
}

/// ... and what had been knocked over when it was made
type Fertig = ((i32, i32), [f64; 2], Vec<Teil>, Arc<Rand>);

fn bauen(w: &Welt, nr: (i32, i32)) -> Fertig {
    let z = Zelle::neu(nr);
    let rand = w.rand();
    let mut b = Bau { um: [z.ecke[0] + 0.5 * SEITE, z.ecke[1] + 0.5 * SEITE], teile: Vec::new() };
    let k = z.kachel();
    if k.0 >= 0 && k.1 >= 0 && k.0 < w.nx && k.1 < w.nz {
        wege::fein(w, &mut b, &z);
        wasser::fein(w, &mut b, &z);
        super::autos::taue::fein(w, &mut b, &z);
    }
    let mut teile = b.teile;
    teile.retain(|t| !t.2.3.is_empty());
    for t in &mut teile {
        weite::richten(&mut t.2);
    }
    (nr, b.um, draehte_teilen(teile), rand)
}

#[derive(Default)]
struct Platz {
    teile: Vec<(MeshId, InstanceId)>,
    /// their levels for farther off
    stufen: Vec<MeshId>,
    punkte: usize,
}

pub struct Feines {
    da: BTreeMap<(i32, i32), Platz>,
    strom: Strom<Fertig>,
    /// those that are there but have changed, since when; when one was made anew last
    anders: BTreeMap<(i32, i32), u64>,
    pub punkte: usize,
    pub laengste: Arc<SpinLock<u64>>,
}

impl Default for Feines {
    fn default() -> Feines {
        Feines { da: BTreeMap::new(), strom: Strom::neu(Art::Feines, 0), anders: BTreeMap::new(), punkte: 0, laengste: Arc::new(SpinLock::new(0)) }
    }
}

/// a square that changes all the time is made anew so often (µs)
const NEU: u64 = 140_000;

impl Feines {
    /// something was knocked over: `alt` before, `neu` now (Welt::rand)
    pub fn anders(&mut self, w: &Welt, alt: &Rand, neu: &Rand) {
        let uhr = plat::time_us();
        let mut hin = |x: f64, z: f64| { self.anders.entry(zelle(x, z)).or_insert(uhr); };
        // (a new game: whatever was there before, too)
        for (a, b) in [(alt, neu), (neu, alt)] {
            for m in b.meter.keys().filter(|m| !a.meter.contains_key(m)) {
                hin(m.0 as f64, m.1 as f64);
            }
            for (k, nr) in b.planken.keys().filter(|p| !a.planken.contains_key(p)) {
                let l = &w.l.wege.kanten[*k as usize];
                // (drawn with the edge's piece it lies on: by that one's middle)
                let (i, _) = l.stelle((*nr >> 2) as f32 * landstrich::wege::geraet::STUECK + 0.5 * landstrich::wege::geraet::STUECK);
                for i in [i.saturating_sub(1).max(1), i, (i + 1).min(l.punkte.len() - 1)] {
                    let (p, q) = (l.punkte[i - 1], l.punkte[i]);
                    hin((l.um.0 + 0.5 * (p.0 + q.0)) as f64, (l.um.1 + 0.5 * (p.1 + q.1)) as f64);
                }
            }
        }
        let da = &self.da;
        self.anders.retain(|z, _| da.contains_key(z));
    }

    /// (for the measurements)
    pub fn fehlt(&self, auge: Vec3, hoch: f64) -> [usize; 3] {
        super::zaehlen(auge, SEITE, WEIT, hoch, &|z| self.da.contains_key(&z))
    }

    pub fn wartet(&self) -> usize {
        self.strom.warten.len()
    }

    pub fn stand(&self) -> alloc::string::String {
        alloc::format!("Feines: {} Zellen, {:.2} Mio. Punkte, längster Bau {:.0} ms", self.da.len(), self.punkte as f64 / 1e6, *self.laengste.lock() as f64 / 1000.0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Arc<Welt>, stoffe: &[Vec<MaterialId>], sch: &Schlange, b: &Blick, sofort: bool, zeit: &Zeitmass) -> gpu::Result<()> {
        let weg = |z: (i32, i32)| { let e = Zelle::neu(z).ecke; b.weg(e[0], e[1], SEITE) };
        let fort: Vec<(i32, i32)> = self.da.keys().copied().filter(|z| weg(*z) > FORT).collect();
        for z in fort {
            let Some(p) = self.da.remove(&z) else { continue };
            self.punkte -= p.punkte;
            for (m, id) in p.teile {
                s.remove(id)?;
                r.remove_mesh(m)?;
            }
            for m in p.stufen {
                r.remove_mesh(m)?;
            }
        }
        // ---- what is wanted
        let soll: Vec<((i32, i32), f32)> = ringe(b.auge, WEIT + 600.0, SEITE).filter(|z| !self.da.contains_key(z)).filter_map(|z| {
            let e = Zelle::neu(z).ecke;
            (b.weg_bald(e[0], e[1], SEITE, 3.0) < WEIT).then(|| (z, b.fehlt(e[0], e[1], SEITE, 0.6)))
        }).collect();
        // ---- ... and what has changed: it stays until the new one is there
        let mut soll = soll;
        let uhr = plat::time_us();
        soll.extend(self.anders.iter().filter(|a| sofort || uhr.saturating_sub(*a.1) > NEU).map(|a| (*a.0, 3.0)));
        let (welt, l) = (w.clone(), self.laengste.clone());
        self.strom.weiter(sch, soll, sofort, move |z| {
            let t = plat::time_us();
            let q = bauen(&welt, z);
            let mut l = l.lock();
            *l = (*l).max(plat::time_us() - t);
            q
        });
        // ---- up with it, the nearest first
        self.strom.warten.sort_unstable_by(|a, b| weg(b.0).total_cmp(&weg(a.0)));
        while zeit.frei() {
            let Some((_, (z, um, teile, rand))) = self.strom.warten.pop() else { break };
            if weg(z) > FORT {
                continue;
            }
            for (m, id) in self.da.remove(&z).map(|p| { self.punkte -= p.punkte; p.teile }).unwrap_or_default() {
                s.remove(id)?;
                r.remove_mesh(m)?;
            }
            // (what happened while it was made is still to come)
            if Arc::ptr_eq(&rand, &w.rand()) {
                self.anders.remove(&z);
            }
            let mut p = Platz::default();
            for (stoff, _, m) in &teile {
                let mesh = netz_hin(r, m)?;
                if *stoff == wege::stoffe::DRAHT {
                    p.stufen.push(draht_stufen(r, mesh, m)?);
                }
                let id = s.add(Instance { mesh, material: stoffe[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([um[0], 0.0, um[1]]) })?;
                p.teile.push((mesh, id));
                p.punkte += m.0.len();
            }
            self.punkte += p.punkte;
            self.da.insert(z, p);
        }
        Ok(())
    }
}

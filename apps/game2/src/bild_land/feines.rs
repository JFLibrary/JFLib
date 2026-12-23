// bild_land/feines -- what one sees of ways and waters only near by: rails, sleepers, posts, signs, reeds, stones
//
// Squares of 250 m about the eye that come within WEIT of it and go beyond FORT, made on the pool's threads, put up a few a picture; what is in them
// say wege::fein and wasser::fein.  They hide nothing: the coarser things of the kilometre stay as they are.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::sqrt;
use physics::Vec3;
use render3d::{Instance, InstanceId, MaterialId, MeshId, Renderer, Scene, Transform};
use rt::sync::SpinLock;

use super::{netz_hin, wasser, wege, weite, Bau, Teil, Welt, X0, Z0};

pub const SEITE: f64 = 250.0;
const WEIT: f64 = 620.0;
const FORT: f64 = 760.0;
/// vertices put up in a picture
const JE_BILD: usize = 40_000;

/// a square of the land (x0, z0, its number)
#[derive(Clone, Copy, Debug)]
pub struct Zelle {
    pub nr: (i32, i32),
    pub ecke: [f64; 2],
}

impl Zelle {
    fn neu(nr: (i32, i32)) -> Zelle {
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

type Fertig = ((i32, i32), [f64; 2], Vec<Teil>);

fn bauen(w: &Welt, nr: (i32, i32)) -> Fertig {
    let z = Zelle::neu(nr);
    let mut b = Bau { um: [z.ecke[0] + 0.5 * SEITE, z.ecke[1] + 0.5 * SEITE], teile: Vec::new() };
    let k = z.kachel();
    if k.0 >= 0 && k.1 >= 0 && k.0 < w.nx && k.1 < w.nz {
        wege::fein(w, &mut b, &z);
        wasser::fein(w, &mut b, &z);
    }
    let mut teile = b.teile;
    teile.retain(|t| !t.2.3.is_empty());
    for t in &mut teile {
        weite::richten(&mut t.2);
    }
    (nr, b.um, teile)
}

#[derive(Default)]
struct Platz {
    teile: Vec<(MeshId, InstanceId)>,
    punkte: usize,
}

pub struct Feines {
    da: BTreeMap<(i32, i32), Platz>,
    arbeit: plat::Job,
    im_bau: Vec<(i32, i32)>,
    fertig: Arc<SpinLock<Vec<Fertig>>>,
    warten: Vec<Fertig>,
    pub punkte: usize,
    pub laengste: Arc<SpinLock<u64>>,
}

impl Default for Feines {
    fn default() -> Feines {
        Feines { da: BTreeMap::new(), arbeit: plat::Job::new(), im_bau: Vec::new(), fertig: Arc::new(SpinLock::new(Vec::new())), warten: Vec::new(), punkte: 0, laengste: Arc::new(SpinLock::new(0)) }
    }
}

impl Feines {
    pub fn wartet(&self) -> usize {
        self.im_bau.len() + self.warten.len()
    }

    pub fn stand(&self) -> alloc::string::String {
        alloc::format!("Feines: {} Zellen, {:.2} Mio. Punkte, längster Bau {:.0} ms", self.da.len(), self.punkte as f64 / 1e6, *self.laengste.lock() as f64 / 1000.0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Arc<Welt>, stoffe: &[Vec<MaterialId>], auge: Vec3, hoch: f64, sofort: bool) -> gpu::Result<()> {
        let weg = |z: (i32, i32)| {
            let e = Zelle::neu(z).ecke;
            let (a, b) = ((e[0] - auge.x).max(auge.x - e[0] - SEITE).max(0.0), (e[1] - auge.z).max(auge.z - e[1] - SEITE).max(0.0));
            sqrt(a * a + b * b + hoch * hoch)
        };
        let fort: Vec<(i32, i32)> = self.da.keys().copied().filter(|z| weg(*z) > FORT).collect();
        for z in fort {
            for (m, id) in self.da.remove(&z).map(|p| { self.punkte -= p.punkte; p.teile }).unwrap_or_default() {
                s.remove(id)?;
                r.remove_mesh(m)?;
            }
        }
        // ---- what is wanted, the nearest first
        let m = zelle(auge.x, auge.z);
        let n = (WEIT / SEITE) as i32 + 1;
        let mut soll: Vec<((i32, i32), f64)> = Vec::new();
        for z in (-n..=n).flat_map(|b| (-n..=n).map(move |a| (m.0 + a, m.1 + b))) {
            let d = weg(z);
            if d < WEIT && !self.da.contains_key(&z) && !self.im_bau.contains(&z) && !self.warten.iter().any(|f| f.0 == z) {
                soll.push((z, d));
            }
        }
        soll.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        let messen = |l: &SpinLock<u64>, t: u64| { let mut l = l.lock(); *l = (*l).max(plat::time_us() - t); };
        if sofort {
            while !self.im_bau.is_empty() && !self.arbeit.done() {
                plat::sleep_ms(1);
            }
            self.im_bau.clear();
            let (f, l) = (&self.fertig, &self.laengste);
            let _ = plat::parallel_for(soll.len(), &|n, _| {
                let t = plat::time_us();
                let q = bauen(w, soll[n].0);
                f.lock().push(q);
                messen(l, t);
            });
            self.warten.append(&mut self.fertig.lock());
        } else if self.im_bau.is_empty() || self.arbeit.done() {
            self.im_bau.clear();
            self.warten.append(&mut self.fertig.lock());
            let v: Vec<(i32, i32)> = soll.iter().take(6).map(|q| q.0).collect();
            if !v.is_empty() {
                let (w, f, a, l) = (w.clone(), self.fertig.clone(), v.clone(), self.laengste.clone());
                self.arbeit.set(v.len() as u64, move |n, _| {
                    let t = plat::time_us();
                    let q = bauen(&w, a[n]);
                    f.lock().push(q);
                    let mut l = l.lock();
                    *l = (*l).max(plat::time_us() - t);
                });
                if self.arbeit.start() {
                    self.im_bau = v;
                }
            }
        }
        // ---- up with it
        let mut platz = if sofort { usize::MAX } else { JE_BILD };
        while platz > 0 {
            let Some((z, um, teile)) = self.warten.pop() else { break };
            if weg(z) > FORT {
                continue;
            }
            let mut p = Platz::default();
            for (stoff, _, m) in &teile {
                let mesh = netz_hin(r, m)?;
                let id = s.add(Instance { mesh, material: stoffe[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([um[0], 0.0, um[1]]) })?;
                p.teile.push((mesh, id));
                p.punkte += m.0.len();
                platz = platz.saturating_sub(m.0.len());
            }
            self.punkte += p.punkte;
            self.da.insert(z, p);
        }
        Ok(())
    }
}

// bild_land/haeuser/modelle -- the small things on the GPU: each once, with what stands for it from afar; where one stands is a `Stelle`.  The trees
// among them are the woods' (../baeume)

use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::baeume::Wuchs;
use landstrich::typen::Dingart;
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Lod, MaterialId, MeshId, Renderer, Scene, Transform};

use crate::fuhrpark::transform;
use rt::sync::SpinLock;

use super::{baeume, dinge};
use crate::bild_land::baeume::{Baeume, Wahl};
use crate::bild_land::{netz_hin, Stoff};

pub const DINGE: [Dingart; ARTEN] = {
    use Dingart::*;
    [Laterne, Bank, Brunnen, Denkmal, Schild, Ortsschild, Haltestelle, Litfasssaeule, Telefonzelle, Muelleimer, Container, Fahnenmast, Auto, Lieferwagen, Traktor, Anhaenger, Bagger, Gabelstapler, Boot, Strohballen, Holzstapel, Palettenstapel, Fass, Rohre, Kabeltrommel, Muellcontainer, Strommast, Leitungsmast, Oberleitungsmast, Signal, Prellbock,
        Schranke, Gueterwagen, Kesselwagen, Flachwagen, Lokomotive, Marktstand, Sonnenschirm, Grabstein, Wegkreuz, Bildstock, Hochsitz, Futterkrippe, Picknicktisch, Wegweiser, Felsblock, Panzersperre, Sandsaecke, Wachhaus, Zielscheibe]
};
const ARTEN: usize = 50;

/// where one stands
#[derive(Clone, Copy, Debug)]
pub struct Stelle {
    /// a thing (its kind, its variant) or a tree (100 + its kind, 0)
    pub was: (u8, u8),
    /// about its square's middle
    pub ort: [f32; 3],
    /// its front
    pub hin: (f32, f32),
    pub gross: f32,
    /// which one it is: a tree by its place (`stelle` of zellen.rs), a thing by its place's and its own number
    pub nr: (i32, i32),
}

/// what happened to one: it stands; a tree lies this way, since when (s); a thing was run over
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zustand {
    Steht,
    Gefallen([f64; 2], f64),
    Platt,
}

type Teile = Vec<(MeshId, Stoff)>;

pub struct Modelle {
    dinge: Vec<Vec<Teile>>,
    baeume: Arc<Baeume>,
    pub dreiecke: usize,
}

/// a mesh with its coarser ones
fn stufen(r: &mut Renderer, m: MeshId, l: &[(Option<MeshId>, f32)]) -> gpu::Result<()> {
    let l: Vec<Lod> = l.iter().map(|&(mesh, below)| Lod { mesh, below }).collect();
    r.set_lods(m, &l)
}

impl Modelle {
    pub fn neu(r: &mut Renderer, waldbaeume: Arc<Baeume>) -> gpu::Result<Modelle> {
        // ---- all of them worked out beside each other
        let ding = SpinLock::new(Vec::new());
        let _ = plat::parallel_for(ARTEN, &|n, _| {
            let v: Vec<dinge::Modell> = (0..dinge::zahl(DINGE[n])).map(|v| dinge::modell(DINGE[n], v)).collect();
            ding.lock().push((n, v));
        });
        let mut ding = core::mem::take(&mut *ding.lock());
        ding.sort_unstable_by_key(|d| d.0);
        let mut out = Modelle { dinge: Vec::new(), baeume: waldbaeume, dreiecke: 0 };
        for (_, varianten) in ding {
            let mut v = Vec::new();
            for m in varianten {
                let mut t = Teile::new();
                // (a coarse one has fewer parts: each belongs to one of the same material, the rest ends where it begins)
                let mut fern: Vec<(Stoff, Option<MeshId>)> = Vec::new();
                for (s, n) in &m.fern {
                    fern.push((*s, Some(netz_hin(r, n)?)));
                }
                // (how small it is follows from the whole: its parts go together)
                let ganz = m.nah.iter().map(|n| radius(&n.1.0)).fold(0.0f32, f32::max).max(1e-3);
                for (s, n) in &m.nah {
                    out.dreiecke += n.3.len() / 3;
                    let mesh = netz_hin(r, n)?;
                    let k = radius(&n.0) / ganz;
                    let mut l = Vec::new();
                    if m.wechsel > 0.0 {
                        let f = fern.iter_mut().find(|f| f.0 == *s && f.1.is_some()).and_then(|f| f.1.take());
                        l.push((f, m.wechsel * k));
                        if f.is_some() {
                            l.push((None, m.weg * k));
                        }
                    } else {
                        l.push((None, m.weg * k));
                    }
                    stufen(r, mesh, &l)?;
                    t.push((mesh, *s));
                }
                v.push(t);
            }
            out.dinge.push(v);
        }
        Ok(out)
    }

    fn teile(&self, st: &Stelle) -> &Teile {
        &self.dinge[st.was.0 as usize][st.was.1 as usize]
    }

    /// a tree: which of the woods' models stands for it
    fn baum(&self, st: &Stelle) -> Option<Wahl> {
        let art = *baeume::ARTEN.get((st.was.0 as usize).checked_sub(100)?)?;
        let hoch = st.gross * baeume::gestalt(art).hoch;
        Some(self.baeume.tafel.wahl(art, Wuchs::Frei, hoch, landstrich::noise::hash2(st.nr.0, st.nr.1, 0x6E1)))
    }

    /// how many instances one has
    pub fn zahl(&self, st: &Stelle) -> usize {
        self.baum(st).map_or_else(|| self.teile(st).len(), |w| self.baeume.zahl(&w))
    }

    /// where one is: as it stands, or as it lies
    pub fn lage(&self, um: [f64; 2], st: &Stelle, z: Zustand) -> Transform {
        let mut st = *st;
        if let Some(w) = self.baum(&st) {
            st.gross = w.gross;
        }
        lage(um, &st, z)
    }

    pub fn setzen(&self, s: &mut Scene, stoffe: &[Vec<MaterialId>], um: [f64; 2], st: &Stelle, z: Zustand, ids: &mut Vec<InstanceId>) -> gpu::Result<()> {
        let transform = self.lage(um, st, z);
        if let Some(w) = self.baum(st) {
            return self.baeume.nah(s, &w, &transform, ids);
        }
        for &(mesh, stoff) in self.teile(st) {
            ids.push(s.add(Instance { mesh, material: stoffe[stoff.0 as usize][stoff.1 as usize], transform })?);
        }
        Ok(())
    }
}

fn lage(um: [f64; 2], st: &Stelle, z: Zustand) -> Transform {
    let ort = Vec3::new(um[0] + st.ort[0] as f64, st.ort[1] as f64, um[1] + st.ort[2] as f64);
    // (+z to its front)
    let steht = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(st.hin.0 as f64, st.hin.1 as f64));
    match z {
        Zustand::Steht => transform(&Iso::new(ort, steht), [st.gross; 3]),
        // (over its foot, faster and faster, a little rebound: as the trees of the training area, bild_munster.rs)
        Zustand::Gefallen(hin, t) => {
            let u = physics::math::clamp(t / 1.5, 0.0, 1.0);
            let w = if t < 1.5 { 86.0 * u * u * u } else { 86.0 - 5.0 * physics::math::sin(physics::math::clamp((t - 1.5) / 0.45, 0.0, 1.0) * core::f64::consts::PI) };
            let achse = Vec3::Y.cross(Vec3::new(hin[0], 0.0, hin[1])).normalize_or_zero();
            transform(&Iso::new(ort + Vec3::new(0.0, 0.12 * u, 0.0), Quat::from_axis_angle(achse, w * core::f64::consts::PI / 180.0).mul(steht)), [st.gross; 3])
        }
        // (pressed flat, a little broader)
        Zustand::Platt => transform(&Iso::new(ort, steht), [1.08 * st.gross, 0.24 * st.gross, 1.04 * st.gross]),
    }
}

fn radius(p: &[[f32; 3]]) -> f32 {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for q in p {
        for k in 0..3 {
            (lo[k], hi[k]) = (lo[k].min(q[k]), hi[k].max(q[k]));
        }
    }
    let d = super::form::minus(hi, lo);
    0.5 * super::form::wurzel(super::form::punkt(d, d))
}

pub fn dingnummer(a: Dingart) -> u8 {
    DINGE.iter().position(|d| *d == a).unwrap_or(0) as u8
}

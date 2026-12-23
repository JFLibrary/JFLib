// bild_container -- (Munster) containers and flat racks in the scene (game2_core container.rs moves them): the body, a container's two leaves, the four
// feet that go out, what is in it, the straps over what is tied down on a rack.  Each kind's model once; what did not move is not touched.

use alloc::string::String;
use alloc::vec::Vec;

use game2_core::container::{tuer_angel, BREIT, FUSS_ORT, INHALTE, LANG, SORTEN};
use game2_core::ladung;
use game2_core::spiel::Spiel;
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, MaterialId, MeshId, Scene, Transform};

use crate::fuhrpark::transform;

/// one of them: its kind, what is in it, where the middle of its underside is, how far its leaves are open, its feet out
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lage {
    pub sorte: u8,
    pub inhalt: u8,
    pub lage: Iso,
    pub tueren: [f64; 2],
    pub fuesse: [f64; 4],
}

/// a piece of strap: where its middle is, how long it is
pub type Gurt = (Iso, f64);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stand {
    pub alle: Vec<Lage>,
    pub gurte: Vec<Gurt>,
}

/// a strap: how wide, how thick (m)
const BAND: [f64; 2] = [0.050, 0.005];
/// where it is hooked in: the eyes in the rack's outer frame (|x|, y)
const OESE: [f64; 2] = [1.196, 0.200];

/// from one point to the other, its flat side up or outwards
fn band(a: Vec3, b: Vec3) -> Gurt {
    let d = b - a;
    let l = d.length().max(1e-6);
    (Iso::new((a + b) * 0.5, Quat::from_rotation_arc(Vec3::X, d * (1.0 / l))), l)
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(g) = &s.gefecht else { return Stand::default() };
        let alle = g.aufsaetze.alle.iter().map(|a| Lage { sorte: a.sorte as u8, inhalt: a.inhalt as u8, lage: a.lage, tueren: a.tueren, fuesse: a.fuesse }).collect();
        // ---- the straps: two over each load that is tied down, down to the rack's edges
        let mut gurte = Vec::new();
        let mut oben: Vec<(usize, Iso, Vec3)> = Vec::new();
        for (x, l) in g.ladung.stuecke.iter().zip(g.ladung.lagen(&s.sim)) {
            let (ladung::Halt::Aufsatz { n, .. }, Some(l)) = (x.halt, l) else { continue };
            let Some(a) = g.aufsaetze.alle.get(n).filter(|a| a.verzurrt) else { continue };
            // (in the rack's frame the box about it)
            let r = a.lage.inv_mul(&l);
            let h = ladung::SORTEN[x.sorte].halb;
            let (u, v) = (r.rot.rotate(Vec3::X), r.rot.rotate(Vec3::Z));
            let halb = Vec3::new(u.x.abs() * h.x + v.x.abs() * h.z, 2.0 * h.y * if x.platt { ladung::PLATT } else { 1.0 }, u.z.abs() * h.x + v.z.abs() * h.z);
            oben.push((n, r, halb));
        }
        for (i, (n, r, h)) in oben.iter().enumerate() {
            // (what carries another one has its strap over that)
            if oben.iter().enumerate().any(|(j, (m, q, _))| j != i && m == n && q.pos.y > r.pos.y + 0.3 && (q.pos.x - r.pos.x).abs() < h.x && (q.pos.z - r.pos.z).abs() < h.z) {
                continue;
            }
            let a = &g.aufsaetze.alle[*n].lage;
            for z in if h.z > 0.35 { &[-0.5, 0.5][..] } else { &[0.0][..] } {
                let z = r.pos.z + z * h.z;
                let y = r.pos.y + h.y + 0.004;
                let p = [Vec3::new(-OESE[0], OESE[1], z), Vec3::new(r.pos.x - h.x - 0.004, y, z), Vec3::new(r.pos.x + h.x + 0.004, y, z), Vec3::new(OESE[0], OESE[1], z)];
                gurte.extend(p.windows(2).map(|w| {
                    let (i, l) = band(w[0], w[1]);
                    (a.mul(&i), l)
                }));
            }
        }
        Stand { alle, gurte }
    }

    pub fn zwischen(a: &Stand, b: &mut Stand, k: f64) {
        for (x, y) in a.alle.iter().zip(&mut b.alle) {
            // (put somewhere else, or another one: it does not glide there)
            if x == y || (x.sorte, x.inhalt) != (y.sorte, y.inhalt) || (x.lage.pos - y.lage.pos).length() > 8.0 {
                continue;
            }
            y.lage = misch(&x.lage, &y.lage, k);
            let m = |u: f64, v: f64| u + (v - u) * k;
            y.tueren = [0, 1].map(|i| m(x.tueren[i], y.tueren[i]));
            y.fuesse = [0, 1, 2, 3].map(|i| m(x.fuesse[i], y.fuesse[i]));
        }
        if a.gurte.len() == b.gurte.len() {
            for (x, y) in a.gurte.iter().zip(&mut b.gurte) {
                if x != y && (x.0.pos - y.0.pos).length() < 2.0 {
                    y.0 = misch(&x.0, &y.0, k);
                }
            }
        }
    }
}

fn misch(p: &Iso, q: &Iso, k: f64) -> Iso {
    let (r, o) = (p.rot, q.rot);
    let v = if r.x * o.x + r.y * o.y + r.z * o.z + r.w * o.w < 0.0 { -k } else { k };
    let m = |a: f64, b: f64| a * (1.0 - k) + b * v;
    Iso::new(p.pos.lerp(q.pos, k), Quat::new(m(r.x, o.x), m(r.y, o.y), m(r.z, o.z), m(r.w, o.w)).normalize())
}

/// a model: its parts
pub type Netz = Vec<(MeshId, MaterialId)>;

/// the models: each kind, the two leaves, the feet's three pieces, what can be in one, a strap (a cube of 1 m, y from its underside)
pub struct Modelle {
    pub sorten: Vec<Netz>,
    pub tueren: [Netz; 2],
    pub fuss: [Netz; 3],
    pub inhalte: Vec<Netz>,
    pub gurt: Netz,
}

impl Modelle {
    /// `hol`: a baked model by its name in the list, a box half that size where it is not baked
    pub fn neu(mut hol: impl FnMut(&str, Vec3) -> Result<Netz, String>) -> Result<Modelle, String> {
        let mut sorten = Vec::new();
        for s in &SORTEN {
            sorten.push(hol(s.datei, Vec3::new(game2_core::container::BREIT, 0.5 * s.hoch, game2_core::container::LANG))?);
        }
        let klein = Vec3::splat(0.05);
        let tueren = [hol("container_tuer_l", klein)?, hol("container_tuer_r", klein)?];
        let fuss = [hol("aufsatz_fuss1", klein)?, hol("aufsatz_fuss2", klein)?, hol("aufsatz_fuss3", klein)?];
        let mut inhalte = Vec::new();
        for i in &INHALTE {
            inhalte.push(match i.datei {
                Some(n) => hol(n, Vec3::splat(0.5))?,
                None => Vec::new(),
            });
        }
        let gurt = hol("aufsatz_gurt", Vec3::splat(0.5))?;
        Ok(Modelle { sorten, tueren, fuss, inhalte, gurt })
    }
}

struct Eins {
    war: Lage,
    /// where it pressed down what grows there the last time
    platt: Option<Vec3>,
    /// the body with what is in it, the leaves, the feet's pieces from above for each foot
    fest: Vec<InstanceId>,
    tueren: [Vec<InstanceId>; 2],
    fuesse: [[Vec<InstanceId>; 3]; 4],
}

pub struct Teile {
    modelle: Modelle,
    alle: Vec<Eins>,
    gurte: Vec<(Gurt, Vec<InstanceId>)>,
}

/// upright and at most a foot over the ground: nothing that grows there stands up through its floor
pub(crate) fn steht_auf(l: &Iso, boden: &impl Fn(f64, f64) -> f64) -> bool {
    l.rot.rotate(Vec3::Y).y > 0.9 && l.pos.y < boden(l.pos.x, l.pos.z) + 0.35
}

/// a leaf's hinge in its frame, turned as far as it is open
fn tuer(l: &Lage, k: usize) -> Iso {
    let s = if k == 0 { 1.0 } else { -1.0 };
    l.lage.mul(&Iso::new(tuer_angel(k), Quat::from_axis_angle(Vec3::Y, -s * l.tueren[k])))
}

/// the piece `k` of foot `i`: the lowest goes first, each 0.2 m out of the one over it
fn fuss(l: &Lage, i: usize, k: usize) -> Iso {
    let [x, z] = FUSS_ORT;
    let (sx, sz) = ([1.0, -1.0, 1.0, -1.0][i], [1.0, 1.0, -1.0, -1.0][i]);
    l.lage.mul(&Iso::at(Vec3::new(sx * x, -(l.fuesse[i] - 0.2 * (2 - k) as f64).max(0.0), sz * z)))
}

fn gurt(g: &Gurt) -> Transform {
    transform(&g.0, [g.1 as f32, BAND[1] as f32, BAND[0] as f32])
}

impl Teile {
    pub fn neu(modelle: Modelle) -> Teile {
        Teile { modelle, alle: Vec::new(), gurte: Vec::new() }
    }

    /// what has come to stand on the ground since the last time: its place, for what grows under it (`boden`: how high the ground is)
    pub fn aufgesetzt(&mut self, boden: impl Fn(f64, f64) -> f64) -> Vec<(Iso, Vec3)> {
        let mut neu = Vec::new();
        for e in &mut self.alle {
            let l = &e.war.lage;
            if e.platt.is_some_and(|p| (p - l.pos).length() < 0.05) || !steht_auf(l, &boden) {
                continue;
            }
            e.platt = Some(l.pos);
            neu.push((*l, Vec3::new(BREIT, 0.0, LANG)));
        }
        neu
    }

    pub fn setzen(&mut self, s: &mut Scene, st: &Stand) -> gpu::Result<()> {
        let leg = |s: &mut Scene, n: &Netz, i: &Iso| n.iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: transform(i, [1.0; 3]) })).collect::<gpu::Result<Vec<_>>>();
        // (another game: others)
        if self.alle.len() != st.alle.len() || self.alle.iter().zip(&st.alle).any(|(a, b)| (a.war.sorte, a.war.inhalt) != (b.sorte, b.inhalt)) {
            for e in self.alle.drain(..) {
                for id in e.fest.into_iter().chain(e.tueren.into_iter().flatten()).chain(e.fuesse.into_iter().flatten().flatten()) {
                    s.remove(id)?;
                }
            }
            for l in &st.alle {
                let mut fest = leg(s, &self.modelle.sorten[l.sorte as usize], &l.lage)?;
                fest.extend(leg(s, &self.modelle.inhalte[l.inhalt as usize], &l.lage)?);
                let mut e = Eins { war: *l, platt: None, fest, tueren: Default::default(), fuesse: Default::default() };
                if SORTEN[l.sorte as usize].tueren {
                    for (k, t) in e.tueren.iter_mut().enumerate() {
                        *t = leg(s, &self.modelle.tueren[k], &tuer(l, k))?;
                    }
                }
                for (i, f) in e.fuesse.iter_mut().enumerate() {
                    for (k, t) in f.iter_mut().enumerate() {
                        *t = leg(s, &self.modelle.fuss[k], &fuss(l, i, k))?;
                    }
                }
                self.alle.push(e);
            }
        }
        for (e, l) in self.alle.iter_mut().zip(&st.alle) {
            if e.war == *l {
                continue;
            }
            let bewegt = e.war.lage != l.lage;
            let hin = |s: &mut Scene, ids: &[InstanceId], i: &Iso| ids.iter().try_for_each(|id| s.set_transform(*id, &transform(i, [1.0; 3])));
            if bewegt {
                hin(s, &e.fest, &l.lage)?;
            }
            for k in 0..2 {
                if bewegt || e.war.tueren[k] != l.tueren[k] {
                    hin(s, &e.tueren[k], &tuer(l, k))?;
                }
            }
            for i in 0..4 {
                if bewegt || e.war.fuesse[i] != l.fuesse[i] {
                    for k in 0..3 {
                        hin(s, &e.fuesse[i][k], &fuss(l, i, k))?;
                    }
                }
            }
            e.war = *l;
        }
        // ---- the straps
        while self.gurte.len() > st.gurte.len() {
            for id in self.gurte.pop().into_iter().flat_map(|g| g.1) {
                s.remove(id)?;
            }
        }
        for (i, g) in st.gurte.iter().enumerate() {
            match self.gurte.get_mut(i) {
                Some(x) if x.0 == *g => {}
                Some(x) => {
                    x.0 = *g;
                    for id in &x.1 {
                        s.set_transform(*id, &gurt(g))?;
                    }
                }
                None => {
                    let t = gurt(g);
                    let ids = self.modelle.gurt.iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: t })).collect::<gpu::Result<Vec<_>>>()?;
                    self.gurte.push((*g, ids));
                }
            }
        }
        Ok(())
    }
}

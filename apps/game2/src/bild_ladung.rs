// bild_ladung -- (Munster) pallets, boxes and drums in the scene (game2_core ladung.rs moves them); each kind's model once, each load an instance
// of it that is only touched when it moved.  A kind that is not baked is drawn as a plain box.  The hand grenades (wurf.rs) are drawn the same way.

use alloc::vec;
use alloc::vec::Vec;

use game2_core::ladung::{PLATT, SORTEN};
use game2_core::spiel::Spiel;
use game2_core::wurf::WUERFE;
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Material, MaterialId, MeshData, MeshId, Renderer, Scene, Transform};

use crate::fuhrpark::transform;

/// a load: its kind, where the middle of its bottom is (None: lost with the plane that carried it), whether it is crushed
pub type Lage = (u8, Option<Iso>, bool);

pub fn stand(s: &Spiel) -> Vec<Lage> {
    s.gefecht.as_ref().map_or(Vec::new(), |g| g.ladung.stuecke.iter().zip(g.ladung.lagen(&s.sim)).map(|(x, l)| (x.sorte as u8, l, x.platt)).collect())
}

/// whoever sits there (his hips, he looks along +z) has room for his legs: none of the loads stands in them
pub fn beinfreiheit(l: &[Lage], platz: &Iso) -> bool {
    let beine = [(-0.12, 0.05, 0.25), (0.12, 0.05, 0.25), (-0.12, 0.05, 0.48), (0.12, 0.05, 0.48), (-0.12, -0.30, 0.48), (0.12, -0.30, 0.48)].map(|(x, y, z)| platz.transform_point(Vec3::new(x, y, z)));
    !l.iter().filter_map(|x| Some((SORTEN[x.0 as usize].halb, x.1?))).filter(|(_, i)| (i.pos - platz.pos).length() < 4.0).any(|(h, i)| {
        beine.iter().map(|b| i.inverse_transform_point(*b)).any(|b| b.x.abs() < h.x + 0.05 && b.z.abs() < h.z + 0.05 && b.y > -0.05 && b.y < 2.0 * h.y + 0.05)
    })
}

/// the hand grenades, each in its place (None: nothing is in it); the model stands on its bottom, the grenade is told by its middle
pub fn wuerfe(s: &Spiel) -> Vec<Lage> {
    s.gefecht.as_ref().map_or(Vec::new(), |g| {
        let wo = |w: &game2_core::wurf::Geworfen| Iso::new(w.ort - w.dreh.rotate(Vec3::new(0.0, WUERFE[w.art as usize].halb.y, 0.0)), w.dreh);
        g.wuerfe.iter().map(|w| w.map_or((0, None, false), |w| (w.art, Some(wo(&w)), false))).collect()
    })
}

pub fn zwischen(a: &[Lage], b: &mut [Lage], k: f64) {
    for (x, y) in a.iter().zip(b) {
        let (Some(p), Some(q)) = (x.1, y.1) else { continue };
        // (put somewhere else, or another thing: it does not glide there)
        if p == q || x.0 != y.0 || (p.pos - q.pos).length() > 8.0 {
            continue;
        }
        let (r, o) = (p.rot, q.rot);
        let v = if r.x * o.x + r.y * o.y + r.z * o.z + r.w * o.w < 0.0 { -k } else { k };
        let m = |a: f64, b: f64| a * (1.0 - k) + b * v;
        let n = Quat::new(m(r.x, o.x), m(r.y, o.y), m(r.z, o.z), m(r.w, o.w));
        y.1 = Some(Iso::new(p.pos.lerp(q.pos, k), n.normalize()));
    }
}

/// where it is drawn: crushed it is lower, a little wider and out of square
fn wo(l: &Lage) -> Transform {
    match (l.1, l.2) {
        (None, _) => FORT,
        (Some(i), false) => transform(&i, [1.0; 3]),
        (Some(i), true) => transform(&i.mul(&Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::Z, 0.035))), [1.04, PLATT as f32, 1.05]),
    }
}

const FORT: Transform = Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

pub struct Teile {
    arten: Vec<Vec<(MeshId, MaterialId)>>,
    stuecke: Vec<(Lage, Vec<InstanceId>)>,
}

/// a box as large as the load
pub fn ersatz(r: &mut Renderer, h: Vec3) -> gpu::Result<Vec<(MeshId, MaterialId)>> {
    let (mut p, mut n, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for (a, u, v) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] {
        for s in [1.0, -1.0] {
            let o = p.len() as u32;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let q = a * s + u * (x * s) + v * y;
                p.push([(q.x * h.x) as f32, ((q.y + 1.0) * h.y) as f32, (q.z * h.z) as f32]);
                n.push((a * s).to_array().map(|v| v as f32));
            }
            ix.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
        }
    }
    let stoff = r.add_material(&Material { roughness: 0.9, ..Material::color(0.10, 0.12, 0.05) })?;
    Ok(vec![(r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &vec![[0.0; 2]; p.len()], indices: &ix })?, stoff)])
}

impl Teile {
    /// the models in the order of the kinds (ladung.rs `SORTEN`, wurf.rs `WUERFE`)
    pub fn neu(arten: Vec<Vec<(MeshId, MaterialId)>>) -> Teile {
        Teile { arten, stuecke: Vec::new() }
    }

    pub fn setzen(&mut self, s: &mut Scene, st: &[Lage]) -> gpu::Result<()> {
        // (another game: other loads)
        if self.stuecke.len() != st.len() || self.stuecke.iter().zip(st).any(|(a, b)| a.0 .0 != b.0) {
            for id in self.stuecke.drain(..).flat_map(|x| x.1) {
                s.remove(id)?;
            }
            for l in st {
                let t = wo(l);
                let ids = self.arten[l.0 as usize].iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: t })).collect::<gpu::Result<Vec<_>>>()?;
                self.stuecke.push((*l, ids));
            }
        }
        for (x, l) in self.stuecke.iter_mut().zip(st) {
            if x.0 == *l {
                continue;
            }
            x.0 = *l;
            let t = wo(l);
            for &id in &x.1 {
                s.set_transform(id, &t)?;
            }
        }
        Ok(())
    }
}

// bild_fahnen -- (the region) the flags on the barracks' masts (game2_core land_kaserne.rs says where, whose, how high): plain blue, red or white
// cloth that moves in the wind.  The two large barracks have a mast of their own, the others get one here
//
//   Stand   every flag as the tick left it
//   Teile   the mast, the cloth in BILDER states of its wave, in three colours; those near the eye are in the scene

use alloc::vec::Vec;

use game2_core::land_kaserne::MAST;
use game2_core::spiel::Spiel;
use physics::math::{sin, sincos};
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Material, MaterialDesc, MaterialId, MeshData, MeshId, Renderer, Scene, Transform};

use crate::fuhrpark::transform;

/// the cloth (m), how far from the eye it is still there, the states of its wave, the ticks each is shown
const TUCH: [f64; 2] = [2.6, 1.6];
const WEIT: f64 = 2600.0;
const BILDER: usize = 12;
const JE: u64 = 5;
const WEG: Transform = Transform { pos: [0.0, -900.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fahne {
    pub ort: Vec3,
    /// 0 blue, 1 red, 2 white
    pub farbe: usize,
    pub hoch: f64,
    pub mast: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Stand(pub Vec<Fahne>);

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(k) = s.karte.as_ref().and_then(|k| k.kasernen.as_ref()) else { return Stand::default() };
        Stand(k.liste.iter().map(|q| { let (wer, hoch) = q.tuch(); Fahne { ort: q.fahne, farbe: wer.map_or(2, |w| (w as usize).min(1)), hoch, mast: !q.haupt } }).collect())
    }
}

/// one that is in the scene: which flag, its mast's instances, its cloth in every state
struct Da {
    nr: usize,
    mast: Vec<InstanceId>,
    tuch: Vec<InstanceId>,
    farbe: usize,
    zeigt: usize,
    hoch: f64,
}

pub struct Teile {
    mast: MeshId,
    bilder: Vec<MeshId>,
    stoffe: [MaterialId; 3],
    grau: MaterialId,
    da: Vec<Da>,
}

/// the mast: a foot, a tube that grows thinner, a knob
fn mast(r: &mut Renderer) -> gpu::Result<MeshId> {
    const N: u32 = 10;
    let profil: [[f64; 2]; 9] = [[0.42, 0.0], [0.42, 0.10], [0.075, 0.12], [0.075, 0.2], [0.045, MAST], [0.05, MAST + 0.02], [0.085, MAST + 0.09], [0.05, MAST + 0.16], [0.0, MAST + 0.18]];
    let (mut p, mut q, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for (k, x) in profil.iter().enumerate() {
        let (a, b) = (profil[k.saturating_sub(1)], profil[(k + 1).min(profil.len() - 1)]);
        for i in 0..N {
            let (s, c) = sincos(i as f64 * core::f64::consts::TAU / N as f64);
            p.push([(x[0] * c) as f32, x[1] as f32, (x[0] * s) as f32]);
            q.push(Vec3::new(c * (b[1] - a[1]), a[0] - b[0], s * (b[1] - a[1])).normalize_or_zero().to_array().map(|v| v as f32));
        }
    }
    for k in 0..profil.len() as u32 - 1 {
        for i in 0..N {
            let (a, b) = (k * N + i, k * N + (i + 1) % N);
            ix.extend([a, a + N, b, b, a + N, b + N]);
        }
    }
    r.add_mesh(&MeshData { positions: &p, normals: &q, uvs: &alloc::vec![[0.0; 2]; p.len()], indices: &ix })
}

/// the cloth in one state: it hangs at the mast along +x, its upper edge at 0
fn tuch(r: &mut Renderer, phase: f64) -> gpu::Result<MeshId> {
    const NX: usize = 14;
    const NY: usize = 6;
    let ort = |u: f64, v: f64| {
        // (it waves more the farther from the mast, its free end sinks a little)
        let a = 0.16 * u * (2.0 - u) + 0.05 * u;
        let w = phase * core::f64::consts::TAU;
        let z = a * (sin(7.2 * u - w + 0.7 * v) + 0.35 * sin(12.5 * u - 2.0 * w + 1.9 * v));
        Vec3::new(0.06 + TUCH[0] * u * (0.97 - 0.02 * sin(w)), -TUCH[1] * v - 0.17 * u * u, z)
    };
    let (mut p, mut q, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..=NY {
        for i in 0..=NX {
            let (u, v) = (i as f64 / NX as f64, j as f64 / NY as f64);
            p.push(ort(u, v).to_array().map(|x| x as f32));
            let e = 0.01;
            let n = (ort(u, v + e) - ort(u, v - e)).cross(ort(u + e, v) - ort(u - e, v));
            q.push((if n.z < 0.0 { -n } else { n }).normalize_or_zero().to_array().map(|x| x as f32));
        }
    }
    for j in 0..NY {
        for i in 0..NX {
            let a = (j * (NX + 1) + i) as u32;
            let b = a + NX as u32 + 1;
            ix.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    r.add_mesh(&MeshData { positions: &p, normals: &q, uvs: &alloc::vec![[0.0; 2]; p.len()], indices: &ix })
}

impl Teile {
    pub fn neu(r: &mut Renderer) -> gpu::Result<Teile> {
        let mut farbe = |c: [f32; 3]| {
            let mut d = MaterialDesc::new(Material { roughness: 0.9, ..Material::color(c[0], c[1], c[2]) });
            d.double_sided = true;
            r.add_material_desc(&d)
        };
        let stoffe = [farbe([0.045, 0.16, 0.52])?, farbe([0.52, 0.045, 0.035])?, farbe([0.80, 0.79, 0.75])?];
        let grau = r.add_material(&Material { roughness: 0.45, ..Material::color(0.62, 0.63, 0.63) })?;
        let mast = mast(r)?;
        let bilder = (0..BILDER).map(|k| tuch(r, k as f64 / BILDER as f64)).collect::<gpu::Result<Vec<_>>>()?;
        Ok(Teile { mast, bilder, stoffe, grau, da: Vec::new() })
    }

    pub fn setzen(&mut self, s: &mut Scene, st: &Stand, takt: u64, auge: Vec3) -> gpu::Result<()> {
        if st.0.is_empty() && self.da.is_empty() {
            return Ok(());
        }
        let nah = |f: &Fahne, weit: f64| (f.ort.x - auge.x) * (f.ort.x - auge.x) + (f.ort.z - auge.z) * (f.ort.z - auge.z) < weit * weit;
        // ---- those that are far go, those of another colour come anew
        let mut k = 0;
        while k < self.da.len() {
            let d = &self.da[k];
            if st.0.get(d.nr).is_none_or(|f| !nah(f, WEIT + 200.0) || f.farbe != d.farbe) {
                let d = self.da.swap_remove(k);
                for id in d.mast.into_iter().chain(d.tuch) {
                    s.remove(id)?;
                }
            } else {
                k += 1;
            }
        }
        for (nr, f) in st.0.iter().enumerate().filter(|(_, f)| nah(f, WEIT)) {
            if self.da.iter().any(|d| d.nr == nr) {
                continue;
            }
            let mast = if f.mast { alloc::vec![s.add(Instance { mesh: self.mast, material: self.grau, transform: transform(&Iso::at(f.ort), [1.0; 3]) })?] } else { Vec::new() };
            let tuch = self.bilder.iter().map(|&mesh| s.add(Instance { mesh, material: self.stoffe[f.farbe], transform: WEG })).collect::<gpu::Result<Vec<_>>>()?;
            self.da.push(Da { nr, mast, tuch, farbe: f.farbe, zeigt: usize::MAX, hoch: -1.0 });
        }
        // ---- the wave, the way up and down
        for d in &mut self.da {
            let Some(f) = st.0.get(d.nr) else { continue };
            let n = ((takt / JE) as usize + 5 * d.nr) % BILDER;
            if n == d.zeigt && (f.hoch - d.hoch).abs() < 1e-4 {
                continue;
            }
            if let Some(&id) = d.tuch.get(d.zeigt).filter(|_| n != d.zeigt) {
                s.set_transform(id, &WEG)?;
            }
            // (the wind from the south-west; hauled down it is just over the ground)
            let y = 2.0 + (MAST - 2.05) * f.hoch;
            let l = Iso::new(f.ort + Vec3::new(0.0, y, 0.0), Quat::from_axis_angle(Vec3::Y, 0.7));
            s.set_transform(d.tuch[n], &transform(&l, [1.0; 3]))?;
            (d.zeigt, d.hoch) = (n, f.hoch);
        }
        Ok(())
    }
}

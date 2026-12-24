// bild_land/vorwald -- the edge of the woods about an airfield's clearing.  The training area's own map lets its trees begin along a square; from the air
// that is a clearing punched out of the wood.  Here the edge gets bays and tongues (`versatz`, which the land's map asks too: karte/malen.rs), and before
// the tall trees stand young birches, pines and junipers (the picture alone: they have no body, what a vehicle runs over lies down)

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use game2_core::flugplatz;
use game2_core::munster::{self, Gelaende, PFLANZEN};
use landstrich::noise::{grad, hash2, smooth, unit};
use physics::{Quat, Vec3};
use render3d::{Instance, InstanceId, MaterialId, MeshId, Scene, Transform};

/// how far apart they stand at least (m)
const JE: f32 = 6.0;
/// the squares they are looked for in (m)
const FELD: f64 = 20.0;

/// where the woods' edge at a place really is: so far aside one has to ask (u, z from the airfield's middle)
pub fn versatz(u: f32, z: f32) -> (f32, f32) {
    let n = |s: u32| 62.0 * grad(u / 150.0, z / 150.0, 0x7E1 + s) + 24.0 * grad(u / 47.0, z / 47.0, 0x7E3 + s);
    (n(0), n(1))
}

/// how much wood there is, its edge with bays (0 .. 1)
pub fn wald(u: f64, z: f64) -> f64 {
    let (a, b) = versatz(u as f32, z as f32);
    // (beside the runway none; into the lane before it bushes reach a little way)
    let k = match flugplatz::frei(u, z) {
        true if u.abs().max(z.abs()) < munster::HALB => return 0.0,
        true => 0.4,
        false => 1.0,
    };
    munster::wald(u + k * a as f64, z + k * b as f64)
}

struct Jung {
    ids: Vec<InstanceId>,
    t: Transform,
    gier: f64,
    liegt: bool,
}

pub struct Vorwald {
    v: Vec<Jung>,
    feld: BTreeMap<(i32, i32), Vec<u32>>,
    liegen: bool,
}

fn feld(x: f64, z: f64) -> (i32, i32) {
    (landstrich::noise::floor_i((x / FELD) as f32), landstrich::noise::floor_i((z / FELD) as f32))
}

fn rot(q: Quat) -> [f32; 4] {
    [q.x as f32, q.y as f32, q.z as f32, q.w as f32]
}

impl Vorwald {
    /// `arten`: of each of PFLANZEN its variants, how large they are against its height
    #[allow(clippy::type_complexity)]
    pub fn neu(s: &mut Scene, g: &Gelaende, arten: &[Vec<(Vec<(MeshId, MaterialId)>, f64)>]) -> gpu::Result<Vorwald> {
        let mut w = Vorwald { v: Vec::new(), feld: BTreeMap::new(), liegen: false };
        let n = (munster::HALB / JE as f64) as i32;
        for (platz, ost) in [0.0, flugplatz::platz(1e9)].into_iter().enumerate() {
            for k in -n..n {
                for i in -n..n {
                    let h = hash2(i, k, 0x7E8 + platz as u32);
                    let (u, z) = ((i as f32 + 0.1 + 0.8 * unit(h, 0)) * JE, (k as f32 + 0.1 + 0.8 * unit(h, 1)) * JE);
                    let (u, z) = (u as f64, z as f64);
                    // (none where the training area lets nothing grow)
                    if munster::wald(u, z) < 0.015 {
                        continue;
                    }
                    let da = wald(u, z) as f32;
                    if unit(h, 2) > 0.62 * smooth(0.02, 0.25, da) * (1.0 - 0.8 * smooth(0.45, 0.85, da)) {
                        continue;
                    }
                    let x = u + ost;
                    let frei = [(0.0, 0.0), (3.5, 0.0), (-3.5, 0.0), (0.0, 3.5), (0.0, -3.5)].iter().all(|q| crate::spuren::weich(g, x + q.0, z + q.1) && g.boden(x + q.0, z + q.1)[3] < 120 && g.spiegel(x + q.0, z + q.1).is_none());
                    if !frei || g.bauten.iter().any(|b| (b.ort.x - u).abs() < 9.0 && (b.ort.z - z).abs() < 9.0) {
                        continue;
                    }
                    let h2 = hash2(i, k, 0x7E9 + platz as u32);
                    let art = match unit(h2, 0) { a if a < 0.46 => 1, a if a < 0.86 => 0, _ => 2 };
                    let Some((netz, mal)) = arten.get(art).filter(|v| !v.is_empty()).map(|v| &v[(h2 >> 7) as usize % v.len()]) else { continue };
                    // (the farther out the younger)
                    let hoch = (0.8 + 1.7 * unit(h2, 1) + 3.2 * da * unit(h2, 2)) as f64;
                    let gross = (hoch / PFLANZEN[art].2 * mal) as f32;
                    let gier = 6.283 * unit(h2, 3) as f64;
                    let t = Transform { pos: [x, g.hoehe(x, z) - 0.02, z], rot: rot(Quat::from_axis_angle(Vec3::Y, gier)), scale: [gross; 3] };
                    let ids = netz.iter().map(|&(mesh, material)| s.add(Instance { mesh, material, transform: t })).collect::<gpu::Result<Vec<_>>>()?;
                    w.feld.entry(feld(x, z)).or_default().push(w.v.len() as u32);
                    w.v.push(Jung { ids, t, gier, liegt: false });
                }
            }
        }
        Ok(w)
    }

    pub fn zahl(&self) -> usize {
        self.v.len()
    }

    /// a vehicle went over a place, `r` m to each side, the way `hin`
    pub fn ueberfahren(&mut self, s: &mut Scene, x: f64, z: f64, r: f64, hin: [f64; 2]) -> gpu::Result<()> {
        let (a, b) = (feld(x - r, z - r), feld(x + r, z + r));
        for k in a.1..=b.1 {
            for i in a.0..=b.0 {
                for &n in self.feld.get(&(i, k)).map_or(&[][..], |v| &v[..]) {
                    let j = &mut self.v[n as usize];
                    let (dx, dz) = (j.t.pos[0] - x, j.t.pos[2] - z);
                    if j.liegt || dx * dx + dz * dz > r * r {
                        continue;
                    }
                    (j.liegt, self.liegen) = (true, true);
                    let achse = Vec3::new(hin[1], 0.0, -hin[0]).normalize_or_zero();
                    let mut t = j.t;
                    t.rot = rot(Quat::from_axis_angle(achse, 1.44).mul(Quat::from_axis_angle(Vec3::Y, j.gier)));
                    t.pos[1] += 0.05;
                    for id in &j.ids {
                        s.set_transform(*id, &t)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// (a new game) they stand again
    pub fn aufrichten(&mut self, s: &mut Scene) -> gpu::Result<()> {
        if !core::mem::take(&mut self.liegen) {
            return Ok(());
        }
        for j in self.v.iter_mut().filter(|j| j.liegt) {
            j.liegt = false;
            for id in &j.ids {
                s.set_transform(*id, &j.t)?;
            }
        }
        Ok(())
    }
}

// bild_land/autos/packen -- a stage's parts as they lie in main memory until somebody bends one of its kind: about a third of what they need open.
// Points on a grid of 1/65535 of the whole stage (a lorry: a quarter of a millimetre; the same grid for every part, so what met still meets),
// normals in three bytes, uv on a grid of its own for each part, the triangles' corners as steps from the one before (mostly one byte)

use alloc::sync::{Arc, Weak};
use alloc::vec::Vec;

use super::laden::{Gruppe, Teil};
use super::stoffe::Teilstoff;

struct Klein {
    gruppe: Gruppe,
    stoff: Teilstoff,
    ort: Vec<[u16; 3]>,
    normale: Vec<[i8; 3]>,
    uv: Vec<[u16; 2]>,
    /// uv: from, how much a step is
    uv_ab: [[f32; 2]; 2],
    ecken: Vec<u8>,
    zahl: usize,
}

pub struct Stufe {
    teile: Vec<Klein>,
    ab: [f32; 3],
    schritt: [f32; 3],
    /// open for as long as somebody holds it
    offen: rt::sync::SpinLock<Weak<Vec<Teil>>>,
}

fn grenzen<const N: usize>(p: impl Iterator<Item = [f32; N]>) -> ([f32; N], [f32; N]) {
    let (mut a, mut b) = ([f32::MAX; N], [f32::MIN; N]);
    for q in p {
        for k in 0..N {
            (a[k], b[k]) = (a[k].min(q[k]), b[k].max(q[k]));
        }
    }
    let s = core::array::from_fn(|k| ((b[k] - a[k]) / 65535.0).max(1e-9));
    if a[0] > b[0] { ([0.0; N], [1.0; N]) } else { (a, s) }
}

fn rund(v: f32) -> u16 {
    (v + 0.5).clamp(0.0, 65535.0) as u16
}

impl Stufe {
    pub fn neu(teile: &[Teil]) -> Stufe {
        let (ab, schritt) = grenzen(teile.iter().flat_map(|t| t.netz.0.iter().copied()));
        let klein = teile.iter().map(|t| {
            let (uv0, uvs) = grenzen(t.netz.2.iter().copied());
            let mut ecken = Vec::with_capacity(t.netz.3.len() * 5 / 4);
            let mut vorher = 0i64;
            for &i in &t.netz.3 {
                let d = i as i64 - vorher;
                vorher = i as i64;
                let mut z = ((d << 1) ^ (d >> 63)) as u64;
                while z >= 128 {
                    ecken.push(z as u8 | 128);
                    z >>= 7;
                }
                ecken.push(z as u8);
            }
            ecken.shrink_to_fit();
            Klein {
                gruppe: t.gruppe,
                stoff: t.stoff,
                ort: t.netz.0.iter().map(|p| core::array::from_fn(|k| rund((p[k] - ab[k]) / schritt[k]))).collect(),
                normale: t.netz.1.iter().map(|n| n.map(|v| { let v = v * 127.0; (if v < 0.0 { v - 0.5 } else { v + 0.5 }).clamp(-127.0, 127.0) as i8 })).collect(),
                uv: t.netz.2.iter().map(|p| core::array::from_fn(|k| rund((p[k] - uv0[k]) / uvs[k]))).collect(),
                uv_ab: [uv0, uvs],
                ecken,
                zahl: t.netz.3.len(),
            }
        }).collect();
        Stufe { teile: klein, ab, schritt, offen: rt::sync::SpinLock::new(Weak::new()) }
    }

    /// what it takes (bytes)
    pub fn bytes(&self) -> usize {
        self.teile.iter().map(|t| 6 * t.ort.len() + 3 * t.normale.len() + 4 * t.uv.len() + t.ecken.len()).sum()
    }

    /// its parts, the same ones for everybody who has them at the time
    pub fn auf(&self) -> Arc<Vec<Teil>> {
        let mut o = self.offen.lock();
        if let Some(t) = o.upgrade() {
            return t;
        }
        let t = Arc::new(self.teile.iter().map(|t| self.teil(t)).collect::<Vec<_>>());
        *o = Arc::downgrade(&t);
        t
    }

    fn teil(&self, t: &Klein) -> Teil {
        let mut ecken = Vec::with_capacity(t.zahl);
        let (mut vorher, mut z, mut um) = (0i64, 0u64, 0u32);
        for &b in &t.ecken {
            z |= ((b & 127) as u64) << um;
            um += 7;
            if b < 128 {
                vorher += (z >> 1) as i64 ^ -((z & 1) as i64);
                ecken.push(vorher as u32);
                (z, um) = (0, 0);
            }
        }
        let normale = t.normale.iter().map(|n| {
            let v = n.map(|v| v as f32);
            let l = (physics::math::sqrt((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) as f64) as f32).max(1.0);
            v.map(|v| v / l)
        }).collect();
        let [ab, s] = t.uv_ab;
        Teil {
            gruppe: t.gruppe,
            stoff: t.stoff,
            netz: (
                t.ort.iter().map(|p| core::array::from_fn(|k| self.ab[k] + p[k] as f32 * self.schritt[k])).collect(),
                normale,
                t.uv.iter().map(|p| [ab[0] + p[0] as f32 * s[0], ab[1] + p[1] as f32 * s[1]]).collect(),
                ecken,
            ),
        }
    }
}

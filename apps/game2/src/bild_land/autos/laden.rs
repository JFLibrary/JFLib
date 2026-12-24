// bild_land/autos/laden -- a kind of car as its script made it (content/fahrzeuge/ziv_*.jfs, baked by tools/munster.py as zivil_*): three stages, each its
// parts, a part's faces by what they are made of
//
//   Gruppe      what moves by itself when a car is crushed: a door, the bonnet, a wheel, a pane
//   Autonetz    one kind; `dach` how high it is over each field of game2_core::autos
//   ganz        a stage as it stands, one mesh for each material

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::{Wagenart, NX, NZ};

use super::stoffe::{self, Teilstoff};
use crate::bild_weite::Netz;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gruppe {
    Karosse,
    Haube,
    Klappe,
    Innen,
    /// front left, front right, rear left, rear right
    Tuer(u8),
    Rad(u8),
    /// the windscreen, the rear one, left, right
    Scheibe(u8),
}

#[derive(Clone)]
pub struct Teil {
    pub gruppe: Gruppe,
    pub stoff: Teilstoff,
    pub netz: Netz,
}

pub struct Autonetz {
    /// (empty once they are on the graphics card: raeumen)
    stufen: [Vec<Teil>; 3],
    /// triangles in each stage
    pub zahl: [usize; 3],
    /// the parts as those that are bent share them: the near stage's faces cut finer, the two coarser ones
    pub zum_biegen: [Arc<Vec<Teil>>; 3],
    pub dach: [[f32; NX]; NZ],
}

pub const LEER: Netz = (Vec::new(), Vec::new(), Vec::new(), Vec::new());

fn gruppe(name: &str) -> Option<(usize, Gruppe)> {
    let mut w = name.split(' ');
    let stufe = w.next()?.strip_prefix('s')?.parse::<usize>().ok().filter(|s| *s < 3)?;
    let was = w.next()?;
    let ecke = |n: &str| match n { "vl" => Some(0), "vr" => Some(1), "hl" => Some(2), "hr" => Some(3), _ => None };
    let g = match was {
        "haube" => Gruppe::Haube,
        "klappe" => Gruppe::Klappe,
        "innen" => Gruppe::Innen,
        "tuer" => Gruppe::Tuer(ecke(w.next()?)?),
        "rad" => Gruppe::Rad(ecke(w.next()?)?),
        "scheibe" => Gruppe::Scheibe(match w.next()? { "v" => 0, "h" => 1, "l" => 2, _ => 3 }),
        _ => Gruppe::Karosse,
    };
    Some((stufe, g))
}

impl Autonetz {
    /// its stages are on the graphics card: only what is bent stays -> how much that is (bytes)
    pub fn raeumen(&mut self) -> usize {
        self.stufen = Default::default();
        let mut n = 0;
        for q in &mut self.zum_biegen {
            if let Some(v) = Arc::get_mut(q) {
                for t in v {
                    (t.netz.0.shrink_to_fit(), t.netz.1.shrink_to_fit(), t.netz.2.shrink_to_fit(), t.netz.3.shrink_to_fit());
                }
            }
            n += q.iter().map(|t| 32 * t.netz.0.len() + 4 * t.netz.3.len()).sum::<usize>();
        }
        n
    }

    pub fn lesen(ordner: &str, a: Wagenart) -> Option<Autonetz> {
        let doc = gltf::load_without_images(&plat::read_file(&format!("{ordner}/{}/model.glb", a.mass().name))?, &mut |_| None, &gltf::Limits::DEFAULT).ok()?;
        let mut stufen: [Vec<Teil>; 3] = Default::default();
        for i in doc.instances(None) {
            let m = doc.meshes.get(i.mesh)?;
            let Some((stufe, g)) = doc.nodes.get(i.node).and_then(|n| gruppe(&n.name)) else { continue };
            if let Some(p) = m.primitives.get(i.primitive) {
                let was = p.material.and_then(|k| doc.materials.get(k)).map_or("", |m| m.name.as_str());
                let (stoff, feld) = stoffe::teilstoff(was);
                let uv: Vec<[f32; 2]> = if stoff == Teilstoff::Teile { alloc::vec![stoffe::feld(feld); p.positions.len()] } else { p.positions.iter().map(|q| stoffe::lack_uv(*q)).collect() };
                let ix: Vec<u32> = if p.indices.is_empty() { (0..p.positions.len() as u32).collect() } else { p.indices.clone() };
                match stufen[stufe].iter_mut().find(|t| t.gruppe == g && t.stoff == stoff) {
                    Some(t) => dazu(&mut t.netz, &p.positions, &p.normals, &uv, &ix),
                    None => stufen[stufe].push(Teil { gruppe: g, stoff, netz: (p.positions.clone(), p.normals.clone(), uv, ix) }),
                }
            }
        }
        if stufen.iter().any(|s| s.is_empty()) {
            return None;
        }
        let dach = dach(&stufen[1], a);
        let fein = Arc::new(stufen[0].iter().map(|t| super::knautsch::feiner(t, 0.19)).collect());
        let zahl = [0, 1, 2].map(|k: usize| stufen[k].iter().map(|t| t.netz.3.len() / 3).sum());
        Some(Autonetz { zahl, zum_biegen: [fein, Arc::new(stufen[1].clone()), Arc::new(stufen[2].clone())], stufen, dach })
    }

    pub fn ganz(&self, stufe: usize) -> Vec<(Teilstoff, Netz)> {
        let mut out: Vec<(Teilstoff, Netz)> = Vec::new();
        for t in &self.stufen[stufe] {
            match out.iter_mut().find(|o| o.0 == t.stoff) {
                Some(o) => dazu(&mut o.1, &t.netz.0, &t.netz.1, &t.netz.2, &t.netz.3),
                None => out.push((t.stoff, t.netz.clone())),
            }
        }
        out.sort_by_key(|t| t.0);
        out
    }
}

pub fn dazu(n: &mut Netz, p: &[[f32; 3]], nn: &[[f32; 3]], uv: &[[f32; 2]], ix: &[u32]) {
    let ab = n.0.len() as u32;
    n.0.extend_from_slice(p);
    n.1.extend_from_slice(nn);
    n.2.extend_from_slice(uv);
    n.3.extend(ix.iter().map(|i| i + ab));
}

/// how high its faces go over each field: the triangles that touch it, sampled
fn dach(teile: &[Teil], a: Wagenart) -> [[f32; NX]; NZ] {
    let m = a.mass();
    let f = m.feld();
    let mut h = [[0.0f32; NX]; NZ];
    for t in teile.iter().filter(|t| !matches!(t.gruppe, Gruppe::Rad(_))) {
        for d in t.netz.3.chunks_exact(3) {
            let p = [d[0], d[1], d[2]].map(|i| t.netz.0[i as usize]);
            for (u, v) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0), (0.33, 0.33), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5), (0.2, 0.6), (0.6, 0.2), (0.2, 0.2)] {
                let q = [0, 1, 2].map(|k| p[0][k] + (p[1][k] - p[0][k]) * u + (p[2][k] - p[0][k]) * v);
                let (i, k) = (((q[0] as f64 + m.halb[0]) / f[0]) as i32, ((q[2] as f64 + m.halb[2]) / f[1]) as i32);
                if (0..NX as i32).contains(&i) && (0..NZ as i32).contains(&k) {
                    let z = &mut h[k as usize][i as usize];
                    *z = z.max(q[1]);
                }
            }
        }
    }
    // (a field none of its faces touch: as high as the kind's line)
    for (k, r) in h.iter_mut().enumerate() {
        for (i, v) in r.iter_mut().enumerate() {
            if *v < 0.15 {
                *v = m.oben(m.mitte(i, k)[1] / m.halb[2]) as f32;
            }
        }
    }
    h
}

/// (a name for the notes)
pub fn stand(da: usize) -> String {
    format!("{da} von {} Arten Autos gebacken", Wagenart::ALLE.len())
}

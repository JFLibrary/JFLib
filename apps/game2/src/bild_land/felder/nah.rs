// bild_land/felder/nah -- the crops as plants about the eye: pieces of some square metres (halme.rs) in the rows the field was sown in, square by
// square of 25 m; what a vehicle has rolled over lies flat and stays so.  With them what stands on fields and pastures: bales, fences, a scarecrow
//
//   Vorrat   each crop's pieces on the GPU
//   Kachel   a square with its pieces

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::geo;
use landstrich::noise::{floor_i, hash2, unit};
use landstrich::typen::{Decke, Frucht, FRUECHTE};
use physics::math::sqrt;
use physics::Vec3;
use render3d::{Instance, MeshViews, InstanceId, Leaves, Lod, Material, MaterialDesc, MaterialId, MeshId, Renderer, Sampling, Scene, TextureRef, Transform};

use super::super::baeume::Bild;
use super::super::wald::strom::{Nr, Strom};
use super::super::{am_platz, boden, netz_hin, Welt, X0, X1, Z0, Z1};
use super::halme;

const SEITE: f64 = 25.0;
/// so far there are any, beyond that they go; higher over the ground than this one sees the far view's fields
const WEIT: f64 = 135.0;
const FORT: f64 = 165.0;
const HOCH: f64 = 58.0;
const VARIANTEN: usize = 3;
const JE_BILD: usize = 900;
/// the tones of a crop from field to field
const TOENE: [[f32; 3]; 3] = [[1.0, 1.0, 1.0], [0.90, 0.92, 0.92], [1.08, 1.05, 0.96]];
/// so flat lies what a vehicle rolled over (its height against what it was)
const PLATT: f32 = 0.16;

struct Halm {
    ort: [f64; 3],
    rot: [f32; 4],
    scale: [f32; 3],
    frucht: u8,
    variante: u8,
    ton: u8,
}

#[derive(Default)]
struct Kachel {
    halme: Vec<Halm>,
    ids: Vec<InstanceId>,
}

pub struct Bestellung {
    netze: Vec<[MeshId; VARIANTEN]>,
    stoffe: Vec<[MaterialId; TOENE.len()]>,
    nummer: [u8; FRUECHTE],
    strom: Strom<Kachel>,
    kacheln: BTreeMap<Nr, Kachel>,
    /// what lies flat, by its middle (tenths of a metre)
    platt: BTreeSet<Nr>,
    /// what stands right before the eye bends aside: which pieces do just now
    beiseite: Vec<(Nr, u16)>,
    pub dreiecke: usize,
}

const FRUECHTE_NAH: [Frucht; 16] = [Frucht::Weizen, Frucht::Gerste, Frucht::Roggen, Frucht::Hafer, Frucht::Mais, Frucht::Raps, Frucht::Rueben, Frucht::Kartoffeln, Frucht::Sonnenblumen, Frucht::Kohl, Frucht::Wein, Frucht::Hopfen, Frucht::Lavendel, Frucht::Spargel, Frucht::Stoppel, Frucht::Heu];

fn stelle(x: f64, z: f64) -> Nr {
    (floor_i((x * 10.0 + 0.5) as f32), floor_i((z * 10.0 + 0.5) as f32))
}

/// the rotation that turns +x to (cos, sin) in (x, z) and +y to n
fn lage(c: f32, s: f32, n: [f32; 3]) -> [f32; 4] {
    use super::super::haeuser::form::{einheit, kreuz, mal, minus, punkt, wurzel};
    let x = einheit(minus([c, 0.0, s], mal(n, punkt([c, 0.0, s], n))));
    let z = kreuz(x, n);
    // (columns x, n, z)
    let (m00, m11, m22) = (x[0], n[1], z[2]);
    let t = m00 + m11 + m22;
    let q = if t > 0.0 {
        let r = wurzel(1.0 + t) * 2.0;
        [(n[2] - z[1]) / r * -1.0, (z[0] - x[2]) / r, (x[1] - n[0]) / r, 0.25 * r]
    } else if m00 > m11 && m00 > m22 {
        let r = wurzel(1.0 + m00 - m11 - m22) * 2.0;
        [0.25 * r, (n[0] + x[1]) / r, (z[0] + x[2]) / r, (z[1] - n[2]) / r * -1.0]
    } else if m11 > m22 {
        let r = wurzel(1.0 + m11 - m00 - m22) * 2.0;
        [(n[0] + x[1]) / r, 0.25 * r, (z[1] + n[2]) / r, (z[0] - x[2]) / r]
    } else {
        let r = wurzel(1.0 + m22 - m00 - m11) * 2.0;
        [(z[0] + x[2]) / r, (z[1] + n[2]) / r, 0.25 * r, (x[1] - n[0]) / r]
    };
    let l = wurzel(q.iter().map(|v| v * v).sum::<f32>()).max(1e-6);
    q.map(|v| v / l)
}

fn rechnen(w: &Welt, (i, k): Nr) -> Kachel {
    let l = w.l;
    let (x0, z0) = ((X0 + i as f64 * SEITE) as f32, (Z0 + k as f64 * SEITE) as f32);
    let kasten = [x0, z0, x0 + SEITE as f32, z0 + SEITE as f32];
    let mut out = Kachel::default();
    for n in l.fluren.korb.kasten([kasten[0] - 3.0, kasten[1] - 3.0, kasten[2] + 3.0, kasten[3] + 3.0]) {
        let f = &l.fluren.felder[n as usize];
        let Some(b) = halme::bau(f.frucht) else { continue };
        let e = l.fluren.ecken(f);
        let g = geo::kasten(e);
        if g[0] > kasten[2] || g[2] < kasten[0] || g[1] > kasten[3] || g[3] < kasten[1] {
            continue;
        }
        let (r, q) = (f.reihe, (-f.reihe.1, f.reihe.0));
        // (the field in its own frame: pieces from edge to edge, stretched a little so that they come out even)
        let rand = |n: (f32, f32)| e.iter().map(|p| (p.0 - g[0]) * n.0 + (p.1 - g[1]) * n.1).fold((f32::MAX, f32::MIN), |s, v| (s.0.min(v), s.1.max(v)));
        let ((a0, a1), (b0, b1)) = (rand(r), rand(q));
        let (a0, a1, b0, b1) = (a0 + 0.2, a1 - 0.2, b0 + 0.2, b1 - 0.2);
        let (na, nb) = ((((a1 - a0) / b.lang + 0.35) as i32).max(1), (((b1 - b0) / b.breit + 0.35) as i32).max(1));
        let (ja, jb) = ((a1 - a0) / na as f32, (b1 - b0) / nb as f32);
        // (which of them may lie in the square)
        let (mut u, mut v) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
        for (x, z) in [(kasten[0], kasten[1]), (kasten[2], kasten[1]), (kasten[2], kasten[3]), (kasten[0], kasten[3])] {
            let (dx, dz) = (x - g[0], z - g[1]);
            let (p, s) = (dx * r.0 + dz * r.1, dx * q.0 + dz * q.1);
            u = (u.0.min(p), u.1.max(p));
            v = (v.0.min(s), v.1.max(s));
        }
        let ton = (hash2(n as i32, 3, 0x6C1) >> 7) as usize % TOENE.len();
        for iq in (((v.0 - b0) / jb) as i32 - 1).max(0)..(((v.1 - b0) / jb) as i32 + 2).min(nb) {
            for ip in (((u.0 - a0) / ja) as i32 - 1).max(0)..(((u.1 - a0) / ja) as i32 + 2).min(na) {
                let (p, s) = (a0 + (ip as f32 + 0.5) * ja, b0 + (iq as f32 + 0.5) * jb);
                let ort = |dp: f32, ds: f32| (g[0] + (p + dp) * r.0 + (s + ds) * q.0, g[1] + (p + dp) * r.1 + (s + ds) * q.1);
                let (x, z) = ort(0.0, 0.0);
                if x < kasten[0] || x >= kasten[2] || z < kasten[1] || z >= kasten[3] || am_platz(x as f64, z as f64) {
                    continue;
                }
                let (ha, hb) = (0.44 * ja, 0.44 * jb);
                if ![(-ha, -hb), (ha, -hb), (ha, hb), (-ha, hb)].iter().all(|c| { let (x, z) = ort(c.0, c.1); geo::drin(e, x, z) }) {
                    continue;
                }
                let halb = 0.5 * ja.max(jb);
                if l.fluren.pfad(x, z) < halb || l.netz.nah(x, z, 0.0) < halb + 0.7 || w.plan.nah(x as f64, z as f64) < halb as f64 || l.wasser.nass(x, z, halb + 0.8) || l.fluren.decke(x, z) == Decke::Ort {
                    continue;
                }
                let h = hash2(floor_i(x * 4.0), floor_i(z * 4.0), 0x6C2);
                // (where the soil is poor they stand lower)
                let hoch = 0.97 + 0.03 * unit(h, 0) + 0.11 * landstrich::noise::grad(x / 26.0, z / 26.0, 0x6C3);
                let y = boden(l, x as f64, z as f64);
                let d = 1.0f64;
                let y2 = |dx: f64, dz: f64| boden(l, x as f64 + dx, z as f64 + dz);
                let nn = Vec3::new(y2(-d, 0.0) - y2(d, 0.0), 2.0 * d, y2(0.0, -d) - y2(0.0, d)).normalize_or_zero();
                // (each second one the other way round: no pattern)
                let um = if h & 1 == 0 { 1.0 } else { -1.0 };
                out.halme.push(Halm { ort: [x as f64, y, z as f64], rot: lage(um * r.0, um * r.1, [nn.x as f32, nn.y as f32, nn.z as f32]), scale: [ja / b.lang, hoch, jb / b.breit], frucht: f.frucht as u8, variante: (h >> 4) as u8 % VARIANTEN as u8, ton: ton as u8 });
            }
        }
    }
    out
}

impl Bestellung {
    pub fn neu(r: &mut Renderer) -> gpu::Result<Bestellung> {
        let bc7 = r.compressed_textures();
        let bild = Bild::neu(super::super::baeume::blatt::N, true, bc7, halme::stufen(), 2);
        let t = TextureRef { texture: bild.mit(|l| r.add_texture_levels(l))?, sampling: Sampling::LINEAR };
        let mut out = Bestellung { netze: Vec::new(), stoffe: Vec::new(), nummer: [u8::MAX; FRUECHTE], strom: Strom::default(), kacheln: BTreeMap::new(), platt: BTreeSet::new(), beiseite: Vec::new(), dreiecke: 0 };
        for (n, f) in FRUECHTE_NAH.into_iter().enumerate() {
            let Some(b) = halme::bau(f) else { continue };
            out.nummer[f as usize] = n as u8;
            let mut v = [MeshId(0); VARIANTEN];
            for (k, v) in v.iter_mut().enumerate() {
                let mut ids = Vec::new();
                for grob in 0..3 {
                    let m = halme::stueck(f, k as u32 + 1, grob);
                    out.dreiecke += m.3.len() / 3;
                    ids.push(netz_hin(r, &m)?);
                }
                // (steps by distance: a piece is as large as it is)
                let radius = 0.5 * landstrich::math::sqrt(b.lang * b.lang + b.breit * b.breit + b.hoch * b.hoch);
                let ab = |weit: f32| radius * 1.732 / weit;
                let nah = if b.hoch > 1.5 { 17.0 } else { 12.0 };
                r.set_lods(ids[0], &[Lod { mesh: Some(ids[1]), below: ab(nah) }, Lod { mesh: Some(ids[2]), below: ab(44.0) }, Lod { mesh: None, below: ab(if b.hoch > 5.0 { 400.0 } else { 138.0 }) }])?;
                // (a field's own shadow: only right before the eye)
                r.set_mesh_views(ids[0], MeshViews { camera: true, cascades: [true, false, false, false] })?;
                *v = ids[0];
            }
            out.netze.push(v);
            let mut s = [MaterialId(0); TOENE.len()];
            for (s, ton) in s.iter_mut().zip(TOENE) {
                let mut m = Material::textured(t);
                m.base_color = [b.ton[0] * ton[0], b.ton[1] * ton[1], b.ton[2] * ton[2], 1.0];
                (m.roughness, m.alpha_cutoff) = (0.95, Some(0.5));
                let mut d = MaterialDesc::new(m);
                // (a low crop is a surface: as bright from above as its field from afar; into a tall one the light falls)
                (d.double_sided, d.leaves) = (true, Some(Leaves::new(if b.hoch > 1.5 { 0.42 } else { 0.16 }, 0.0)));
                *s = r.add_material_desc(&d)?;
            }
            out.stoffe.push(s);
        }
        Ok(out)
    }

    fn lage(&self, h: &Halm) -> Transform {
        let mut scale = h.scale;
        if self.platt.contains(&stelle(h.ort[0], h.ort[2])) {
            scale[1] *= PLATT;
        }
        Transform { pos: h.ort, rot: h.rot, scale }
    }

    pub fn setzen(&mut self, s: &mut Scene, w: &Arc<Welt>, auge: Vec3, hoch: f64, sofort: bool) -> gpu::Result<()> {
        let weg = |(i, k): Nr| {
            let (x, z) = (X0 + i as f64 * SEITE, Z0 + k as f64 * SEITE);
            let (a, b) = ((x - auge.x).max(auge.x - x - SEITE).max(0.0), (z - auge.z).max(auge.z - z - SEITE).max(0.0));
            sqrt(a * a + b * b + hoch * hoch)
        };
        let mut frei = if sofort { usize::MAX } else { JE_BILD };
        // ---- what is too far
        let fort: Vec<Nr> = self.kacheln.keys().copied().filter(|&n| weg(n) > FORT || hoch > HOCH + 12.0).collect();
        for n in fort {
            if let Some(k) = self.kacheln.remove(&n) {
                for id in &k.ids {
                    s.remove(*id)?;
                }
                frei = frei.saturating_sub(k.ids.len());
            }
            if frei == 0 {
                break;
            }
        }
        if hoch > HOCH {
            self.strom.warten.clear();
            return Ok(());
        }
        // ---- what comes
        let n = (WEIT / SEITE) as i32 + 2;
        let (a, b) = (((auge.x - X0) / SEITE) as i32, ((auge.z - Z0) / SEITE) as i32);
        let (nx, nz) = (((X1 - X0) / SEITE) as i32, ((Z1 - Z0) / SEITE) as i32);
        let mut soll: Vec<(Nr, f64)> = ((b - n).max(0)..=(b + n).min(nz - 1)).flat_map(|k| ((a - n).max(0)..=(a + n).min(nx - 1)).map(move |i| (i, k))).filter(|q| !self.kacheln.contains_key(q)).map(|q| (q, weg(q))).filter(|q| q.1 < WEIT).collect();
        soll.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        let nummern: Vec<Nr> = soll.iter().map(|q| q.0).collect();
        {
            let w = w.clone();
            self.strom.weiter(&nummern, 24, sofort, move |n| rechnen(&w, n));
        }
        // (the nearest first)
        self.strom.warten.sort_by(|a, b| weg(b.0).total_cmp(&weg(a.0)));
        while frei > 0 {
            let Some((n, mut k)) = self.strom.warten.pop() else { break };
            for h in &k.halme {
                let f = self.nummer[h.frucht as usize] as usize;
                k.ids.push(s.add(Instance { mesh: self.netze[f][h.variante as usize], material: self.stoffe[f][h.ton as usize], transform: self.lage(h) })?);
            }
            frei = frei.saturating_sub(k.ids.len().max(1));
            self.kacheln.insert(n, k);
        }
        // ---- one's own eye pushes the stalks aside
        let mut neu: Vec<(Nr, u16)> = Vec::new();
        for i in a - 1..=a + 1 {
            for k in b - 1..=b + 1 {
                let Some(q) = self.kacheln.get(&(i, k)) else { continue };
                for (n, h) in q.halme.iter().enumerate() {
                    let (dx, dz) = (h.ort[0] - auge.x, h.ort[2] - auge.z);
                    let hh = halme::bau(FRUECHTE_NAH[self.nummer[h.frucht as usize] as usize]).map_or(0.0, |b| b.hoch as f64);
                    if dx * dx + dz * dz < 2.3 && auge.y < h.ort[1] + 1.15 * hh && hh < 5.0 {
                        neu.push(((i, k), n as u16));
                    }
                }
            }
        }
        if neu != self.beiseite {
            for (alt, weg) in [(core::mem::replace(&mut self.beiseite, neu.clone()), false), (neu, true)] {
                for (nr, n) in alt {
                    let Some(q) = self.kacheln.get(&nr) else { continue };
                    if let (Some(h), Some(id)) = (q.halme.get(n as usize), q.ids.get(n as usize)) {
                        let mut t = self.lage(h);
                        if weg {
                            t.scale[1] *= 0.05;
                        }
                        s.set_transform(*id, &t)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// a vehicle has rolled over a place: what stands within r of it lies flat
    pub fn walzen(&mut self, s: &mut Scene, x: f64, z: f64, r: f64) -> gpu::Result<()> {
        let n = |v: f64, o: f64| ((v - o) / SEITE) as i32;
        for k in n(z - r, Z0)..=n(z + r, Z0) {
            for i in n(x - r, X0)..=n(x + r, X0) {
                let Some(q) = self.kacheln.get(&(i, k)) else { continue };
                let mut neu: Vec<usize> = Vec::new();
                for (n, h) in q.halme.iter().enumerate() {
                    let (dx, dz) = (h.ort[0] - x, h.ort[2] - z);
                    if dx * dx + dz * dz < r * r && self.platt.insert(stelle(h.ort[0], h.ort[2])) {
                        neu.push(n);
                    }
                }
                for n in neu {
                    if let (Some(h), Some(id)) = (q.halme.get(n), q.ids.get(n)) {
                        s.set_transform(*id, &self.lage(h))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// (a new game) everything stands again
    pub fn aufrichten(&mut self, s: &mut Scene) -> gpu::Result<()> {
        if self.platt.is_empty() {
            return Ok(());
        }
        self.platt.clear();
        for q in self.kacheln.values() {
            for (h, id) in q.halme.iter().zip(&q.ids) {
                s.set_transform(*id, &self.lage(h))?;
            }
        }
        Ok(())
    }

    pub fn wartet(&self) -> usize {
        self.strom.wartet()
    }

    pub fn stand(&self) -> String {
        format!("Feldfrüchte: {} Stücke in {} Kacheln", self.kacheln.values().map(|k| k.ids.len()).sum::<usize>(), self.kacheln.len())
    }
}

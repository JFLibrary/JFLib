// bild_land/baeume/horste -- a piece of a wood as one picture: some thirty trees with what grows under them, seen from all sides.  Where single trees are
// a few pixels wide these stand in their place out to the horizon's haze: a wood keeps its crowns, its gaps, its dark edge
//
//   Kronen    what a stand's crowns are (../wald/dach.rs says which), TOENE its tones
//   backen    the picture of one, from the trees' own models
//   Horste    them on the GPU; `setzen` puts one into the scene

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use render3d::impostor::{bake_fine, ImpostorBake, ImpostorPart};
use render3d::{Instance, InstanceId, Leaves, Lod, MaterialId, MeshId, MeshViews, Renderer, Scene, TextureData, Transform};

use super::wuchs::{self, Baumnetz};
use super::{blatt, stellvertreter, Bild, FERN_BIS, FY, S, STUFE};
use crate::bild_land::haeuser::form::wuerfel;
use crate::bild_weite::Netz;

/// what the roof of a wood is made of
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kronen {
    Fichten,
    Kiefern,
    Buchen,
    Eichen,
    Misch,
    Jung,
}
pub const KRONEN: [Kronen; 6] = [Kronen::Fichten, Kronen::Kiefern, Kronen::Buchen, Kronen::Eichen, Kronen::Misch, Kronen::Jung];
/// tones of each (linear, times the picture)
pub const TOENE: [[f32; 3]; 5] = [[1.0, 1.0, 1.0], [0.84, 0.89, 0.92], [1.15, 1.10, 0.90], [1.30, 1.24, 0.96], [0.62, 0.45, 0.60]];
/// the last one: half of its trees have no leaves any more
pub const ZERSCHOSSEN: usize = 4;
/// different ones of each
pub const VARIANTEN: usize = 3;
pub const ZAHL: usize = KRONEN.len() * VARIANTEN;
/// they are gone so far away (m, as large as they are made)
pub const BIS: f32 = 5400.0;
/// trees along a side of one
pub const N: i32 = 6;
const BILDER: [u32; 2] = [8, 64];

/// a tree's model as `backen` needs it: its mesh, its leaves' sheet, how light the picture has them, its wood's colour, its height
pub struct Baumteil<'a> {
    pub netz: &'a Baumnetz,
    pub blatt: &'a [u8],
    pub blatt_n: usize,
    pub hell: f32,
    pub holz: [f32; 3],
    pub hoch: f32,
}

pub struct Gebacken {
    bild: (ImpostorBake, f32, Bild, Bild),
}

/// how high its trees are, metres from one to the next
pub fn mass(k: Kronen) -> (f32, f32) {
    match k {
        Kronen::Fichten => (26.0, 4.5),
        Kronen::Kiefern => (20.0, 4.8),
        Kronen::Buchen => (27.0, 6.0),
        Kronen::Eichen => (24.0, 6.3),
        Kronen::Misch => (26.0, 5.3),
        Kronen::Jung => (4.4, 2.1),
    }
}

/// so far away one as large as it is made has come in whole (m): where the single trees of its stand go (../wald/dach.rs `abloesung`).  Young pines and
/// birches are small ones of a large model: they go much sooner than a young spruce
pub fn ab(k: Kronen) -> f32 {
    if k == Kronen::Jung { 360.0 } else { FERN_BIS[0] }
}

/// a side of the ground one stands for (m)
pub fn seite(k: Kronen) -> f32 {
    N as f32 * mass(k).1
}

pub fn backen<'a>(nr: usize, baum: &dyn Fn(usize, usize) -> Option<Baumteil<'a>>, bc7: bool) -> Option<Gebacken> {
    let k = KRONEN[nr / VARIANTEN];
    let (hoch, je) = mass(k);
    use landstrich::typen::Baumart as B;
    let arten: &[(S, f32, B)] = match k {
        Kronen::Fichten => &[(S::FichteWald, 0.94, B::Fichte), (S::BucheWald, 0.06, B::Buche)],
        Kronen::Kiefern => &[(S::KieferWald, 0.90, B::Kiefer), (S::BirkeWald, 0.10, B::Birke)],
        Kronen::Buchen => &[(S::BucheWald, 0.94, B::Buche), (S::EicheWald, 0.06, B::Eiche)],
        Kronen::Eichen => &[(S::EicheWald, 0.52, B::Eiche), (S::AhornWald, 0.18, B::Ahorn), (S::LindeWald, 0.15, B::Linde), (S::EscheWald, 0.15, B::Esche)],
        Kronen::Misch => &[(S::FichteWald, 0.46, B::Fichte), (S::BucheWald, 0.32, B::Buche), (S::EicheWald, 0.22, B::Eiche)],
        Kronen::Jung => &[(S::FichteJung, 0.55, B::Fichte), (S::LaubJung, 0.45, B::Buche)],
    };
    struct Stueck<'a> {
        t: Baumteil<'a>,
        laub: Netz,
        holz: Netz,
        /// by how deep they hang
        tief: Vec<Vec<u32>>,
        farbe: [f32; 3],
    }
    let mut v: Vec<Stueck> = Vec::new();
    let w = |i: u32, q: u32| wuerfel(nr as u32 * 4001 + i, 860 + q);
    let mut hin = |t: Baumteil<'a>, x: f32, z: f32, gross: f32, dreh: f32, farbe: [f32; 3]| {
        let (s, c) = (sin(dreh), cos(dreh));
        let um = |n: &Netz| -> Netz { Netz::from((n.0.iter().map(|p| [x + gross * (p[0] * c - p[2] * s), gross * p[1], z + gross * (p[0] * s + p[2] * c)]).collect(), n.1.iter().map(|p| [p[0] * c - p[2] * s, p[1], p[0] * s + p[2] * c]).collect(), n.2.clone(), n.3.clone())) };
        let laub = um(&wuchs::anteil(&t.netz.laub, Leaves::CARD_LEAST, &Leaves::card_size));
        let mut tief: Vec<Vec<u32>> = alloc::vec![Vec::new(); 8];
        for e in laub.3.chunks_exact(3) {
            tief[(laub.2[e[0] as usize][0] as usize).min(7)].extend(e);
        }
        let holz = um(&t.netz.holz[2]);
        v.push(Stueck { t, laub, holz, tief, farbe });
    };
    for b in 0..N {
        for a in 0..N {
            let i = (b * N + a) as u32;
            // (now and then one is missing)
            if w(i, 0) < 0.07 {
                continue;
            }
            let mut q = w(i, 1);
            let art = arten.iter().find(|a| { q -= a.1; q < 0.0 }).unwrap_or(&arten[0]);
            let Some(t) = baum(art.0 as usize, (w(i, 2) * 64.0) as usize) else { continue };
            let (x, z) = ((a as f32 + 0.5 + 0.75 * (w(i, 3) - 0.5) - 0.5 * N as f32) * je, (b as f32 + 0.5 + 0.75 * (w(i, 4) - 0.5) - 0.5 * N as f32) * je);
            let gross = hoch / t.hoch * (0.80 + 0.30 * w(i, 5));
            let hell = 0.84 + 0.32 * w(i, 6);
            let warm = 0.94 + 0.12 * w(i, 7);
            let f = super::ton(art.2);
            hin(t, x, z, gross, 6.2832 * w(i, 8), [f[0] * hell * warm, f[1] * hell, f[2] * hell * (2.0 - warm)]);
        }
    }
    // ---- what grows under them: seen from the side a wood is closed and dark down there
    if k != Kronen::Jung {
        for i in 0..14u32 {
            let i = 100 + i;
            let Some(t) = baum(if w(i, 0) < 0.6 { S::Strauch } else { S::LaubJung } as usize, i as usize) else { continue };
            let halb = 0.5 * N as f32 * je;
            hin(t, halb * (2.0 * w(i, 1) - 1.0), halb * (2.0 * w(i, 2) - 1.0), 0.9 + 1.1 * w(i, 3), 6.2832 * w(i, 4), [0.42, 0.44, 0.40]);
        }
    }
    let mut teile: Vec<ImpostorPart> = Vec::new();
    for s in &v {
        for (n, i) in s.tief.iter().enumerate().filter(|t| !t.1.is_empty()) {
            let h = (1.0 - STUFE * n as f32) * s.t.hell;
            teile.push(ImpostorPart { positions: &s.laub.0, normals: &s.laub.1, uvs: &s.laub.2, indices: i, base_color: [h * s.farbe[0], h * s.farbe[1], h * s.farbe[2], 1.0], texture: Some(TextureData { width: s.t.blatt_n as u32, height: s.t.blatt_n as u32, rgba: s.t.blatt, srgb: true, nearest: true }), alpha_cutoff: Some(0.5) });
        }
        if !s.holz.3.is_empty() {
            // (the trunks stand in the crowns' shade)
            let h = s.t.holz.map(|v| 0.55 * v);
            teile.push(ImpostorPart { positions: &s.holz.0, normals: &s.holz.1, uvs: &s.holz.2, indices: &s.holz.3, base_color: [h[0], h[1], h[2], 1.0], texture: None, alpha_cutoff: None });
        }
    }
    let [f, g] = BILDER;
    let mut b = bake_fine(&teile, f, g, 3)?;
    let breit = b.broad();
    let seite = b.atlas() as usize;
    let farbe = Bild::neu(seite, true, bc7, blatt::stufen(seite, f as usize, core::mem::take(&mut b.albedo)), 1);
    let normal = core::mem::take(&mut b.normal);
    let normal = Bild::neu(seite, false, bc7, render3d::mip_chain(&TextureData { width: seite as u32, height: seite as u32, rgba: &normal, srgb: false, nearest: false }), 1);
    Some(Gebacken { bild: (b, breit, farbe, normal) })
}

pub struct Horste {
    netze: Vec<MeshId>,
    stoffe: [MaterialId; TOENE.len()],
}

impl Horste {
    pub fn neu(r: &mut Renderer, v: Vec<Gebacken>, stoffe: [MaterialId; TOENE.len()], bytes: &mut u64) -> gpu::Result<Horste> {
        let mut netze = Vec::new();
        for (n, g) in v.into_iter().enumerate() {
            let (b, breit, f, q) = &g.bild;
            *bytes += f.bytes() + q.bytes();
            let bild = f.mit(|f| q.mit(|q| r.add_impostor_deep(b, *breit, f, q)))?;
            r.set_mesh_views(bild, MeshViews { camera: true, cascades: [false; 4] })?;
            // (they come in where the single trees go: over the same way)
            let m = stellvertreter(r, b.center, &[Lod { mesh: Some(bild), below: b.radius * FY / ab(KRONEN[n / VARIANTEN]) }, Lod { mesh: None, below: b.radius * FY / BIS }])?;
            netze.push(m);
        }
        Ok(Horste { netze, stoffe })
    }

    /// one of a kind: `gross` against its model, a number for which, a tone
    /// one of them in another tone
    pub fn faerben(&self, s: &mut Scene, id: InstanceId, ton: usize) -> gpu::Result<()> {
        s.set_material(id, self.stoffe[ton % TOENE.len()])
    }

    pub fn setzen(&self, s: &mut Scene, k: Kronen, ton: usize, wurf: u32, t: &Transform, ids: &mut Vec<InstanceId>) -> gpu::Result<()> {
        if let Some(mesh) = self.netze.get(k as usize * VARIANTEN + wurf as usize % VARIANTEN) {
            ids.push(s.add(Instance { mesh: *mesh, material: self.stoffe[ton % TOENE.len()], transform: *t })?);
        }
        Ok(())
    }
}

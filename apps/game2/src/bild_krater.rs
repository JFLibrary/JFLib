// bild_krater -- (Munster) what a blast on the ground leaves in the picture (game2_core munster.rs, Karte::einschlag): the clods in the air, the
// black places on the ground and on concrete; the crater itself is the ground's (bild_munster.rs), the flash and the sheaf of earth are
// render3d's effects (bild_panzer.rs)
//
//   Krater    the clods' kinds (a blocky lump of a metre in one of two earths) and their instances, which the clods of a kind take in turn;
//             the black places, each a mesh laid on the places of the grid under it with a picture of soot, made anew when the ground there
//             changes

use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::{self, Brand, Brocken, Erde, Gelaende, HALB, N, RASTER};
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Material, MaterialDesc, MaterialId, MeshData, MeshId, Renderer, Sampling, Scene, TextureData, TextureRef, Transform, Wrap};

use crate::fuhrpark::transform;

/// where an instance waits that is not wanted
const UNTEN: Transform = Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };
/// how far a black place lies over the ground, over concrete
const UEBER: f64 = 0.035;
const UEBER_BETON: f64 = 0.02;

/// a black place as it is drawn: whose (Brand::nr), its mesh and instance, the places of the grid under it [x0, z0, x1, z1], to be laid anew
struct Fleck {
    nr: u32,
    mesh: MeshId,
    inst: InstanceId,
    rahmen: [usize; 4],
    neu: bool,
}

pub struct Krater {
    /// per kind: its lump, its earth, the instances its clods take
    arten: Vec<(MeshId, MaterialId, Vec<InstanceId>)>,
    russ: MaterialId,
    flecken: Vec<Fleck>,
}

/// a clod: a cube of a metre, a little flatter than high, with a low pyramid on each face; its corners and tips pushed about; flat faces
fn klumpen(r: &mut Renderer, samen: u64) -> gpu::Result<MeshId> {
    let w = |c: i64, k: i64| munster::wurf(c, k, samen) - 0.5;
    let ecke: Vec<Vec3> = (0..8i64).map(|c| Vec3::new(((c & 1) as f64 - 0.5) * (0.85 + 0.5 * w(c, 0)), (((c >> 1) & 1) as f64 - 0.5) * (0.7 + 0.4 * w(c, 1)), (((c >> 2) & 1) as f64 - 0.5) * (0.85 + 0.5 * w(c, 2)))).collect();
    let (mut p, mut n, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    for (f, q) in [[0usize, 2, 6, 4], [1, 3, 7, 5], [0, 1, 5, 4], [2, 3, 7, 6], [0, 1, 3, 2], [4, 5, 7, 6]].into_iter().enumerate() {
        let m = q.iter().fold(Vec3::ZERO, |a, &i| a + ecke[i]) * 0.25;
        let spitze = m * (1.25 + 0.3 * w(8 + f as i64, 3));
        for j in 0..4 {
            let (a, b) = (ecke[q[j]], ecke[q[(j + 1) % 4]]);
            let mut t = [spitze, a, b];
            let mut d = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            // (each face out of the lump)
            if d.dot(spitze) < 0.0 {
                t.swap(1, 2);
                d = -d;
            }
            for v in t {
                ix.push(p.len() as u32);
                p.push([v.x as f32, v.y as f32, v.z as f32]);
                n.push([d.x as f32, d.y as f32, d.z as f32]);
            }
        }
    }
    let uv = vec![[0.5f32; 2]; p.len()];
    r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix })
}

/// the picture of soot: black in the middle, thinner outwards, its edge frayed, the ground showing through in flecks
fn russ_bild() -> Vec<u8> {
    const S: usize = 128;
    let mut out = Vec::with_capacity(S * S * 4);
    for y in 0..S {
        for x in 0..S {
            let (u, v) = (2.0 * (x as f64 + 0.5) / S as f64 - 1.0, 2.0 * (y as f64 + 0.5) / S as f64 - 1.0);
            let d = sqrt(u * u + v * v);
            let rand = 0.50 + 0.34 * munster::rausch(4.5 * u + 9.0, 4.5 * v + 9.0, 1.0, 91) + 0.10 * munster::rausch(16.0 * u, 16.0 * v, 1.0, 93);
            let fleck = 0.55 + 0.45 * munster::rausch(13.0 * u + 3.0, 13.0 * v + 3.0, 1.0, 92);
            // (rays out of the middle, as the blast threw what burnt)
            let strahl = 0.75 + 0.25 * munster::rausch(5.0 * atan2(v, u), 0.5, 1.0, 94);
            let a = (1.0 - munster::stufe(rand - 0.30, rand, d * (2.0 - strahl))) * fleck * (0.62 + 0.30 * (1.0 - d).max(0.0));
            out.extend([22, 19, 16, (255.0 * clamp(a, 0.0, 1.0)) as u8]);
        }
    }
    out
}

impl Krater {
    pub fn neu(r: &mut Renderer) -> gpu::Result<Krater> {
        let mut erde = |c: [f32; 3]| r.add_material(&Material { roughness: 1.0, ..Material::color(c[0], c[1], c[2]) });
        // (the heath's dark humus and the pale sand under it)
        let stoffe = [erde([0.085, 0.058, 0.038])?, erde([0.34, 0.26, 0.16])?];
        let mut arten = Vec::new();
        for k in 0..6 {
            arten.push((klumpen(r, 70 + k / 2)?, stoffe[(k % 2) as usize], Vec::new()));
        }
        let bild = russ_bild();
        let t = r.add_texture(&TextureData { width: 128, height: 128, rgba: &bild, srgb: true, nearest: false })?;
        let mut m = Material::textured(TextureRef { texture: t, sampling: Sampling { wrap_u: Wrap::Clamp, wrap_v: Wrap::Clamp, ..Sampling::LINEAR } });
        m.roughness = 1.0;
        let mut d = MaterialDesc::new(m);
        d.blend = true;
        Ok(Krater { arten, russ: r.add_material_desc(&d)?, flecken: Vec::new() })
    }

    /// the ground changed at these places of the grid: the black places on them are laid anew
    pub fn geaendert(&mut self, orte: &[(u16, u16)]) {
        for f in self.flecken.iter_mut().filter(|f| !f.neu) {
            let [x0, z0, x1, z1] = f.rahmen;
            f.neu = orte.iter().any(|&(i, k)| (x0..=x1).contains(&(i as usize)) && (z0..=z1).contains(&(k as usize)));
        }
    }

    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, g: &Gelaende, erde: &Erde, brocken: &[Brocken], braende: &[Brand]) -> gpu::Result<()> {
        // ---- the clods: each kind's instances in turn, turning as they fly
        let n = self.arten.len();
        for (k, (mesh, material, inst)) in self.arten.iter_mut().enumerate() {
            let alle: Vec<&Brocken> = brocken.iter().filter(|b| b.nr as usize % n == k).collect();
            while inst.len() < alle.len() {
                inst.push(s.add(Instance { mesh: *mesh, material: *material, transform: UNTEN })?);
            }
            for (j, &id) in inst.iter().enumerate() {
                let t = alle.get(j).map_or(UNTEN, |b| {
                    let w = |i: i64| munster::wurf(b.nr as i64, i, 5);
                    let achse = Vec3::new(w(0) - 0.5, w(1) - 0.5, w(2) - 0.5).normalize_or_zero();
                    let dreh = Quat::from_axis_angle(if achse == Vec3::ZERO { Vec3::X } else { achse }, (3.0 + 7.0 * w(3)) * b.seit + 6.3 * w(4));
                    // (as large as the earth it carries: a lump holds two thirds of the cube round it)
                    let gross = (1.15 * munster::kubikwurzel(b.menge)).max(0.1) as f32;
                    transform(&Iso::new(b.ort, dreh), [gross; 3])
                });
                s.set_transform(id, &t)?;
            }
        }
        // ---- the black places: gone with their crater's entry, laid when the ground under them lies, anew when it changed
        let mut k = 0;
        while k < self.flecken.len() {
            let f = &self.flecken[k];
            if f.neu || !braende.iter().any(|b| b.nr == f.nr && b.liegt) {
                let f = self.flecken.swap_remove(k);
                s.remove(f.inst)?;
                r.remove_mesh(f.mesh)?;
                continue;
            }
            k += 1;
        }
        for b in braende.iter().filter(|b| b.liegt) {
            if self.flecken.iter().any(|f| f.nr == b.nr) {
                continue;
            }
            let Some((mesh, rahmen)) = russ_netz(r, g, erde, b)? else { continue };
            let inst = s.add(Instance { mesh, material: self.russ, transform: transform(&Iso::at(b.ort), [1.0; 3]) })?;
            self.flecken.push(Fleck { nr: b.nr, mesh, inst, rahmen, neu: false });
        }
        Ok(())
    }
}

/// (a region) the same outside the training area in the west: over the land's own height, a metre from point to point as the terrain there
fn russ_im_land(r: &mut Renderer, g: &Gelaende, l: game2_core::flugplatz::Land, b: &Brand) -> gpu::Result<Option<(MeshId, [usize; 4])>> {
    let ost = game2_core::flugplatz::platz(b.ort.x);
    let auf_karte = (b.ort.x - ost).abs().max(b.ort.z.abs()) < HALB - 8.0;
    let ganz = |v: f64| physics::math::clamp(v, -2.0e5, 2.0e5) as i64;
    let (x0, x1, z0, z1) = (ganz(b.ort.x - b.r) - 1, ganz(b.ort.x + b.r) + 1, ganz(b.ort.z - b.r) - 1, ganz(b.ort.z + b.r) + 1);
    let (sn, cs) = sincos(b.nr as f64 * 2.399_963);
    let (mut p, mut n, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // (over a road's surface, which is drawn over its bed)
    let hoch = |x: f64, z: f64| {
        if auf_karte {
            return if g.beton_da(x, z) { g.hoehe(x, z) + UEBER_BETON } else { g.bild((x - ost) as i64, z as i64).0 as f64 + UEBER };
        }
        game2_core::land_boden::fest(l, x, z) + UEBER + if l.0.fahrbahn(x as f32, z as f32).is_some() { 0.035 } else { 0.0 }
    };
    for k in z0..=z1 {
        for j in x0..=x1 {
            let (x, z) = (j as f64, k as f64);
            let (u, v) = ((x - b.ort.x) / (2.0 * b.r), (z - b.ort.z) / (2.0 * b.r));
            p.push([(x - b.ort.x) as f32, (hoch(x, z) - b.ort.y) as f32, (z - b.ort.z) as f32]);
            let d = Vec3::new(hoch(x - 0.5, z) - hoch(x + 0.5, z), 1.0, hoch(x, z - 0.5) - hoch(x, z + 0.5)).normalize_or_zero();
            n.push(if auf_karte { [0.0, 1.0, 0.0] } else { [d.x as f32, d.y as f32, d.z as f32] });
            uv.push([(0.5 + u * cs - v * sn) as f32, (0.5 + u * sn + v * cs) as f32]);
        }
    }
    let w = (x1 - x0 + 1) as u32;
    for k in 0..(z1 - z0) as u32 {
        for j in 0..(x1 - x0) as u32 {
            let (a, bb, c, d) = (k * w + j, k * w + j + 1, (k + 1) * w + j, (k + 1) * w + j + 1);
            ix.extend([a, d, bb, a, c, d]);
        }
    }
    Ok(Some((r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix })?, [usize::MAX, 0, 0, 0])))
}

/// a black place as a mesh about its middle: the places of the grid under it as they lie now (on concrete over the slab), split as the
/// terrain splits its cells; the picture of soot turned by the place's number
fn russ_netz(r: &mut Renderer, g: &Gelaende, erde: &Erde, b: &Brand) -> gpu::Result<Option<(MeshId, [usize; 4])>> {
    if let Some(l) = g.land.filter(|_| b.ort.x.abs().max(b.ort.z.abs()) > HALB) {
        return russ_im_land(r, g, l, b);
    }
    let o = (N - 1) as f64;
    let i = |v: f64| ((v + HALB) / RASTER).clamp(0.0, o) as usize;
    let (x0, x1, z0, z1) = (i(b.ort.x - b.r), (i(b.ort.x + b.r) + 1).min(N - 1), i(b.ort.z - b.r), (i(b.ort.z + b.r) + 1).min(N - 1));
    let m = (N as i64 - 1) / 2;
    let (sn, cs) = sincos(b.nr as f64 * 2.399_963);
    let (mut p, mut uv) = (Vec::new(), Vec::new());
    for k in z0..=z1 {
        for j in x0..=x1 {
            let (x, z) = (j as f64 * RASTER - HALB, k as f64 * RASTER - HALB);
            let y = if g.beton_da(x, z) { g.hoehe(x, z) + UEBER_BETON } else { (g.bild(j as i64 - m, k as i64 - m).0 + erde.an(j, k)) as f64 + UEBER };
            let (u, v) = ((x - b.ort.x) / (2.0 * b.r), (z - b.ort.z) / (2.0 * b.r));
            p.push([(x - b.ort.x) as f32, (y - b.ort.y) as f32, (z - b.ort.z) as f32]);
            uv.push([(0.5 + u * cs - v * sn) as f32, (0.5 + u * sn + v * cs) as f32]);
        }
    }
    let w = (x1 - x0 + 1) as u32;
    let mut ix = Vec::new();
    for k in 0..(z1 - z0) as u32 {
        for j in 0..(x1 - x0) as u32 {
            let (a, bb, c, d) = (k * w + j, k * w + j + 1, (k + 1) * w + j, (k + 1) * w + j + 1);
            ix.extend([a, d, bb, a, c, d]);
        }
    }
    if ix.is_empty() {
        return Ok(None);
    }
    let mut n = vec![Vec3::ZERO; p.len()];
    for t in ix.chunks_exact(3) {
        let [a, bb, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(p[i as usize]));
        let f = (bb - a).cross(c - a);
        for &i in t {
            n[i as usize] += f;
        }
    }
    let n: Vec<[f32; 3]> = n.into_iter().map(|v| { let v = v.normalize_or_zero(); [v.x as f32, v.y as f32, v.z as f32] }).collect();
    Ok(Some((r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &uv, indices: &ix })?, [x0, z0, x1, z1])))
}

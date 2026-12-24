// compactscene -- (GAME2 L3, B8) a scene of meshes whose vertices take 16 or 32 bytes (render3d::CompactVertices), in every kind of list:
// the gallery's image "compact" (every path draws it alike, the browser's too: web.rs, tests/engine_web.mjs) and what compacttest.rs compares

use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Antialias, Camera, CompactGrid, CompactVertices, Instance, InstanceId, Lod, Material, MaterialDesc, MeshData, MeshId, Renderer, Sampling, Scene, Shadows, Sun, TextureData,
               TextureRef, Transform};

use crate::common::*;
use crate::cpu;

/// its gallery image (common.rs, tests.rs, web.rs: every path draws it alike)
pub const COMPACT: [&str; 1] = ["compact"];

/// how a scene's meshes lie in the pool
#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    /// 32 bytes, the values those the compact form has
    Twin,
    Compact,
    /// every second mesh compact, the others twins
    Mixed,
    /// (the measure of the comparison) as Twin, each normal off by its last place: a root on the GPU ends a place beside one on the CPU
    Nudged,
}

/// a mesh with values off every grid: stretched, moved, its uv over several repeats
pub fn uneven(g: Geo, k: [f32; 3], uv: f32) -> Geo {
    Geo { pos: g.pos.iter().map(|p| [p[0] * k[0] + 0.012_345_6, p[1] * k[1] - 0.023_456_7, p[2] * k[2] + 0.034_567_8]).collect(),
          uv: g.uv.iter().map(|t| [t[0] * uv + 0.123_45, t[1] * uv * 0.91 - 0.054_32]).collect(), ..g }
}

/// a mesh with the values its compact form has
fn twin(g: &Geo, v: &CompactVertices) -> Geo {
    let mut o = Geo { pos: Vec::new(), nrm: Vec::new(), uv: Vec::new(), idx: g.idx.clone() };
    for i in 0..v.len() {
        let (p, n, t) = v.vertex(i);
        o.pos.push(p);
        o.nrm.push(n);
        o.uv.push(t);
    }
    o
}

pub fn pack(g: &Geo, grid: CompactGrid) -> Result<CompactVertices> {
    CompactVertices::new(&g.pos, &g.nrm, &g.uv, grid).ok_or(GpuError::Invalid("a mesh that does not fit"))
}

/// mesh number k of a scene, with these levels (their indices, the share below which each is drawn)
fn put(r: &mut Renderer, g: &Geo, k: usize, form: Form, levels: &[(Vec<u32>, f32)]) -> Result<MeshId> {
    let grid = CompactGrid::of(&g.pos).ok_or(GpuError::Invalid("a mesh beyond the grids"))?;
    let v = pack(g, grid)?;
    let mut own = twin(g, &v);
    if form == Form::Nudged {
        own.nrm.iter_mut().flatten().filter(|n| **n != 0.0).for_each(|n| *n = f32::from_bits(n.to_bits() ^ 1));
    }
    let m = if form == Form::Compact || form == Form::Mixed && k % 2 == 0 { r.add_compact_mesh(&v, &g.idx)? } else { r.add_mesh(&own.data())? };
    let mut lods = Vec::new();
    for (ix, below) in levels {
        lods.push(Lod { mesh: Some(r.add_mesh_level(m, &MeshData { indices: ix, ..own.data() })?), below: *below });
    }
    r.set_lods(m, &lods)?;
    Ok(m)
}

/// the scene; `linear`: with the passes in linear light and the anti-aliasing over time
pub fn scene_of(r: &mut Renderer, form: Form, linear: bool) -> Result<(Scene, Vec<InstanceId>)> {
    let part = |g: &Geo, k: usize| -> Vec<u32> { g.idx.chunks_exact(3).enumerate().filter(|(i, _)| i % k == 0).flat_map(|(_, x)| [x[0], x[1], x[2]]).collect() };
    let fine = uneven(ball(40, 56), [1.237; 3], 3.3);
    let (one, two) = (part(&fine, 2), part(&fine, 4));
    let geos = [uneven(cube(), [0.913, 0.777, 1.019], 1.7), fine, uneven(prism(7, 0.6), [1.111; 3], 1.0), uneven(plate(), [1.371, 1.193, 1.0], 2.3),
                beyond_16_bits(uneven(prism(20, 0.5), [1.013; 3], 1.0)), uneven(cube(), [11.317, 0.071, 0.213], 6.9), uneven(ball(10, 14), [0.417, 1.613, 0.523], 0.7)];
    let mut meshes = Vec::new();
    for (k, g) in geos.iter().enumerate() {
        let levels = if k == 1 { vec![(one.clone(), 0.12), (two.clone(), 0.06)] } else { Vec::new() };
        meshes.push(put(r, g, k, form, &levels)?);
    }
    let mut tex = Vec::new();
    for (n, px, srgb) in [(256, noise_rgba(256, 256, 31), true), (128, bump_map(128, 71), false), (128, holes_rgba(), true)] {
        let id = r.add_texture(&TextureData { width: n, height: n, rgba: &px, srgb, nearest: false })?;
        tex.push(Some(TextureRef { texture: id, sampling: Sampling::LINEAR }));
    }
    let mut mats = Vec::new();
    for (i, c) in gallery_colors(12).iter().enumerate() {
        let mut m = Material { roughness: 0.35 + 0.05 * i as f32, metallic: if i % 5 == 1 { 0.8 } else { 0.0 }, ..Material::color(c[0], c[1], c[2]) };
        if i % 3 == 0 {
            m.base_color_texture = tex[0];
        }
        if i % 4 == 2 {
            m.normal_texture = tex[1];
        }
        let mut d = MaterialDesc::new(m);
        match i {
            4 | 9 => {
                d.material.base_color_texture = tex[2];
                d.material.alpha_cutoff = Some(0.5);
                d.double_sided = i == 9;
            }
            5 | 11 => {
                d.material.base_color[3] = 0.45;
                d.blend = true;
                d.double_sided = i == 11;
            }
            7 => d.double_sided = true,
            _ => {}
        }
        mats.push(r.add_material_desc(&d)?);
    }
    let mut s = Scene::new(r)?;
    s.set_camera(&Camera::look_at([5.0, 5.0, 26.0], [0.0, 0.0, -8.0], [0.0, 1.0, 0.0], 1.0, GALLERY_W as f64 / GALLERY_H as f64, 0.1, f64::INFINITY));
    s.set_sun(&Sun::DEFAULT);
    s.set_shadows(Some(&Shadows { cascades: 2, size: 1024, distance: 80.0, ..Shadows::DEFAULT }))?;
    let mut rng = Rng(9091);
    let mut ids = Vec::new();
    for i in 0..420usize {
        let q = |r: &mut Rng, a: f64, b: f64| (r.range(a, b) * 1024.0) as i64 as f64 / 1024.0;
        let axis = cpu::norm([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0) + 0.01]);
        let k = rng.range(0.6, 1.5) as f32;
        let mut scale = [k, k * rng.range(0.7, 1.3) as f32, k];
        if rng.below(4) == 0 {
            scale[rng.below(3) as usize] *= -1.0;
        }
        let pos = [q(&mut rng, -22.0, 22.0), q(&mut rng, -9.0, 12.0), q(&mut rng, -60.0, 14.0)];
        let transform = Transform { pos, rot: quat(axis, rng.range(0.0, 6.0)), scale };
        ids.push(s.add(Instance { mesh: meshes[i % meshes.len()], material: mats[rng.below(12) as usize], transform })?);
    }
    // the ground: a plate 60 a side
    let ground = put(r, &Geo { pos: plate().pos.iter().map(|p| [p[0] * 31.4159, p[1] * 27.1828, 0.0]).collect(), ..plate() }, 1, form, &[])?;
    s.add(Instance { mesh: ground, material: mats[3], transform: Transform { pos: [0.0, -9.5, -20.0], rot: quat([1.0, 0.0, 0.0], -core::f64::consts::FRAC_PI_2), scale: [1.0; 3] } })?;
    if linear {
        r.set_size(GALLERY_W, GALLERY_H)?;
        s.set_antialias(Antialias::Temporal);
    }
    Ok((s, ids))
}

/// the gallery image: every second mesh compact
pub fn compact_gallery(r: &mut Renderer) -> Result<Scene> {
    Ok(scene_of(r, Form::Mixed, false)?.0)
}

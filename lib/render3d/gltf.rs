// gltf -- a jflib-gltf Document into a Renderer (G5b; docs/GLTF.md): each primitive as a mesh, each image as a
// texture (once per image, colour space and filter: base colour and emissive sRGB, the others linear), each
// material as a row, and the instances of a scene with their world matrices taken apart (gltf::decompose)
// for Scene::add.  (G7f) BLEND and doubleSided go through MaterialDesc.  What the engine cannot show yet is counted in
// notes: uv sets other than 0, world matrices with shear (drawn without it).
//
//   let doc = ::gltf::load(&bytes, &mut |uri| read(dir, uri), &::gltf::Limits::DEFAULT)?;
//   let imported = render3d::gltf::upload(&mut renderer, &doc, None)?;
//   for i in &imported.instances { scene.add(*i)?; }
//
// (GAME2 wave 2a) upload_skins: the primitives with joints and weights as skinned meshes (Renderer::add_skinned_mesh), the
// scene's nodes with a skin as figures (SkinnedNode); a figure's posed meshes and joints are the caller's (lib/game_render3d's
// SkinnedFigure: from an anim pose).  upload draws such a node as any other, in its bind pose, at its world matrix.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ::gltf as g;
use gpu::*;

use crate::{Instance, Light, LightKind, Material, MaterialDesc, MaterialId, MeshData, MeshId, Mip, Renderer, SKIN_JOINTS_MAX, Sampling, SkinData, Sun, TextureData, TextureId,
            TextureRef, Transform, Wrap};

/// what upload made of a Document
#[derive(Clone, Debug, Default)]
pub struct Imported {
    /// the renderer's mesh of each primitive: meshes[mesh][primitive]
    pub meshes: Vec<Vec<MeshId>>,
    /// the renderer's material of each of the document's, and glTF's default material for primitives without
    pub materials: Vec<MaterialId>,
    pub default_material: Option<MaterialId>,
    /// textures uploaded
    pub textures: u32,
    /// the scene's instances, for Scene::add
    pub instances: Vec<Instance>,
    /// instances whose world matrix has shear, which a Transform cannot hold (the largest |cos| between
    /// two axes above 1e-4); drawn without it
    pub sheared: u32,
    /// (G5c) the scene's point and spot lights (KHR_lights_punctual), for Scene::set_lights
    pub lights: Vec<Light>,
    /// (G5c) its directional lights as suns (ambient 0); a Scene has one sun
    pub suns: Vec<Sun>,
    /// what the engine leaves out (once each)
    pub notes: Vec<String>,
}

fn sampling(s: &g::Sampler) -> Sampling {
    let wrap = |w: g::Wrap| match w {
        g::Wrap::Repeat => Wrap::Repeat,
        g::Wrap::ClampToEdge => Wrap::Clamp,
        g::Wrap::MirroredRepeat => Wrap::Mirror,
    };
    Sampling {
        mag_nearest: s.mag == g::Filter::Nearest,
        min_nearest: s.min == g::Filter::Nearest,
        mip: match s.mip {
            None => Mip::None,
            Some(g::Filter::Nearest) => Mip::Nearest,
            Some(g::Filter::Linear) => Mip::Linear,
        },
        wrap_u: wrap(s.wrap_s),
        wrap_v: wrap(s.wrap_t),
    }
}

/// the document's meshes, textures, materials, and the instances of `scene` (None: the document's)
pub fn upload(r: &mut Renderer, doc: &g::Document, scene: Option<usize>) -> Result<Imported> {
    upload_with(r, doc, scene, &mut |_, _| None)
}

/// (GAME2 foundation round, S35) as `upload`, with textures from elsewhere: `textures` is asked for each (image, sRGB) a material takes
/// and gives its levels ready for the GPU (a KTX2 file baked beside the model); None: the document's own image
pub fn upload_with(r: &mut Renderer, doc: &g::Document, scene: Option<usize>, textures: &mut dyn FnMut(usize, bool) -> Option<crate::ktx2::Ktx2>) -> Result<Imported> {
    let mut out = Imported::default();
    let note = |out: &mut Imported, s: String| {
        if !out.notes.contains(&s) {
            out.notes.push(s);
        }
    };
    for m in &doc.meshes {
        let mut ids = Vec::with_capacity(m.primitives.len());
        for p in &m.primitives {
            ids.push(r.add_mesh(&MeshData { positions: &p.positions, normals: &p.normals, uvs: &p.uvs, indices: &p.indices })?);
        }
        out.meshes.push(ids);
    }
    // textures by (image, sRGB, nearest): an image used both ways goes up twice
    let mut uploaded: BTreeMap<(usize, bool, bool), TextureId> = BTreeMap::new();
    let mut tex = |r: &mut Renderer, out: &mut Imported, t: &Option<g::TextureRef>, srgb: bool| -> Result<Option<TextureRef>> {
        let Some(t) = t else { return Ok(None) };
        let Some(texture) = doc.textures.get(t.texture) else { return Ok(None) };
        let Some(image) = texture.image.and_then(|i| doc.images.get(i).map(|im| (i, im))) else { return Ok(None) };
        if image.1.width == 0 {
            return Ok(None);
        }
        if t.tex_coord != 0 {
            note(out, String::from("textures on uv sets other than 0 are drawn with uv set 0"));
        }
        let nearest = texture.sampler.mag == g::Filter::Nearest;
        let id = match uploaded.get(&(image.0, srgb, nearest)) {
            Some(id) => *id,
            None => {
                let id = match textures(image.0, srgb).filter(|k| k.srgb == srgb) {
                    Some(k) => k.with_levels(|l| r.add_texture_levels(l))?,
                    None => r.add_texture(&TextureData { width: image.1.width, height: image.1.height, rgba: &image.1.rgba, srgb, nearest })?,
                };
                uploaded.insert((image.0, srgb, nearest), id);
                out.textures += 1;
                id
            }
        };
        Ok(Some(TextureRef { texture: id, sampling: sampling(&texture.sampler) }))
    };
    for m in &doc.materials {
        let mut mat = Material::color(1.0, 1.0, 1.0);
        mat.base_color = m.base_color_factor;
        mat.metallic = m.metallic_factor;
        mat.roughness = m.roughness_factor;
        mat.emissive = m.emissive_factor;
        mat.normal_scale = m.normal_scale;
        mat.occlusion_strength = m.occlusion_strength;
        mat.base_color_texture = tex(r, &mut out, &m.base_color_texture, true)?;
        mat.metallic_roughness_texture = tex(r, &mut out, &m.metallic_roughness_texture, false)?;
        mat.normal_texture = tex(r, &mut out, &m.normal_texture, false)?;
        mat.occlusion_texture = tex(r, &mut out, &m.occlusion_texture, false)?;
        mat.emissive_texture = tex(r, &mut out, &m.emissive_texture, true)?;
        // (G7f) BLEND: blended, sorted back to front per instance; doubleSided: both faces (MaterialDesc)
        let mut d = MaterialDesc::new(mat);
        match m.alpha_mode {
            g::AlphaMode::Opaque => {}
            g::AlphaMode::Mask => d.material.alpha_cutoff = Some(m.alpha_cutoff),
            g::AlphaMode::Blend => d.blend = true,
        }
        d.double_sided = m.double_sided;
        if d.material.normal_texture.is_some() {
            note(&mut out, String::from("normal maps take the triangle's tangent frame from derivatives, not MikkTSpace (docs/RENDER3D.md)"));
        }
        out.materials.push(r.add_material_desc(&d)?);
    }
    // (a Document's fields are public: one built by hand is checked here, not trusted)
    let insts = doc.instances(scene);
    for i in &insts {
        let Some(prim) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else {
            return Err(GpuError::Invalid("gltf::upload: an instance of a primitive the document lacks"));
        };
        let Some(&mesh) = out.meshes.get(i.mesh).and_then(|m| m.get(i.primitive)) else {
            return Err(GpuError::Invalid("gltf::upload: an instance of a primitive the document lacks"));
        };
        if !i.world.iter().all(|v| v.is_finite()) {
            return Err(GpuError::Invalid("gltf::upload: a world matrix that is not finite"));
        }
        let material = match prim.material {
            Some(m) => *out.materials.get(m).ok_or(GpuError::Invalid("gltf::upload: a primitive's material the document lacks"))?,
            None => match out.default_material {
                Some(d) => d,
                None => {
                    let d = r.add_material(&Material { metallic: 1.0, ..Material::color(1.0, 1.0, 1.0) })?;
                    out.default_material = Some(d);
                    d
                }
            },
        };
        let trs = g::decompose(&i.world);
        if trs.shear > 1e-4 {
            out.sheared += 1;
        }
        let q = trs.rotation;
        let transform = Transform { pos: trs.translation, rot: [q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32],
                                    scale: [trs.scale[0] as f32, trs.scale[1] as f32, trs.scale[2] as f32] };
        out.instances.push(Instance { mesh, material, transform });
    }
    if out.sheared > 0 {
        let s = format!("{} instances with shear in their world matrix, drawn without it", out.sheared);
        note(&mut out, s);
    }
    // (G5c) KHR_lights_punctual: where the nodes put them, which way their -z points
    for lr in doc.lights_of(scene) {
        let Some(l) = doc.lights.get(lr.light) else { continue };
        let (pos, dir) = (lr.position(), lr.direction());
        if !pos.iter().chain(dir.iter()).all(|v| v.is_finite()) {
            return Err(GpuError::Invalid("gltf::upload: a light's world matrix is not finite"));
        }
        let kind = match l.kind {
            g::LightKind::Directional => {
                let c = l.color;
                out.suns.push(Sun { direction: [-dir[0], -dir[1], -dir[2]], color: [c[0] * l.intensity, c[1] * l.intensity, c[2] * l.intensity], ambient: [0.0; 3] });
                continue;
            }
            g::LightKind::Point => LightKind::Point,
            g::LightKind::Spot { inner, outer } => LightKind::Spot { inner, outer },
        };
        out.lights.push(Light { kind, pos, direction: dir, color: l.color, intensity: l.intensity, range: l.range });
    }
    if out.suns.len() > 1 {
        let s = format!("{} directional lights: a scene has one sun (Imported::suns)", out.suns.len());
        note(&mut out, s);
    }
    Ok(out)
}

/// (GAME2 wave 2a) a node of the scene with a skin and a mesh: a figure
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SkinnedNode {
    pub node: usize,
    /// the document's skin (its joints, inverse bind matrices; anim::Rig::from_skin makes its skeleton)
    pub skin: usize,
    /// per primitive of the node's mesh with joints and weights: its skinned mesh (the bind pose; Renderer::add_posed_mesh
    /// makes a figure's own) and its material
    pub parts: Vec<(MeshId, MaterialId)>,
}

/// (GAME2 wave 2a) what upload_skins made of a Document
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct ImportedSkins {
    /// the skinned mesh of each primitive with joints and weights: meshes[mesh][primitive] (None: none)
    pub meshes: Vec<Vec<Option<MeshId>>>,
    /// the scene's nodes with a skin, in the scene's order
    pub nodes: Vec<SkinnedNode>,
    /// what was left out (once each)
    pub notes: Vec<String>,
}

/// (GAME2 wave 2a) the primitives of a Document with joints and weights (Document::vertex_skins) as skinned meshes: per vertex
/// the four strongest joints (gltf::VertexSkin::strongest), as many joints as the largest skin of a node that draws the mesh
/// (or its largest joint + 1), the materials those of `imported` (upload of the same document; glTF's default material where
/// a primitive has none).  The nodes of `scene` (None: the file's) with a skin come back as figures.  Left out with a note: a
/// primitive whose skin has more than SKIN_JOINTS_MAX joints.  Errors as add_skinned_mesh's
pub fn upload_skins(r: &mut Renderer, doc: &g::Document, imported: &Imported, scene: Option<usize>) -> Result<ImportedSkins> {
    let mut out = ImportedSkins { meshes: doc.meshes.iter().map(|m| alloc::vec![None; m.primitives.len()]).collect(), ..ImportedSkins::default() };
    let note = |o: &mut ImportedSkins, s: String| {
        if !o.notes.contains(&s) {
            o.notes.push(s);
        }
    };
    // per mesh the joints of the largest skin that draws it
    let mut joints: BTreeMap<usize, usize> = BTreeMap::new();
    for rig in &doc.rigs {
        if let (Some(sk), Some(m)) = (rig.skin.and_then(|k| doc.skins.get(k)), doc.nodes.get(rig.node).and_then(|n| n.mesh)) {
            let e = joints.entry(m).or_insert(0);
            *e = (*e).max(sk.joints.len());
        }
    }
    let mut default_material = imported.default_material;
    for vs in &doc.vertex_skins {
        let Some(prim) = doc.meshes.get(vs.mesh).and_then(|m| m.primitives.get(vs.primitive)) else {
            return Err(GpuError::Invalid("gltf::upload_skins: joints and weights of a primitive the document lacks"));
        };
        let n = prim.positions.len();
        if vs.vertices() != n || vs.sets == 0 {
            return Err(GpuError::Invalid("gltf::upload_skins: joints and weights not one per vertex"));
        }
        let (mut js, mut ws) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let mut top = 0usize;
        for v in 0..n {
            let (j, w) = vs.strongest(v);
            top = top.max(j.iter().map(|&x| x as usize + 1).max().unwrap_or(1));
            js.push(j);
            ws.push(w);
        }
        let count = joints.get(&vs.mesh).copied().unwrap_or(0).max(top);
        if count > SKIN_JOINTS_MAX as usize {
            let s = format!("skinned primitives of skins with more than {SKIN_JOINTS_MAX} joints are left out");
            note(&mut out, s);
            continue;
        }
        let data = MeshData { positions: &prim.positions, normals: &prim.normals, uvs: &prim.uvs, indices: &prim.indices };
        let id = r.add_skinned_mesh(&data, &SkinData { joints: &js, weights: &ws, joint_count: count as u32 })?;
        out.meshes[vs.mesh][vs.primitive] = Some(id);
        if vs.sets > 1 {
            note(&mut out, String::from("more than four joints per vertex: the four strongest are drawn"));
        }
    }
    let mut seen: Vec<usize> = Vec::new();
    for i in doc.instances(scene) {
        let Some(skin) = doc.skin_of(i.node) else { continue };
        if seen.contains(&i.node) {
            continue;
        }
        seen.push(i.node);
        let mut parts = Vec::new();
        let Some(m) = doc.nodes.get(i.node).and_then(|n| n.mesh).and_then(|m| doc.meshes.get(m).map(|x| (m, x))) else { continue };
        for (k, prim) in m.1.primitives.iter().enumerate() {
            let Some(mesh) = out.meshes[m.0][k] else { continue };
            let material = match prim.material {
                Some(x) => *imported.materials.get(x).ok_or(GpuError::Invalid("gltf::upload_skins: a primitive's material the import lacks"))?,
                None => match default_material {
                    Some(d) => d,
                    None => {
                        let d = r.add_material(&Material { metallic: 1.0, ..Material::color(1.0, 1.0, 1.0) })?;
                        default_material = Some(d);
                        d
                    }
                },
            };
            parts.push((mesh, material));
        }
        if !parts.is_empty() {
            out.nodes.push(SkinnedNode { node: i.node, skin, parts });
        }
    }
    Ok(out)
}

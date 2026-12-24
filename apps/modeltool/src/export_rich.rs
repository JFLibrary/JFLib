// export_rich -- (GAME2 wave 2c) the model as a self-contained .glb when it has generated textures or skins (the
// other models keep export.rs and lib/gltf's writer, which takes neither): per material the three maps as PNG in the
// binary chunk (baseColorTexture, metallicRoughnessTexture, normalTexture, occlusionTexture from the "orm" map), a
// repeating sampler; per part one mesh with POSITION, NORMAL, TEXCOORD_0 and, when skinned, JOINTS_0 (unsigned short)
// and WEIGHTS_0 (float, normalised again in f32); per skeleton a joint hierarchy of nodes (each joint at its head
// relative to its parent, not turned at rest; the root with the skeleton's placement) carrying the model's pose as
// the nodes' rotations, and a skin with the inverse bind matrices (the inverse of the placement times the head).
// A viewer that skins (render3d after game 2's wave 2a) shows the posed figure; the vertices are the bind pose.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::host::Model;
use crate::json::{self, J};
use crate::texgen::{self, TexCache};

/// the binary chunk and its views
struct Bin {
    data: Vec<u8>,
    views: Vec<J>,
    accessors: Vec<J>,
}

impl Bin {
    fn align(&mut self) {
        while self.data.len() % 4 != 0 {
            self.data.push(0);
        }
    }

    /// a view of bytes; its index
    fn view(&mut self, bytes: &[u8], target: Option<i64>) -> usize {
        self.align();
        let at = self.data.len();
        self.data.extend_from_slice(bytes);
        let mut f = vec![("buffer", J::Int(0)), ("byteOffset", J::Int(at as i64)), ("byteLength", J::Int(bytes.len() as i64))];
        if let Some(t) = target {
            f.push(("target", J::Int(t)));
        }
        self.views.push(J::obj(f));
        self.views.len() - 1
    }

    /// an accessor of f32 values (`n` per element, `ty` "VEC3" ...); with min and max for positions
    fn floats(&mut self, v: &[f32], n: usize, ty: &str, minmax: bool, target: Option<i64>) -> usize {
        let mut b = Vec::with_capacity(v.len() * 4);
        for x in v {
            b.extend_from_slice(&x.to_le_bytes());
        }
        let view = self.view(&b, target);
        let mut f = vec![("bufferView", J::Int(view as i64)), ("componentType", J::Int(5126)), ("count", J::Int((v.len() / n) as i64)), ("type", J::str(ty))];
        if minmax && !v.is_empty() {
            let mut lo = vec![f64::INFINITY; n];
            let mut hi = vec![f64::NEG_INFINITY; n];
            for e in v.chunks_exact(n) {
                for k in 0..n {
                    lo[k] = lo[k].min(e[k] as f64);
                    hi[k] = hi[k].max(e[k] as f64);
                }
            }
            f.push(("min", J::nums(&lo)));
            f.push(("max", J::nums(&hi)));
        }
        self.accessors.push(J::obj(f));
        self.accessors.len() - 1
    }

    fn u32s(&mut self, v: &[u32]) -> usize {
        let mut b = Vec::with_capacity(v.len() * 4);
        for x in v {
            b.extend_from_slice(&x.to_le_bytes());
        }
        let view = self.view(&b, Some(34963));
        self.accessors.push(J::obj(vec![("bufferView", J::Int(view as i64)), ("componentType", J::Int(5125)), ("count", J::Int(v.len() as i64)), ("type", J::str("SCALAR"))]));
        self.accessors.len() - 1
    }

    fn u16x4(&mut self, v: &[[u16; 4]]) -> usize {
        let mut b = Vec::with_capacity(v.len() * 8);
        for e in v {
            for x in e {
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
        let view = self.view(&b, Some(34962));
        self.accessors.push(J::obj(vec![("bufferView", J::Int(view as i64)), ("componentType", J::Int(5123)), ("count", J::Int(v.len() as i64)), ("type", J::str("VEC4"))]));
        self.accessors.len() - 1
    }
}

/// a rotation matrix (rows) as a unit quaternion [x, y, z, w]
fn quat_of(m: &[[f64; 3]; 3]) -> [f64; 4] {
    let t = m[0][0] + m[1][1] + m[2][2];
    let q = if t > 0.0 {
        let s = geom::math::sqrt(t + 1.0) * 2.0;
        [(m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, 0.25 * s]
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = geom::math::sqrt(1.0 + m[0][0] - m[1][1] - m[2][2]) * 2.0;
        [0.25 * s, (m[0][1] + m[1][0]) / s, (m[0][2] + m[2][0]) / s, (m[2][1] - m[1][2]) / s]
    } else if m[1][1] > m[2][2] {
        let s = geom::math::sqrt(1.0 + m[1][1] - m[0][0] - m[2][2]) * 2.0;
        [(m[0][1] + m[1][0]) / s, 0.25 * s, (m[1][2] + m[2][1]) / s, (m[0][2] - m[2][0]) / s]
    } else {
        let s = geom::math::sqrt(1.0 + m[2][2] - m[0][0] - m[1][1]) * 2.0;
        [(m[0][2] + m[2][0]) / s, (m[1][2] + m[2][1]) / s, 0.25 * s, (m[1][0] - m[0][1]) / s]
    };
    let l = geom::math::sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    [q[0] / l, q[1] / l, q[2] / l, q[3] / l]
}

fn qmul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// whether a model needs this exporter
pub fn needed(model: &Model) -> bool {
    model.materials.iter().any(|m| m.texture.is_some() || m.alpha < 1.0) || model.parts.iter().any(|p| p.skin.is_some())
}

/// the model as a .glb with its textures at `tex` texels, its skins and its pose
pub fn glb(model: &Model, cache: &mut TexCache, tex: usize) -> Result<Vec<u8>, String> {
    glb_mit(model, cache, tex, false)
}

/// (L3, B1) `gemeinsam`: the materials that can take their normals and their roughness from the shared pictures (gemeinsam.rs); two
/// materials with the same picture name one image
pub fn glb_mit(model: &Model, cache: &mut TexCache, tex: usize, gemeinsam: bool) -> Result<Vec<u8>, String> {
    let mut bin = Bin { data: Vec::new(), views: Vec::new(), accessors: Vec::new() };
    let (mut images, mut textures, mut materials) = (Vec::new(), Vec::new(), Vec::new());
    let mut schon: BTreeMap<(String, usize), i64> = BTreeMap::new();
    let gebraucht = model.materials.iter().filter_map(|m| m.texture.as_ref()).flat_map(|t| match crate::gemeinsam::teilen(t).filter(|_| gemeinsam) {
        Some(g) => vec![g.farbe, g.relief, g.rau],
        None => vec![t.clone()],
    });
    texgen::vorab(cache, gebraucht.collect(), tex);
    for m in &model.materials {
        let c = m.color.map(crate::export::srgb_to_linear);
        let mut pbr = vec![("baseColorFactor", J::nums(&[c[0], c[1], c[2], m.alpha])), ("metallicFactor", J::Num(m.metallic)), ("roughnessFactor", J::Num(m.roughness))];
        let mut f: Vec<(&str, J)> = vec![("name", J::str(&m.name))];
        if let Some(g) = m.texture.as_ref().and_then(crate::gemeinsam::teilen).filter(|_| gemeinsam) {
            let mut bild = |t: &texgen::TexSpec, k: usize| -> i64 {
                *schon.entry((t.key(), k)).or_insert_with(|| {
                    let maps = texgen::maps(cache, t, tex);
                    let n = maps.size as u32;
                    let view = bin.view(&crate::bild::png([&maps.albedo, &maps.normal, &maps.orm][k], n, n), None);
                    images.push(J::obj(vec![("bufferView", J::Int(view as i64)), ("mimeType", J::str("image/png"))]));
                    textures.push(J::obj(vec![("sampler", J::Int(0)), ("source", J::Int(images.len() as i64 - 1))]));
                    textures.len() as i64 - 1
                })
            };
            let (a, nrm, orm) = (bild(&g.farbe, 0), bild(&g.relief, 1), bild(&g.rau, 2));
            pbr = vec![
                ("baseColorFactor", J::nums(&[1.0, 1.0, 1.0, m.alpha])),
                ("baseColorTexture", J::obj(vec![("index", J::Int(a))])),
                ("metallicFactor", J::Num(1.0)),
                ("roughnessFactor", J::Num(g.roughness)),
                ("metallicRoughnessTexture", J::obj(vec![("index", J::Int(orm))])),
            ];
            f.push(("normalTexture", J::obj(vec![("index", J::Int(nrm)), ("scale", J::Num(g.normal_scale))])));
            f.push(("occlusionTexture", J::obj(vec![("index", J::Int(orm))])));
        } else if let Some(t) = &m.texture {
            let maps = texgen::maps(cache, t, tex).clone();
            let n = maps.size as u32;
            let cut = maps.cutout;
            let mut tex_of = |rgba: &[u8], bin: &mut Bin| -> i64 {
                // ((GAME2 wave 4b) a texture that cuts out keeps its alpha: the material is MASK; the others as before, RGB)
                let png = if cut && core::ptr::eq(rgba.as_ptr(), maps.albedo.as_ptr()) { crate::bild::png_rgba(rgba, n, n) } else { crate::bild::png(rgba, n, n) };
                let view = bin.view(&png, None);
                images.push(J::obj(vec![("bufferView", J::Int(view as i64)), ("mimeType", J::str("image/png"))]));
                textures.push(J::obj(vec![("sampler", J::Int(0)), ("source", J::Int(images.len() as i64 - 1))]));
                textures.len() as i64 - 1
            };
            let a = tex_of(&maps.albedo, &mut bin);
            let nrm = tex_of(&maps.normal, &mut bin);
            let orm = tex_of(&maps.orm, &mut bin);
            pbr = vec![
                ("baseColorFactor", J::nums(&[1.0, 1.0, 1.0, m.alpha])),
                ("baseColorTexture", J::obj(vec![("index", J::Int(a))])),
                ("metallicFactor", J::Num(1.0)),
                ("roughnessFactor", J::Num(1.0)),
                ("metallicRoughnessTexture", J::obj(vec![("index", J::Int(orm))])),
            ];
            f.push(("normalTexture", J::obj(vec![("index", J::Int(nrm))])));
            f.push(("occlusionTexture", J::obj(vec![("index", J::Int(orm))])));
            if maps.cutout {
                f.push(("alphaMode", J::str("MASK")));
            }
        }
        f.insert(1, ("pbrMetallicRoughness", J::obj(pbr)));
        if m.alpha < 1.0 {
            f.push(("alphaMode", J::str("BLEND")));
            f.push(("doubleSided", J::Bool(true)));
        }
        materials.push(J::obj(f));
    }
    // the joints of each skeleton as nodes (after the parts' nodes), with the pose
    let np = model.parts.len();
    let mut joint_nodes: Vec<J> = Vec::new();
    let mut skins: Vec<J> = Vec::new();
    let mut roots: Vec<i64> = Vec::new();
    for (k, s) in model.skeletons.iter().enumerate() {
        let base = np + joint_nodes.len();
        let sk = crate::skinning::anim_skeleton(s).map_err(|e| format!("glTF: Skelett {}: {}", k, e))?;
        let pose = crate::skinning::pose_of(model, k, &sk);
        let pq = quat_of(&s.place.m);
        let bones = &s.local.bones;
        let mut ibm: Vec<f32> = Vec::with_capacity(16 * bones.len());
        for (j, b) in bones.iter().enumerate() {
            let q = pose.local[j].rot;
            let mut rot = [q.x, q.y, q.z, q.w];
            let mut t = pose.local[j].pos;
            if b.parent.is_none() {
                let w = s.place.apply(geom::Vec3::new(t.x, t.y, t.z));
                t = anim::Vec3::new(w.x, w.y, w.z);
                rot = qmul(pq, rot);
                roots.push((base + j) as i64);
            }
            let children: Vec<J> = (0..bones.len()).filter(|&c| bones[c].parent == Some(j)).map(|c| J::Int((base + c) as i64)).collect();
            let mut f = vec![("name", J::str(&b.name)), ("translation", J::nums(&[t.x, t.y, t.z])), ("rotation", J::nums(&rot))];
            if !children.is_empty() {
                f.push(("children", J::Arr(children)));
            }
            joint_nodes.push(J::obj(f));
            // the inverse bind matrix: (placement after a move to the head)^-1, column-major
            let inv = crate::skinning::rigid_inverse(&s.place.then_after(&geom::Affine::translation(b.head)));
            let m = inv.m;
            for c in 0..3 {
                for r in 0..3 {
                    ibm.push(m[r][c] as f32);
                }
                ibm.push(0.0);
            }
            ibm.extend_from_slice(&[inv.t.x as f32, inv.t.y as f32, inv.t.z as f32, 1.0]);
        }
        let acc = bin.floats(&ibm, 16, "MAT4", false, None);
        let root = roots.last().copied().unwrap_or(base as i64);
        skins.push(J::obj(vec![("name", J::Str(format!("skelett {}", k))), ("inverseBindMatrices", J::Int(acc as i64)), ("skeleton", J::Int(root)), ("joints", J::Arr((0..bones.len()).map(|j| J::Int((base + j) as i64)).collect()))]));
    }
    let mut meshes = Vec::with_capacity(np);
    let mut nodes = Vec::with_capacity(np + joint_nodes.len());
    let verschoben = gemeinsam.then(|| crate::naht::verschieben(model).uvs);
    for (i, p) in model.parts.iter().enumerate() {
        let pos: Vec<f32> = p.mesh.positions_f32().into_iter().flatten().collect();
        let nrm: Vec<f32> = p.mesh.normals_f32().into_iter().flatten().collect();
        // ((L3, B1) scorched parts: their pattern lies where its borders show least)
        let uv: Vec<f32> = match verschoben.as_ref().and_then(|v| v[i].as_ref()) {
            Some(uv) => uv.iter().flatten().map(|&c| c as f32).collect(),
            None => p.mesh.uvs_f32().into_iter().flatten().collect(),
        };
        let a_pos = bin.floats(&pos, 3, "VEC3", true, Some(34962));
        let a_nrm = bin.floats(&nrm, 3, "VEC3", false, Some(34962));
        let a_uv = bin.floats(&uv, 2, "VEC2", false, Some(34962));
        let a_idx = bin.u32s(&p.mesh.indices);
        let mut attrs = vec![("POSITION", J::Int(a_pos as i64)), ("NORMAL", J::Int(a_nrm as i64)), ("TEXCOORD_0", J::Int(a_uv as i64))];
        let mut node = vec![("name", J::str(&p.name)), ("mesh", J::Int(i as i64))];
        if let Some(s) = &p.skin {
            let wts: Vec<f32> = s
                .weights
                .weights
                .iter()
                .flat_map(|w| {
                    let f = [w[0] as f32, w[1] as f32, w[2] as f32, w[3] as f32];
                    let sum = f[0] + f[1] + f[2] + f[3];
                    [f[0] / sum, f[1] / sum, f[2] / sum, f[3] / sum]
                })
                .collect();
            attrs.push(("JOINTS_0", J::Int(bin.u16x4(&s.weights.joints) as i64)));
            attrs.push(("WEIGHTS_0", J::Int(bin.floats(&wts, 4, "VEC4", false, Some(34962)) as i64)));
            node.push(("skin", J::Int(s.skel as i64)));
        }
        meshes.push(J::obj(vec![("name", J::str(&p.name)), ("primitives", J::Arr(vec![J::obj(vec![("attributes", J::obj(attrs)), ("indices", J::Int(a_idx as i64)), ("material", J::Int(p.material as i64))])]))]));
        nodes.push(J::obj(node));
    }
    nodes.extend(joint_nodes);
    let mut scene_nodes: Vec<J> = (0..np).map(|i| J::Int(i as i64)).collect();
    scene_nodes.extend(roots.iter().map(|&r| J::Int(r)));
    bin.align();
    let mut doc = vec![
        ("asset", J::obj(vec![("version", J::str("2.0")), ("generator", J::Str(format!("JFLib modeltool {}", crate::APP_VERSION)))])),
        ("scene", J::Int(0)),
        ("scenes", J::Arr(vec![J::obj(vec![("name", J::str(&model.name)), ("nodes", J::Arr(scene_nodes))])])),
        ("nodes", J::Arr(nodes)),
        ("meshes", J::Arr(meshes)),
        ("materials", J::Arr(materials)),
    ];
    if !textures.is_empty() {
        doc.push(("textures", J::Arr(textures)));
        doc.push(("images", J::Arr(images)));
        doc.push(("samplers", J::Arr(vec![J::obj(vec![("magFilter", J::Int(9729)), ("minFilter", J::Int(9987)), ("wrapS", J::Int(10497)), ("wrapT", J::Int(10497))])])));
    }
    if !skins.is_empty() {
        doc.push(("skins", J::Arr(skins)));
    }
    doc.push(("accessors", J::Arr(core::mem::take(&mut bin.accessors))));
    doc.push(("bufferViews", J::Arr(core::mem::take(&mut bin.views))));
    doc.push(("buffers", J::Arr(vec![J::obj(vec![("byteLength", J::Int(bin.data.len() as i64))])])));
    let mut text = json::write(&J::obj(doc)).into_bytes();
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + bin.data.len();
    if total > u32::MAX as usize {
        return Err(String::from("glTF: größer als 4 GiB"));
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(bin.data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin.data);
    Ok(out)
}

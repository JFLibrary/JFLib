// skingltf -- (GAME2 wave 2a) the glTF part of render3dtest --test skin: JOINTS_n and WEIGHTS_n in lib/gltf and
// render3d::gltf::upload_skins, with files written here (the JSON by hand, the buffer byte by byte; nothing is downloaded).
//
// The file: a skin of four joints (a chain of nodes with their inverse bind matrices) and a mesh of three primitives drawn by
// a node with that skin: the limb of skintest.rs with JOINTS_0 as unsigned bytes and WEIGHTS_0 as floats; the same with
// JOINTS_0 as unsigned shorts, WEIGHTS_0 as normalised shorts and a second set (JOINTS_1 bytes, WEIGHTS_1 normalised bytes:
// eight joints per vertex, some named twice); a small limb without normals (flat normals: its vertices split per triangle).
// Read back as .glb and as .gltf with a data URI, against what was written (normalised here: the weights over all sets of a
// vertex sum to 1); 13 files with one broken rule each (the rest loads, the rig part is left out with the expected error);
// every length of the .glb cut off; 600 files with 1 to 6 bytes changed, none panics.  Drawn through upload_skins with posed
// meshes and joints made here from the file's inverse bind matrices, against the ray caster (the four strongest joints
// picked here, from the description, not from the import).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Instance, Renderer, Scene, Transform};

use crate::common::*;
use crate::cpu::{self, Look};
use crate::skinlimb::{self as sk, M, Skinned};
use crate::tests::{T, out, ref_camera, shot, sun_of};

/// one rule a file breaks (None: a good file)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fault {
    None,
    JointsAlone,
    WeightsAlone,
    SetOneAlone,
    JointBeyond,
    NegativeWeight,
    ZeroWeights,
    FloatJoints,
    Vec3Weights,
    ShortCount,
    NormalizedJoints,
    ByteWeights,
    FiveSets,
}

const FAULTS: [(Fault, &str); 12] = [(Fault::JointsAlone, "JOINTS_0 without WEIGHTS_0"), (Fault::WeightsAlone, "WEIGHTS_0 without JOINTS_0"),
                                     (Fault::SetOneAlone, "JOINTS_1 and WEIGHTS_1 without set 0"), (Fault::JointBeyond, "joint 4 of a skin of 4"),
                                     (Fault::NegativeWeight, "a negative weight"), (Fault::ZeroWeights, "a vertex whose weights are all 0"),
                                     (Fault::FloatJoints, "joints as floats"), (Fault::Vec3Weights, "weights as VEC3"), (Fault::ShortCount, "one joint fewer than vertices"),
                                     (Fault::NormalizedJoints, "joints as normalised bytes"), (Fault::ByteWeights, "weights as bytes, not normalised"),
                                     (Fault::FiveSets, "five sets of joints and weights")];

/// the buffer and the JSON's views and accessors
struct Bin {
    data: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
}

impl Bin {
    /// bytes as a view of their own, an accessor over them -> the accessor
    fn put(&mut self, bytes: &[u8], ctype: u32, normalized: bool, count: usize, kind: &str, extra: &str) -> usize {
        while self.data.len() % 4 != 0 {
            self.data.push(0);
        }
        let at = self.data.len();
        self.data.extend_from_slice(bytes);
        self.views.push(format!("{{\"buffer\":0,\"byteOffset\":{at},\"byteLength\":{}}}", bytes.len()));
        let norm = if normalized { ",\"normalized\":true" } else { "" };
        self.accessors.push(format!("{{\"bufferView\":{},\"componentType\":{ctype},\"count\":{count},\"type\":\"{kind}\"{norm}{extra}}}", self.views.len() - 1));
        self.accessors.len() - 1
    }

    fn f32s(&mut self, v: &[f32], per: usize, kind: &str, extra: &str) -> usize {
        let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.put(&b, 5126, false, v.len() / per, kind, extra)
    }
}

/// the second primitive's weights: set 0 as normalised shorts (round16 of the limb's), set 1 as normalised bytes on the joints
/// in turn round (each named twice per vertex)
fn shorts_and_bytes(s: &Skinned, v: usize) -> ([u16; 4], [u8; 4]) {
    let q = sk::round16(s.weights[v]);
    let q = [q[0] as u16, q[1] as u16, q[2] as u16, q[3] as u16];
    let b = [(v % 7) as u8 * 3, 9, (v % 3) as u8 * 11, 20];
    (q, b)
}

/// the second primitive's weights as the reader has them (f32 like the reader's conversion), before normalising: set 0 then set 1
fn second_raw(s: &Skinned, v: usize) -> ([u16; 4], [f32; 4], [u16; 4], [f32; 4]) {
    let (q, b) = shorts_and_bytes(s, v);
    (s.joints[v], q.map(|x| x as f32 / 65535.0), [3, 2, 1, 0], b.map(|x| x as f32 / 255.0))
}

/// the file (JSON, BIN) with one fault, and the limbs it holds (a, b: the first two primitives' geometry; c: the flat one)
fn file(fault: Fault) -> (String, Vec<u8>, Skinned, Skinned) {
    let a = sk::limb(8, 8);
    let c = sk::limb(6, 3);
    let mut bin = Bin { data: Vec::new(), views: Vec::new(), accessors: Vec::new() };
    let geo = |bin: &mut Bin, g: &Geo, normals: bool| -> (usize, Option<usize>, usize, usize) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &g.pos {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let mm = format!(",\"min\":[{},{},{}],\"max\":[{},{},{}]", lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]);
        let pos = bin.f32s(&g.pos.iter().flatten().copied().collect::<Vec<_>>(), 3, "VEC3", &mm);
        let nrm = if normals { Some(bin.f32s(&g.nrm.iter().flatten().copied().collect::<Vec<_>>(), 3, "VEC3", "")) } else { None };
        let uv = bin.f32s(&g.uv.iter().flatten().copied().collect::<Vec<_>>(), 2, "VEC2", "");
        let idx: Vec<u8> = g.idx.iter().flat_map(|&i| (i as u16).to_le_bytes()).collect();
        let ix = bin.put(&idx, 5123, false, g.idx.len(), "SCALAR", "");
        (pos, nrm, uv, ix)
    };
    let n = a.geo.pos.len();
    // primitive 0: joints as bytes, weights as floats (normalised in f32 as an exporter writes them)
    let (p0, n0, u0, i0) = geo(&mut bin, &a.geo, true);
    let mut j0: Vec<u8> = a.joints.iter().flat_map(|j| j.map(|x| x as u8)).collect();
    let mut w0: Vec<f32> = a.weights.iter().flat_map(|w| {
        let sum: f32 = w.iter().sum();
        w.map(|x| x / sum)
    }).collect();
    if fault == Fault::JointBeyond {
        j0[4 * 5 + 2] = 4;
    }
    if fault == Fault::NegativeWeight {
        w0[4 * 3 + 1] = -0.25;
    }
    if fault == Fault::ZeroWeights {
        for k in 0..4 {
            w0[4 * 6 + k] = 0.0;
        }
    }
    let ja = match fault {
        Fault::FloatJoints => bin.f32s(&j0.iter().map(|&x| x as f32).collect::<Vec<_>>(), 4, "VEC4", ""),
        Fault::NormalizedJoints => bin.put(&j0, 5121, true, n, "VEC4", ""),
        Fault::ShortCount => bin.put(&j0[..4 * (n - 1)], 5121, false, n - 1, "VEC4", ""),
        _ => bin.put(&j0, 5121, false, n, "VEC4", ""),
    };
    let wa = match fault {
        Fault::Vec3Weights => bin.f32s(&w0[..3 * n], 3, "VEC3", ""),
        Fault::ByteWeights => bin.put(&w0.iter().map(|&x| (x * 255.0) as u8).collect::<Vec<_>>(), 5121, false, n, "VEC4", ""),
        _ => bin.f32s(&w0, 4, "VEC4", ""),
    };
    let set0 = match fault {
        Fault::JointsAlone => format!("\"JOINTS_0\":{ja}"),
        Fault::WeightsAlone => format!("\"WEIGHTS_0\":{wa}"),
        Fault::SetOneAlone => format!("\"JOINTS_1\":{ja},\"WEIGHTS_1\":{wa}"),
        Fault::FiveSets => (0..5).map(|k| format!("\"JOINTS_{k}\":{ja},\"WEIGHTS_{k}\":{wa}")).collect::<Vec<_>>().join(","),
        _ => format!("\"JOINTS_0\":{ja},\"WEIGHTS_0\":{wa}"),
    };
    let prim0 = format!("{{\"attributes\":{{\"POSITION\":{p0},\"NORMAL\":{},\"TEXCOORD_0\":{u0},{set0}}},\"indices\":{i0},\"material\":0}}", n0.unwrap_or(0));
    // primitive 1: joints as shorts, weights as normalised shorts; a second set of bytes
    let (p1, n1, u1, i1) = geo(&mut bin, &a.geo, true);
    let (mut j1s, mut w1s, mut j1b, mut w1b) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for v in 0..n {
        let (q, b) = shorts_and_bytes(&a, v);
        j1s.extend(a.joints[v].iter().flat_map(|x| x.to_le_bytes()));
        w1s.extend(q.iter().flat_map(|x| x.to_le_bytes()));
        j1b.extend_from_slice(&[3u8, 2, 1, 0]);
        w1b.extend_from_slice(&b);
    }
    let ja1 = bin.put(&j1s, 5123, false, n, "VEC4", "");
    let wa1 = bin.put(&w1s, 5123, true, n, "VEC4", "");
    let jb1 = bin.put(&j1b, 5121, false, n, "VEC4", "");
    let wb1 = bin.put(&w1b, 5121, true, n, "VEC4", "");
    let prim1 = format!("{{\"attributes\":{{\"POSITION\":{p1},\"NORMAL\":{},\"TEXCOORD_0\":{u1},\"JOINTS_0\":{ja1},\"WEIGHTS_0\":{wa1},\"JOINTS_1\":{jb1},\"WEIGHTS_1\":{wb1}}},\"indices\":{i1},\"material\":1}}",
                        n1.unwrap_or(0));
    // primitive 2: no normals (flat: split per triangle), joints as bytes, weights as floats
    let (p2, _, u2, i2) = geo(&mut bin, &c.geo, false);
    let j2: Vec<u8> = c.joints.iter().flat_map(|j| j.map(|x| x as u8)).collect();
    let w2: Vec<f32> = c.weights.iter().flat_map(|w| {
        let sum: f32 = w.iter().sum();
        w.map(|x| x / sum)
    }).collect();
    let ja2 = bin.put(&j2, 5121, false, c.geo.pos.len(), "VEC4", "");
    let wa2 = bin.f32s(&w2, 4, "VEC4", "");
    let prim2 = format!("{{\"attributes\":{{\"POSITION\":{p2},\"TEXCOORD_0\":{u2},\"JOINTS_0\":{ja2},\"WEIGHTS_0\":{wa2}}},\"indices\":{i2},\"material\":0}}");
    // the skin's inverse bind matrices: the inverses of the joints' world matrices (column-major)
    let binds = [sk::I, sk::tr(0.0, 0.8, 0.0), sk::tr(0.0, 1.6, 0.0), sk::tr(0.0, 0.8, 0.0)];
    let ibm: Vec<f32> = binds.iter().flat_map(|b| col_major(&sk::inverse(b))).collect();
    let ib = bin.f32s(&ibm, 16, "MAT4", "");
    let json = format!(concat!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"render3dtest skin\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0,4]}}],",
        "\"nodes\":[{{\"name\":\"j0\",\"children\":[1,3]}},{{\"name\":\"j1\",\"translation\":[0,0.8,0],\"children\":[2]}},{{\"name\":\"j2\",\"translation\":[0,0.8,0]}},",
        "{{\"name\":\"j3\",\"translation\":[0,0.8,0]}},{{\"name\":\"figure\",\"mesh\":0,\"skin\":0}}],",
        "\"skins\":[{{\"joints\":[0,1,2,3],\"inverseBindMatrices\":{ib},\"skeleton\":0}}],",
        "\"meshes\":[{{\"primitives\":[{prim0},{prim1},{prim2}]}}],",
        "\"materials\":[{{\"pbrMetallicRoughness\":{{\"baseColorFactor\":[0.9,0.55,0.35,1],\"metallicFactor\":0}}}},{{\"pbrMetallicRoughness\":{{\"baseColorFactor\":[0.35,0.75,0.5,1],\"metallicFactor\":0}}}}],",
        "\"buffers\":[{{\"byteLength\":{len}}}],\"bufferViews\":[{views}],\"accessors\":[{accs}]}}"),
        ib = ib, prim0 = prim0, prim1 = prim1, prim2 = prim2, len = bin.data.len(), views = bin.views.join(","), accs = bin.accessors.join(","));
    (json, bin.data, a, c)
}

/// a matrix column-major (glTF's), f32
fn col_major(m: &M) -> [f32; 16] {
    [m[0][0] as f32, m[1][0] as f32, m[2][0] as f32, 0.0, m[0][1] as f32, m[1][1] as f32, m[2][1] as f32, 0.0, m[0][2] as f32, m[1][2] as f32, m[2][2] as f32, 0.0,
     m[0][3] as f32, m[1][3] as f32, m[2][3] as f32, 1.0]
}

fn glb(fault: Fault) -> Vec<u8> {
    let (json, bin, _, _) = file(fault);
    gltf::write_glb(json.as_bytes(), Some(&bin))
}

fn load(bytes: &[u8]) -> core::result::Result<gltf::Document, gltf::Error> {
    gltf::load(bytes, &mut |_| None, &gltf::Limits::DEFAULT)
}

/// a vertex's weights normalised over its sets (f64 of the f32 values, back to f32), as the description says
fn normalised(sets: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let sum: f64 = sets.iter().flatten().map(|&x| x as f64).sum();
    sets.iter().map(|w| w.map(|x| (x as f64 / sum) as f32)).collect()
}

/// the four strongest of a vertex's joints (a joint named twice: its weights added), normalised: picked here from the
/// description (stronger first, of equal ones the lower joint)
fn strongest(j: &[[u16; 4]], w: &[[f32; 4]]) -> ([u16; 4], [f32; 4]) {
    let mut per = [0.0f64; 4];
    for k in 0..j.len() {
        for i in 0..4 {
            if w[k][i] > 0.0 {
                per[j[k][i] as usize] += w[k][i] as f64;
            }
        }
    }
    let mut order: Vec<usize> = (0..4).filter(|&x| per[x] > 0.0).collect();
    order.sort_by(|&a, &b| per[b].partial_cmp(&per[a]).unwrap_or(core::cmp::Ordering::Equal).then(a.cmp(&b)));
    let sum: f64 = order.iter().map(|&x| per[x]).sum();
    let (mut jj, mut ww) = ([0u16; 4], [0f32; 4]);
    for (i, &x) in order.iter().take(4).enumerate() {
        jj[i] = x as u16;
        ww[i] = (per[x] / sum) as f32;
    }
    (jj, ww)
}

/// the reader's document of the good file
pub fn files(t: &mut T) {
    let (json, bin, a, c) = file(Fault::None);
    let glb_bytes = gltf::write_glb(json.as_bytes(), Some(&bin));
    let uri = format!("data:application/octet-stream;base64,{}", gltf::base64_encode(&bin));
    let embedded = json.replacen("\"buffers\":[{\"byteLength\"", &format!("\"buffers\":[{{\"uri\":\"{uri}\",\"byteLength\""), 1);
    let (Ok(doc), Ok(doc2)) = (load(&glb_bytes), load(embedded.as_bytes())) else {
        t.ok(false, &format!("skin glTF: the files load: {:?} {:?}", load(&glb_bytes).err(), load(embedded.as_bytes()).err()));
        return;
    };
    t.ok(doc == doc2 && doc.animation_error.is_none() && doc.vertex_skin_error.is_none() && doc.skins.len() == 1 && doc.vertex_skins.len() == 3
         && !doc.notes.iter().any(|x| x.contains("JOINTS") || x.contains("WEIGHTS")),
         &format!("skin glTF: the .glb and the .gltf with a data URI load to the same document: {} skin, {} primitives with joints, notes {:?}", doc.skins.len(), doc.vertex_skins.len(), doc.notes));
    let n = a.geo.pos.len();
    // primitive 0: as written, normalised again
    let v0 = doc.vertex_skin(0, 0);
    let want0: Vec<[f32; 4]> = (0..n).map(|v| {
        let sum: f32 = a.weights[v].iter().sum();
        normalised(&[a.weights[v].map(|x| x / sum)])[0]
    }).collect();
    let same0 = v0.is_some_and(|s| s.sets == 1 && s.joints == a.joints && bits(&s.weights) == bits(&want0));
    // primitive 1: two sets, normalised over both
    let v1 = doc.vertex_skin(0, 1);
    let (mut wj1, mut ww1) = (Vec::new(), Vec::new());
    for v in 0..n {
        let (ja, wa, jb, wb) = second_raw(&a, v);
        let w = normalised(&[wa, wb]);
        wj1.extend_from_slice(&[ja, jb]);
        ww1.extend_from_slice(&w);
    }
    let same1 = v1.is_some_and(|s| s.sets == 2 && s.joints == wj1 && bits(&s.weights) == bits(&ww1));
    // the four strongest, here and in lib/gltf
    let strong_same = v1.is_some_and(|s| (0..n).all(|v| {
        let (j, w) = s.strongest(v);
        let (jr, wr) = strongest(&wj1[v * 2..v * 2 + 2], &ww1[v * 2..v * 2 + 2]);
        j == jr && w.iter().zip(wr.iter()).all(|(x, y)| (x - y).abs() <= 1e-6)
    }));
    // primitive 2: flat normals, every split vertex with its file vertex's
    let v2 = doc.vertex_skin(0, 2);
    let prim2 = doc.meshes.first().and_then(|m| m.primitives.get(2));
    let same2 = match (v2, prim2) {
        (Some(s), Some(p)) => p.flat_normals && s.vertices() == p.positions.len() && c.geo.idx.iter().enumerate().all(|(k, &f)| {
            let sum: f32 = c.weights[f as usize].iter().sum();
            s.joints[k] == c.joints[f as usize] && bits(&[s.weights[k]]) == bits(&normalised(&[c.weights[f as usize].map(|x| x / sum)]))
        }),
        _ => false,
    };
    let sums = doc.vertex_skins.iter().all(|s| (0..s.vertices()).all(|v| {
        let x: f64 = s.weights[v * s.sets..(v + 1) * s.sets].iter().flatten().map(|&w| w as f64).sum();
        (x - 1.0).abs() < 1e-6
    }));
    t.ok(same0 && same1 && same2 && strong_same && sums,
         &format!("skin glTF: joints and weights read back: bytes and floats ({same0}), shorts, normalised shorts and a second set of bytes ({same1}), split by flat normals ({same2}); \
                   the four strongest ({strong_same}); every vertex's weights sum to 1 ({sums})"));
    // what write_document refuses (it writes no skins yet)
    t.ok(matches!(gltf::write_document(&gltf::Document { vertex_skins: doc.vertex_skins.clone(), meshes: doc.meshes.clone(), ..gltf::Document::default() }), Err(gltf::Error::Unsupported(_))),
         "skin glTF: write_document refuses joints and weights rather than leaving them out");
    // one broken rule each: the file loads with its skin, the joints and weights are left out with the error (the skins and
    // animations as before wave 2a)
    let mut fine = 0;
    for (f, what) in FAULTS {
        match load(&glb(f)) {
            Ok(d) => {
                let kind = match f {
                    Fault::FiveSets => matches!(d.vertex_skin_error, Some(gltf::Error::Unsupported(_))),
                    _ => matches!(d.vertex_skin_error, Some(gltf::Error::Invalid(_))),
                };
                let ok = kind && d.vertex_skins.is_empty() && d.animation_error.is_none() && d.skins == doc.skins && d.meshes == doc.meshes
                         && d.notes.iter().any(|x| x.starts_with("the joints and weights of the vertices were left out"));
                if ok {
                    fine += 1;
                } else {
                    out(&format!("    {what}: {:?}, {:?}", d.vertex_skin_error, d.animation_error));
                }
            }
            Err(e) => out(&format!("    {what}: does not load: {e:?}")),
        }
    }
    t.ok(fine == FAULTS.len(), &format!("skin glTF: {fine} of {} files with a broken rule load with their skin and without their joints and weights, the error as expected",
                                        FAULTS.len()));
    // the limit of numbers: below what the joints and weights need (the skin's inverse bind matrices fit)
    let lim = gltf::Limits { animation_values: 16 * 4 + 8 * n as u64, ..gltf::Limits::DEFAULT };
    let limited = gltf::load(&glb_bytes, &mut |_| None, &lim);
    t.ok(limited.as_ref().is_ok_and(|d| matches!(d.vertex_skin_error, Some(gltf::Error::Limit(_))) && d.vertex_skins.is_empty() && d.skins.len() == 1),
         &format!("skin glTF: Limits::animation_values below the joints and weights: {:?}", limited.map(|d| d.vertex_skin_error)));
    // the skins left out (a broken skin): the joints and weights with them
    let broken = json.replacen("\"skeleton\":0", "\"skeleton\":9", 1);
    let bd = load(&gltf::write_glb(broken.as_bytes(), Some(&bin)));
    t.ok(bd.as_ref().is_ok_and(|d| d.animation_error.is_some() && d.vertex_skins.is_empty() && d.vertex_skin_error.is_none()),
         &format!("skin glTF: a broken skin leaves the joints and weights out with it: {:?}", bd.map(|d| d.animation_error)));
    // every length cut off: none loads
    let mut loads = 0;
    for len in 0..glb_bytes.len() {
        loads += load(&glb_bytes[..len]).is_ok() as u32;
    }
    t.ok(loads == 0, &format!("skin glTF: each of the {} shorter lengths of the .glb: {loads} load", glb_bytes.len()));
    // bytes changed at random: no panic
    let mut rng = Rng(77);
    let (mut ok, mut err) = (0, 0);
    for _ in 0..600 {
        let mut b = glb_bytes.clone();
        for _ in 0..1 + rng.below(6) {
            let at = rng.below(b.len() as u32) as usize;
            b[at] = rng.below(256) as u8;
        }
        match load(&b) {
            Ok(_) => ok += 1,
            Err(_) => err += 1,
        }
    }
    t.ok(ok + err == 600, &format!("skin glTF: 600 files with 1 to 6 bytes changed: {ok} load, {err} errors, no panic"));
}

fn bits(w: &[[f32; 4]]) -> Vec<u32> {
    w.iter().flatten().map(|x| x.to_bits()).collect()
}

/// the good file through upload and upload_skins, posed with joints made here, against the ray caster
pub fn drawn(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let (json, bin, a, c) = file(Fault::None);
    let Ok(doc) = load(&gltf::write_glb(json.as_bytes(), Some(&bin))) else {
        t.ok(false, "skin glTF: the file loads");
        return None;
    };
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let imported = t.res(render3d::gltf::upload(&mut r, &doc, None), "upload")?;
    let skins = t.res(render3d::gltf::upload_skins(&mut r, &doc, &imported, None), "upload_skins")?;
    let node = skins.nodes.first().cloned();
    t.ok(skins.nodes.len() == 1 && node.as_ref().is_some_and(|x| x.node == 4 && x.skin == 0 && x.parts.len() == 3)
         && skins.notes.iter().any(|x| x.contains("four strongest")) && skins.meshes[0].iter().all(|m| m.is_some()),
         &format!("{level}: upload_skins: {} figure, {} parts, notes {:?}", skins.nodes.len(), node.as_ref().map_or(0, |x| x.parts.len()), skins.notes));
    let node = node?;
    let joints = r.skin_info(node.parts[0].0).map_or(0, |i| i.joint_count);
    t.ok(joints == 4, &format!("{level}: the skinned meshes have the skin's {joints} joints"));
    // a pose: the joints' model matrices (limb_pose) times the file's inverse bind matrices
    let pose = sk::limb_pose([0.5, 1.1, -0.7, 0.5], [1.0; 3]);
    let ibm: Vec<M> = doc.skins[0].inverse_bind.iter().map(|m| [[m[0], m[4], m[8], m[12]], [m[1], m[5], m[9], m[13]], [m[2], m[6], m[10], m[14]]]).collect();
    let binds = [sk::I, sk::tr(0.0, 0.8, 0.0), sk::tr(0.0, 1.6, 0.0), sk::tr(0.0, 0.8, 0.0)];
    // (limb_pose is model * inverse bind: the model matrices are pose * bind)
    let pal: Vec<[f32; 12]> = (0..4).map(|j| sk::rows(&sk::mm(&sk::mm(&pose[j], &binds[j]), &ibm[j]))).collect();
    let (w, h) = (sk::W, sk::H);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let mut sc = t.res(Scene::new(&r), "Scene::new")?;
    sc.set_sun(&sun_of());
    let cam = render3d::Camera::look_at([2.0, 2.0, 5.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 0.9, w as f64 / h as f64, 0.05, f64::INFINITY);
    sc.set_camera(&cam);
    // the three parts side by side (their own transforms), each posed
    let places = [[-1.2, 0.0, 0.0], [0.6, 0.0, -0.5], [2.0, 0.3, 0.5]];
    for (k, &(mesh, material)) in node.parts.iter().enumerate() {
        let posed = t.res(r.add_posed_mesh(mesh), "add_posed_mesh")?;
        let id = t.res(sc.add(Instance { mesh: posed, material, transform: Transform::at(places[k]) }), "add")?;
        t.res(sc.set_joints(id, &pal), "set_joints")?;
    }
    let img = shot(t, dev, &mut off, &mut r, &mut sc, "the glTF figure")?;
    // the reference from the description: primitive 0 with its weights, 1 with the four strongest of its eight, 2 split flat
    let mut rs = cpu::RefScene::new(sun_of().direction, sun_of().color.map(|v| v as f64), sun_of().ambient.map(|v| v as f64));
    let colors = [[0.9f32, 0.55, 0.35], [0.35, 0.75, 0.5], [0.9, 0.55, 0.35]];
    let n = a.geo.pos.len();
    let s1 = Skinned {
        geo: a.geo.clone(),
        joints: (0..n).map(|v| {
            let (ja, wa, jb, wb) = second_raw(&a, v);
            strongest(&[ja, jb], &normalised(&[wa, wb])).0
        }).collect(),
        weights: (0..n).map(|v| {
            let (ja, wa, jb, wb) = second_raw(&a, v);
            strongest(&[ja, jb], &normalised(&[wa, wb])).1
        }).collect(),
        count: 4,
    };
    let flat = doc.meshes[0].primitives[2].clone();
    let s2 = Skinned {
        geo: Geo { pos: flat.positions.clone(), nrm: flat.normals.clone(), uv: flat.uvs.clone(), idx: flat.indices.clone() },
        joints: c.geo.idx.iter().map(|&f| c.joints[f as usize]).collect(),
        weights: c.geo.idx.iter().map(|&f| c.weights[f as usize]).collect(),
        count: 4,
    };
    for (k, s) in [&a, &s1, &s2].into_iter().enumerate() {
        let spec = Spec { mesh: 0, material: 0, pos: places[k], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };
        rs.add_look(&sk::skin_cpu(s, &pal, false), &spec, Look::color(colors[k]));
    }
    let cmp = cpu::compare(&rs, &ref_camera(&cam), w, h, CLEAR8, &img, None);
    t.ok(cmp.fine() && cmp.objects_seen == 3, &format!("{level}: the file's three skinned primitives posed against the ray caster: {}", cmp.text()));
    Some(())
}

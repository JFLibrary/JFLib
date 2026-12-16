// gltf_t -- lib/gltf's skins, animations and morph targets (G7i) with files made here: the JSON by hand (formats::json),
// the binary buffer byte by byte.  "gltf": everything read back exactly, as .glb and as .gltf with its buffer beside it;
// "interp": the clips of lib/anim against glTF's formulas (Appendix "Interpolation") computed from the written numbers;
// "rig": skeletons from skins and node trees, their rest poses against the file's world matrices; "broken": one rule
// broken at a time (each leaves the rest of the file as before, the error in animation_error), cut and changed bytes
// (no panic).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use anim::{Quat, Rig, Vec3, Wrap};
use formats::json::{self, Number, Value};
use gltf::{AnimPath, Document, Error, Interpolation, Limits};

use crate::refs;
use crate::{Ctx, Rng};

const FLOAT: u64 = 5126;
const BYTE: u64 = 5120;
const UBYTE: u64 = 5121;
const SHORT: u64 = 5122;
const USHORT: u64 = 5123;

fn n(x: f64) -> Value {
    Value::Number(Number::parse(&format!("{}", x + 0.0)).expect("a number"))
}

fn u(x: usize) -> Value {
    Value::u64(x as u64)
}

fn s(x: &str) -> Value {
    Value::string(x)
}

fn a(v: Vec<Value>) -> Value {
    Value::Array(v)
}

fn o(f: Vec<(&str, Value)>) -> Value {
    Value::Object(f.into_iter().map(|(k, v)| (String::from(k), v)).collect())
}

fn nums(v: &[f64]) -> Value {
    a(v.iter().map(|&x| n(x)).collect())
}

/// the binary buffer, its views and accessors as they are made
#[derive(Default)]
struct Builder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accs: Vec<Value>,
}

impl Builder {
    fn view(&mut self, bytes: &[u8], stride: Option<usize>) -> usize {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let off = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let mut f = vec![("buffer", u(0)), ("byteOffset", u(off)), ("byteLength", u(bytes.len()))];
        if let Some(st) = stride {
            f.push(("byteStride", u(st)));
        }
        self.views.push(o(f));
        self.views.len() - 1
    }

    fn acc(&mut self, view: Option<usize>, ctype: u64, ty: &str, count: usize, normalized: bool) -> usize {
        let mut f = vec![("componentType", Value::u64(ctype)), ("type", s(ty)), ("count", u(count))];
        if let Some(v) = view {
            f.insert(0, ("bufferView", u(v)));
        }
        if normalized {
            f.push(("normalized", Value::Bool(true)));
        }
        self.accs.push(o(f));
        self.accs.len() - 1
    }

    fn floats(&mut self, v: &[f32], ty: &str) -> usize {
        let comps = match ty {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => 16,
        };
        let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        let view = self.view(&bytes, None);
        self.acc(Some(view), FLOAT, ty, v.len() / comps, false)
    }

    fn ints(&mut self, bytes: &[u8], ctype: u64, ty: &str, count: usize, normalized: bool) -> usize {
        let view = self.view(bytes, None);
        self.acc(Some(view), ctype, ty, count, normalized)
    }
}

/// a sampler as written: interpolation, times, values as f32 (normalized integers: decoded by glTF's formulas here)
#[derive(Clone)]
pub struct WrittenSampler {
    pub interp: Interpolation,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
    pub width: usize,
}

/// what the base file holds, for the checks
pub struct Spec {
    pub json: Value,
    pub bin: Vec<u8>,
    pub ibm: Vec<f32>,
    pub samplers: [Vec<WrittenSampler>; 2],
    /// (sampler, node, path) per animation
    pub channels: [Vec<(usize, Option<usize>, AnimPath)>; 2],
    pub targets0: [Vec<f32>; 3],
    pub flat_target: Vec<f32>,
    /// unused accessors the broken files point at
    pub bad: Bad,
}

#[derive(Clone, Copy)]
pub struct Bad {
    pub nan: usize,
    pub vec3_4: usize,
    pub vec2: usize,
    pub mat4_1: usize,
    pub short_scalar: usize,
    pub dec: usize,
    pub neg: usize,
    pub eq: usize,
    pub ub_vec3: usize,
    pub vec3_3: usize,
    pub tp_2: usize,
}

fn qf(q: Quat) -> [f32; 4] {
    [q.x as f32, q.y as f32, q.z as f32, q.w as f32]
}

/// the base file: an armature (scaled 1.5) with hips, spine, head and a leg; a skinned mesh with two morph targets
/// and weights of its node; a node with a matrix; a mesh with flat normals and a morph target; three skins; two
/// animations (all three interpolations, floats and every normalized integer type, a strided time accessor, a sparse
/// output, a channel without a node, one with an extension's path)
pub fn spec() -> Spec {
    let mut b = Builder::default();
    // meshes
    let pos0: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let nrm0: [f32; 9] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0];
    let p0 = b.floats(&pos0, "VEC3");
    let n0 = b.floats(&nrm0, "VEC3");
    let i0 = b.ints(&[0, 0, 1, 0, 2, 0], USHORT, "SCALAR", 3, false);
    let targets0: [Vec<f32>; 3] = [vec![0.1, 0.0, 0.0, 0.0, 0.2, 0.0, 0.0, 0.0, 0.3], vec![0.0, 0.5, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, -0.5], vec![-1.0, 0.25, 0.0, 0.0, 0.0, 2.0, 0.5, 0.5, 0.5]];
    let tp0 = b.floats(&targets0[0], "VEC3");
    let tn0 = b.floats(&targets0[1], "VEC3");
    let tp1 = b.floats(&targets0[2], "VEC3");
    let pos1: [f32; 12] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0];
    let p1 = b.floats(&pos1, "VEC3");
    let i1 = b.ints(&[0, 0, 1, 0, 2, 0, 0, 0, 2, 0, 3, 0], USHORT, "SCALAR", 6, false);
    let flat_target: Vec<f32> = vec![0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0, 3.0, 0.0, 0.0, 4.0];
    let tq0 = b.floats(&flat_target, "VEC3");
    // inverse bind matrices of skin 0: four, every number different
    let ibm: Vec<f32> = (0..64).map(|k| (k as f32) * 0.125 - 3.0).collect();
    let ibm_acc = b.floats(&ibm, "MAT4");
    // animation 0
    let qa = qf(Quat::from_axis_angle(Vec3::Y, 0.3));
    let qb = qf(Quat::from_axis_angle(Vec3::Y, 1.0));
    let qc = qf(Quat::from_axis_angle(Vec3::new(1.0, 1.0, 0.0).normalize_or_zero(), 2.0));
    let mut s0: Vec<WrittenSampler> = Vec::new();
    let mut ch0 = Vec::new();
    let sampler = |b: &mut Builder, list: &mut Vec<WrittenSampler>, interp: Interpolation, times: &[f32], values: &[f32], ty: &str, width: usize| -> Value {
        let ti = b.floats(times, "SCALAR");
        let vi = b.floats(values, ty);
        list.push(WrittenSampler { interp, times: times.to_vec(), values: values.to_vec(), width });
        let name = match interp {
            Interpolation::Step => "STEP",
            Interpolation::Linear => "LINEAR",
            Interpolation::CubicSpline => "CUBICSPLINE",
        };
        o(vec![("input", u(ti)), ("output", u(vi)), ("interpolation", s(name))])
    };
    let mut samplers0 = Vec::new();
    samplers0.push(sampler(&mut b, &mut s0, Interpolation::Linear, &[0.0, 0.5, 1.0], &[0.0, 1.0, 0.0, 0.0, 1.1, 0.2, 0.0, 1.0, 0.4], "VEC3", 3));
    let mut rot = Vec::new();
    for q in [qa, qb, qc] {
        rot.extend_from_slice(&q);
    }
    samplers0.push(sampler(&mut b, &mut s0, Interpolation::Linear, &[0.0, 0.5, 1.0], &rot, "VEC4", 4));
    let mut cub = Vec::new();
    let mut r = Rng::new(77);
    for q in [qa, qc, qb] {
        for _ in 0..4 {
            cub.push(r.range(-0.5, 0.5) as f32);
        }
        cub.extend_from_slice(&q);
        for _ in 0..4 {
            cub.push(r.range(-0.5, 0.5) as f32);
        }
    }
    samplers0.push(sampler(&mut b, &mut s0, Interpolation::CubicSpline, &[0.0, 0.4, 1.2], &cub, "VEC4", 4));
    samplers0.push(sampler(&mut b, &mut s0, Interpolation::Step, &[0.2, 0.7], &[1.0, 1.0, 1.0, 1.5, 0.5, 1.0], "VEC3", 3));
    samplers0.push(sampler(&mut b, &mut s0, Interpolation::Linear, &[0.0, 1.0], &[0.0, 1.0, 1.0, 0.0], "SCALAR", 1));
    let cub3: Vec<f32> = (0..27).map(|_| r.range(-1.0, 1.0) as f32).collect();
    samplers0.push(sampler(&mut b, &mut s0, Interpolation::CubicSpline, &[0.0, 0.6, 1.2], &cub3, "VEC3", 3));
    for (k, (node, path)) in [(1, AnimPath::Translation), (1, AnimPath::Rotation), (2, AnimPath::Rotation), (4, AnimPath::Scale), (5, AnimPath::Weights), (3, AnimPath::Translation)]
        .into_iter()
        .enumerate()
    {
        ch0.push((k, Some(node), path));
    }
    // animation 1: normalized integers, a strided time accessor, a sparse output, a channel without a node
    let mut s1: Vec<WrittenSampler> = Vec::new();
    let mut samplers1 = Vec::new();
    let strided: Vec<u8> = [0.0f32, 99.0, 0.25, -7.0, 0.5, 1e30].iter().flat_map(|x| x.to_le_bytes()).collect();
    let sv = b.view(&strided, Some(8));
    let t3 = b.acc(Some(sv), FLOAT, "SCALAR", 3, false);
    let t2 = b.floats(&[0.0, 0.5], "SCALAR");
    let i16s: [i16; 12] = [0, 0, 0, 32767, 0, 23170, 0, 23170, -32768, 1000, -1000, 5];
    let o0 = b.ints(&i16s.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(), SHORT, "VEC4", 3, true);
    let dec_s = |c: i16| (c as f32 / 32767.0).max(-1.0);
    s1.push(WrittenSampler { interp: Interpolation::Linear, times: vec![0.0, 0.25, 0.5], values: i16s.iter().map(|&c| dec_s(c)).collect(), width: 4 });
    samplers1.push(o(vec![("input", u(t3)), ("output", u(o0))]));
    let i8s: [i8; 8] = [0, 0, 0, 127, -128, 0, 64, -5];
    let o1 = b.ints(&i8s.iter().map(|&x| x as u8).collect::<Vec<u8>>(), BYTE, "VEC4", 2, true);
    s1.push(WrittenSampler { interp: Interpolation::Step, times: vec![0.0, 0.5], values: i8s.iter().map(|&c| (c as f32 / 127.0).max(-1.0)).collect(), width: 4 });
    samplers1.push(o(vec![("input", u(t2)), ("output", u(o1)), ("interpolation", s("STEP"))]));
    // sparse: two zeros, the second replaced
    let si = b.view(&[1u8, 0, 0, 0], None);
    let svv = b.view(&[0.5f32, 0.25, -1.0].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(), None);
    b.accs.push(o(vec![
        ("componentType", Value::u64(FLOAT)),
        ("type", s("VEC3")),
        ("count", u(2)),
        ("sparse", o(vec![("count", u(1)), ("indices", o(vec![("bufferView", u(si)), ("componentType", Value::u64(UBYTE))])), ("values", o(vec![("bufferView", u(svv))]))])),
    ]));
    let o2 = b.accs.len() - 1;
    s1.push(WrittenSampler { interp: Interpolation::Linear, times: vec![0.0, 0.5], values: vec![0.0, 0.0, 0.0, 0.5, 0.25, -1.0], width: 3 });
    samplers1.push(o(vec![("input", u(t2)), ("output", u(o2))]));
    let u8s: [u8; 8] = [0, 0, 0, 255, 0, 128, 0, 200];
    let o3 = b.ints(&u8s, UBYTE, "VEC4", 2, true);
    s1.push(WrittenSampler { interp: Interpolation::Linear, times: vec![0.0, 0.5], values: u8s.iter().map(|&c| c as f32 / 255.0).collect(), width: 4 });
    samplers1.push(o(vec![("input", u(t2)), ("output", u(o3))]));
    let u16s: [u16; 4] = [0, 65535, 32768, 1];
    let o4 = b.ints(&u16s.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(), USHORT, "SCALAR", 4, true);
    s1.push(WrittenSampler { interp: Interpolation::Linear, times: vec![0.0, 0.5], values: u16s.iter().map(|&c| c as f32 / 65535.0).collect(), width: 1 });
    samplers1.push(o(vec![("input", u(t2)), ("output", u(o4))]));
    let ch1 = vec![(0, Some(3), AnimPath::Rotation), (1, Some(2), AnimPath::Rotation), (2, Some(4), AnimPath::Translation), (3, Some(1), AnimPath::Rotation), (4, Some(5), AnimPath::Weights), (2, None, AnimPath::Translation)];
    // accessors no part of the base file uses (the broken files point at them)
    let bad = Bad {
        nan: b.floats(&[0.0, f32::NAN], "SCALAR"),
        vec3_4: b.floats(&[0.0; 12], "VEC3"),
        vec2: b.floats(&[0.0; 6], "VEC2"),
        mat4_1: b.floats(&[0.0; 16], "MAT4"),
        short_scalar: b.ints(&[0, 0, 1, 0, 2, 0], SHORT, "SCALAR", 3, false),
        dec: b.floats(&[0.0, 1.0, 0.5], "SCALAR"),
        neg: b.floats(&[-0.5, 0.0, 1.0], "SCALAR"),
        eq: b.floats(&[0.0, 1.0, 1.0], "SCALAR"),
        ub_vec3: b.ints(&[0, 0, 0, 1, 1, 1, 2, 2, 2], UBYTE, "VEC3", 3, true),
        vec3_3: b.floats(&[0.0; 9], "VEC3"),
        tp_2: b.floats(&[0.0; 6], "VEC3"),
    };
    let trs = |t: [f64; 3], q: Quat, sc: f64| vec![("translation", nums(&t)), ("rotation", nums(&[q.x, q.y, q.z, q.w])), ("scale", nums(&[sc, sc, sc]))];
    let mut nodes = Vec::new();
    let mut f = trs([0.0, 0.0, 0.5], Quat::IDENTITY, 1.5);
    f.insert(0, ("name", s("armature")));
    f.push(("children", a(vec![u(1), u(5)])));
    nodes.push(o(f));
    let mut f = trs([0.0, 1.0, 0.0], Quat::from_axis_angle(Vec3::Y, 0.3), 1.0);
    f.insert(0, ("name", s("hips")));
    f.push(("children", a(vec![u(2), u(4)])));
    nodes.push(o(f));
    nodes.push(o(vec![("name", s("spine")), ("translation", nums(&[0.0, 0.3, 0.0])), ("children", a(vec![u(3)]))]));
    let mut f = trs([0.0, 0.4, 0.05], Quat::from_axis_angle(Vec3::X, 0.2), 1.0);
    f.insert(0, ("name", s("head")));
    nodes.push(o(f));
    nodes.push(o(vec![("name", s("leg")), ("translation", nums(&[0.1, -0.1, 0.0]))]));
    nodes.push(o(vec![("name", s("body")), ("mesh", u(0)), ("skin", u(0)), ("weights", nums(&[0.1, 0.9]))]));
    nodes.push(o(vec![("name", s("lamp")), ("matrix", nums(&[0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 1.0]))]));
    nodes.push(o(vec![("name", s("plain")), ("translation", nums(&[-1.0, 0.0, 0.0])), ("mesh", u(1))]));
    let json = o(vec![
        ("asset", o(vec![("version", s("2.0")), ("generator", s("animtest"))])),
        ("scene", u(0)),
        ("scenes", a(vec![o(vec![("nodes", a(vec![u(0), u(6), u(7)]))])])),
        ("nodes", a(nodes)),
        (
            "meshes",
            a(vec![
                o(vec![
                    ("name", s("body")),
                    (
                        "primitives",
                        a(vec![o(vec![
                            ("attributes", o(vec![("POSITION", u(p0)), ("NORMAL", u(n0))])),
                            ("indices", u(i0)),
                            ("targets", a(vec![o(vec![("POSITION", u(tp0)), ("NORMAL", u(tn0))]), o(vec![("POSITION", u(tp1))])])),
                        ])]),
                    ),
                    ("weights", nums(&[0.25, 0.5])),
                ]),
                o(vec![("name", s("flat")), ("primitives", a(vec![o(vec![("attributes", o(vec![("POSITION", u(p1))])), ("indices", u(i1)), ("targets", a(vec![o(vec![("POSITION", u(tq0))])]))])]))]),
            ]),
        ),
        (
            "skins",
            a(vec![
                o(vec![("name", s("figure")), ("joints", a(vec![u(2), u(1), u(4), u(3)])), ("skeleton", u(1)), ("inverseBindMatrices", u(ibm_acc))]),
                o(vec![("joints", a(vec![u(3), u(1)]))]),
                o(vec![("joints", a(vec![u(4), u(7)]))]),
            ]),
        ),
        (
            "animations",
            a(vec![
                o(vec![("name", s("walk")), ("samplers", a(samplers0)), ("channels", a(ch0.iter().map(|&(sm, nd, p)| channel(sm, nd, p)).collect()))]),
                o(vec![
                    ("name", s("normed")),
                    ("samplers", a(samplers1)),
                    ("channels", a(ch1.iter().map(|&(sm, nd, p)| channel(sm, nd, p)).chain([o(vec![("sampler", u(0)), ("target", o(vec![("path", s("pointer"))]))])]).collect())),
                ]),
            ]),
        ),
        ("accessors", a(core::mem::take(&mut b.accs))),
        ("bufferViews", a(core::mem::take(&mut b.views))),
        ("buffers", a(vec![o(vec![("byteLength", u(b.bin.len()))])])),
    ]);
    Spec { json, bin: b.bin, ibm, samplers: [s0, s1], channels: [ch0, ch1], targets0, flat_target, bad }
}

fn channel(sampler: usize, node: Option<usize>, path: AnimPath) -> Value {
    let p = match path {
        AnimPath::Translation => "translation",
        AnimPath::Rotation => "rotation",
        AnimPath::Scale => "scale",
        _ => "weights",
    };
    let mut t = vec![("path", s(p))];
    if let Some(nd) = node {
        t.insert(0, ("node", u(nd)));
    }
    o(vec![("sampler", u(sampler)), ("target", o(t))])
}

/// a .glb of the JSON and the buffer
pub fn glb(json: &Value, bin: &[u8]) -> Vec<u8> {
    gltf::write_glb(json::stringify(json).expect("JSON").as_bytes(), Some(bin))
}

pub fn load(bytes: &[u8], limits: &Limits) -> gltf::Result<Document> {
    gltf::load(bytes, &mut |_| None, limits)
}

/// a member of a JSON value by a path of keys and indices
fn at<'a>(v: &'a mut Value, path: &[&str]) -> &'a mut Value {
    let mut cur = v;
    for p in path {
        cur = match cur {
            Value::Object(f) => &mut f.iter_mut().find(|(k, _)| k == p).expect("a key").1,
            Value::Array(items) => &mut items[p.parse::<usize>().expect("an index")],
            _ => panic!("not a container at {p}"),
        };
    }
    cur
}

/// the parts of a document that existed before G7i (notes left out: the new parts add their own)
fn base_parts(d: &Document) -> Document {
    Document { version: d.version.clone(), generator: d.generator.clone(), meshes: d.meshes.clone(), materials: d.materials.clone(), textures: d.textures.clone(),
               images: d.images.clone(), nodes: d.nodes.clone(), scenes: d.scenes.clone(), scene: d.scene, lights: d.lights.clone(), ..Document::default() }
}

fn f32s_eq(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.to_bits() == y.to_bits())
}

// ---------------------------------------------------------------- gltf

pub fn read_back(c: &mut Ctx) {
    let sp = spec();
    let file = glb(&sp.json, &sp.bin);
    let doc = match load(&file, &Limits::DEFAULT) {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || format!("the base file does not load: {e}"));
            return;
        }
    };
    c.check(doc.animation_error.is_none(), || format!("animation_error {:?}", doc.animation_error));
    // the same as .gltf with its buffer beside it
    let mut j = sp.json.clone();
    at(&mut j, &["buffers", "0"]).insert("uri", s("rig%20buffer.bin"));
    let text = json::stringify(&j).unwrap();
    let bin = sp.bin.clone();
    let doc2 = gltf::load(text.as_bytes(), &mut |uri| if uri == "rig buffer.bin" { Some(bin.clone()) } else { None }, &Limits::DEFAULT);
    c.check(doc2.as_ref().is_ok_and(|d| *d == doc), || format!("as .gltf with a buffer file: {:?}", doc2.as_ref().err()));
    // skins
    c.check(doc.skins.len() == 3, || format!("{} skins", doc.skins.len()));
    if let Some(sk) = doc.skins.first() {
        c.check(sk.name == "figure" && sk.joints == [2, 1, 4, 3] && sk.skeleton == Some(1), || format!("skin 0: {:?}", sk));
        let ibm_ok = sk.inverse_bind.len() == 4 && (0..4).all(|k| (0..16).all(|e| sk.inverse_bind[k][e] == sp.ibm[k * 16 + e] as f64));
        c.check(ibm_ok, || format!("skin 0: the inverse bind matrices"));
    }
    if let Some(sk) = doc.skins.get(1) {
        c.check(sk.joints == [3, 1] && sk.skeleton.is_none() && sk.inverse_bind == vec![gltf::IDENTITY; 2], || format!("skin 1 without matrices: identities"));
    }
    // the nodes' skins and weights
    c.check(doc.rigs.len() == 1 && doc.skin_of(5) == Some(0) && doc.rig_of(5).is_some_and(|r| r.weights == [0.1, 0.9]) && doc.skin_of(1).is_none(), || format!("rigs {:?}", doc.rigs));
    // morph targets
    c.check(doc.morphs.len() == 2, || format!("{} morphs", doc.morphs.len()));
    if let Some(m) = doc.morph_of(0) {
        let t = &m.targets;
        let v3 = |v: &[f32]| v.chunks(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<[f32; 3]>>();
        let ok = m.weights == [0.25, 0.5] && t.len() == 1 && t[0].len() == 2 && t[0][0].positions == v3(&sp.targets0[0]) && t[0][0].normals == v3(&sp.targets0[1])
            && t[0][1].positions == v3(&sp.targets0[2]) && t[0][1].normals.is_empty();
        c.check(ok, || format!("mesh 0's morph targets: {:?}", m));
    }
    if let Some(m) = doc.morph_of(1) {
        // flat normals split the 4 vertices into 6 (indices 0 1 2 0 2 3): the target's values follow
        let want: Vec<[f32; 3]> = [0usize, 1, 2, 0, 2, 3].iter().map(|&i| [sp.flat_target[i * 3], sp.flat_target[i * 3 + 1], sp.flat_target[i * 3 + 2]]).collect();
        let ok = m.weights == [0.0] && doc.meshes[1].primitives[0].flat_normals && m.targets[0][0].positions == want && doc.meshes[1].primitives[0].positions.len() == 6;
        c.check(ok, || format!("mesh 1 (flat normals): the target split with its vertices: {:?}", m.targets));
    }
    // animations: every number as written
    c.check(doc.animations.len() == 2, || format!("{} animations", doc.animations.len()));
    for (k, anim) in doc.animations.iter().enumerate().take(2) {
        c.check(anim.name == ["walk", "normed"][k], || format!("animation {k}'s name {}", anim.name));
        c.check(anim.samplers.len() == sp.samplers[k].len(), || format!("animation {k}: {} samplers", anim.samplers.len()));
        for (i, (got, w)) in anim.samplers.iter().zip(sp.samplers[k].iter()).enumerate() {
            c.check(got.interpolation == w.interp && got.width == w.width && f32s_eq(&got.times, &w.times) && f32s_eq(&got.values, &w.values), || {
                format!("animation {k} sampler {i}: {:?} {:?} against {:?}", got.times, got.values, w.values)
            });
        }
        let want: Vec<(usize, Option<usize>, AnimPath)> = sp.channels[k].clone();
        let got: Vec<(usize, Option<usize>, AnimPath)> = anim.channels.iter().map(|ch| (ch.sampler, ch.node, ch.path)).collect();
        c.check(got == want, || format!("animation {k}: channels {got:?}"));
    }
    c.check(doc.animations.first().is_some_and(|a| a.duration() == 1.2f32), || format!("the duration of animation 0"));
    c.check(doc.notes.iter().any(|n| n.contains("pointer")) && doc.notes.iter().any(|n| n.contains("without a node")), || format!("notes {:?}", doc.notes));
    // the file without its skins, animations and morph targets loads to the same rest
    let mut plain = sp.json.clone();
    if let Value::Object(f) = &mut plain {
        f.retain(|(k, _)| k != "skins" && k != "animations");
    }
    for m in 0..2 {
        if let Value::Object(f) = at(&mut plain, &["meshes", &format!("{m}"), "primitives", "0"]) {
            f.retain(|(k, _)| k != "targets");
        }
        if let Value::Object(f) = at(&mut plain, &["meshes", &format!("{m}")]) {
            f.retain(|(k, _)| k != "weights");
        }
    }
    if let Value::Object(f) = at(&mut plain, &["nodes", "5"]) {
        f.retain(|(k, _)| k != "skin" && k != "weights");
    }
    let before = load(&glb(&plain, &sp.bin), &Limits::DEFAULT);
    c.check(before.as_ref().is_ok_and(|b| base_parts(b) == base_parts(&doc) && b.skins.is_empty() && b.animations.is_empty() && b.morphs.is_empty()), || {
        format!("without them: the same meshes, nodes and scenes")
    });
    // write_document refuses them
    c.check(matches!(gltf::write_document(&doc), Err(Error::Unsupported(_))), || format!("write_document with animations"));
    if let Ok(b) = &before {
        let mut x = b.clone();
        x.notes.clear();
        c.check(gltf::write_document(&x).is_ok(), || format!("write_document without them"));
    }
}

// ---------------------------------------------------------------- interp

/// glTF's formulas for a written sampler at time t (computed from the written f32 numbers)
fn spec_value(w: &WrittenSampler, t: f64, rotation: bool) -> [f64; 4] {
    let ts: Vec<f64> = w.times.iter().map(|&x| x as f64).collect();
    let n = ts.len();
    let per = if w.interp == Interpolation::CubicSpline { 3 } else { 1 };
    let val = |k: usize, part: usize| -> [f64; 4] {
        let mut v = [0.0; 4];
        for (cc, x) in v.iter_mut().enumerate().take(w.width) {
            *x = w.values[(k * per + part) * w.width + cc] as f64;
        }
        v
    };
    let mid = if per == 3 { 1 } else { 0 };
    let norm = |v: [f64; 4]| -> [f64; 4] {
        if rotation {
            let q = Quat::new(v[0], v[1], v[2], v[3]).normalize();
            [q.x, q.y, q.z, q.w]
        } else {
            v
        }
    };
    if t <= ts[0] {
        return norm(val(0, mid));
    }
    if t >= ts[n - 1] {
        return norm(val(n - 1, mid));
    }
    let mut k = 0;
    while ts[k + 1] <= t {
        k += 1;
    }
    let td = ts[k + 1] - ts[k];
    let sp = (t - ts[k]) / td;
    match w.interp {
        Interpolation::Step => norm(val(k, 0)),
        Interpolation::Linear => {
            let (a, b) = (val(k, 0), val(k + 1, 0));
            if rotation {
                let q = refs::slerp(Quat::new(a[0], a[1], a[2], a[3]).normalize(), Quat::new(b[0], b[1], b[2], b[3]).normalize(), sp);
                [q.x, q.y, q.z, q.w]
            } else {
                [a[0] + (b[0] - a[0]) * sp, a[1] + (b[1] - a[1]) * sp, a[2] + (b[2] - a[2]) * sp, 0.0]
            }
        }
        Interpolation::CubicSpline => {
            let mut v = [0.0; 4];
            let (v0, b0, a1, v1) = (val(k, 1), val(k, 2), val(k + 1, 0), val(k + 1, 1));
            for (cc, x) in v.iter_mut().enumerate().take(w.width) {
                *x = refs::hermite(v0[cc], b0[cc], v1[cc], a1[cc], td, sp);
            }
            norm(v)
        }
    }
}

pub fn interp(c: &mut Ctx) {
    let sp = spec();
    let Ok(doc) = load(&glb(&sp.json, &sp.bin), &Limits::DEFAULT) else {
        c.check(false, || format!("the base file does not load"));
        return;
    };
    let rig = match Rig::from_node(&doc, 0) {
        Ok(r) => r,
        Err(e) => {
            c.check(false, || format!("Rig::from_node: {e}"));
            return;
        }
    };
    let mut r = Rng::new(10);
    for k in 0..2 {
        let (clip, left) = match rig.clip(&doc, k) {
            Ok(x) => x,
            Err(e) => {
                c.check(false, || format!("animation {k}: {e}"));
                continue;
            }
        };
        // left out: the weights channels (and in animation 1 the channel without a node)
        c.check(left == [1, 2][k], || format!("animation {k}: {left} channels left out"));
        c.check(clip.duration() == [1.2f32 as f64, 0.5][k], || format!("animation {k}: duration {}", clip.duration()));
        let mut pose = rig.skeleton.rest_pose();
        for _ in 0..c.n(400) {
            let t = r.range(-0.2, 1.4);
            clip.sample(&rig.skeleton, t, Wrap::Clamp, &mut pose);
            for &(si, node, path) in &sp.channels[k] {
                let Some(bone) = node.and_then(|nd| rig.bone_of(nd)) else { continue };
                let w = &sp.samplers[k][si];
                let tc = t.clamp(0.0, clip.duration());
                let want = spec_value(w, tc, path == AnimPath::Rotation);
                let l = pose.local[bone];
                let ok = match path {
                    AnimPath::Translation => (l.pos - Vec3::new(want[0], want[1], want[2])).length() < 1e-12,
                    AnimPath::Scale => (l.scale - Vec3::new(want[0], want[1], want[2])).length() < 1e-12,
                    AnimPath::Rotation => refs::qdist(l.rot, Quat::new(want[0], want[1], want[2], want[3])) < 1e-11,
                    _ => true,
                };
                c.check(ok, || format!("animation {k} sampler {si} ({path:?}, node {node:?}) at {t}: {l:?} against {want:?}"));
            }
        }
    }
}

// ---------------------------------------------------------------- rig

pub fn rig(c: &mut Ctx) {
    let sp = spec();
    let Ok(doc) = load(&glb(&sp.json, &sp.bin), &Limits::DEFAULT) else {
        c.check(false, || format!("the base file does not load"));
        return;
    };
    let mut model = Vec::new();
    // skin 0: hips, spine, head, leg (parents first), its base the armature
    match Rig::from_skin(&doc, 0) {
        Ok(rig) => {
            c.check(rig.nodes == [1, 2, 3, 4], || format!("skin 0's bones: nodes {:?}", rig.nodes));
            let parents: Vec<Option<usize>> = (0..rig.skeleton.len()).map(|i| rig.skeleton.parent(i)).collect();
            c.check(parents == [None, Some(0), Some(1), Some(0)], || format!("skin 0's parents {parents:?}"));
            c.check(rig.skeleton.bones()[2].name == "head", || format!("names"));
            c.check((rig.base.scale - Vec3::splat(1.5)).length() < 1e-15 && (rig.base.pos - Vec3::new(0.0, 0.0, 0.5)).length() < 1e-15, || format!("base {:?}", rig.base));
            rig.skeleton.model(&rig.skeleton.rest_pose(), &mut model);
            for (b, &nd) in rig.nodes.iter().enumerate() {
                let m = refs::trs(rig.base.pos, rig.base.rot, rig.base.scale);
                let mine = refs::mul(&m, &refs::trs(model[b].pos, model[b].rot, model[b].scale));
                let d = refs::diff(&mine, &refs::from_cols(&doc.nodes[nd].world));
                c.check(d < 1e-12, || format!("skin 0 bone {b} (node {nd}): base * model against the file's world matrix: {d:e}"));
            }
        }
        Err(e) => {
            c.check(false, || format!("Rig::from_skin(0): {e}"));
        }
    }
    // skin 1 (head and hips): the spine between them becomes a bone
    match Rig::from_skin(&doc, 1) {
        Ok(rig) => c.check(rig.nodes == [1, 2, 3], || format!("skin 1's bones {:?}", rig.nodes)),
        Err(e) => c.check(false, || format!("Rig::from_skin(1): {e}")),
    };
    // skin 2: the leg (under the hips) and the plain node (a root): different parents
    c.check(matches!(Rig::from_skin(&doc, 2), Err(anim::Error::Gltf(_))), || format!("skin 2: joints under different nodes"));
    c.check(Rig::from_skin(&doc, 9).is_err() && Rig::from_node(&doc, 99).is_err(), || format!("refused: a skin or node that is not there"));
    // a node tree: the armature and everything below, its base the identity; every bone's model placement is the file's
    // world matrix
    match Rig::from_node(&doc, 0) {
        Ok(rig) => {
            c.check(rig.nodes == [0, 1, 2, 3, 4, 5] && rig.base == anim::Transform::IDENTITY, || format!("the armature's tree {:?}", rig.nodes));
            rig.skeleton.model(&rig.skeleton.rest_pose(), &mut model);
            for (b, &nd) in rig.nodes.iter().enumerate() {
                let d = refs::diff(&refs::trs(model[b].pos, model[b].rot, model[b].scale), &refs::from_cols(&doc.nodes[nd].world));
                c.check(d < 1e-12, || format!("tree bone {b} (node {nd}): {d:e}"));
            }
            c.check(rig.clip(&doc, 5).is_err(), || format!("refused: an animation that is not there"));
        }
        Err(e) => {
            c.check(false, || format!("Rig::from_node(0): {e}"));
        }
    }
}

// ---------------------------------------------------------------- broken

/// what a broken file must give: an Invalid or a Limit in animation_error
#[derive(Clone, Copy, PartialEq, Debug)]
enum Want {
    Invalid,
    Limit,
}

pub fn broken(c: &mut Ctx) {
    let sp = spec();
    let base_doc = match load(&glb(&sp.json, &sp.bin), &Limits::DEFAULT) {
        Ok(d) => base_parts(&d),
        Err(e) => {
            c.check(false, || format!("the base file does not load: {e}"));
            return;
        }
    };
    let bad = sp.bad;
    type Change = fn(&mut Value, &Bad);
    let cases: &[(&str, Want, Change)] = &[
        ("a skin without joints", Want::Invalid, |j, _| *at(j, &["skins", "0", "joints"]) = a(vec![])),
        ("a joint that is no node", Want::Invalid, |j, _| *at(j, &["skins", "0", "joints", "0"]) = u(99)),
        ("a joint twice", Want::Invalid, |j, _| *at(j, &["skins", "0", "joints", "1"]) = u(2)),
        ("a negative joint", Want::Invalid, |j, _| *at(j, &["skins", "0", "joints", "1"]) = Value::i64(-1)),
        ("a skeleton that is no node", Want::Invalid, |j, _| *at(j, &["skins", "0", "skeleton"]) = u(99)),
        ("a skeleton above none of the joints", Want::Invalid, |j, _| *at(j, &["skins", "0", "skeleton"]) = u(7)),
        ("inverse bind matrices of type VEC2", Want::Invalid, |j, b| *at(j, &["skins", "0", "inverseBindMatrices"]) = u(b.vec2)),
        ("one inverse bind matrix for four joints", Want::Invalid, |j, b| *at(j, &["skins", "0", "inverseBindMatrices"]) = u(b.mat4_1)),
        ("inverse bind matrices of an accessor that is not there", Want::Invalid, |j, _| *at(j, &["skins", "0", "inverseBindMatrices"]) = u(999)),
        ("a skin that is a number", Want::Invalid, |j, _| *at(j, &["skins", "0"]) = u(3)),
        ("a node's skin that is not there", Want::Invalid, |j, _| *at(j, &["nodes", "5", "skin"]) = u(9)),
        ("a skin on a node without a mesh", Want::Invalid, |j, _| {
            at(j, &["nodes", "4"]).insert("skin", u(0));
        }),
        ("three weights for two targets", Want::Invalid, |j, _| *at(j, &["nodes", "5", "weights"]) = nums(&[0.1, 0.2, 0.3])),
        ("weights on a node whose mesh has no targets", Want::Invalid, |j, _| {
            at(j, &["nodes", "4"]).insert("weights", nums(&[0.5]));
        }),
        ("a weight that is text", Want::Invalid, |j, _| *at(j, &["nodes", "5", "weights", "0"]) = s("x")),
        ("mesh weights of another count", Want::Invalid, |j, _| *at(j, &["meshes", "0", "weights"]) = nums(&[1.0])),
        ("a target of two vertices for three", Want::Invalid, |j, b| *at(j, &["meshes", "0", "primitives", "0", "targets", "0", "POSITION"]) = u(b.tp_2)),
        ("a target attribute that is text", Want::Invalid, |j, _| *at(j, &["meshes", "0", "primitives", "0", "targets", "0", "POSITION"]) = s("x")),
        ("targets that are an object", Want::Invalid, |j, _| *at(j, &["meshes", "0", "primitives", "0", "targets"]) = o(vec![])),
        ("a target of type VEC2", Want::Invalid, |j, b| *at(j, &["meshes", "0", "primitives", "0", "targets", "1", "POSITION"]) = u(b.vec2)),
        ("primitives with 2 and 0 targets", Want::Invalid, |j, _| {
            let mut p = at(j, &["meshes", "0", "primitives", "0"]).clone();
            if let Value::Object(f) = &mut p {
                f.retain(|(k, _)| k != "targets");
            }
            if let Value::Array(v) = at(j, &["meshes", "0", "primitives"]) {
                v.push(p);
            }
        }),
        ("an animation without samplers", Want::Invalid, |j, _| *at(j, &["animations", "0", "samplers"]) = a(vec![])),
        ("an animation without channels", Want::Invalid, |j, _| *at(j, &["animations", "0", "channels"]) = a(vec![])),
        ("the interpolation QUADRATIC", Want::Invalid, |j, _| *at(j, &["animations", "0", "samplers", "0", "interpolation"]) = s("QUADRATIC")),
        ("key times that go back", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "0", "input"]) = u(b.dec)),
        ("a key time below 0", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "0", "input"]) = u(b.neg)),
        ("two equal key times", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "0", "input"]) = u(b.eq)),
        ("key times of type VEC2", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "0", "input"]) = u(b.vec2)),
        ("key times as shorts", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "0", "input"]) = u(b.short_scalar)),
        ("a key time NaN", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "4", "input"]) = u(b.nan)),
        ("an output of type MAT4", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "0", "output"]) = u(b.mat4_1)),
        ("four values for three keys", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "0", "output"]) = u(b.vec3_4)),
        ("a channel's sampler that is not there", Want::Invalid, |j, _| *at(j, &["animations", "0", "channels", "0", "sampler"]) = u(17)),
        ("a channel's node that is not there", Want::Invalid, |j, _| *at(j, &["animations", "0", "channels", "0", "target", "node"]) = u(99)),
        ("a channel without a target", Want::Invalid, |j, _| {
            if let Value::Object(f) = at(j, &["animations", "0", "channels", "0"]) {
                f.retain(|(k, _)| k != "target");
            }
        }),
        ("a channel without a path", Want::Invalid, |j, _| {
            if let Value::Object(f) = at(j, &["animations", "0", "channels", "0", "target"]) {
                f.retain(|(k, _)| k != "path");
            }
        }),
        ("a rotation by a VEC3 sampler", Want::Invalid, |j, _| *at(j, &["animations", "0", "channels", "1", "sampler"]) = u(0)),
        ("weights on a node without morph targets", Want::Invalid, |j, _| *at(j, &["animations", "0", "channels", "4", "target", "node"]) = u(1)),
        ("two channels on one node and path", Want::Invalid, |j, _| *at(j, &["animations", "0", "channels", "5", "target", "node"]) = u(1)),
        ("a channel on a node with a matrix", Want::Invalid, |j, _| *at(j, &["animations", "0", "channels", "5", "target", "node"]) = u(6)),
        ("a translation as normalized bytes", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "0", "output"]) = u(b.ub_vec3)),
        ("an output accessor that is not there", Want::Invalid, |j, _| *at(j, &["animations", "0", "samplers", "0", "output"]) = u(999)),
        ("a sampler without input", Want::Invalid, |j, _| {
            if let Value::Object(f) = at(j, &["animations", "0", "samplers", "0"]) {
                f.retain(|(k, _)| k != "input");
            }
        }),
        ("a cubic spline with one value per key", Want::Invalid, |j, b| *at(j, &["animations", "0", "samplers", "5", "output"]) = u(b.vec3_3)),
        ("an animation that is a string", Want::Invalid, |j, _| *at(j, &["animations", "1"]) = s("x")),
        ("a sampler's count of 2 * 10^9 without a view", Want::Limit, |j, _| {
            if let Value::Array(v) = at(j, &["accessors"]) {
                v.push(o(vec![("componentType", Value::u64(FLOAT)), ("type", s("SCALAR")), ("count", Value::u64(2_000_000_000))]));
                let last = v.len() - 1;
                *at(j, &["animations", "0", "samplers", "0", "input"]) = u(last);
            }
        }),
    ];
    for (what, want, change) in cases {
        let mut j = sp.json.clone();
        change(&mut j, &bad);
        match load(&glb(&j, &sp.bin), &Limits::DEFAULT) {
            Ok(d) => {
                let kind = match &d.animation_error {
                    Some(Error::Invalid(_)) => Some(Want::Invalid),
                    Some(Error::Limit(_)) => Some(Want::Limit),
                    _ => None,
                };
                let empty = d.skins.is_empty() && d.animations.is_empty() && d.morphs.is_empty() && d.rigs.is_empty();
                // (a second primitive changes the mesh: compare the rest only then)
                let rest_same = base_parts(&d) == base_doc || what.starts_with("primitives with");
                let noted = d.notes.iter().any(|n| n.starts_with("skins, animations and morph targets were left out"));
                c.check(kind == Some(*want) && empty && rest_same && noted, || format!("{what}: {:?}, lists empty {empty}, the rest as before {rest_same}", d.animation_error));
            }
            Err(e) => {
                c.check(false, || format!("{what}: the whole file failed: {e}"));
            }
        }
    }
    // the limit of their numbers
    let file = glb(&sp.json, &sp.bin);
    let mut lim = Limits::DEFAULT;
    lim.animation_values = 50;
    let d = load(&file, &lim);
    c.check(d.as_ref().is_ok_and(|d| matches!(d.animation_error, Some(Error::Limit(_))) && d.animations.is_empty() && base_parts(d) == base_doc), || format!("animation_values 50"));
    lim.animation_values = 10_000;
    c.check(load(&file, &lim).is_ok_and(|d| d.animation_error.is_none()), || format!("animation_values 10 000"));
    // cut files: none loads, none panics; changed bytes: no panic
    let mut cut_ok = 0;
    let lens: Vec<usize> = (0..file.len()).filter(|k| *k < 400 || k % 7 == 0).collect();
    for &l in &lens {
        if load(&file[..l], &Limits::DEFAULT).is_err() {
            cut_ok += 1;
        }
    }
    c.check(cut_ok == lens.len(), || format!("cut files: {cut_ok} of {} refused", lens.len()));
    let mut r = Rng::new(11);
    let (mut loaded, mut errs, mut anim_errs) = (0, 0, 0);
    let rounds = c.n(1500);
    for _ in 0..rounds {
        let mut f = file.clone();
        for _ in 0..1 + r.below(6) {
            let k = r.below(f.len());
            f[k] = r.next_u64() as u8;
        }
        match load(&f, &Limits::DEFAULT) {
            Ok(d) => {
                loaded += 1;
                if d.animation_error.is_some() {
                    anim_errs += 1;
                }
                // whatever loaded converts without a panic
                for s in 0..d.skins.len() {
                    if let Ok(rig) = Rig::from_skin(&d, s) {
                        for a in 0..d.animations.len() {
                            if let Ok((clip, _)) = rig.clip(&d, a) {
                                let mut p = rig.skeleton.rest_pose();
                                clip.sample(&rig.skeleton, 0.3, Wrap::Loop, &mut p);
                            }
                        }
                    }
                }
            }
            Err(_) => errs += 1,
        }
    }
    crate::out(&format!("  broken: {} rules, {} cut files, {rounds} changed files: {loaded} load ({anim_errs} without their animations), {errs} errors, no panic\n", cases.len(), lens.len()));
    c.check(loaded + errs == rounds, || format!("changed files"));
}

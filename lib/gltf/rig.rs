// rig -- (G7i) skins, animations and morph targets of a glTF file: read as strictly as the rest (every index, count
// and number checked, the values limited by Limits::animation_values before they are allocated), but apart from it:
// read.rs keeps the Document it read before G7i when this part fails, with the error in Document::animation_error.
//
//   Skin          joints (nodes, each once), one inverse bind matrix per joint (the identity without the accessor),
//                 the skeleton root (a joint or an ancestor of every joint)
//   Animation     samplers (key times: finite, 0 or more, strictly increasing; values as the file holds them,
//                 normalized integers of rotations and weights as glTF maps them to -1 ..= 1 / 0 ..= 1) and channels
//                 (a node's translation, rotation, scale or morph weights; one channel per node and path)
//   Morph         a mesh's morph targets per primitive (positions and normals per vertex of Primitive, so flat
//                 normals' split vertices too), its default weights; read, not applied
//   NodeRig       a node's skin and its own morph weights
//   VertexSkin    (GAME2 wave 2a) a primitive's JOINTS_n and WEIGHTS_n: four joints and weights per vertex and set (sets 0,
//                 1, ... up to SKIN_SETS_MAX, as the file has them), the joints checked against the skin of every node that
//                 draws the mesh, the weights not negative and normalised over all sets of a vertex; read after the rest of
//                 this part (read_vertex_skins) and apart from it: when they break a rule, Document::vertex_skin_error says so
//                 and the skins, animations and morph targets stay as they were read before wave 2a
//
// The sampler's values are not changed (no normalising of rotations): what the file says, read back exactly.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use formats::json::Value;

use crate::read::{Ctx, MorphSrc, arr, index, need, text};
use crate::{Document, Error, Result, invalid};

const FLOAT: u64 = 5126;
const UBYTE: u64 = 5121;
const USHORT: u64 = 5123;
const BYTE: u64 = 5120;
const SHORT: u64 = 5122;

/// the component types glTF allows for rotations and weights: float and the normalized integers
const ROTATION_TYPES: &[(u64, bool)] = &[(FLOAT, false), (BYTE, true), (UBYTE, true), (SHORT, true), (USHORT, true)];

/// (G7i) a skin: the joints a skinned mesh hangs on
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skin {
    pub name: String,
    /// the joints: nodes of the file, each once
    pub joints: Vec<usize>,
    /// one per joint: the inverse of the joint's world matrix when the mesh was bound to it, column-major (the
    /// identity where the file has none)
    pub inverse_bind: Vec<[f64; 16]>,
    /// the file's skeleton root: a joint, or an ancestor of every joint
    pub skeleton: Option<usize>,
}

/// (G7i) what a channel moves
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AnimPath {
    /// the node's translation (3 numbers per value)
    Translation,
    /// its rotation, a quaternion x, y, z, w (4)
    Rotation,
    /// its scale (3)
    Scale,
    /// the morph weights of its mesh (one per target)
    Weights,
}

/// (G7i) how a sampler fills the time between two keys (glTF's Appendix "Interpolation")
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpolation {
    /// the value of the key before
    Step,
    /// straight; rotations by spherical linear interpolation
    Linear,
    /// a cubic Hermite spline with an in-tangent and an out-tangent per key
    CubicSpline,
}

/// (G7i) the keys of an animation: times and values
#[derive(Clone, Debug, PartialEq)]
pub struct AnimSampler {
    pub interpolation: Interpolation,
    /// the key times in seconds: finite, 0 or more, strictly increasing
    pub times: Vec<f32>,
    /// the values, `width` numbers each: per key one value, with CubicSpline three (in-tangent, value, out-tangent);
    /// a sampler of morph weights has one value per target and key (per key: target 0, 1, ...)
    pub values: Vec<f32>,
    /// numbers per value: 3 (VEC3), 4 (VEC4), 1 (SCALAR)
    pub width: usize,
}

impl AnimSampler {
    /// the number of keys
    pub fn keys(&self) -> usize {
        self.times.len()
    }

    /// the last key time (0 without keys)
    pub fn end(&self) -> f32 {
        self.times.last().copied().unwrap_or(0.0)
    }
}

/// (G7i) a channel: which sampler moves what of which node
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    /// the sampler of the same animation
    pub sampler: usize,
    /// the node it moves; None: the file names none (an extension's target), it moves nothing
    pub node: Option<usize>,
    pub path: AnimPath,
}

/// (G7i) an animation: channels driven by samplers
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Animation {
    pub name: String,
    pub channels: Vec<Channel>,
    pub samplers: Vec<AnimSampler>,
}

impl Animation {
    /// how long it runs: the latest key time of its samplers (glTF starts every animation at 0)
    pub fn duration(&self) -> f32 {
        self.samplers.iter().map(AnimSampler::end).fold(0.0, |a, b| if b > a { b } else { a })
    }
}

/// (G7i) what a morph target adds to the vertices of one primitive (empty: nothing to that attribute)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MorphTarget {
    /// one displacement per vertex of the Primitive
    pub positions: Vec<[f32; 3]>,
    /// one normal displacement per vertex of the Primitive
    pub normals: Vec<[f32; 3]>,
}

/// (G7i) the morph targets of a mesh: read, not applied (render3d draws the base shape)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Morph {
    pub mesh: usize,
    /// the mesh's default weights, one per target (zeros where the file has none)
    pub weights: Vec<f32>,
    /// per primitive of Mesh::primitives (in its order), per target
    pub targets: Vec<Vec<MorphTarget>>,
}

/// (G7i) a node's part in skinning and morphing
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeRig {
    pub node: usize,
    /// the skin its mesh is bound to
    pub skin: Option<usize>,
    /// its own morph weights (empty: the mesh's)
    pub weights: Vec<f32>,
}

impl Document {
    /// (G7i) the skin of a node's mesh
    pub fn skin_of(&self, node: usize) -> Option<usize> {
        self.rig_of(node).and_then(|r| r.skin)
    }

    /// (G7i) a node's skin and morph weights, if it has either
    pub fn rig_of(&self, node: usize) -> Option<&NodeRig> {
        self.rigs.binary_search_by(|r| r.node.cmp(&node)).ok().map(|i| &self.rigs[i])
    }

    /// (G7i) a mesh's morph targets, if it has some
    pub fn morph_of(&self, mesh: usize) -> Option<&Morph> {
        self.morphs.binary_search_by(|m| m.mesh.cmp(&mesh)).ok().map(|i| &self.morphs[i])
    }
}

/// (GAME2 wave 2a) the most sets of joints and weights (JOINTS_0 .. JOINTS_3) a primitive may have: 16 joints per vertex
pub const SKIN_SETS_MAX: usize = 4;

/// (GAME2 wave 2a) the joints and weights of a primitive's vertices (JOINTS_n and WEIGHTS_n), for skinning (render3d's skinned
/// meshes take the four strongest: strongest)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VertexSkin {
    pub mesh: usize,
    /// its place in Mesh::primitives
    pub primitive: usize,
    /// the sets of four (JOINTS_0 with WEIGHTS_0, then _1, ...): 1 ..= SKIN_SETS_MAX
    pub sets: usize,
    /// per vertex of the Primitive and set four joints, places in the joints of the skin of the node that draws it: vertex
    /// v's set k at v * sets + k (flat normals' split vertices have their file vertex's)
    pub joints: Vec<[u16; 4]>,
    /// their weights, not negative, normalised: a vertex's weights over all its sets sum to 1 (to f32's rounding)
    pub weights: Vec<[f32; 4]>,
}

impl VertexSkin {
    /// the vertices (of the Primitive)
    pub fn vertices(&self) -> usize {
        self.joints.len() / self.sets.max(1)
    }

    /// a vertex's four strongest joints with their weights, normalised again to sum to 1: what a skinned mesh of four joints
    /// per vertex draws.  A joint named twice counts with the sum of its weights; the stronger first, of equal ones the
    /// lower joint; places beyond the joints that have weight hold joint 0 with weight 0
    pub fn strongest(&self, v: usize) -> ([u16; 4], [f32; 4]) {
        let mut all: Vec<(u16, f64)> = Vec::with_capacity(4 * self.sets);
        for k in 0..self.sets {
            let (j, w) = (self.joints.get(v * self.sets + k).copied().unwrap_or([0; 4]), self.weights.get(v * self.sets + k).copied().unwrap_or([0.0; 4]));
            for i in 0..4 {
                if w[i] > 0.0 {
                    match all.iter_mut().find(|x| x.0 == j[i]) {
                        Some(x) => x.1 += w[i] as f64,
                        None => all.push((j[i], w[i] as f64)),
                    }
                }
            }
        }
        all.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
        all.truncate(4);
        let sum = all.iter().fold(0.0, |a, x| a + x.1);
        let (mut j, mut w) = ([0u16; 4], [0f32; 4]);
        for (i, x) in all.iter().enumerate() {
            j[i] = x.0;
            w[i] = if sum > 0.0 { (x.1 / sum) as f32 } else { 0.0 };
        }
        (j, w)
    }
}

impl Document {
    /// (GAME2 wave 2a) the joints and weights of a primitive (mesh, its place in Mesh::primitives), if it has them
    pub fn vertex_skin(&self, mesh: usize, primitive: usize) -> Option<&VertexSkin> {
        self.vertex_skins.binary_search_by(|s| (s.mesh, s.primitive).cmp(&(mesh, primitive))).ok().map(|i| &self.vertex_skins[i])
    }
}

/// what this part reads
pub(crate) struct Rigging {
    pub skins: Vec<Skin>,
    pub animations: Vec<Animation>,
    pub morphs: Vec<Morph>,
    pub rigs: Vec<NodeRig>,
}

/// numbers read against Limits::animation_values
struct Budget {
    used: u64,
    max: u64,
}

impl Budget {
    /// elements of `width` numbers still allowed
    fn room(&self, width: usize) -> u64 {
        (self.max - self.used) / width.max(1) as u64
    }

    fn take(&mut self, n: u64) -> Result<()> {
        self.used = self.used.saturating_add(n);
        if self.used > self.max {
            return Err(Error::Limit(format!("skins, animations and morph targets of more than {} numbers", self.max)));
        }
        Ok(())
    }
}

/// a number array of finite values (None: absent)
fn number_list(v: &Value, key: &str, what: &str) -> Result<Option<Vec<f32>>> {
    let Some(x) = v.get(key) else { return Ok(None) };
    let Some(a) = x.as_array() else { return invalid(format!("{what}.{key}: not an array")) };
    let mut out = Vec::with_capacity(a.len());
    for (i, e) in a.iter().enumerate() {
        match e {
            Value::Number(n) => match n.as_str().parse::<f64>() {
                Ok(f) if f.is_finite() => out.push(f as f32),
                _ => return invalid(format!("{what}.{key}[{i}]: not a finite number")),
            },
            _ => return invalid(format!("{what}.{key}[{i}]: not a number")),
        }
    }
    Ok(Some(out))
}

/// skins, morph targets, the nodes' skins and weights, animations of the file read into doc (which has the rest)
/// (the sources of primitives with morph targets, and (GAME2 wave 2a) with joints and weights: read.rs's, for both readers)
pub(crate) fn read(cx: &mut Ctx, doc: &Document, src: &[MorphSrc]) -> Result<Rigging> {
    let root = cx.root;
    let mut budget = Budget { used: 0, max: cx.limits.animation_values };
    let skins = read_skins(cx, root, doc, &mut budget)?;
    let morphs = read_morphs(cx, root, doc, src, &mut budget)?;
    let rigs = read_node_rigs(root, doc, skins.len(), &morphs)?;
    let animations = read_animations(cx, root, doc, &morphs, &mut budget)?;
    Ok(Rigging { skins, animations, morphs, rigs })
}

/// (GAME2 wave 2a) the joints and weights of the primitives, after the rest of this part (doc has its skins and rigs): their
/// numbers in a budget of their own (Limits::animation_values), the joints checked against the skins of the nodes that draw
/// each mesh
pub(crate) fn read_vertex(cx: &mut Ctx, doc: &Document, src: &[MorphSrc]) -> Result<Vec<VertexSkin>> {
    let mut budget = Budget { used: 0, max: cx.limits.animation_values };
    let root = cx.root;
    let v = read_vertex_skins(cx, root, src, &mut budget)?;
    check_joints(doc, &doc.skins, &doc.rigs, &v)?;
    Ok(v)
}

/// (GAME2 wave 2a) JOINTS_n and WEIGHTS_n of the primitives that have them: sets from 0 up, each joints and weights together,
/// as many as the file's vertices; joints VEC4 of unsigned bytes or shorts, weights VEC4 of floats or normalised unsigned
/// bytes or shorts, not negative, a vertex's weights over all sets not all 0 (normalised to sum to 1)
fn read_vertex_skins(cx: &mut Ctx, root: &Value, src: &[MorphSrc], budget: &mut Budget) -> Result<Vec<VertexSkin>> {
    let mut out = Vec::new();
    for s in src.iter().filter(|s| s.skin) {
        let w = format!("mesh {} primitive {}", s.mesh, s.file);
        let Some(attrs) = arr(root, "meshes").get(s.mesh).and_then(|m| arr(m, "primitives").get(s.file)).and_then(|p| p.get("attributes")) else {
            return invalid(format!("{w}: no attributes"));
        };
        let acc = |name: &str| -> Result<Option<usize>> {
            match attrs.get(name) {
                None => Ok(None),
                Some(v) => match v.as_u64().and_then(|u| usize::try_from(u).ok()) {
                    Some(a) => Ok(Some(a)),
                    None => invalid(format!("{w}: attribute {name} is not an accessor index")),
                },
            }
        };
        // the sets: JOINTS_k and WEIGHTS_k together, from 0 up without a gap
        let mut sets = 0usize;
        let mut file_j: Vec<Vec<f32>> = Vec::new();
        let mut file_w: Vec<Vec<f32>> = Vec::new();
        let names = attrs.as_object().map_or(0, |o| o.iter().filter(|(k, _)| crate::read::skin_attribute(k)).count());
        loop {
            let (jn, wn) = (format!("JOINTS_{sets}"), format!("WEIGHTS_{sets}"));
            let (ja, wa) = (acc(&jn)?, acc(&wn)?);
            let (ja, wa) = match (ja, wa) {
                (None, None) => break,
                (Some(j), Some(x)) => (j, x),
                _ => return invalid(format!("{w}: {jn} and {wn} come together")),
            };
            if sets == SKIN_SETS_MAX {
                return Err(Error::Unsupported(format!("{w}: more than {SKIN_SETS_MAX} sets of joints and weights")));
            }
            let j = cx.read_floats_max(ja, "VEC4", 4, &[(UBYTE, false), (USHORT, false)], &format!("{w} {jn}"), budget.room(8))?;
            budget.take(j.len() as u64)?;
            let x = cx.read_floats_max(wa, "VEC4", 4, &[(FLOAT, false), (UBYTE, true), (USHORT, true)], &format!("{w} {wn}"), budget.room(8))?;
            budget.take(x.len() as u64)?;
            if j.len() / 4 != s.vertices || x.len() / 4 != s.vertices {
                return invalid(format!("{w}: {jn} or {wn} not one per vertex ({} vertices)", s.vertices));
            }
            if x.iter().any(|&v| v < 0.0) {
                return invalid(format!("{w}: a negative weight in {wn}"));
            }
            file_j.push(j);
            file_w.push(x);
            sets += 1;
        }
        // (every JOINTS_n and WEIGHTS_n was a set's: none beyond a gap)
        if names != 2 * sets {
            return invalid(format!("{w}: joints and weights not in sets from 0 up (JOINTS_0 and WEIGHTS_0, then _1, ...)"));
        }
        // normalised per file vertex over all sets
        let n = s.vertices;
        let mut norm_w: Vec<[f32; 4]> = vec![[0.0; 4]; n * sets];
        let mut joints: Vec<[u16; 4]> = vec![[0; 4]; n * sets];
        for v in 0..n {
            let mut sum = 0.0f64;
            for k in 0..sets {
                for i in 0..4 {
                    sum += file_w[k][v * 4 + i] as f64;
                }
            }
            if sum <= 0.0 {
                return invalid(format!("{w}: vertex {v}: its weights are all 0"));
            }
            for k in 0..sets {
                for i in 0..4 {
                    norm_w[v * sets + k][i] = (file_w[k][v * 4 + i] as f64 / sum) as f32;
                    joints[v * sets + k][i] = file_j[k][v * 4 + i] as u16;
                }
            }
        }
        // per vertex of the primitive (flat normals: their file vertex's)
        let (joints, weights) = match &s.flat {
            Some(map) => {
                let mut j = Vec::with_capacity(map.len() * sets);
                let mut x = Vec::with_capacity(map.len() * sets);
                for &f in map {
                    for k in 0..sets {
                        j.push(joints[f as usize * sets + k]);
                        x.push(norm_w[f as usize * sets + k]);
                    }
                }
                (j, x)
            }
            None => (joints, norm_w),
        };
        out.push(VertexSkin { mesh: s.mesh, primitive: s.kept, sets, joints, weights });
    }
    out.sort_by(|a, b| (a.mesh, a.primitive).cmp(&(b.mesh, b.primitive)));
    Ok(out)
}

/// (GAME2 wave 2a) the joints of a mesh's vertices are places in the joints of the skin of every node that draws it
fn check_joints(doc: &Document, skins: &[Skin], rigs: &[NodeRig], vs: &[VertexSkin]) -> Result<()> {
    for r in rigs {
        let (Some(s), Some(m)) = (r.skin, doc.nodes.get(r.node).and_then(|n| n.mesh)) else { continue };
        let count = skins.get(s).map_or(0, |k| k.joints.len());
        for v in vs.iter().filter(|v| v.mesh == m) {
            if let Some(bad) = v.joints.iter().flatten().find(|&&j| j as usize >= count) {
                return invalid(format!("node {}: mesh {m} names joint {bad}, its skin {s} has {count}", r.node));
            }
        }
    }
    Ok(())
}

fn read_skins(cx: &mut Ctx, root: &Value, doc: &Document, budget: &mut Budget) -> Result<Vec<Skin>> {
    let nodes = doc.nodes.len();
    let list = arr(root, "skins");
    let mut out = Vec::new();
    // the skin that took each node last (its index + 1): joints unique per skin, one array for every skin
    let mut taken = vec![0u32; nodes];
    for (i, s) in list.iter().enumerate() {
        let w = format!("skin {i}");
        if s.as_object().is_none() {
            return invalid(format!("{w}: not an object"));
        }
        let mark = i as u32 + 1;
        let js = match s.get("joints").and_then(|j| j.as_array()) {
            Some(a) if !a.is_empty() => a,
            _ => return invalid(format!("{w}: no joints")),
        };
        let mut joints = Vec::with_capacity(js.len().min(nodes));
        for j in js {
            match j.as_u64().and_then(|u| usize::try_from(u).ok()) {
                Some(n) if n < nodes && taken[n] != mark => {
                    taken[n] = mark;
                    joints.push(n);
                }
                _ => return invalid(format!("{w}: a joint that is no node, or twice")),
            }
        }
        let skeleton = index(s, "skeleton", &w)?;
        if let Some(k) = skeleton {
            if k >= nodes {
                return invalid(format!("{w}: no skeleton node {k}"));
            }
            // a joint or an ancestor of every joint (the nodes are a forest: each walk ends at a root)
            for &j in &joints {
                let mut at = Some(j);
                while let Some(n) = at {
                    if n == k {
                        break;
                    }
                    at = doc.nodes[n].parent;
                }
                if at.is_none() {
                    return invalid(format!("{w}: the skeleton node {k} is no ancestor of joint {j}"));
                }
            }
        }
        let inverse_bind = match index(s, "inverseBindMatrices", &w)? {
            None => vec![crate::IDENTITY; joints.len()],
            Some(a) => {
                let m = cx.read_floats_max(a, "MAT4", 16, &[(FLOAT, false)], &w, budget.room(16))?;
                budget.take(m.len() as u64)?;
                let count = m.len() / 16;
                if count < joints.len() {
                    return invalid(format!("{w}: {count} inverse bind matrices for {} joints", joints.len()));
                }
                if count > joints.len() {
                    cx.note(String::from("inverse bind matrices beyond a skin's joints are ignored"));
                }
                (0..joints.len()).map(|k| core::array::from_fn(|e| m[k * 16 + e] as f64)).collect()
            }
        };
        out.push(Skin { name: text(s, "name"), joints, inverse_bind, skeleton });
    }
    Ok(out)
}

/// the number of morph targets of a file mesh (all its primitives must have the same)
fn target_count(m: &Value, w: &str) -> Result<usize> {
    let mut count: Option<usize> = None;
    for (pi, p) in arr(m, "primitives").iter().enumerate() {
        let n = match p.get("targets") {
            None => 0,
            Some(t) => match t.as_array() {
                Some(a) => a.len(),
                None => return invalid(format!("{w} primitive {pi}: targets is not an array")),
            },
        };
        match count {
            None => count = Some(n),
            Some(c) if c != n => return invalid(format!("{w}: primitives with {c} and {n} morph targets")),
            _ => {}
        }
    }
    Ok(count.unwrap_or(0))
}

fn read_morphs(cx: &mut Ctx, root: &Value, doc: &Document, src: &[MorphSrc], budget: &mut Budget) -> Result<Vec<Morph>> {
    let mut out = Vec::new();
    for (mi, m) in arr(root, "meshes").iter().enumerate() {
        let w = format!("mesh {mi}");
        let n = target_count(m, &w)?;
        let weights = number_list(m, "weights", &w)?;
        if weights.as_ref().is_some_and(|v| v.len() != n) {
            return invalid(format!("{w}: {} weights for {n} morph targets", weights.as_ref().map_or(0, |v| v.len())));
        }
        if n == 0 {
            continue;
        }
        let kept = doc.meshes.get(mi).map_or(0, |x| x.primitives.len());
        let mut targets: Vec<Vec<MorphTarget>> = vec![Vec::new(); kept];
        let prims = arr(m, "primitives");
        for s in src.iter().filter(|s| s.mesh == mi && s.morph) {
            let wp = format!("{w} primitive {}", s.file);
            let Some(list) = prims.get(s.file).and_then(|p| p.get("targets")).and_then(|t| t.as_array()) else {
                return invalid(format!("{wp}: no targets"));
            };
            let mut per = Vec::with_capacity(list.len());
            for (ti, t) in list.iter().enumerate() {
                let wt = format!("{wp} target {ti}");
                let Some(attrs) = t.as_object() else { return invalid(format!("{wt}: not an object")) };
                let mut target = MorphTarget::default();
                for (k, v) in attrs {
                    let Some(a) = v.as_u64().and_then(|u| usize::try_from(u).ok()) else {
                        return invalid(format!("{wt}: attribute {} is not an accessor index", crate::short(k)));
                    };
                    let slot = match k.as_str() {
                        "POSITION" => &mut target.positions,
                        "NORMAL" => &mut target.normals,
                        _ => {
                            cx.note(format!("the morph target attribute {} is not read", crate::short(k)));
                            continue;
                        }
                    };
                    let f = cx.read_floats_max(a, "VEC3", 3, &[(FLOAT, false)], &wt, budget.room(3))?;
                    budget.take(f.len() as u64)?;
                    if f.len() / 3 != s.vertices {
                        return invalid(format!("{wt}: {} values of {k} for {} vertices", f.len() / 3, s.vertices));
                    }
                    let at = |i: usize| [f[i * 3], f[i * 3 + 1], f[i * 3 + 2]];
                    *slot = match &s.flat {
                        // (the indices were checked against the vertex count when the primitive was read)
                        Some(map) => map.iter().map(|&i| at(i as usize)).collect(),
                        None => (0..s.vertices).map(at).collect(),
                    };
                }
                per.push(target);
            }
            if let Some(slot) = targets.get_mut(s.kept) {
                *slot = per;
            }
        }
        out.push(Morph { mesh: mi, weights: weights.unwrap_or_else(|| vec![0.0; n]), targets });
    }
    Ok(out)
}

fn read_node_rigs(root: &Value, doc: &Document, skins: usize, morphs: &[Morph]) -> Result<Vec<NodeRig>> {
    let mut out = Vec::new();
    for (ni, v) in arr(root, "nodes").iter().enumerate() {
        let w = format!("node {ni}");
        let mesh = doc.nodes.get(ni).and_then(|n| n.mesh);
        let skin = index(v, "skin", &w)?;
        if let Some(s) = skin {
            if s >= skins {
                return invalid(format!("{w}: no skin {s}"));
            }
            if mesh.is_none() {
                return invalid(format!("{w}: a skin without a mesh"));
            }
        }
        let weights = number_list(v, "weights", &w)?.unwrap_or_default();
        if !weights.is_empty() {
            let n = mesh.and_then(|m| morphs.iter().find(|x| x.mesh == m)).map_or(0, |x| x.weights.len());
            if weights.len() != n {
                return invalid(format!("{w}: {} weights for {n} morph targets of its mesh", weights.len()));
            }
        }
        if skin.is_some() || !weights.is_empty() {
            out.push(NodeRig { node: ni, skin, weights });
        }
    }
    Ok(out)
}

fn read_animations(cx: &mut Ctx, root: &Value, doc: &Document, morphs: &[Morph], budget: &mut Budget) -> Result<Vec<Animation>> {
    let json_nodes = arr(root, "nodes");
    let mut out = Vec::new();
    for (ai, a) in arr(root, "animations").iter().enumerate() {
        let w = format!("animation {ai}");
        if a.as_object().is_none() {
            return invalid(format!("{w}: not an object"));
        }
        let ss = arr(a, "samplers");
        let cs = arr(a, "channels");
        if ss.is_empty() || cs.is_empty() {
            return invalid(format!("{w}: no samplers or no channels"));
        }
        let mut samplers = Vec::with_capacity(ss.len());
        for (si, s) in ss.iter().enumerate() {
            let ws = format!("{w} sampler {si}");
            let interpolation = match s.get("interpolation").map(|v| v.as_str()) {
                None | Some(Some("LINEAR")) => Interpolation::Linear,
                Some(Some("STEP")) => Interpolation::Step,
                Some(Some("CUBICSPLINE")) => Interpolation::CubicSpline,
                _ => return invalid(format!("{ws}.interpolation: LINEAR, STEP or CUBICSPLINE")),
            };
            let times = cx.read_floats_max(need(s, "input", &ws)?, "SCALAR", 1, &[(FLOAT, false)], &ws, budget.room(1))?;
            budget.take(times.len() as u64)?;
            if times[0] < 0.0 {
                return invalid(format!("{ws}: a key time below 0"));
            }
            if times.windows(2).any(|p| !(p[1] > p[0])) {
                return invalid(format!("{ws}: key times that do not increase"));
            }
            let out_acc = need(s, "output", &ws)?;
            let kind = arr(root, "accessors").get(out_acc).and_then(|x| x.get("type")).and_then(|t| t.as_str()).unwrap_or("");
            let (width, types): (usize, &[(u64, bool)]) = match kind {
                "VEC3" => (3, &[(FLOAT, false)]),
                "VEC4" => (4, ROTATION_TYPES),
                "SCALAR" => (1, ROTATION_TYPES),
                _ => return invalid(format!("{ws}: an output accessor of type {:?} (VEC3, VEC4 or SCALAR)", crate::short(kind))),
            };
            let values = cx.read_floats_max(out_acc, kind, width, types, &ws, budget.room(width))?;
            budget.take(values.len() as u64)?;
            let per_key = if interpolation == Interpolation::CubicSpline { 3 } else { 1 };
            // values per key and width: weights hold one per target, checked with the channel
            let elems = values.len() / width;
            if elems % (times.len() * per_key) != 0 || (width != 1 && elems != times.len() * per_key) {
                return invalid(format!("{ws}: {elems} output values for {} keys", times.len()));
            }
            samplers.push(AnimSampler { interpolation, times, values, width });
        }
        let mut channels = Vec::with_capacity(cs.len());
        for (ci, c) in cs.iter().enumerate() {
            let wc = format!("{w} channel {ci}");
            let sampler = need(c, "sampler", &wc)?;
            let Some(sm) = samplers.get(sampler) else { return invalid(format!("{wc}: no sampler {sampler}")) };
            let Some(t) = c.get("target").filter(|t| t.as_object().is_some()) else { return invalid(format!("{wc}: no target")) };
            let node = index(t, "node", &wc)?;
            if node.is_some_and(|n| n >= doc.nodes.len()) {
                return invalid(format!("{wc}: no node {}", node.unwrap_or(0)));
            }
            let path = match t.get("path").and_then(|p| p.as_str()) {
                Some("translation") => AnimPath::Translation,
                Some("rotation") => AnimPath::Rotation,
                Some("scale") => AnimPath::Scale,
                Some("weights") => AnimPath::Weights,
                Some(p) => {
                    // (KHR_animation_pointer's "pointer" and other extensions' paths: not required, so not needed)
                    cx.note(format!("animation channels with the path {} are left out", crate::short(p)));
                    continue;
                }
                None => return invalid(format!("{wc}: no path")),
            };
            let per_key = if sm.interpolation == Interpolation::CubicSpline { 3 } else { 1 };
            let need_width = match path {
                AnimPath::Translation | AnimPath::Scale => 3,
                AnimPath::Rotation => 4,
                AnimPath::Weights => 1,
            };
            if sm.width != need_width {
                return invalid(format!("{wc}: a sampler of {} numbers per value for {path:?}", sm.width));
            }
            if let Some(n) = node {
                if path == AnimPath::Weights {
                    let targets = doc.nodes[n].mesh.and_then(|m| morphs.iter().find(|x| x.mesh == m)).map_or(0, |x| x.weights.len());
                    if targets == 0 || sm.values.len() != sm.times.len() * per_key * targets {
                        return invalid(format!("{wc}: {} weights for {} keys of a mesh with {targets} morph targets", sm.values.len(), sm.times.len()));
                    }
                } else if json_nodes.get(n).is_some_and(|x| x.get("matrix").is_some()) {
                    return invalid(format!("{wc}: node {n} has a matrix (an animated node has translation, rotation and scale)"));
                }
                if channels.iter().any(|x: &Channel| x.node == Some(n) && x.path == path) {
                    return invalid(format!("{wc}: node {n} {path:?} has a channel already"));
                }
            } else {
                cx.note(String::from("animation channels without a node move nothing"));
            }
            channels.push(Channel { sampler, node, path });
        }
        out.push(Animation { name: text(a, "name"), channels, samplers });
    }
    Ok(out)
}

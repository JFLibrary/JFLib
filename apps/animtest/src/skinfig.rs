// skinfig -- (GAME2 wave 2a) a smooth figure for render3d's skinning on the GPU, driven by the demo's clips through
// lib/game_render3d's SkinnedFigure.  Game 2's real figures are modelled later (lib/geom, modeltool); this one shows the
// technique: the demo skeleton (16 bones) and four more (neck, two toes, a jaw), or with forty more (three bones per finger,
// ten of the face: 60 joints); a body of tapered tubes with round ends and of ellipsoids that blend into each other at the
// joints; per vertex the four nearest of its shape's bones, weighted by 1 / (d^2 + 4e-4)^2 of the distance to each bone's
// segment.
//
//   animtest --test skin            the group "skin": joint_palette against 4 x 4 products (refs.rs), skin_bones of a glTF
//                                   rig, the figure walking on the GPU (its posed vertices read back against linear blend
//                                   skinning written here, its instances' transforms, remove)
//   animtest --skin-pictures DIR    the smooth figure walking and running (side and front), close views, the rigid-part figure
//                                   beside it; PNG files
//   animtest --bench-skin [--runs N] [--res WxH]   100 figures of about 20 000 triangles and 60 joints, 300 of about 4 000 and
//                                   20 joints, walking: CPU (posing, joints, prepare, record) and GPU per frame, against the
//                                   same meshes without skinning

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use anim::{Bone, Pose, Quat, Skeleton, Transform, Vec3, Wrap};
use game_render3d::{SkinnedFigure, SkinnedPart, joint_palette};
use gpu::*;
use physics::math::{cos, sin, sqrt};
use render3d::{Camera, Instance, Material, MaterialId, MeshData, MeshId, Renderer, RendererDesc, Scene, Shadows, SkinData, Sun};

use crate::figure::{self, FOOT_L, FOOT_R, HAND_L, HAND_R, HEAD, LOWER_ARM_L, LOWER_ARM_R, LOWER_LEG_L, LOWER_LEG_R, PELVIS, TORSO, UPPER_ARM_L, UPPER_ARM_R,
                    UPPER_LEG_L, UPPER_LEG_R};
use crate::pictures::{self, Off};
use crate::refs;
use crate::{Ctx, Rng, out};

pub const NECK: usize = 16;
pub const TOE_L: usize = 17;
pub const TOE_R: usize = 18;
pub const JAW: usize = 19;
/// (the detailed figure) the first finger bone: per hand five fingers of three bones (left hand first), then ten of the face
pub const FINGERS: usize = 20;
pub const FACE: usize = 50;

const TAU: f64 = core::f64::consts::TAU;

/// how fine the figure is
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detail {
    /// 20 joints, about 4 000 triangles: a crowd
    Crowd,
    /// 20 joints, about 9 000 triangles: the pictures
    Picture,
    /// 60 joints (fingers, face), about 20 000 triangles: the measurement
    Full,
}

/// the skeleton: the demo's 16 bones, neck, toes, jaw; with Detail::Full fingers and face
pub fn skeleton(d: Detail) -> Skeleton {
    let mut bones: Vec<Bone> = figure::skeleton().bones().to_vec();
    bones.push(Bone::new("neck", Some(TORSO), Transform::at(Vec3::new(0.0, 0.44, 0.0))));
    bones.push(Bone::new("toe_l", Some(FOOT_L), Transform::at(Vec3::new(0.0, -0.05, 0.12))));
    bones.push(Bone::new("toe_r", Some(FOOT_R), Transform::at(Vec3::new(0.0, -0.05, 0.12))));
    bones.push(Bone::new("jaw", Some(HEAD), Transform::at(Vec3::new(0.0, 0.08, 0.04))));
    if d == Detail::Full {
        for (hand, side) in [(HAND_L, 1.0), (HAND_R, -1.0)] {
            for f in 0..5 {
                let first = bones.len();
                // four fingers across the hand, the thumb forward and to the inside
                let at = if f == 0 { Vec3::new(-side * 0.01, -0.035, 0.035) } else { Vec3::new(side * (0.012 - 0.008 * f as f64), -0.085, 0.01 - 0.007 * f as f64) };
                let len = if f == 0 { 0.03 } else { 0.033 - 0.003 * (f as f64 - 2.0).abs() };
                bones.push(Bone::new("finger", Some(hand), Transform::at(at)));
                bones.push(Bone::new("finger", Some(first), Transform::at(Vec3::new(0.0, -len, 0.0))));
                bones.push(Bone::new("finger", Some(first + 1), Transform::at(Vec3::new(0.0, -len * 0.8, 0.0))));
            }
        }
        // the face: eyes, brows, cheeks, the lips, the nose, the chin
        for p in [[0.04, 0.17, 0.1], [-0.04, 0.17, 0.1], [0.045, 0.21, 0.1], [-0.045, 0.21, 0.1], [0.06, 0.12, 0.08], [-0.06, 0.12, 0.08], [0.0, 0.085, 0.11],
                  [0.0, 0.065, 0.105], [0.0, 0.14, 0.12], [0.0, 0.04, 0.09]] {
            bones.push(Bone::new("face", Some(HEAD), Transform::at(Vec3::new(p[0], p[1], p[2]))));
        }
    }
    Skeleton::new(bones).expect("the smooth figure's skeleton")
}

/// the model placements of the extra bones from the demo skeleton's (16), at rest relative to their parents; the fingers
/// curl by `curl` (radians per bone about x)
pub fn extend(sk: &Skeleton, model16: &[Transform], curl: f64, out: &mut Vec<Transform>) {
    out.clear();
    out.extend_from_slice(&model16[..16.min(model16.len())]);
    for b in 16..sk.len() {
        let bone = &sk.bones()[b];
        let p = bone.parent.and_then(|p| out.get(p).copied()).unwrap_or(Transform::IDENTITY);
        let mut local = bone.rest;
        if (FINGERS..FACE).contains(&b) {
            local.rot = local.rot.mul(Quat::from_axis_angle(Vec3::X, curl));
        }
        out.push(p.mul(&local));
    }
}

/// a part of the body: its colour (sRGB), mesh data, four joints and weights per vertex
pub struct BodyPart {
    pub name: &'static str,
    pub color: [f64; 3],
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub idx: Vec<u32>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}

impl BodyPart {
    pub fn mesh(&self) -> MeshData<'_> {
        MeshData { positions: &self.pos, normals: &self.nrm, uvs: &self.uv, indices: &self.idx }
    }

    pub fn triangles(&self) -> usize {
        self.idx.len() / 3
    }
}

/// a bone's segment at rest (model space): its origin to the middle of its children's, or along a tail of its own
fn segments(sk: &Skeleton) -> Vec<(Vec3, Vec3)> {
    let mut model = Vec::new();
    sk.model(&sk.rest_pose(), &mut model);
    (0..sk.len())
        .map(|b| {
            let kids: Vec<usize> = (0..sk.len()).filter(|&c| sk.parent(c) == Some(b) && !(16..20).contains(&c) && c < FINGERS).collect();
            let a = model[b].pos;
            let e = if !kids.is_empty() && b != HEAD && b != HAND_L && b != HAND_R {
                kids.iter().fold(Vec3::ZERO, |s, &k| s + model[k].pos) * (1.0 / kids.len() as f64)
            } else {
                let tail = match b {
                    HEAD => Vec3::new(0.0, 0.2, 0.0),
                    HAND_L | HAND_R => Vec3::new(0.0, -0.08, 0.0),
                    FOOT_L | FOOT_R => Vec3::new(0.0, -0.04, 0.1),
                    TOE_L | TOE_R => Vec3::new(0.0, 0.0, 0.06),
                    NECK => Vec3::new(0.0, 0.1, 0.0),
                    JAW => Vec3::new(0.0, -0.03, 0.06),
                    _ if (FINGERS..FACE).contains(&b) => Vec3::new(0.0, -0.025, 0.0),
                    _ => Vec3::ZERO,
                };
                model[b].transform_point(tail)
            };
            (a, e)
        })
        .collect()
}

fn seg_dist(p: Vec3, (a, b): (Vec3, Vec3)) -> f64 {
    let ab = b - a;
    let l = ab.dot(ab);
    let t = if l > 0.0 { ((p - a).dot(ab) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p - (a + ab * t)).length()
}

/// a mesh in the making
struct Build<'a> {
    part: BodyPart,
    segs: &'a [(Vec3, Vec3)],
}

impl Build<'_> {
    /// a vertex with the four nearest of `bones`
    fn vertex(&mut self, p: Vec3, n: Vec3, uv: [f32; 2], bones: &[usize]) {
        let mut w: Vec<(f64, usize)> = bones.iter().map(|&b| {
            let d = seg_dist(p, self.segs[b]);
            (1.0 / ((d * d + 4e-4) * (d * d + 4e-4)), b)
        }).collect();
        w.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(core::cmp::Ordering::Equal));
        let mut j = [0u16; 4];
        let mut x = [0f32; 4];
        for (k, e) in w.iter().take(4).enumerate() {
            j[k] = e.1 as u16;
            x[k] = e.0 as f32;
        }
        let part = &mut self.part;
        part.pos.push([p.x as f32, p.y as f32, p.z as f32]);
        let n = n.normalize_or_zero();
        part.nrm.push([n.x as f32, n.y as f32, n.z as f32]);
        part.uv.push(uv);
        part.joints.push(j);
        part.weights.push(x);
    }

    /// rings of `sides` vertices along a profile (s along w, radius, normal's part along w and outward), in the frame u, v, w at
    /// `at`, the frame's axes scaled by `scale` (normals by its inverse)
    #[allow(clippy::too_many_arguments)]
    fn rings(&mut self, at: Vec3, u: Vec3, v: Vec3, w: Vec3, scale: Vec3, profile: &[(f64, f64, f64, f64)], sides: u32, bones: &[usize]) {
        let first = self.part.pos.len() as u32;
        for (i, &(s, r, na, nr)) in profile.iter().enumerate() {
            for k in 0..sides {
                let a = TAU * k as f64 / sides as f64;
                let (c, sn) = (cos(a), sin(a));
                let p = at + u * (c * r * scale.x) + v * (sn * r * scale.y) + w * (s * scale.z);
                let n = u * (c * nr / scale.x) + v * (sn * nr / scale.y) + w * (na / scale.z);
                self.vertex(p, n, [k as f32 / sides as f32, i as f32 / (profile.len() - 1).max(1) as f32], bones);
            }
        }
        for i in 0..profile.len() as u32 - 1 {
            for k in 0..sides {
                let (a, b) = (first + i * sides + k, first + i * sides + (k + 1) % sides);
                let (c, d) = (a + sides, b + sides);
                self.part.idx.extend_from_slice(&[a, b, d, a, d, c]);
            }
        }
    }

    /// a tapered tube from a (radius ra) to b (rb) with round ends, its cross-section scaled by ex, ez
    #[allow(clippy::too_many_arguments)]
    fn tube(&mut self, a: Vec3, b: Vec3, ra: f64, rb: f64, ex: f64, ez: f64, sides: u32, rings: u32, caps: u32, bones: &[usize]) {
        let w = (b - a).normalize_or_zero();
        let pick = if w.y.abs() < 0.9 { Vec3::Y } else { Vec3::Z };
        let u = w.cross(pick).normalize_or_zero();
        let v = w.cross(u);
        let len = (b - a).length();
        let slope = sqrt(len * len + (ra - rb) * (ra - rb));
        let mut prof = Vec::new();
        for k in 0..caps {
            let t = -TAU / 4.0 + (TAU / 4.0) * k as f64 / caps as f64;
            prof.push((ra * sin(t), ra * cos(t), sin(t), cos(t)));
        }
        for k in 0..=rings {
            let t = k as f64 / rings as f64;
            prof.push((t * len, ra + (rb - ra) * t, (ra - rb) / slope, len / slope));
        }
        for k in 1..=caps {
            let t = (TAU / 4.0) * k as f64 / caps as f64;
            prof.push((len + rb * sin(t), rb * cos(t), sin(t), cos(t)));
        }
        self.rings(a, u, v, w, Vec3::new(ex, ez, 1.0), &prof, sides, bones);
    }

    /// an ellipsoid of radii r about c
    fn ellipsoid(&mut self, c: Vec3, r: Vec3, stacks: u32, sides: u32, bones: &[usize]) {
        let prof: Vec<(f64, f64, f64, f64)> = (0..=stacks).map(|k| {
            let t = -TAU / 4.0 + (TAU / 2.0) * k as f64 / stacks as f64;
            (sin(t), cos(t), sin(t), cos(t))
        }).collect();
        // (u = x, v = y x u... the frame (x, -z, y): u x v = w)
        self.rings(c, Vec3::X, Vec3::new(0.0, 0.0, -1.0), Vec3::Y, Vec3::new(r.x, r.z, r.y), &prof, sides, bones);
    }
}

fn srgb(c: f64) -> f32 {
    let c = c.clamp(0.0, 1.0);
    (c * (c * (c * 0.305306011 + 0.682171111) + 0.012522878)) as f32
}

/// the body: skin (head, neck, hands, fingers), shirt (torso, arms), trousers (hips, legs), shoes
pub fn body(d: Detail) -> (Skeleton, Vec<BodyPart>) {
    let sk = skeleton(d);
    let segs = segments(&sk);
    let mut model = Vec::new();
    sk.model(&sk.rest_pose(), &mut model);
    let at = |b: usize| model[b].pos;
    // how fine: (sides, rings per metre, cap rings, stacks)
    let (sides, per_m, caps, stacks) = match d {
        Detail::Crowd => (12u32, 22.0f64, 3u32, 9u32),
        Detail::Picture => (20, 34.0, 5, 16),
        Detail::Full => (28, 52.0, 6, 22),
    };
    let rings = |len: f64| ((len * per_m) as u32).max(2);
    let face: Vec<usize> = if d == Detail::Full { (FACE..FACE + 10).collect() } else { Vec::new() };
    let new = |name: &'static str, color: [f64; 3]| BodyPart { name, color, pos: Vec::new(), nrm: Vec::new(), uv: Vec::new(), idx: Vec::new(), joints: Vec::new(), weights: Vec::new() };
    let mut parts = Vec::new();
    // skin
    let mut b = Build { part: new("skin", [0.93, 0.76, 0.62]), segs: &segs };
    let mut head_bones = vec![HEAD, NECK, JAW];
    head_bones.extend_from_slice(&face);
    b.ellipsoid(at(HEAD) + Vec3::new(0.0, 0.15, 0.01), Vec3::new(0.105, 0.13, 0.12), stacks, sides, &head_bones);
    b.tube(at(TORSO) + Vec3::new(0.0, 0.40, 0.0), at(HEAD) + Vec3::new(0.0, 0.06, 0.0), 0.055, 0.05, 1.0, 1.0, sides, rings(0.2), caps, &[NECK, TORSO, HEAD]);
    for (hand, lower, fin) in [(HAND_L, LOWER_ARM_L, FINGERS), (HAND_R, LOWER_ARM_R, FINGERS + 15)] {
        let mut hb = vec![hand, lower];
        if d == Detail::Full {
            hb.extend(fin..fin + 15);
        }
        b.ellipsoid(model[hand].transform_point(Vec3::new(0.0, -0.045, 0.0)), Vec3::new(0.03, 0.055, 0.045), stacks / 2 + 2, sides / 2 + 2, &hb);
        if d == Detail::Full {
            for f in 0..5 {
                let k = fin + 3 * f;
                let (a, e) = (model[k].pos, model[k + 2].transform_point(Vec3::new(0.0, -0.022, 0.0)));
                b.tube(a, e, 0.011, 0.009, 1.0, 1.0, 8, 6, 2, &[k, k + 1, k + 2, hand]);
            }
        }
    }
    parts.push(b.part);
    // shirt: the torso (its own bones only: with the upper arms' a raised arm drags the side of the chest along, linear
    // blend skinning's web) and the arms
    let mut b = Build { part: new("shirt", [0.92, 0.91, 0.86]), segs: &segs };
    b.tube(at(PELVIS) + Vec3::new(0.0, 0.02, 0.0), at(TORSO) + Vec3::new(0.0, 0.40, 0.0), 0.15, 0.16, 1.0, 0.68, sides + 8, rings(0.5), caps, &[PELVIS, TORSO, NECK]);
    for (upper, lower, hand) in [(UPPER_ARM_L, LOWER_ARM_L, HAND_L), (UPPER_ARM_R, LOWER_ARM_R, HAND_R)] {
        let a = at(upper) + (at(upper) - at(TORSO)) * 0.0 + Vec3::new(0.0, -0.02, 0.0);
        b.tube(a, at(hand) + (at(hand) - at(lower)) * 0.05, 0.058, 0.04, 1.0, 1.0, sides, rings(0.55), caps, &[upper, lower, hand, TORSO]);
    }
    parts.push(b.part);
    // trousers: the hips and the legs
    let mut b = Build { part: new("trousers", [0.38, 0.29, 0.21]), segs: &segs };
    b.ellipsoid(at(PELVIS) + Vec3::new(0.0, -0.03, 0.0), Vec3::new(0.17, 0.11, 0.12), stacks, sides + 8, &[PELVIS, UPPER_LEG_L, UPPER_LEG_R, TORSO]);
    for (upper, lower, foot) in [(UPPER_LEG_L, LOWER_LEG_L, FOOT_L), (UPPER_LEG_R, LOWER_LEG_R, FOOT_R)] {
        b.tube(at(upper) + Vec3::new(0.0, 0.02, 0.0), at(foot) + Vec3::new(0.0, 0.04, 0.0), 0.085, 0.05, 1.0, 1.0, sides, rings(0.85), caps, &[upper, lower, foot, PELVIS]);
    }
    parts.push(b.part);
    // shoes
    let mut b = Build { part: new("shoes", [0.12, 0.10, 0.09]), segs: &segs };
    for (foot, toe, lower) in [(FOOT_L, TOE_L, LOWER_LEG_L), (FOOT_R, TOE_R, LOWER_LEG_R)] {
        b.ellipsoid(at(foot) + Vec3::new(0.0, -0.025, 0.05), Vec3::new(0.05, 0.045, 0.125), stacks / 2 + 3, sides, &[foot, toe, lower]);
    }
    parts.push(b.part);
    (sk, parts)
}

/// per joint the inverse of its rest model matrix (column-major): the skin's inverse bind matrices
pub fn inverse_bind(sk: &Skeleton) -> Vec<[f64; 16]> {
    let mut model = Vec::new();
    sk.model(&sk.rest_pose(), &mut model);
    model.iter().map(|t| {
        // a placement without scale: its inverse is the transposed rotation and the turned back translation
        let inv = Transform { pos: t.rot.inverse_rotate(-t.pos), rot: t.rot.conjugate(), scale: Vec3::splat(1.0) };
        inv.to_matrix()
    }).collect()
}

/// a figure's parts on a renderer: skinned meshes and PBR materials
pub fn upload(r: &mut Renderer, parts: &[BodyPart], joints: u32) -> gpu::Result<Vec<SkinnedPart>> {
    let mut out = Vec::new();
    for p in parts {
        let mesh = r.add_skinned_mesh(&p.mesh(), &SkinData { joints: &p.joints, weights: &p.weights, joint_count: joints })?;
        let mut m = Material::color(srgb(p.color[0]), srgb(p.color[1]), srgb(p.color[2]));
        m.roughness = if p.name == "shoes" { 0.45 } else { 0.8 };
        out.push(SkinnedPart { mesh, material: r.add_material(&m)? });
    }
    Ok(out)
}

/// the walk (or run) sampled at time `t` for the 16 demo bones, then the rest: the model placements of every joint
pub fn pose_at(sk: &Skeleton, clip: &anim::Clip, t: f64, pose: &mut Pose, m16: &mut Vec<Transform>, model: &mut Vec<Transform>) {
    let demo = figure::skeleton();
    clip.sample(&demo, t, Wrap::Loop, pose);
    // (the root held over the origin: walking in place)
    pose.local[figure::ROOT].pos = Vec3::ZERO;
    demo.model(pose, m16);
    extend(sk, m16, 0.25 + 0.2 * sin(TAU * t / clip.duration()), model);
}

// ---------------------------------------------------------------- the group "skin"

/// linear blend skinning here: per vertex the joints' 4 x 4 products (refs.rs) blended by the normalised weights
fn lbs(p: &BodyPart, mats: &[refs::M4]) -> Vec<Vec3> {
    (0..p.pos.len())
        .map(|v| {
            let sum: f64 = p.weights[v].iter().map(|&w| w as f64).sum();
            let q = Vec3::new(p.pos[v][0] as f64, p.pos[v][1] as f64, p.pos[v][2] as f64);
            let mut o = Vec3::ZERO;
            for k in 0..4 {
                o = o + refs::apply(&mats[p.joints[v][k] as usize], q) * (p.weights[v][k] as f64 / sum);
            }
            o
        })
        .collect()
}

pub fn run(c: &mut Ctx) {
    // joint_palette against the 4 x 4 product model * inverse bind (rows, f32)
    let mut r = Rng::new(31);
    for i in 0..c.n(2000) {
        let model: Vec<Transform> = (0..8).map(|_| Transform { pos: r.vec(-50.0, 50.0), rot: r.quat(), scale: Vec3::new(r.range(0.5, 2.0), r.range(0.5, 2.0), r.range(0.5, 2.0)) }).collect();
        let ib: Vec<[f64; 16]> = (0..6).map(|_| Transform { pos: r.vec(-2.0, 2.0), rot: r.quat(), scale: Vec3::splat(r.range(0.5, 2.0)) }.to_matrix()).collect();
        let bones = [3usize, 0, 7, usize::MAX, 5, 99];
        let mut pal = vec![[0f32; 12]; 8];
        joint_palette(&model, &bones, &ib, &mut pal);
        for j in 0..8 {
            let want = if j < 6 {
                let ibm = refs::from_cols(&ib[j]);
                match model.get(bones[j]) {
                    Some(m) => refs::mul(&refs::trs(m.pos, m.rot, m.scale), &ibm),
                    None => ibm,
                }
            } else {
                refs::trs(Vec3::ZERO, Quat::IDENTITY, Vec3::splat(1.0))
            };
            let mut worst = 0.0f64;
            for row in 0..3 {
                for col in 0..4 {
                    let (got, w) = (pal[j][row * 4 + col] as f64, want[row][col]);
                    worst = worst.max((got - w).abs() / (1.0 + w.abs()));
                }
            }
            c.check(worst < 2e-7, || format!("case {i} joint {j}: joint_palette against model * inverse bind: {worst:e}"));
        }
    }
    // skin_bones: a skin's joints in another order than the rig's bones
    skin_bones_check(c);
    // the figure on the GPU
    match pictures::device() {
        Ok((dev, name)) => {
            if let Err(e) = gpu_check(c, &dev) {
                c.check(false, || format!("the smooth figure on the GPU ({name}): {e}"));
            }
        }
        Err(e) => out(&format!("skin: SKIP the GPU part (keine GPU: {e})\n")),
    }
}

fn skin_bones_check(c: &mut Ctx) {
    // nodes: 0 root (joint 2 of the skin), 1 child of 0 (joint 0), 2 child of 1 (joint 1)
    let node = |name: &str, parent: Option<usize>, children: Vec<usize>, y: f64| {
        let local = Transform::at(Vec3::new(0.0, y, 0.0)).to_matrix();
        gltf::Node { name: String::from(name), mesh: None, children, parent, local, world: local, light: None }
    };
    let mut nodes = vec![node("a", None, vec![1], 0.0), node("b", Some(0), vec![2], 1.0), node("c", Some(1), vec![], 1.0)];
    nodes[1].world = Transform::at(Vec3::new(0.0, 1.0, 0.0)).to_matrix();
    nodes[2].world = Transform::at(Vec3::new(0.0, 2.0, 0.0)).to_matrix();
    let doc = gltf::Document { nodes, skins: vec![gltf::Skin { name: String::new(), joints: vec![1, 2, 0], inverse_bind: vec![gltf::IDENTITY; 3], skeleton: Some(0) }], ..gltf::Document::default() };
    match anim::Rig::from_skin(&doc, 0) {
        Ok(rig) => {
            let b = game_render3d::skin_bones(&rig, &doc.skins[0]);
            let want: Vec<usize> = [1, 2, 0].iter().map(|&n| rig.bone_of(n).unwrap_or(usize::MAX)).collect();
            c.check(b == want && b.iter().all(|&x| x < 3), || format!("skin_bones {b:?}, want {want:?}"));
        }
        Err(e) => {
            c.check(false, || format!("Rig::from_skin: {e}"));
        }
    }
}

fn gpu_check(c: &mut Ctx, dev: &Device) -> gpu::Result<()> {
    let (sk, parts) = body(Detail::Picture);
    let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm))?;
    r.set_size(64, 64)?;
    let mut off = Off::new(dev, 64, 64)?;
    let sparts = upload(&mut r, &parts, sk.len() as u32)?;
    let ib = inverse_bind(&sk);
    let bones: Vec<usize> = (0..sk.len()).collect();
    let clips = figure::clips();
    let (mut pose, mut m16, mut model) = (Pose::default(), Vec::new(), Vec::new());
    pose_at(&sk, &clips[figure::WALK], 0.0, &mut pose, &mut m16, &mut model);
    let mut s = Scene::new(&r)?;
    s.set_camera(&Camera::look_at([0.0, 1.0, 5.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 0.8, 1.0, 0.1, 100.0));
    let place = game::Transform::new(Vec3::new(1e6 + 0.5, 0.0, -2e6), anim::from_yaw(0.7));
    s.set_origin([1e6, 0.0, -2e6]);
    let meshes = r.mesh_count();
    let mut fig = SkinnedFigure::add(&mut r, &mut s, sparts.clone(), bones, ib.clone(), &place, &model)?;
    c.check(r.mesh_count() == meshes + parts.len() as u32 && fig.instances().len() == parts.len(), || format!("{} posed meshes made", r.mesh_count() - meshes));
    let (mut worst, mut frames) = (0.0f64, 0);
    for k in 0..c.n(16) {
        let t = figure::WALK_T * k as f64 / c.n(16) as f64;
        pose_at(&sk, &clips[figure::WALK], t, &mut pose, &mut m16, &mut model);
        let place = game::Transform::new(Vec3::new(1e6 + 0.5 + 0.1 * k as f64, 0.0, -2e6), anim::from_yaw(0.7 + 0.05 * k as f64));
        fig.update(&mut s, &place, &model)?;
        s.prepare(&mut r)?;
        off.draw(&mut r, &mut s)?;
        // the instances' transforms follow the place
        let want = game_render3d::transform(&place);
        for &id in fig.instances() {
            c.check(s.transform(id).ok() == Some(want), || format!("frame {k}: an instance's transform"));
        }
        // the posed vertices against linear blend skinning here (4 x 4 products of the model placements and the inverse bind
        // matrices, refs.rs)
        let mats: Vec<refs::M4> = (0..sk.len()).map(|j| refs::mul(&refs::trs(model[j].pos, model[j].rot, model[j].scale), &refs::from_cols(&ib[j]))).collect();
        for (pi, p) in parts.iter().enumerate() {
            let want = lbs(p, &mats);
            let info = r.mesh_info(fig.posed_meshes()[pi]).ok_or(GpuError::Invalid("a posed mesh"))?;
            let mut v = vec![[0f32; 8]; info.vertices as usize];
            dev.queue().read_buffer(r.vertex_buffer(), info.base_vertex as u64 * 32, &mut v)?;
            for (q, w) in v.iter().zip(want.iter()) {
                let d = (Vec3::new(q[0] as f64, q[1] as f64, q[2] as f64) - *w).length();
                worst = worst.max(d);
            }
        }
        frames += 1;
    }
    // (the weights are 16-bit on the GPU: a few 1e-6 m on a figure of 1.85 m)
    c.check(worst < 2e-5, || format!("the posed vertices of {frames} frames of the walk against linear blend skinning: {worst:e} m"));
    out(&format!("skin: {} parts, {} vertices, {} triangles, {} joints; posed vertices of {frames} frames within {worst:.1e} m of the CPU's skinning\n", parts.len(),
                 parts.iter().map(|p| p.pos.len()).sum::<usize>(), parts.iter().map(|p| p.triangles()).sum::<usize>(), sk.len()));
    fig.remove(&mut r, &mut s)?;
    c.check(r.mesh_count() == meshes && s.is_empty(), || format!("remove: {} meshes, {} instances left", r.mesh_count(), s.len()));
    Ok(())
}

// ---------------------------------------------------------------- the pictures

struct Studio {
    r: Renderer,
    off: Off,
    sk: Skeleton,
    parts: Vec<SkinnedPart>,
    ib: Vec<[f64; 16]>,
    ground: MaterialId,
    plate: MeshId,
    w: u32,
    h: u32,
}

impl Studio {
    fn new(dev: &Device, w: u32, h: u32) -> gpu::Result<Studio> {
        let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm))?;
        r.set_size(w * 2, h * 2)?;
        let off = Off::new(dev, w * 2, h * 2)?;
        let (sk, body_parts) = body(Detail::Picture);
        let parts = upload(&mut r, &body_parts, sk.len() as u32)?;
        let ib = inverse_bind(&sk);
        let mut g = Material::color(srgb(0.55), srgb(0.6), srgb(0.5));
        g.roughness = 0.95;
        let ground = r.add_material(&g)?;
        let plate = pictures::cube(&mut r)?;
        Ok(Studio { r, off, sk, parts, ib, ground, plate, w, h })
    }

    fn draw(&mut self, model: &[Transform], cam: &Camera) -> gpu::Result<Vec<u8>> {
        let mut s = Scene::new(&self.r)?;
        let bones: Vec<usize> = (0..self.sk.len()).collect();
        let fig = SkinnedFigure::add(&mut self.r, &mut s, self.parts.clone(), bones, self.ib.clone(), &game::Transform::IDENTITY, model)?;
        s.add(Instance { mesh: self.plate, material: self.ground, transform: render3d::Transform { pos: [0.0, -0.05, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [6.0, 0.1, 6.0] } })?;
        s.set_camera(cam);
        s.set_sun(&Sun { direction: [0.45, 0.85, 0.55], color: [0.85 * core::f32::consts::PI; 3], ambient: [0.32, 0.34, 0.38] });
        s.set_shadows(Some(&Shadows { cascades: 2, size: 2048, distance: 20.0, split: 0.5, reach: 20.0 }))?;
        let big = self.off.shot(&mut self.r, &mut s)?;
        fig.remove(&mut self.r, &mut s)?;
        Ok(pictures::down(&big, self.w * 2, self.h * 2))
    }
}

fn side_front(view: u32, aspect: f64) -> Camera {
    let c = [0.0, 0.95, 0.0];
    let eye = if view == 0 { [10.0, 0.95, 0.0] } else { [0.0, 0.95, 10.0] };
    let mut cam = Camera::look_at(eye, c, [0.0, 1.0, 0.0], 0.5, aspect, 0.1, 30.0);
    cam.ortho = Some(2.3);
    cam
}

fn cycle(st: &mut Studio, clip: usize, frames: u32) -> gpu::Result<(Vec<u8>, u32, u32)> {
    let clips = figure::clips();
    let c = &clips[clip];
    let (mut pose, mut m16, mut model) = (Pose::default(), Vec::new(), Vec::new());
    let mut cells = Vec::new();
    for view in 0..2 {
        for k in 0..frames {
            pose_at(&st.sk, c, c.duration() * k as f64 / frames as f64, &mut pose, &mut m16, &mut model);
            let cam = side_front(view, st.w as f64 / st.h as f64);
            cells.push(st.draw(&model, &cam)?);
        }
    }
    Ok(pictures::sheet(&cells, st.w, st.h, frames))
}

/// close views: three-quarter from the front at three moments of the walk, then the wave (the arm raised, the elbow bent both
/// ways) on top of standing
fn close(st: &mut Studio) -> gpu::Result<(Vec<u8>, u32, u32)> {
    let clips = figure::clips();
    let demo = figure::skeleton();
    let (mut pose, mut m16, mut model) = (Pose::default(), Vec::new(), Vec::new());
    let mut cells = Vec::new();
    let cam = Camera::look_at([1.8, 1.35, 2.7], [0.0, 0.9, 0.0], [0.0, 1.0, 0.0], 0.75, st.w as f64 / st.h as f64, 0.05, 50.0);
    for k in 0..3 {
        pose_at(&st.sk, &clips[figure::WALK], figure::WALK_T * k as f64 / 3.0 + 0.1, &mut pose, &mut m16, &mut model);
        cells.push(st.draw(&model, &cam)?);
    }
    let mut layer = Pose::default();
    let mask = anim::Mask::subtree(&demo, UPPER_ARM_R);
    for t in [0.0, 0.4] {
        clips[figure::IDLE].sample(&demo, t, Wrap::Loop, &mut pose);
        clips[figure::WAVE].sample(&demo, t, Wrap::Loop, &mut layer);
        anim::blend::blend_masked(&mut pose, &layer, 1.0, &mask);
        demo.model(&pose, &mut m16);
        extend(&st.sk, &m16, 0.3, &mut model);
        cells.push(st.draw(&model, &cam)?);
    }
    Ok(pictures::sheet(&cells, st.w, st.h, 5))
}

pub fn pictures(dir: &str) -> i32 {
    let (dev, name) = match pictures::device() {
        Ok(d) => d,
        Err(e) => {
            out(&format!("animtest --skin-pictures: keine GPU: {e}\n"));
            return 1;
        }
    };
    out(&format!("animtest --skin-pictures: {name}\n"));
    let res = (|| -> gpu::Result<Vec<(&'static str, (Vec<u8>, u32, u32))>> {
        let mut st = Studio::new(&dev, 192, 280)?;
        let walk = cycle(&mut st, figure::WALK, 8)?;
        let run = cycle(&mut st, figure::RUN, 8)?;
        let mut wide = Studio::new(&dev, 300, 380)?;
        let near = close(&mut wide)?;
        Ok(vec![("haut_gehen.png", walk), ("haut_laufen.png", run), ("haut_nah.png", near)])
    })();
    match res {
        Ok(files) => {
            let mut failed = 0;
            for (file, (img, w, h)) in files {
                let path = format!("{}/{}", dir.trim_end_matches(['/', '\\']), file);
                if plat::write_file(&path, &pictures::png(&img, w, h)) {
                    out(&format!("  {path} ({w} x {h})\n"));
                } else {
                    out(&format!("  {path}: nicht geschrieben\n"));
                    failed += 1;
                }
            }
            (failed > 0) as i32
        }
        Err(e) => {
            out(&format!("animtest --skin-pictures: {e}\n"));
            1
        }
    }
}

// ---------------------------------------------------------------- the measurement

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// what one variant measured: medians per frame (CPU in ms: posing, joints, prepare, record, then the submit to the GPU's end
/// by the clock (where the GPU has no timestamps: Metal); GPU in ms: uploads with the skinning pass, the camera's visibility,
/// shadows, the main pass, the frame)
struct Bench {
    cpu: [f64; 5],
    gpu: [f64; 5],
    triangles: usize,
    vertices: usize,
}

/// n figures of detail d in a grid, walking (skinned: SkinnedFigure; else the skinned meshes themselves, posed by nothing),
/// `frames` frames at w x h
#[allow(clippy::too_many_arguments)]
fn bench_one(dev: &Device, d: Detail, n: usize, skinned: bool, frames: usize, w: u32, h: u32, level: &str) -> gpu::Result<Bench> {
    let (sk, parts) = body(d);
    let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm))?;
    r.set_size(w, h)?;
    let mut off = Off::new(dev, w, h)?;
    let sparts = upload(&mut r, &parts, sk.len() as u32)?;
    let ib = inverse_bind(&sk);
    let mut g = Material::color(0.3, 0.35, 0.25);
    g.roughness = 0.95;
    let ground = r.add_material(&g)?;
    let plate = pictures::cube(&mut r)?;
    let mut s = Scene::new(&r)?;
    let cols = (sqrt(n as f64) as usize).max(1);
    let clips = figure::clips();
    let (mut pose, mut m16, mut model) = (Pose::default(), Vec::new(), Vec::new());
    let places: Vec<game::Transform> = (0..n).map(|i| game::Transform::new(Vec3::new((i % cols) as f64 * 1.4 - cols as f64 * 0.7, 0.0, -((i / cols) as f64) * 1.6), anim::from_yaw(0.3 * i as f64))).collect();
    let mut figs = Vec::new();
    pose_at(&sk, &clips[figure::WALK], 0.0, &mut pose, &mut m16, &mut model);
    for p in &places {
        if skinned {
            figs.push(SkinnedFigure::add(&mut r, &mut s, sparts.clone(), (0..sk.len()).collect(), ib.clone(), p, &model)?);
        } else {
            for sp in &sparts {
                s.add(Instance { mesh: sp.mesh, material: sp.material, transform: game_render3d::transform(p) })?;
            }
        }
    }
    let rows = n.div_ceil(cols) as f64;
    s.add(Instance { mesh: plate, material: ground, transform: render3d::Transform { pos: [0.0, -0.05, -rows * 0.8], rot: [0.0, 0.0, 0.0, 1.0], scale: [cols as f32 * 1.6 + 4.0, 0.1, rows as f32 * 1.8 + 4.0] } })?;
    s.set_camera(&Camera::look_at([0.0, 6.0 + rows * 0.4, 6.0], [0.0, 0.8, -rows * 0.7], [0.0, 1.0, 0.0], 0.9, w as f64 / h as f64, 0.1, 500.0));
    s.set_sun(&Sun { direction: [0.45, 0.85, 0.55], color: [0.85 * core::f32::consts::PI; 3], ambient: [0.32, 0.34, 0.38] });
    s.set_shadows(Some(&Shadows::for_level(dev.level())))?;
    s.set_stats(true);
    let (mut c_pose, mut c_joints, mut c_prep, mut c_rec, mut c_wait) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for f in 0..frames + 10 {
        let t0 = plat::time_us();
        let mut models = Vec::with_capacity(n);
        for i in 0..n {
            let t = f as f64 / 60.0 + i as f64 * 0.137;
            // (no fmod in no_std: the clip loops by itself)
            pose_at(&sk, &clips[figure::WALK], t, &mut pose, &mut m16, &mut model);
            models.push(model.clone());
        }
        let t1 = plat::time_us();
        for (fig, (p, m)) in figs.iter_mut().zip(places.iter().zip(models.iter())) {
            fig.update(&mut s, p, m)?;
        }
        let t2 = plat::time_us();
        s.prepare(&mut r)?;
        let t3 = plat::time_us();
        let (rec, wait) = off.draw_timed(&mut r, &mut s)?;
        if f >= 10 {
            c_pose.push((t1 - t0) as f64 / 1000.0);
            c_joints.push((t2 - t1) as f64 / 1000.0);
            c_prep.push((t3 - t2) as f64 / 1000.0);
            // (Renderer::record and the encoder's finish, before the submit)
            c_rec.push(rec as f64 / 1000.0);
            c_wait.push(wait as f64 / 1000.0);
        }
    }
    s.collect_stats();
    let st = s.take_stats();
    let (mut up, mut cull, mut shadow, mut draw, mut all) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for x in st.iter().skip(10) {
        if let Some(sp) = x.stamps {
            up.push(sp[1] - sp[0]);
            cull.push(sp[2] - sp[1]);
            all.push(sp[3] - sp[0]);
        }
        shadow.push(x.cascades.iter().map(|c| c[0] + c[1]).sum());
        draw.push(x.draw);
    }
    let _ = level;
    Ok(Bench {
        cpu: [median(&mut c_pose), median(&mut c_joints), median(&mut c_prep), median(&mut c_rec), median(&mut c_wait)],
        gpu: [median(&mut up), median(&mut cull), median(&mut shadow), median(&mut draw), median(&mut all)],
        triangles: parts.iter().map(|p| p.triangles()).sum(),
        vertices: parts.iter().map(|p| p.pos.len()).sum(),
    })
}

pub fn bench(runs: usize, w: u32, h: u32, basis: bool) -> i32 {
    let dev = (|| -> core::result::Result<(Device, String), String> {
        let inst = gpu::Instance::with(&InstanceDesc { app_name: "animtest", validate: false }).map_err(|e| format!("{e}"))?;
        let adapter = inst.adapter().map_err(|e| format!("{e}"))?;
        let name = adapter.info().name.clone();
        let level = if basis { Level::Basis } else { adapter.level() };
        Ok((adapter.create_device(&DeviceDesc { max_level: level }).map_err(|e| format!("{e}"))?, name))
    })();
    let (dev, name) = match dev {
        Ok(d) => d,
        Err(e) => {
            out(&format!("animtest --bench-skin: keine GPU: {e}\n"));
            return 1;
        }
    };
    out(&format!("animtest --bench-skin: {name}, level {:?}, {w} x {h}, medians of {runs} runs of 60 frames\n", dev.level()));
    for (label, d, n) in [("100 figures", Detail::Full, 100usize), ("300 figures", Detail::Crowd, 300)] {
        for skinned in [true, false] {
            let mut rs = Vec::new();
            for _ in 0..runs {
                match bench_one(&dev, d, n, skinned, 60, w, h, "") {
                    Ok(b) => rs.push(b),
                    Err(e) => {
                        out(&format!("  {label}: {e}\n"));
                        return 1;
                    }
                }
            }
            let med = |f: &dyn Fn(&Bench) -> f64| {
                let mut v: Vec<f64> = rs.iter().map(f).collect();
                median(&mut v)
            };
            let b = &rs[0];
            out(&format!("  {label} of {} triangles ({} vertices), {}: CPU posing {:.2} ms, joints {:.2} ms, prepare {:.2} ms, record {:.2} ms, submit to done {:.2} ms; \
                          GPU uploads+skinning {:.3} ms, visibility {:.3} ms, shadows {:.3} ms, main pass {:.3} ms, frame {:.3} ms\n",
                         b.triangles, b.vertices, if skinned { "skinned" } else { "the same meshes unskinned" }, med(&|x| x.cpu[0]), med(&|x| x.cpu[1]),
                         med(&|x| x.cpu[2]), med(&|x| x.cpu[3]), med(&|x| x.cpu[4]), med(&|x| x.gpu[0]), med(&|x| x.gpu[1]), med(&|x| x.gpu[2]), med(&|x| x.gpu[3]), med(&|x| x.gpu[4])));
        }
    }
    0
}

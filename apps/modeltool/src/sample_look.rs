// sample_look -- (GAME2 wave 2, docs/GAME2.md "Stilprobe") modeltool --stilprobe DIR: the street corner of
// apps/game2/content/stilprobe in the picture of style 1.  The scene is built from its script (the copy in the program,
// stilprobe.rs), written as a .glb (export_rich.rs: the generated textures, the figure's joints and weights, its pose as the
// joint nodes' rotations) and read back as a game reads it: render3d::gltf::upload for meshes, materials and textures,
// upload_skins for the figure, whose posed meshes the GPU skins every frame from joints that lib/anim computes
// (Rig::from_skin, the pose of the file's nodes, Skeleton::model).  Drawn at 1920 x 1080 with FXAA, with every part of
// render3d's look at the device's Quality (ambient occlusion, soft shadows with blended cascades, the sky light, HDR with an
// automatic exposure, bloom and a gentle grade), each view in the morning and in low evening light, and the same views with
// none of it as NAME_alt.png (render3d's old path: the sun, a uniform ambient light, the 3 x 3 shadow filter).
//
//   modeltool --stilprobe DIR [--views markt,ecke,...] [--light morgen,abend] [--res WxH] [--tex N] [--no-alt]
//                             [--eye X,Y,Z --target X,Y,Z [--fov DEG]]   (a view of one's own, frei_*.png)
//   modeltool --stilprobe DIR --bench [--frames N] [--warmup N]     the GPU's time per frame of each view, on and off
//
// What it checks on the way (exit code 3 when one fails): the file's skin with lib/anim's joints against modeltool's
// deformation on the CPU (geom::skin::deform, the script's pose; vertex for vertex), the figure skinned on the GPU against
// the same skinned here in f64 as static meshes (the close view on each of render3d's four paths, pixel for pixel: posed
// meshes draw through the look's pipelines as any mesh), every view drawn on the path it should take (render3d's look_path:
// 3 with everything, 0 without).  The settings below are the scene's (light, exposure,
// grade, occlusion): the models are the scripts'.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::Vec3;
use gpu::*;
use render3d::{Antialias, AutoExposure, Camera, Grade, Instance, Lut, MaterialId, MeshData, Quality, Renderer, RendererDesc, Scene, Shadows, SkyLight, Sun, Tonemap,
               Transform};

use crate::out;
use crate::render::{Off, png, upload};

/// a camera of the pictures: eye, target, vertical field of view in degrees
pub struct View {
    pub name: &'static str,
    pub eye: [f64; 3],
    pub target: [f64; 3],
    pub fov: f64,
}

/// The views (the scene's frame: the ground floors' fronts at z = 0, the corner of the corner house at x = 0, the lane to the
/// right (+x), the market in front (+z), the pavement at y = 0).  markt, ecke and figur are the script's cameras (README of the
/// style sample); erker looks up at the oriel on the corner from the market, auto at the car by the kerb.
pub const VIEWS: [View; 5] = [
    View { name: "markt", eye: [8.5, 2.1, 16.5], target: [-6.5, 4.2, 0.0], fov: 50.0 },
    View { name: "ecke", eye: [3.6, 1.65, 7.8], target: [-4.5, 2.4, 0.5], fov: 46.0 },
    View { name: "erker", eye: [-3.4, 1.7, 9.2], target: [-0.4, 6.0, 0.2], fov: 46.0 },
    View { name: "figur", eye: [-1.6, 1.7, 3.6], target: [-3.2, 1.35, 1.25], fov: 34.0 },
    View { name: "auto", eye: [-15.0, 1.45, 8.9], target: [-10.4, 0.55, 4.0], fov: 40.0 },
];

/// the time of day
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Daylight {
    Morning,
    Evening,
}

impl Daylight {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Daylight::Morning => "morgen",
            Daylight::Evening => "abend",
        }
    }
}

/// the scene's settings at a time of day: the sun (towards it; its radiance), the sky light's hemispheres and glow, the
/// background's radiance, the automatic exposure's key, the grade (warmth, saturation, contrast), the occlusion's radius
/// and strength, the bloom's strength
#[derive(Clone, Copy, Debug)]
pub(crate) struct Light {
    sun: [f64; 3],
    color: [f32; 3],
    sky: [f32; 3],
    ground: [f32; 3],
    glow: [f32; 3],
    pub(crate) clear: [f32; 4],
    key: f32,
    warmth: f32,
    saturation: f32,
    contrast: f32,
    ao_radius: f32,
    ao_strength: f32,
    bloom: f32,
}

/// the settings of a time of day, with what the command line changes (--sun X,Y,Z, --key, --warmth, --sat, --contrast,
/// --ao R, --ao-strength, --bloom: to try settings without building again)
pub(crate) fn light_with(d: Daylight, args: &[String]) -> Light {
    let mut l = light(d);
    let f = |k: &str| arg(args, k).and_then(|v| v.parse::<f32>().ok());
    if let Some(v) = arg(args, "--sun") {
        let v: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
        if v.len() == 3 {
            l.sun = [v[0], v[1], v[2]];
        }
    }
    l.key = f("--key").unwrap_or(l.key);
    l.warmth = f("--warmth").unwrap_or(l.warmth);
    l.saturation = f("--sat").unwrap_or(l.saturation);
    l.contrast = f("--contrast").unwrap_or(l.contrast);
    l.ao_radius = f("--ao").unwrap_or(l.ao_radius);
    l.ao_strength = f("--ao-strength").unwrap_or(l.ao_strength);
    l.bloom = f("--bloom").unwrap_or(l.bloom);
    l
}

pub(crate) fn light(d: Daylight) -> Light {
    match d {
        // a summer morning: the sun from the front left, 33 degrees up (the lane's side in the shade)
        Daylight::Morning => Light {
            sun: [-0.5, 0.55, 0.67],
            color: [3.3, 3.1, 2.8],
            sky: [0.22, 0.27, 0.37],
            ground: [0.14, 0.12, 0.10],
            glow: [0.07, 0.05, 0.035],
            clear: [0.45, 0.62, 0.86, 1.0],
            key: 0.3,
            warmth: 0.06,
            saturation: 1.1,
            contrast: 1.1,
            ao_radius: 1.2,
            ao_strength: 1.3,
            bloom: 0.12,
        },
        // low evening light from the lane's side (+x) and the front, 12 degrees up, orange
        Daylight::Evening => Light {
            sun: [0.75, 0.21, 0.62],
            color: [3.2, 1.95, 1.0],
            sky: [0.13, 0.14, 0.21],
            ground: [0.10, 0.08, 0.06],
            glow: [0.10, 0.06, 0.03],
            clear: [0.42, 0.38, 0.46, 1.0],
            key: 0.26,
            warmth: 0.12,
            saturation: 1.1,
            contrast: 1.1,
            ao_radius: 1.2,
            ao_strength: 1.3,
            bloom: 0.12,
        },
    }
}

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let l = geom::math::sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// the camera of a view at this aspect
pub(crate) fn camera(v: &View, aspect: f64) -> Camera {
    Camera::look_at(v.eye, v.target, [0.0, 1.0, 0.0], v.fov * core::f64::consts::PI / 180.0, aspect, 0.05, f64::INFINITY)
}

/// which parts of render3d's look a picture takes: 0 none (render3d's old path), 1 the sky light and soft shadows (look.wgsl
/// into the target: path 1), 2 and HDR with exposure, bloom and grade (path 2), 3 and ambient occlusion (path 3): all
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Parts(pub u32);

pub(crate) const ALL: Parts = Parts(3);
pub(crate) const OLD: Parts = Parts(0);

/// Light, shadows and the parts of the picture of a scene (at the device's Quality); without the sky light the sun has a
/// uniform ambient light, the mean of sky and ground, as before wave 2b
pub(crate) fn configure(s: &mut Scene, q: &Quality, l: &Light, parts: Parts) -> Result<()> {
    let (sky, hdr, occl) = (parts.0 >= 1, parts.0 >= 2, parts.0 >= 3);
    let mut sun = Sun { direction: normalize(l.sun), color: l.color, ambient: [0.0; 3] };
    if !sky {
        sun.ambient = [0.5 * (l.sky[0] + l.ground[0]), 0.5 * (l.sky[1] + l.ground[1]), 0.5 * (l.sky[2] + l.ground[2])];
    }
    s.set_sun(&sun);
    // the cascades over the scene (40 x 30 m) from any of the views
    let base = q.shadows.unwrap_or(Shadows::for_level(Level::Voll));
    s.set_shadows(Some(&Shadows { distance: 70.0, split: 0.75, reach: 100.0, ..base }))?;
    let mut sl = SkyLight::new(l.sky, l.ground);
    sl.glow = l.glow;
    s.set_sky_light(if sky { Some(&sl) } else { None })?;
    s.set_soft_shadows(if sky { q.soft_shadows.as_ref() } else { None })?;
    let ao = q.ao.map(|mut a| {
        a.radius = l.ao_radius;
        a.strength = l.ao_strength;
        a
    });
    s.set_ao(if occl { ao.as_ref() } else { None })?;
    s.set_tonemap(Tonemap::Neutral);
    s.set_exposure(1.0);
    s.set_antialias(Antialias::Fxaa);
    if hdr {
        let bloom = q.bloom.map(|mut b| {
            b.strength = l.bloom;
            b.threshold = 1.0;
            b.knee = 0.5;
            b
        });
        s.set_bloom(bloom.as_ref())?;
        let mut a = AutoExposure::new(l.key);
        a.min = 0.7;
        a.max = 1.6;
        s.set_auto_exposure(Some(&a))?;
        let mut g = Grade::NEUTRAL;
        g.lift = [0.005, 0.004, 0.0];
        g.saturation = l.saturation;
        g.contrast = l.contrast;
        g.warmth = l.warmth;
        s.set_grading(Some(&g.lut(Lut::SIZE)?))?;
    } else {
        s.set_bloom(None)?;
        s.set_auto_exposure(None)?;
        s.set_grading(None)?;
    }
    Ok(())
}

/// a 4 x 4 product a * b, column-major
fn mat_mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut m = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            m[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
        }
    }
    m
}

/// the joints of a skin: per joint (base * model placement of its bone) * inverse bind, column-major (as rows for render3d:
/// rows)
fn palette(doc: &gltf::Document, skin: usize) -> core::result::Result<Vec<[f64; 16]>, String> {
    let rig = anim::Rig::from_skin(doc, skin).map_err(|e| format!("Rig::from_skin: {e:?}"))?;
    let sk = &doc.skins[skin];
    let mut model = Vec::new();
    rig.skeleton.model(&rig.skeleton.rest_pose(), &mut model);
    let base = rig.base.to_matrix();
    let mut out = Vec::with_capacity(sk.joints.len());
    for (j, &node) in sk.joints.iter().enumerate() {
        let b = rig.bone_of(node).ok_or_else(|| format!("Gelenk {j}: kein Knochen"))?;
        out.push(mat_mul(&mat_mul(&base, &model[b].to_matrix()), &sk.inverse_bind[j]));
    }
    Ok(out)
}

/// a column-major matrix as the three rows render3d takes
fn rows(m: &[f64; 16]) -> [f32; 12] {
    [m[0] as f32, m[4] as f32, m[8] as f32, m[12] as f32, m[1] as f32, m[5] as f32, m[9] as f32, m[13] as f32, m[2] as f32, m[6] as f32, m[10] as f32, m[14] as f32]
}

/// a vertex skinned as render3d's pass skins it (docs/RENDER3D.md "Skinning"), here in f64: the matrix mixed by the four
/// strongest joints' weights, the place through it, the normal through its cofactors, normalised
fn skin_vertex(pal: &[[f64; 16]], j: [u16; 4], w: [f32; 4], p: [f32; 3], n: [f32; 3]) -> ([f64; 3], [f64; 3]) {
    let mut m = [0.0f64; 12];
    for k in 0..4 {
        if let Some(a) = pal.get(j[k] as usize) {
            for (i, v) in m.iter_mut().enumerate() {
                *v += w[k] as f64 * a[i];
            }
        }
    }
    // columns: x = m[0..3], y = m[4..7], z = m[8..11]; the translation from the palette's fourth column
    let mut t = [0.0f64; 3];
    for k in 0..4 {
        if let Some(a) = pal.get(j[k] as usize) {
            for (r, v) in t.iter_mut().enumerate() {
                *v += w[k] as f64 * a[12 + r];
            }
        }
    }
    let (a, b, c) = (p[0] as f64, p[1] as f64, p[2] as f64);
    let pos = [m[0] * a + m[4] * b + m[8] * c + t[0], m[1] * a + m[5] * b + m[9] * c + t[1], m[2] * a + m[6] * b + m[10] * c + t[2]];
    // the cofactor matrix of A (A[r][c] = m[c * 4 + r]): cof * n = (det A) A^-T n
    let at = |r: usize, c: usize| m[c * 4 + r];
    let cof = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        at(r1, c1) * at(r2, c2) - at(r1, c2) * at(r2, c1)
    };
    let nn = [n[0] as f64, n[1] as f64, n[2] as f64];
    let mut q = [0.0f64; 3];
    for (r, v) in q.iter_mut().enumerate() {
        *v = cof(r, 0) * nn[0] + cof(r, 1) * nn[1] + cof(r, 2) * nn[2];
    }
    let l = geom::math::sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2]);
    let nrm = if l > 0.0 { [q[0] / l, q[1] / l, q[2] / l] } else { nn };
    (pos, nrm)
}

/// The figure's skinned primitives as render3d skins them (skin_vertex), for the reference scene; and against modeltool's
/// deformation on the CPU (geom::skin::deform with the script's weights and pose): the largest distance of a vertex (m), the
/// largest angle between the normals (degrees: deform mixes the turned normals, render3d turns by the mixed matrix's
/// cofactors) and the part.  Part i of the model is mesh i of the file (export_rich.rs)
#[allow(clippy::type_complexity)]
fn skin_reference(doc: &gltf::Document, model: &crate::host::Model, palettes: &[(usize, Vec<[f64; 16]>)]) -> (Vec<(usize, Vec<[f32; 3]>, Vec<[f32; 3]>)>, f64, f64, String) {
    let deformed = crate::skinning::posed_meshes(model);
    let (mut far, mut angle, mut part) = (0.0f64, 0.0f64, String::new());
    let mut out = Vec::new();
    for vs in &doc.vertex_skins {
        let Some(prim) = doc.meshes.get(vs.mesh).and_then(|m| m.primitives.get(vs.primitive)) else { continue };
        let Some(skin) = doc.instances(None).iter().find(|i| i.mesh == vs.mesh).and_then(|i| doc.skin_of(i.node)) else { continue };
        let Some(pal) = palettes.iter().find(|p| p.0 == skin).map(|p| &p.1) else { continue };
        let cpu = deformed.get(vs.mesh).filter(|c| c.positions.len() == prim.positions.len());
        if cpu.is_none() {
            far = f64::INFINITY;
            part = format!("{}: die Ecken passen nicht", model.parts.get(vs.mesh).map_or("?", |p| p.name.as_str()));
        }
        let (mut ps, mut ns) = (Vec::with_capacity(prim.positions.len()), Vec::with_capacity(prim.positions.len()));
        for v in 0..prim.positions.len() {
            let (j, w) = vs.strongest(v);
            let (x, n) = skin_vertex(pal, j, w, prim.positions[v], prim.normals[v]);
            ps.push([x[0] as f32, x[1] as f32, x[2] as f32]);
            ns.push([n[0] as f32, n[1] as f32, n[2] as f32]);
            if let Some(c) = cpu {
                let (cp, cn) = (c.positions[v], c.normals[v]);
                let d = geom::math::sqrt((x[0] - cp.x) * (x[0] - cp.x) + (x[1] - cp.y) * (x[1] - cp.y) + (x[2] - cp.z) * (x[2] - cp.z));
                let cos = n[0] * cn.x + n[1] * cn.y + n[2] * cn.z;
                let cr = [n[1] * cn.z - n[2] * cn.y, n[2] * cn.x - n[0] * cn.z, n[0] * cn.y - n[1] * cn.x];
                let sin = geom::math::sqrt(cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]);
                let deg = geom::math::atan2(sin, cos) * 180.0 / core::f64::consts::PI;
                if d > far {
                    far = d;
                    part = model.parts[vs.mesh].name.clone();
                }
                angle = angle.max(deg);
            }
        }
        out.push((vs.mesh, ps, ns));
    }
    (out, far, angle, part)
}

/// the style sample in a renderer: the scene with the figure skinned on the GPU, and (for the check) one with the figure skinned
/// on the CPU
struct Stage {
    r: Renderer,
    s: Scene,
    cpu: Scene,
    /// posed meshes, their triangles and vertices
    posed: usize,
    posed_tris: usize,
    triangles: usize,
    /// skin_reference: the largest distance and normal angle of the file's skinning from modeltool's deformation, the part
    lbs: (f64, f64, String),
}

fn stage(dev: &Device, doc: &gltf::Document, model: &crate::host::Model) -> core::result::Result<Stage, String> {
    let e = |w: &str, x: GpuError| format!("{w}: {x}");
    let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm)).map_err(|x| e("Renderer", x))?;
    let imported = render3d::gltf::upload(&mut r, doc, None).map_err(|x| e("gltf::upload", x))?;
    let skins = render3d::gltf::upload_skins(&mut r, doc, &imported, None).map_err(|x| e("gltf::upload_skins", x))?;
    for n in imported.notes.iter().chain(skins.notes.iter()) {
        out(&format!("  glTF: {n}\n"));
    }
    let mut s = Scene::new(&r).map_err(|x| e("Scene", x))?;
    let mut cpu = Scene::new(&r).map_err(|x| e("Scene", x))?;
    let mut triangles = 0usize;
    // the parts without a skin as they are, in both scenes
    for (i, inst) in doc.instances(None).iter().zip(&imported.instances) {
        if doc.skin_of(i.node).is_some() {
            continue;
        }
        triangles += doc.meshes[i.mesh].primitives[i.primitive].indices.len() / 3;
        s.add(*inst).map_err(|x| e("Scene::add", x))?;
        cpu.add(*inst).map_err(|x| e("Scene::add", x))?;
    }
    // the ground beyond the street: a plate just under it
    let ground = geom::cuboid(400.0, 0.02, 400.0).map(|g| g.translated(Vec3::new(-10.0, -0.3, 0.0))).map_err(|x| format!("Boden: {}", x.message()))?;
    let gm = crate::render::material(&mut r, [0.46, 0.43, 0.38], 0.95, 0.0).map_err(|x| e("Boden", x))?;
    if let Some(g) = upload(&mut r, &ground).map_err(|x| e("Boden", x))? {
        for sc in [&mut s, &mut cpu] {
            sc.add(Instance { mesh: g, material: gm, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Scene::add", x))?;
        }
    }
    // the figure on the GPU: per skin its joints from lib/anim, per part a posed mesh
    let (mut posed, mut posed_tris) = (0usize, 0usize);
    let mut joints: Vec<(usize, Vec<[f64; 16]>)> = Vec::new();
    for node in &skins.nodes {
        if !joints.iter().any(|j| j.0 == node.skin) {
            joints.push((node.skin, palette(doc, node.skin)?));
        }
        let pal: Vec<[f32; 12]> = joints.iter().find(|j| j.0 == node.skin).ok_or("Skin")?.1.iter().map(rows).collect();
        for &(mesh, material) in &node.parts {
            let n = r.skin_info(mesh).ok_or("skin_info")?.joint_count as usize;
            let pm = r.add_posed_mesh(mesh).map_err(|x| e("add_posed_mesh", x))?;
            let id = s.add(Instance { mesh: pm, material, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Scene::add", x))?;
            s.set_joints(id, &pal[..n.min(pal.len())]).map_err(|x| e("set_joints", x))?;
            posed += 1;
        }
        if let Some(m) = doc.nodes[node.node].mesh {
            posed_tris += doc.meshes[m].primitives.iter().map(|p| p.indices.len() / 3).sum::<usize>();
        }
    }
    // the same figure skinned here on the CPU in f64 as static meshes, with the file's materials
    let (reference, far, angle, part) = skin_reference(doc, model, &joints);
    for (mesh, ps, ns) in &reference {
        let prim = &doc.meshes[*mesh].primitives[0];
        let material: MaterialId = match prim.material {
            Some(m) => *imported.materials.get(m).ok_or("Material")?,
            None => continue,
        };
        let id = r.add_mesh(&MeshData { positions: ps, normals: ns, uvs: &prim.uvs, indices: &prim.indices }).map_err(|x| e("add_mesh", x))?;
        cpu.add(Instance { mesh: id, material, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Scene::add", x))?;
    }
    Ok(Stage { r, s, cpu, posed, posed_tris, triangles: triangles + posed_tris, lbs: (far, angle, part) })
}

/// three frames of a scene (the exposure's first frame takes its goal; the rest settle the frames in flight), the last one's
/// pixels
pub(crate) fn shoot(off: &mut Off, r: &mut Renderer, s: &mut Scene, clear: [f32; 4]) -> Result<Vec<u8>> {
    let mut px = Vec::new();
    for k in 0..3 {
        s.set_time(k as f64 / 30.0);
        px = off.shot_clear(r, s, clear)?;
    }
    Ok(px)
}

/// pixels whose largest channel differs by more than `tol`, and the largest difference
pub(crate) fn diff(a: &[u8], b: &[u8], tol: u8) -> (usize, u8) {
    let (mut n, mut most) = (0, 0u8);
    for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        let d = (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0);
        most = most.max(d);
        if d > tol {
            n += 1;
        }
    }
    (n, most)
}

pub(crate) fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

/// modeltool --stilprobe DIR ...: 0 drawn, 1 the script failed, 2 no GPU or a file not written, 3 a check failed
pub fn run(dir: &str, args: &[String]) -> i32 {
    let dir = dir.trim_end_matches(['/', '\\']);
    let (mut w, mut h) = (1920u32, 1080u32);
    if let Some(r) = arg(args, "--res") {
        let mut p = r.split('x').filter_map(|x| x.parse::<u32>().ok());
        w = p.next().unwrap_or(w).clamp(64, 7680);
        h = p.next().unwrap_or(h).clamp(64, 4320);
    }
    let tex = arg(args, "--tex").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1024).clamp(16, 2048).next_power_of_two();
    // --eye X,Y,Z --target X,Y,Z [--fov DEG]: a view of one's own ("frei") instead of the list
    let three = |k: &str| -> Option<[f64; 3]> {
        let v: Vec<f64> = arg(args, k)?.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
        (v.len() == 3).then(|| [v[0], v[1], v[2]])
    };
    let free = match (three("--eye"), three("--target")) {
        (Some(eye), Some(target)) => Some(View { name: "frei", eye, target, fov: arg(args, "--fov").and_then(|v| v.parse::<f64>().ok()).unwrap_or(40.0).clamp(1.0, 150.0) }),
        _ => None,
    };
    let views: Vec<&View> = match (&free, arg(args, "--views")) {
        (Some(f), _) => vec![f],
        (None, Some(v)) => VIEWS.iter().filter(|x| v.split(',').any(|n| n == x.name)).collect(),
        (None, None) => VIEWS.iter().collect(),
    };
    let lights: Vec<Daylight> = match arg(args, "--light") {
        Some(v) => [Daylight::Morning, Daylight::Evening].into_iter().filter(|d| v.split(',').any(|n| n == d.name())).collect(),
        None => vec![Daylight::Morning, Daylight::Evening],
    };
    let bench = args.iter().any(|a| a == "--bench");
    let alt = !args.iter().any(|a| a == "--no-alt");
    if !plat::mkdir(dir) {
        out(&format!("modeltool: kann den Ordner {dir} nicht anlegen\n"));
        return 2;
    }
    // the scene from its script, as a .glb, read back
    let t0 = plat::time_us();
    let Some(&(name, src)) = crate::stilprobe::ASSETS.iter().find(|a| a.0 == "strassenecke.jfs") else { return 2 };
    let mut loader = crate::stilprobe::loader;
    let run = crate::run::run_script(name, src, &[], &mut loader);
    if !run.ok() {
        for p in &run.problems {
            out(&crate::run::format_problem(p, &[(String::from(name), String::from(src))]));
        }
        return 1;
    }
    let t1 = plat::time_us();
    let mut cache = crate::texgen::TexCache::new();
    let glb = match crate::export_rich::glb(&run.model, &mut cache, tex) {
        Ok(b) => b,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            return 2;
        }
    };
    let doc = match gltf::load(&glb, &mut |_| None, &gltf::Limits::DEFAULT) {
        Ok(d) => d,
        Err(e) => {
            out(&format!("modeltool: das glTF der Stilprobe: {e:?}\n"));
            return 2;
        }
    };
    let t2 = plat::time_us();
    out(&format!("Stilprobe: gebaut in {:.1} s, glTF ({} MB, Texturen {tex}) in {:.1} s\n", (t1 - t0) as f64 / 1e6, glb.len() / 1_000_000, (t2 - t1) as f64 / 1e6));
    // --skip-without-gpu (the suite, tests/stilprobe_bild.uis): a machine without a usable GPU is no failure, another
    // error of the GPU is one
    let no_gpu = |e: gpu::GpuError| {
        let none = matches!(e, GpuError::NoLoader | GpuError::NoAdapter | GpuError::Disabled | GpuError::Unsupported(_));
        let skip = none && args.iter().any(|a| a == "--skip-without-gpu");
        out(&format!("{}modeltool: keine GPU: {e}\n", if skip { "SKIP " } else { "" }));
        if skip { 0 } else { 2 }
    };
    let inst = match gpu::Instance::with(&InstanceDesc { app_name: "modeltool", validate: false }) {
        Ok(i) => i,
        Err(e) => return no_gpu(e),
    };
    let adapter = match inst.adapter() {
        Ok(a) => a,
        Err(e) => return no_gpu(e),
    };
    let dev = match adapter.create_device(&DeviceDesc::DEFAULT) {
        Ok(d) => d,
        Err(e) => return no_gpu(e),
    };
    let q = Quality::of(&dev);
    let mut st = match stage(&dev, &doc, &run.model) {
        Ok(s) => s,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            return 2;
        }
    };
    out(&format!("  {} ({:?}, Klasse {:?}); {} Dreiecke, die Figur in {} posierten Meshes zu {} Dreiecken\n", adapter.info().name, dev.level(), q.class, st.triangles, st.posed,
                 st.posed_tris));
    let mut fails = 0;
    let mut check = |ok: bool, what: &str| {
        out(&format!("  {} {what}\n", if ok { "ok  " } else { "FEHLER" }));
        if !ok {
            fails += 1;
        }
    };
    check(st.lbs.0 <= 1e-5, &format!("die Haut des glTF mit den Gelenken aus lib/anim (f64) gegen modeltools Verformung auf der CPU: höchstens {:.2e} m daneben ({}); die Normalen nach den Kofaktoren bis {:.1}° von den gemischten", st.lbs.0, st.lbs.2, st.lbs.1));
    let aspect = w as f64 / h as f64;
    if bench {
        return match bench_views(&dev, &mut st, &q, &views, w, h, args) {
            Ok(()) => 0,
            Err(e) => {
                out(&format!("modeltool: {e}\n"));
                2
            }
        };
    }
    let mut off = match Off::new(&dev, w, h) {
        Ok(o) => o,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            return 2;
        }
    };
    // the check: the figure skinned on the GPU against the CPU's, the close view on each of render3d's four paths
    if let Some(v) = VIEWS.iter().find(|v| v.name == "figur").filter(|_| !args.iter().any(|a| a == "--no-check")) {
        let cam = camera(v, aspect);
        for parts in [OLD, Parts(1), Parts(2), ALL] {
            if parts.0 == 3 && q.ao.is_none() {
                continue;
            }
            let mut shots = Vec::new();
            let mut paths = Vec::new();
            for gpu_side in [true, false] {
                let s = if gpu_side { &mut st.s } else { &mut st.cpu };
                s.set_camera(&cam);
                let r = configure(s, &q, &light(Daylight::Morning), parts).and_then(|_| shoot(&mut off, &mut st.r, s, light(Daylight::Morning).clear));
                match r {
                    Ok(px) => shots.push(px),
                    Err(e) => {
                        out(&format!("modeltool: {e}\n"));
                        return 2;
                    }
                }
                paths.push(s.look_path());
            }
            let (n, most) = diff(&shots[0], &shots[1], 8);
            let all = (w * h) as usize;
            if n * 1000 > all || args.iter().any(|a| a == "--keep-check") {
                // where they differ: red over the GPU's picture, darkened
                let mut vis = shots[0].clone();
                for (p, q) in vis.chunks_exact_mut(4).zip(shots[1].chunks_exact(4)) {
                    let d = (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0);
                    if d > 8 {
                        p.copy_from_slice(&[255, 0, 0, 255]);
                    } else {
                        for c in p.iter_mut().take(3) {
                            *c /= 3;
                        }
                    }
                }
                let _ = plat::write_file(&format!("{dir}/pruefung_figur_weg{}.png", parts.0), &png(&vis, w, h));
            }
            check(n * 1000 <= all && paths[0] == paths[1] && paths[0] == parts.0,
                  &format!("Weg {}: die Figur auf der GPU gehäutet wie auf der CPU (f64): {n} von {all} Pixeln um mehr als 8 anders (höchstens 1 ‰), größte Abweichung {most}",
                           paths[0]));
        }
    }
    for &d in &lights {
        let l = light_with(d, args);
        for v in &views {
            st.s.set_camera(&camera(v, aspect));
            for all in [true, false] {
                if !all && !alt {
                    continue;
                }
                let px = match configure(&mut st.s, &q, &l, if all { ALL } else { OLD }).and_then(|_| shoot(&mut off, &mut st.r, &mut st.s, l.clear)) {
                    Ok(px) => px,
                    Err(e) => {
                        out(&format!("modeltool: {e}\n"));
                        return 2;
                    }
                };
                let path = st.s.look_path();
                let file = format!("{dir}/{}_{}{}.png", v.name, d.name(), if all { "" } else { "_alt" });
                if !plat::write_file(&file, &png(&px, w, h)) {
                    out(&format!("modeltool: kann {file} nicht schreiben\n"));
                    return 2;
                }
                let want = if all { if q.ao.is_some() { 3 } else { 2 } } else { 0 };
                check(path == want, &format!("{file} (Weg {path})"));
            }
        }
    }
    out(&format!("  {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    if fails > 0 { 3 } else { 0 }
}

/// --bench: per view the GPU's time per frame (median and 95th percentile of the timestamps; the frames' interval where there
/// are none), everything on and off, in the morning light
fn bench_views(dev: &Device, st: &mut Stage, q: &Quality, views: &[&View], w: u32, h: u32, args: &[String]) -> core::result::Result<(), String> {
    let num = |k: &str, d: usize| arg(args, k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(d);
    let (frames, warmup) = (num("--frames", 240), num("--warmup", 60));
    let e = |x: GpuError| format!("{x}");
    st.r.set_size(w, h).map_err(e)?;
    let color = dev.create_texture(&TextureDesc::d2(w, h, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)).map_err(e)?;
    out(&format!("  Messung: {w} x {h}, {frames} Bilder nach {warmup}, Morgen, FXAA\n"));
    let mut first = true;
    for v in views {
        st.s.set_camera(&camera(v, w as f64 / h as f64));
        for all in [true, false] {
            configure(&mut st.s, q, &light_with(Daylight::Morning, args), if all { ALL } else { OLD }).map_err(e)?;
            st.s.set_stats(true);
            let _ = st.s.take_stats();
            let (mut interval, mut last) = (Vec::new(), 0u64);
            for k in 0..warmup + frames {
                st.s.wait_slot().map_err(e)?;
                let now = plat::time_us();
                if k > warmup {
                    interval.push((now - last) as f64 / 1000.0);
                }
                last = now;
                st.s.set_time(k as f64 / 60.0);
                st.s.prepare(&mut st.r).map_err(e)?;
                let mut enc = dev.encoder().map_err(e)?;
                let ca = ColorAttachment { view: color.view(), load: Load::Clear, clear: light(Daylight::Morning).clear, store: true,
                                           before: if first { Layout::Undefined } else { Layout::ColorTarget }, after: Layout::ColorTarget };
                first = false;
                st.r.record(&mut enc, &st.s, ca, None).map_err(e)?;
                let id = dev.queue().submit([enc.finish().map_err(e)?]).map_err(e)?;
                st.s.submitted(id);
            }
            dev.wait_idle().map_err(e)?;
            st.s.collect_stats();
            let stats = st.s.take_stats();
            st.s.set_stats(false);
            let mut t: Vec<f64> = stats.iter().filter(|x| x.frame as usize >= warmup).filter_map(|x| x.stamps.map(|a| a[3] - a[0])).collect();
            let what = if t.is_empty() {
                t = interval;
                "Abstand"
            } else {
                "GPU"
            };
            t.sort_by(|a, b| a.total_cmp(b));
            let (m, p95) = if t.is_empty() { (0.0, 0.0) } else { (t[t.len() / 2], t[(t.len() * 95 / 100).min(t.len() - 1)]) };
            out(&format!("  {:<6} {:<4} {what} {m:6.2} ms Median, {p95:6.2} ms 95. Perzentil (Weg {})\n", v.name, if all { "alle" } else { "alt" }, st.s.look_path()));
        }
    }
    Ok(())
}

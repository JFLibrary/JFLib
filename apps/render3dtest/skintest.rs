// skintest -- (GAME2 wave 2a) render3dtest --test skin: skinning on the GPU (docs/RENDER3D.md "Skinning (G7i)") against
// references written here, which share nothing with lib/render3d's skin.rs and skin.wgsl: the joints' matrices as 4 x 4 products
// in f64, linear blend skinning per vertex in f64 (the normal through the inverse of the blended matrix, found by elimination),
// the weights' rounding to 16 bits redone from its definition, then the ray caster (cpu.rs) over the skinned triangles.
//
//   weights     (no GPU) the rounding of weights to 16 bits: sums of exactly 65535, the largest remainders up
//   pixels      a limb of four joints (up to four weights per vertex, given unnormalised) in five poses against the ray caster;
//               the vertices the pass wrote read back against the CPU's skinning; without joints = the skinned mesh itself
//   shadows     a bent limb over a ground plate in the sun against exact shadow rays (the posed mesh casts)
//   bounds      the sphere of the posed joints holds every vertex (the CPU's and the GPU's) in 120 frames of a swing;
//               a sphere too small (the bind pose's) cuts the limb out of a view that sees only its hand
//   many        300 posed meshes of one skinned mesh in their own poses against the ray caster; the pass's stats
//   far         the same image at the origin and at 1e7 (the origin there)
//   occlusion   a limb swinging out from behind a wall: with the occlusion test = without, both against the ray caster
//   frames      three frames in flight with their own joints: each = the same frame drawn alone
//   rules       what add_skinned_mesh, add_posed_mesh, set_joints, set_bounds, prepare, set_lods and remove_mesh refuse
//   glTF        (skingltf.rs) JOINTS_n and WEIGHTS_n of hand-built files, broken files, drawn through upload_skins
//
// Each of the GPU parts on Voll and on a device limited to Basis.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, Instance, InstanceId, Material, MaterialId, MeshId, Renderer, Scene, SkinData, Transform};

use crate::common::*;
use crate::cpu::{self, Look, RefScene};
use crate::skinlimb::*;
use crate::tests::{T, on_levels, ref_camera, shot, sun_of};

/// the sphere around the box of the vertices (an upper bound of the smallest sphere's radius, at most sqrt 3 times it)
fn box_sphere(g: &Geo) -> ([f64; 3], f64) {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in &g.pos {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k] as f64);
            hi[k] = hi[k].max(p[k] as f64);
        }
    }
    let c = [0, 1, 2].map(|k| 0.5 * (lo[k] + hi[k]));
    let r = g.pos.iter().map(|p| cpu::sqrt((0..3).map(|k| (p[k] as f64 - c[k]) * (p[k] as f64 - c[k])).sum())).fold(0.0, f64::max);
    (c, r)
}

// ---------------------------------------------------------------- a renderer with skinned limbs

/// a renderer with the limb as skinned mesh 0, a cube as mesh 1, the colours as materials
pub struct Rig {
    pub r: Renderer,
    pub limb: Skinned,
    pub skinned: MeshId,
    pub cube: MeshId,
    pub materials: Vec<MaterialId>,
}

pub fn rig(dev: &Device, format: Format, limb_mesh: Skinned) -> Result<Rig> {
    let mut r = Renderer::new(dev, &linear_desc(format))?;
    let skinned = r.add_skinned_mesh(&limb_mesh.geo.data(), &limb_mesh.data())?;
    let cube = r.add_mesh(&cube().data())?;
    let mut materials = Vec::new();
    for c in COLORS {
        materials.push(r.add_material(&Material::color(c[0], c[1], c[2]))?);
    }
    Ok(Rig { r, limb: limb_mesh, skinned, cube, materials })
}

/// a posed figure of the rig in a scene: its posed mesh, instance and the spec of its transform
pub struct Posed {
    pub mesh: MeshId,
    pub id: InstanceId,
}

pub fn add_posed(rg: &mut Rig, s: &mut Scene, spec: Spec, joints: Option<&[[f32; 12]]>) -> Result<Posed> {
    let mesh = rg.r.add_posed_mesh(rg.skinned)?;
    let id = s.add(Instance { mesh, material: rg.materials[spec.material as usize], transform: Transform { pos: spec.pos, rot: spec.rot, scale: spec.scale } })?;
    if let Some(j) = joints {
        s.set_joints(id, j)?;
    }
    Ok(Posed { mesh, id })
}

fn ref_scene() -> RefScene {
    let sun = sun_of();
    RefScene::new(sun.direction, sun.color.map(|v| v as f64), sun.ambient.map(|v| v as f64))
}

fn judge(t: &mut T, rs: &RefScene, cam: &Camera, off: &Off, img: &[u8], what: &str) -> cpu::Compared {
    let c = cpu::compare(rs, &ref_camera(cam), off.w, off.h, CLEAR8, img, None);
    t.ok(c.fine(), &format!("{what}: {}", c.text()));
    c
}

/// the posed mesh's vertices as the pass wrote them: positions and normals
fn read_posed(t: &mut T, dev: &Device, r: &Renderer, mesh: MeshId) -> Option<Vec<[f32; 8]>> {
    let info = r.mesh_info(mesh)?;
    let mut v = vec![[0f32; 8]; info.vertices as usize];
    t.res(dev.queue().read_buffer(r.vertex_buffer(), info.base_vertex as u64 * 32, &mut v), "read the posed vertices")?;
    Some(v)
}

/// the largest distance of the GPU's positions and normals from the CPU's
fn vertex_errors(gpu: &[[f32; 8]], cpu: &Geo) -> (f64, f64) {
    let (mut dp, mut dn) = (0.0f64, 0.0f64);
    for (k, v) in gpu.iter().enumerate() {
        for a in 0..3 {
            dp = dp.max((v[a] as f64 - cpu.pos[k][a] as f64).abs());
            dn = dn.max((v[4 + a] as f64 - cpu.nrm[k][a] as f64).abs());
        }
    }
    (dp, dn)
}

// ---------------------------------------------------------------- the test

pub fn skin(t: &mut T) {
    weights(t);
    on_levels(t, &mut |t, dev, level| { let _ = skin_on(t, dev, level); });
    crate::skingltf::files(t);
    on_levels(t, &mut |t, dev, level| { let _ = crate::skingltf::drawn(t, dev, level); });
}

/// (no GPU) the rounding of weights, against its definition and its sums
fn weights(t: &mut T) {
    let mut rng = Rng(2026);
    let (mut sums, mut bad) = (0u32, 0u32);
    for i in 0..20000 {
        let mut w = [0f32; 4];
        for k in 0..4 {
            // some zeros, some tiny, some huge
            w[k] = match rng.below(5) {
                0 => 0.0,
                1 => rng.range(0.0, 1e-6) as f32,
                2 => rng.range(0.0, 1e6) as f32,
                _ => rng.range(0.0, 1.0) as f32,
            };
        }
        if w.iter().all(|&x| x == 0.0) {
            w[i % 4] = 1.0;
        }
        let q = round16(w);
        sums += (q.iter().sum::<u32>() == 65535) as u32;
        // every place within 1 of its exact share
        let sum: f64 = w.iter().map(|&x| x as f64).sum();
        bad += (0..4).any(|k| (q[k] as f64 - w[k] as f64 / sum * 65535.0).abs() >= 1.0) as u32;
    }
    t.ok(sums == 20000 && bad == 0, &format!("weights rounded to 16 bits: {sums} of 20000 sum to 65535, {bad} a place 1 or more from its share"));
}

fn skin_on(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    pixels(t, dev, level)?;
    shadows(t, dev, level)?;
    bounds(t, dev, level)?;
    many(t, dev, level)?;
    far(t, dev, level)?;
    occlusion(t, dev, level)?;
    frames(t, dev, level)?;
    rules(t, dev, level)?;
    Some(())
}

fn pixels(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut rg = t.res(rig(dev, Format::Rgba8Unorm, limb(24, 32)), "the limb")?;
    let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    let cam = camera([1.5, 2.0, 5.0], [0.0, 1.0, 0.0], W, H);
    for (k, (a, s)) in POSES.iter().enumerate() {
        let mut sc = t.res(Scene::new(&rg.r), "Scene::new")?;
        sc.set_sun(&sun_of());
        sc.set_camera(&cam);
        let spec = Spec { mesh: 0, material: (k % 3) as u32, pos: [0.25, -0.5, 0.0], rot: quat([0.0, 1.0, 0.0], 0.3 * k as f64), scale: [1.0; 3] };
        let pal = palette(&limb_pose(*a, *s));
        let p = t.res(add_posed(&mut rg, &mut sc, spec, Some(&pal)), "a posed limb")?;
        let img = shot(t, dev, &mut off, &mut rg.r, &mut sc, "a pose")?;
        let mut rs = ref_scene();
        rs.add_look(&skin_cpu(&rg.limb, &pal, false), &spec, Look::color(COLORS[spec.material as usize]));
        judge(t, &rs, &cam, &off, &img, &format!("{level}: the limb in pose {k} against the ray caster"));
        // the pass's vertices against the CPU's skinning with the weights rounded as the GPU has them
        let v = read_posed(t, dev, &rg.r, p.mesh)?;
        let (dp, dn) = vertex_errors(&v, &skin_cpu(&rg.limb, &pal, true));
        t.ok(dp < 4e-6 && dn < 4e-6, &format!("{level}: pose {k}: the {} vertices the pass wrote against the CPU's skinning: positions {dp:.1e}, normals {dn:.1e}", v.len()));
        if k == 0 {
            // without joints: the bind pose, the same image as the skinned mesh drawn itself
            t.res(sc.set_joints(p.id, &[]), "set_joints none")?;
            let none = shot(t, dev, &mut off, &mut rg.r, &mut sc, "no joints")?;
            let mut s2 = t.res(Scene::new(&rg.r), "Scene::new")?;
            s2.set_sun(&sun_of());
            s2.set_camera(&cam);
            t.res(s2.add(Instance { mesh: rg.skinned, material: rg.materials[0], transform: Transform { pos: spec.pos, rot: spec.rot, scale: spec.scale } }), "the skinned mesh")?;
            let own = shot(t, dev, &mut off, &mut rg.r, &mut s2, "the skinned mesh")?;
            let (n, _) = diff(&none, &own);
            let (m, mm) = diff(&img, &own);
            // (the bind pose's joints blend to weights that sum to 1 in f32 only up to its rounding)
            t.ok(n == 0 && m <= 8 && mm <= 2, &format!("{level}: without joints a posed mesh draws as its skinned mesh ({n} pixels differ); with the bind pose's joints {m} (largest {mm})"));
            let st = sc.skin_stats();
            t.ok(st.instances == 1 && st.posed == 0 && st.vertices == rg.limb.geo.pos.len() as u64,
                 &format!("{level}: the pass's stats without joints: {} instance, {} with joints, {} vertices", st.instances, st.posed, st.vertices));
        }
    }
    Some(())
}

fn shadows(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut rg = t.res(rig(dev, Format::Rgba8Unorm, limb(24, 32)), "the limb")?;
    let (w, h) = (SHADOW_W, SHADOW_H);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let cam = camera([2.0, 4.5, 6.0], [0.0, 0.5, 0.0], w, h);
    let mut sc = t.res(Scene::new(&rg.r), "Scene::new")?;
    let sun = render3d::Sun { direction: [0.35, 0.9, 0.25], ..sun_of() };
    sc.set_sun(&sun);
    sc.set_camera(&cam);
    t.res(sc.set_shadows(Some(&SHADOWS)), "set_shadows")?;
    let ground = Spec { mesh: 1, material: 3, pos: [0.0, -0.1, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [4.0, 0.1, 4.0] };
    t.res(sc.add(Instance { mesh: rg.cube, material: rg.materials[3], transform: Transform { pos: ground.pos, rot: ground.rot, scale: ground.scale } }), "ground")?;
    let pal = palette(&limb_pose([1.1, 1.3, -0.6, 0.4], [1.0; 3]));
    let spec = Spec { mesh: 0, material: 0, pos: [-0.4, 0.5, 0.2], rot: quat([0.0, 1.0, 0.0], 0.5), scale: [1.0; 3] };
    t.res(add_posed(&mut rg, &mut sc, spec, Some(&pal)), "a posed limb")?;
    let img = shot(t, dev, &mut off, &mut rg.r, &mut sc, "shadows")?;
    let mut rs = RefScene::new(sun.direction, sun.color.map(|v| v as f64), sun.ambient.map(|v| v as f64));
    rs.shadows = true;
    rs.add_look(&cube(), &ground, Look::color(COLORS[3]));
    let skinned = skin_cpu(&rg.limb, &pal, false);
    rs.add_look(&skinned, &spec, Look::color(COLORS[0]));
    let c = cpu::compare_shadows(&rs, &ref_camera(&cam), w, h, CLEAR8, &img, 1);
    t.ok(c.bad == 0 && c.edges_bad == 0 && c.inside * 2000 <= c.on_objects && c.shadowed > 200,
         &format!("{level}: a bent limb's shadow on the ground against exact shadow rays: {}", c.text()));
    // the test can tell: the same image against the limb's bind pose casting
    let mut rb = RefScene::new(sun.direction, sun.color.map(|v| v as f64), sun.ambient.map(|v| v as f64));
    rb.shadows = true;
    rb.add_look(&cube(), &ground, Look::color(COLORS[3]));
    rb.add_look_as(&skinned, &spec, Look::color(COLORS[0]), true, false);
    rb.add_look_as(&rg.limb.geo, &spec, Look::color(COLORS[0]), false, true);
    let cb = cpu::compare_shadows(&rb, &ref_camera(&cam), w, h, CLEAR8, &img, 1);
    t.ok(cb.bad + cb.inside > 200, &format!("{level}: the test can tell: against the bind pose's shadow {} wrong, {} inside", cb.bad, cb.inside));
    Some(())
}

/// a swing of the limb over 120 frames: every vertex in the sphere the scene took, the CPU's and the pass's
fn bounds(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut rg = t.res(rig(dev, Format::Rgba8Unorm, limb(16, 24)), "the limb")?;
    let mut off = t.res(Off::new(dev, 64, 64, Format::Rgba8Unorm), "target")?;
    let mut sc = t.res(Scene::new(&rg.r), "Scene::new")?;
    sc.set_camera(&camera([0.0, 1.0, 8.0], [0.0, 1.0, 0.0], 64, 64));
    let spec = Spec { mesh: 0, material: 1, pos: [3.0, 1.0, -2.0], rot: quat(cpu::norm([1.0, 1.0, 0.0]), 0.7), scale: [1.5, 1.5, 1.5] };
    let p = t.res(add_posed(&mut rg, &mut sc, spec, None), "a posed limb")?;
    let (mut inside, mut gpu_inside, mut same, mut frames) = (true, true, true, 0u32);
    let (mut worst, mut loose) = (0.0f64, 0.0f64);
    for f in 0..120 {
        let x = f as f64 / 120.0 * core::f64::consts::TAU;
        let (s1, c1) = cpu::sincos(x);
        let (s2, _) = cpu::sincos(2.0 * x + 0.5);
        let scale = [1.0 + 0.4 * s1, 1.0 - 0.3 * s2, 1.0 + 0.2 * c1];
        let pal = palette(&limb_pose([1.4 * s1, 2.4 * (0.5 + 0.5 * c1), 1.3 * s2, 0.9 * c1], scale));
        t.res(sc.set_joints(p.id, &pal), "set_joints")?;
        shot(t, dev, &mut off, &mut rg.r, &mut sc, "a frame of the swing")?;
        let Some(b) = t.res(sc.instance_bounds(p.id), "instance_bounds")? else {
            t.ok(false, &format!("{level}: frame {f}: no sphere of the joints"));
            return None;
        };
        same &= rg.r.posed_bounds(p.mesh, &pal) == Some(b);
        for rounded in [false, true] {
            let g = skin_cpu(&rg.limb, &pal, rounded);
            for q in &g.pos {
                let d = cpu::sqrt((0..3).map(|k| (q[k] as f64 - b.0[k]) * (q[k] as f64 - b.0[k])).sum());
                worst = worst.max(d / b.1);
                inside &= d <= b.1;
            }
            if !rounded {
                loose = loose.max(b.1 / box_sphere(&g).1);
            }
        }
        let v = read_posed(t, dev, &rg.r, p.mesh)?;
        for q in &v {
            let d = cpu::sqrt((0..3).map(|k| (q[k] as f64 - b.0[k]) * (q[k] as f64 - b.0[k])).sum());
            gpu_inside &= d <= b.1;
        }
        frames += 1;
    }
    t.ok(inside && gpu_inside && same && frames == 120,
         &format!("{level}: a swing of 120 frames (bent, twisted, a joint scaled): every vertex in the joints' sphere (the CPU's {inside}, the pass's {gpu_inside}, \
                   at most {:.3} of the radius from its centre); the scene's sphere = Renderer::posed_bounds {same}; the sphere at most {loose:.2} times that of the \
                   vertices' box", worst));
    // a sphere too small cuts: the limb bent sideways, a view of its hand only; with the bind pose's sphere it is gone
    let (w, h) = (96u32, 96u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let mut sc = t.res(Scene::new(&rg.r), "Scene::new")?;
    sc.set_sun(&sun_of());
    let cam = Camera::look_at([-1.9, 0.3, 2.5], [-1.9, 0.3, 0.0], [0.0, 1.0, 0.0], 0.5, 1.0, 0.05, f64::INFINITY);
    sc.set_camera(&cam);
    let spec = Spec { mesh: 0, material: 0, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };
    let pal = palette(&limb_pose([1.45, 0.0, 0.0, 0.0], [1.0; 3]));
    let p = t.res(add_posed(&mut rg, &mut sc, spec, Some(&pal)), "a posed limb")?;
    let img = shot(t, dev, &mut off, &mut rg.r, &mut sc, "the hand")?;
    let mut rs = ref_scene();
    rs.add_look(&skin_cpu(&rg.limb, &pal, false), &spec, Look::color(COLORS[0]));
    let c = judge(t, &rs, &cam, &off, &img, &format!("{level}: the limb bent sideways, a view of its hand only, the joints' sphere"));
    let bind = rg.r.cull_sphere(rg.skinned)?;
    t.res(sc.set_bounds(p.id, Some(bind)), "set_bounds")?;
    let cut = shot(t, dev, &mut off, &mut rg.r, &mut sc, "the hand, cut")?;
    let k = cpu::compare(&rs, &ref_camera(&cam), w, h, CLEAR8, &cut, None);
    let clear = cut.chunks_exact(4).all(|px| px[..3] == CLEAR8);
    t.ok(c.solid_hit > 500 && k.bad > 500 && clear,
         &format!("{level}: the same with the bind pose's sphere (set_bounds): the hand is cut ({} wrong of {} solid pixels on the limb, nothing drawn: {clear})", k.bad, c.solid_hit));
    t.res(sc.set_bounds(p.id, None), "set_bounds")?;
    let back = shot(t, dev, &mut off, &mut rg.r, &mut sc, "the hand again")?;
    t.ok(diff(&back, &img).0 == 0, &format!("{level}: set_bounds(None): the joints' sphere again, the same image"));
    Some(())
}

/// 300 posed meshes of one skinned mesh, each in a pose of its own
fn many(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut rg = t.res(rig(dev, Format::Rgba8Unorm, limb(10, 12)), "the limb")?;
    let (w, h) = (GALLERY_W, GALLERY_H);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let mut sc = t.res(Scene::new(&rg.r), "Scene::new")?;
    sc.set_sun(&sun_of());
    let cam = camera([0.0, 9.0, 26.0], [0.0, 0.0, -2.0], w, h);
    sc.set_camera(&cam);
    let mut rs = ref_scene();
    let mut rng = Rng(300);
    for i in 0..300 {
        let (x, z) = ((i % 20) as f64 * 1.6 - 15.2, (i / 20) as f64 * -1.8 + 8.0);
        let spec = Spec { mesh: 0, material: (i % 4) as u32, pos: [x, 0.0, z], rot: quat([0.0, 1.0, 0.0], rng.range(0.0, 6.0)), scale: [0.7; 3] };
        let pose = [rng.range(-1.2, 1.2), rng.range(-2.0, 2.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)];
        let pal = palette(&limb_pose(pose, [rng.range(0.7, 1.3), rng.range(0.7, 1.3), rng.range(0.7, 1.3)]));
        t.res(add_posed(&mut rg, &mut sc, spec, Some(&pal)), "a posed limb")?;
        rs.add_look(&skin_cpu(&rg.limb, &pal, false), &spec, Look::color(COLORS[spec.material as usize]));
    }
    let img = shot(t, dev, &mut off, &mut rg.r, &mut sc, "300 limbs")?;
    let c = judge(t, &rs, &cam, &off, &img, &format!("{level}: 300 posed meshes of one skinned mesh, each in its own pose"));
    let st = sc.skin_stats();
    t.ok(st.instances == 300 && st.posed == 300 && st.joints == 1200 && st.vertices == 300 * rg.limb.geo.pos.len() as u64 && c.objects_seen > 150,
         &format!("{level}: the pass: {} instances, {} with joints, {} joints, {} vertices, {} bytes; {} limbs seen", st.instances, st.posed, st.joints, st.vertices, st.bytes, c.objects_seen));
    Some(())
}

/// the same image at the origin and at 1e7
fn far(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut imgs = Vec::new();
    for at in [[0.0, 0.0, 0.0], [1e7 + 0.25, -2e6, 1e7 - 0.5]] {
        let mut rg = t.res(rig(dev, Format::Rgba8Unorm, limb(24, 32)), "the limb")?;
        let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
        let mut sc = t.res(Scene::new(&rg.r), "Scene::new")?;
        sc.set_sun(&sun_of());
        sc.set_origin(at);
        let cam = camera([at[0] + 1.5, at[1] + 2.0, at[2] + 5.0], [at[0], at[1] + 1.0, at[2]], W, H);
        sc.set_camera(&cam);
        let pal = palette(&limb_pose([-0.7, 1.6, 0.9, 0.6], [1.0; 3]));
        let spec = Spec { mesh: 0, material: 2, pos: [at[0] + 0.25, at[1] - 0.5, at[2]], rot: quat([0.0, 1.0, 0.0], 0.6), scale: [1.0; 3] };
        t.res(add_posed(&mut rg, &mut sc, spec, Some(&pal)), "a posed limb")?;
        let img = shot(t, dev, &mut off, &mut rg.r, &mut sc, "far")?;
        if at[0] != 0.0 {
            let mut rs = ref_scene();
            rs.add_look(&skin_cpu(&rg.limb, &pal, false), &spec, Look::color(COLORS[2]));
            judge(t, &rs, &cam, &off, &img, &format!("{level}: a posed limb at 1e7 (the origin there) against the ray caster"));
        }
        imgs.push(img);
    }
    let (n, m) = diff(&imgs[0], &imgs[1]);
    t.ok(n == 0, &format!("{level}: the same posed limb at the origin and at 1e7: {n} pixels differ (largest {m})"));
    Some(())
}

/// a limb swinging out from behind a wall: the occlusion test's two phases with the joints' spheres
fn occlusion(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut outs = [Vec::new(), Vec::new()];
    let cam = camera([0.0, 1.2, 6.0], [0.0, 1.0, 0.0], W, H);
    let wall = Spec { mesh: 1, material: 3, pos: [-1.2, 1.0, 1.5], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.3, 1.5, 0.1] };
    let spec = Spec { mesh: 0, material: 1, pos: [-1.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };
    for (k, on) in [false, true].into_iter().enumerate() {
        let mut rg = t.res(rig(dev, Format::Rgba8Unorm, limb(16, 24)), "the limb")?;
        let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
        let mut sc = t.res(Scene::new(&rg.r), "Scene::new")?;
        sc.set_sun(&sun_of());
        sc.set_camera(&cam);
        sc.set_occlusion(on);
        t.res(sc.add(Instance { mesh: rg.cube, material: rg.materials[3], transform: Transform { pos: wall.pos, rot: wall.rot, scale: wall.scale } }), "wall")?;
        let p = t.res(add_posed(&mut rg, &mut sc, spec, None), "a posed limb")?;
        for f in 0..8 {
            let pal = palette(&limb_pose([0.25 - 0.3 * f as f64, 0.2 * f as f64, 0.0, 0.0], [1.0; 3]));
            t.res(sc.set_joints(p.id, &pal), "set_joints")?;
            let img = shot(t, dev, &mut off, &mut rg.r, &mut sc, "a frame")?;
            if on && (f == 0 || f == 7) {
                let mut rs = ref_scene();
                rs.add_look(&cube(), &wall, Look::color(COLORS[3]));
                rs.add_look(&skin_cpu(&rg.limb, &pal, false), &spec, Look::color(COLORS[1]));
                judge(t, &rs, &cam, &off, &img, &format!("{level}: frame {f} of the limb swinging out from behind a wall, with the occlusion test"));
            }
            outs[k].push(img);
        }
    }
    let differ: u32 = outs[0].iter().zip(outs[1].iter()).map(|(a, b)| diff(a, b).0).sum();
    t.ok(differ == 0, &format!("{level}: 8 frames of the swing with the occlusion test = without: {differ} pixels differ"));
    Some(())
}

/// three frames in flight, each with its own joints: each = that frame drawn alone
fn frames(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let poses: Vec<Vec<[f32; 12]>> = POSES[1..4].iter().map(|(a, s)| palette(&limb_pose(*a, *s))).collect();
    let cam = camera([1.5, 2.0, 5.0], [0.0, 1.0, 0.0], W, H);
    let spec = Spec { mesh: 0, material: 0, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };
    let mut r = t.res(Renderer::new(dev, &frames_desc(3)), "Renderer::new")?;
    let limb_mesh = limb(24, 32);
    let skinned = t.res(r.add_skinned_mesh(&limb_mesh.geo.data(), &limb_mesh.data()), "add_skinned_mesh")?;
    let mat = t.res(r.add_material(&Material::color(COLORS[0][0], COLORS[0][1], COLORS[0][2])), "material")?;
    let posed = t.res(r.add_posed_mesh(skinned), "add_posed_mesh")?;
    let mut sc = t.res(Scene::new(&r), "Scene::new")?;
    sc.set_sun(&sun_of());
    sc.set_camera(&cam);
    let id = t.res(sc.add(Instance { mesh: posed, material: mat, transform: Transform::at(spec.pos) }), "add")?;
    let mut offs = Vec::new();
    let mut ids = Vec::new();
    for p in &poses {
        t.res(sc.set_joints(id, p), "set_joints")?;
        let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
        ids.push(t.res(off.submit(&mut r, &mut sc), "a frame in flight")?);
        offs.push(off);
    }
    for i in &ids {
        t.res(dev.wait(*i, 10_000_000_000), "wait")?;
    }
    let mut differ = 0;
    for (k, p) in poses.iter().enumerate() {
        let a = t.res(offs[k].read(), "read")?;
        let mut rg = t.res(rig(dev, Format::Rgba8Unorm, limb(24, 32)), "the limb")?;
        let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
        let mut s1 = t.res(Scene::new(&rg.r), "Scene::new")?;
        s1.set_sun(&sun_of());
        s1.set_camera(&cam);
        t.res(add_posed(&mut rg, &mut s1, spec, Some(p)), "alone")?;
        let b = shot(t, dev, &mut off, &mut rg.r, &mut s1, "alone")?;
        differ += diff(&a, &b).0;
    }
    t.ok(differ == 0, &format!("{level}: three frames in flight with their own joints = each drawn alone: {differ} pixels differ"));
    Some(())
}

/// what the API refuses
fn rules(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let inv = |x: gpu::Result<MeshId>| matches!(x, Err(GpuError::Invalid(_)));
    let inv0 = |x: gpu::Result<()>| matches!(x, Err(GpuError::Invalid(_)));
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let l = limb(8, 4);
    let g = l.geo.data();
    let n = l.geo.pos.len();
    let with = |j: &[[u16; 4]], w: &[[f32; 4]], c: u32| -> (Vec<[u16; 4]>, Vec<[f32; 4]>, u32) { (j.to_vec(), w.to_vec(), c) };
    let mut bad_w = l.weights.clone();
    bad_w[3] = [0.0; 4];
    let mut neg_w = l.weights.clone();
    neg_w[5] = [1.0, -0.5, 0.0, 0.0];
    let mut nan_w = l.weights.clone();
    nan_w[2][1] = f32::NAN;
    let mut far_j = l.joints.clone();
    far_j[7][2] = 4;
    let cases = [with(&l.joints[..n - 1], &l.weights, 4), with(&l.joints, &l.weights[..n - 1], 4), with(&l.joints, &bad_w, 4), with(&l.joints, &neg_w, 4),
                 with(&l.joints, &nan_w, 4), with(&far_j, &l.weights, 4), with(&l.joints, &l.weights, 0), with(&l.joints, &l.weights, render3d::SKIN_JOINTS_MAX + 1)];
    let meshes = r.mesh_count();
    let refused = cases.iter().filter(|(j, w, c)| inv(r.add_skinned_mesh(&g, &SkinData { joints: j, weights: w, joint_count: *c }))).count();
    t.ok(refused == cases.len() && r.mesh_count() == meshes,
         &format!("{level}: add_skinned_mesh refuses {refused} of {} (joints or weights not one per vertex, weights all 0, negative, NaN, a joint beyond the count, 0 joints, too many) and keeps no mesh", cases.len()));
    let skinned = t.res(r.add_skinned_mesh(&g, &l.data()), "add_skinned_mesh")?;
    let plain = t.res(r.add_mesh(&cube().data()), "add_mesh")?;
    let mat = t.res(r.add_material(&Material::color(1.0, 1.0, 1.0)), "material")?;
    let posed = t.res(r.add_posed_mesh(skinned), "add_posed_mesh")?;
    let info = r.skin_info(posed);
    let sinfo = r.skin_info(skinned);
    t.ok(inv(r.add_posed_mesh(plain)) && inv(r.add_posed_mesh(posed)) && inv(r.add_posed_mesh(MeshId(999))) && r.skin_info(plain).is_none()
         && info.is_some_and(|i| i.posed && i.skinned == skinned && i.joint_count == 4) && sinfo.is_some_and(|i| !i.posed && i.posed_meshes == 1),
         &format!("{level}: add_posed_mesh refuses a plain mesh, a posed one, an unknown one; skin_info {info:?}, {sinfo:?}"));
    let a = r.mesh_info(posed)?;
    let b = r.mesh_info(skinned)?;
    t.ok(a.first_index == b.first_index && a.indices == b.indices && a.vertices == b.vertices && a.base_vertex != b.base_vertex,
         &format!("{level}: a posed mesh has the skinned mesh's indices ({} from {}) and {} vertices of its own from {}", a.indices, a.first_index, a.vertices, a.base_vertex));
    let lod = render3d::Lod { mesh: Some(plain), below: 0.1 };
    t.ok(inv0(r.set_lods(posed, &[lod])) && inv0(r.set_lods(plain, &[render3d::Lod { mesh: Some(posed), below: 0.1 }])),
         &format!("{level}: set_lods refuses levels of a posed mesh and a posed mesh as a level"));
    let mut sc = t.res(Scene::new(&r), "Scene::new")?;
    let id = t.res(sc.add(Instance { mesh: posed, material: mat, transform: Transform::at([0.0; 3]) }), "add")?;
    let nan = [[f32::NAN; 12]; 4];
    let ok_pal = palette(&limb_pose([0.1, 0.2, 0.3, 0.4], [1.0; 3]));
    let set_refused = [inv0(sc.set_joints(id, &nan)), inv0(sc.set_joints(id, &vec![[0.0; 12]; render3d::SKIN_JOINTS_MAX as usize + 1])),
                       inv0(sc.set_bounds(id, Some(([0.0, f64::NAN, 0.0], 1.0)))), inv0(sc.set_bounds(id, Some(([0.0; 3], -1.0))))];
    t.ok(set_refused.iter().all(|&x| x), &format!("{level}: set_joints refuses NaN and too many joints, set_bounds a NaN centre and a negative radius ({} of 4)",
                                                   set_refused.iter().filter(|&&x| x).count()));
    // prepare: joints not as many as the skin's; joints on an instance of a plain mesh; a second instance of a posed mesh
    t.res(sc.set_joints(id, &ok_pal[..3]), "set_joints")?;
    let few = inv0(sc.prepare(&mut r));
    t.res(sc.set_joints(id, &ok_pal), "set_joints")?;
    let fine = sc.prepare(&mut r).is_ok();
    let id2 = t.res(sc.add(Instance { mesh: plain, material: mat, transform: Transform::at([3.0, 0.0, 0.0]) }), "add")?;
    t.res(sc.set_joints(id2, &ok_pal), "set_joints")?;
    let on_plain = inv0(sc.prepare(&mut r));
    t.res(sc.set_joints(id2, &[]), "set_joints")?;
    let fine2 = sc.prepare(&mut r).is_ok();
    let id3 = t.res(sc.add(Instance { mesh: posed, material: mat, transform: Transform::at([-3.0, 0.0, 0.0]) }), "add")?;
    let twice = inv0(sc.prepare(&mut r));
    t.res(sc.remove(id3), "remove")?;
    let fine3 = sc.prepare(&mut r).is_ok();
    t.ok(few && fine && on_plain && fine2 && twice && fine3,
         &format!("{level}: prepare refuses 3 joints for a skin of 4 ({few}), joints on a plain mesh's instance ({on_plain}), two instances of one posed mesh ({twice}); fine after each fix ({fine} {fine2} {fine3})"));
    // removal: the skinned mesh stays while its posed mesh does; a posed mesh used by a scene stays
    let keep = inv0(r.remove_mesh(skinned)) && inv0(r.remove_mesh(posed));
    t.res(sc.remove(id), "remove")?;
    let gone = r.remove_mesh(posed).is_ok() && r.remove_mesh(skinned).is_ok() && r.skin_info(skinned).is_none();
    // the slots and ranges again: a new skinned mesh and posed mesh draw
    let again = r.add_skinned_mesh(&g, &l.data()).and_then(|s| r.add_posed_mesh(s));
    t.ok(keep && gone && again.is_ok(), &format!("{level}: remove_mesh keeps a skinned mesh with a posed mesh and a posed mesh in use ({keep}); after both, both go ({gone}); new ones take their places"));
    Some(())
}

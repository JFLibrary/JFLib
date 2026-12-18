// farshadowtest -- (GAME2 engine wave 1) render3d's sun shadows beyond the cascades against exact rays: hills (terraintest's
// reference clipmap) and boxes standing on them, a ray from every point towards the sun
//
//   rays      pictures from above and along the land, the near map and the far one, a low sun and a high one: the share of the sun
//             each pixel shows (from three pictures: with the shadows, without, without the sun) against its ray's; what lies
//             within a few texels of a shadow's edge may be between
//   seam      with cascades near the eye: their shadow goes over into the far maps' without a bright ring
//   calm      the maps are not made anew while the camera goes a little, turns, or other things move; made anew about another place
//             they say the same of the land; what casts comes and goes, the sun moves
//   off       without them the picture as before byte for byte; what is refused

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Camera, FarShadows, Instance, InstanceId, Material, MaterialId, MeshId, Renderer, Scene, Shadows, SoftShadows, Sun, TerrainDesc, TerrainLayer, Tonemap, Transform};

use crate::common::*;
use crate::cpu::{self, exp, floor, norm, sqrt};
use crate::terraintest::{Fed, RefClip, Samples};
use crate::tests::{T, on_levels, ref_camera, shot_clear};

type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul(a: V, k: f64) -> V {
    a.map(|v| v * k)
}

const W: u32 = 160;
const H: u32 = 120;

// ---------------------------------------------------------------- the land and its reference

/// hills some 20 m high, 80 m across
struct Hills;

impl Samples for Hills {
    fn sample(&self, k: u32, x: i64, z: i64) -> (f32, [u8; 4]) {
        let (x, z) = ((x << k) as f64, (z << k) as f64);
        let bump = |cx: f64, cz: f64, r: f64, h: f64| h * exp(-((x - cx) * (x - cx) + (z - cz) * (z - cz)) / (2.0 * r * r));
        let h = bump(70.0, -55.0, 20.0, 18.0) + bump(-60.0, 50.0, 14.0, 12.0) + bump(300.0, 100.0, 45.0, 40.0) + bump(-260.0, -220.0, 40.0, 35.0) + 0.6 * geom::height::noise2(x / 31.0, z / 31.0, 4);
        (h as f32, [255, 0, 0, 0])
    }
    fn top(&self) -> f64 {
        60.0
    }
}

/// boxes: the middle of the foot, half the sides, the height
const BOXES: [([f64; 3], [f64; 2], f64); 6] = [([0.0, 0.0, 0.0], [9.0, 5.0], 14.0), ([-30.0, 0.0, -40.0], [4.0, 4.0], 30.0), ([25.0, 0.0, 45.0], [20.0, 3.0], 9.0),
                                               ([-210.0, 0.0, 130.0], [16.0, 16.0], 28.0), ([150.0, 0.0, -230.0], [30.0, 12.0], 22.0), ([60.0, 0.0, 240.0], [12.0, 30.0], 25.0)];

struct Box3 {
    lo: V,
    hi: V,
}

/// the land and the boxes as rays meet them
struct Ref<'a> {
    clip: RefClip<'a>,
    boxes: Vec<Box3>,
    sun: V,
}

impl Ref<'_> {
    /// the nearest meeting of a ray with a box: its parameter, the face's normal
    fn boxed(&self, o: V, d: V, tmin: f64) -> Option<(f64, V)> {
        let mut best: Option<(f64, V)> = None;
        for b in &self.boxes {
            let (mut t0, mut t1, mut n) = (f64::NEG_INFINITY, f64::INFINITY, [0.0; 3]);
            for k in 0..3 {
                if d[k] == 0.0 {
                    if o[k] < b.lo[k] || o[k] > b.hi[k] {
                        t1 = f64::NEG_INFINITY;
                    }
                    continue;
                }
                let (a, c) = ((b.lo[k] - o[k]) / d[k], (b.hi[k] - o[k]) / d[k]);
                if a.min(c) > t0 {
                    t0 = a.min(c);
                    n = [0.0; 3];
                    n[k] = -d[k].signum();
                }
                t1 = t1.min(a.max(c));
            }
            if t0 <= t1 && t0 >= tmin && best.is_none_or(|x| t0 < x.0) {
                best = Some((t0, n));
            }
        }
        best
    }

    /// what a ray meets first: the place, whether it looks up (the land, a roof)
    fn meets(&self, o: V, d: V) -> Option<(V, bool)> {
        let b = self.boxed(o, d, 0.0);
        let l = self.clip.trace(o, d, 0.0, 2e4);
        match (b, l) {
            (Some((t, n)), l) if l.as_ref().is_none_or(|l| t < l.t) => Some((add(o, mul(d, t)), n[1] > 0.5)),
            (_, Some(l)) => Some((l.p, true)),
            _ => None,
        }
    }

    /// the sun reaches the land or roof at (x, z)
    fn lit_at(&self, x: f64, z: f64) -> Option<bool> {
        let (p, _) = self.meets([x, 300.0, z], [0.0, -1.0, 0.0])?;
        Some(self.lit(p))
    }

    fn lit(&self, p: V) -> bool {
        let o = add(p, [0.0, 0.02, 0.0]);
        self.boxed(o, self.sun, 0.0).is_none() && self.clip.trace(o, self.sun, 0.0, 4000.0).is_none()
    }
}

// ---------------------------------------------------------------- the scene

struct Ready {
    r: Renderer,
    s: Scene,
    off: Off,
    cube: MeshId,
    white: MaterialId,
    desc: TerrainDesc,
    boxes: Vec<InstanceId>,
}

const CLEAR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
/// the maps of the tests: 256 m and 1024 m a side
fn maps() -> FarShadows {
    FarShadows::new(-20.0, 80.0).with_size(256).with_spacing([1.0, 4.0])
}

fn sun_at(up: f64, around: f64) -> V {
    let ((s, c), (sa, ca)) = (cpu::sincos(up), cpu::sincos(around));
    [c * ca, s, c * sa]
}

fn light(dir: V, on: bool) -> Sun {
    Sun { direction: dir, color: [if on { 0.8 * core::f32::consts::PI } else { 0.0 }; 3], ambient: [0.15; 3] }
}

fn ready(t: &mut T, dev: &Device) -> Option<Ready> {
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let cube = t.res(r.add_mesh(&cube().data()), "a box")?;
    let white = t.res(r.add_material(&Material { roughness: 1.0, ..Material::color(0.8, 0.8, 0.8) }), "a material")?;
    t.res(r.set_far_caster(cube, true), "set_far_caster")?;
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    s.set_tonemap(Tonemap::None);
    let mut desc = TerrainDesc::new(TerrainLayer::new(white, 4.0));
    (desc.block, desc.levels) = (14, 6);
    t.res(s.set_terrain(Some(&desc)), "set_terrain")?;
    t.res(s.set_shadows(None), "no cascades")?;
    let mut boxes = Vec::new();
    for b in &BOXES {
        boxes.push(t.res(s.add(boxed(b, cube, white)), "a box")?);
    }
    let off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    t.res(r.set_size(W, H), "size")?;
    Some(Ready { r, s, off, cube, white, desc, boxes })
}

/// a box as an instance of the cube (its foot 5 m in the ground)
fn boxed(b: &([f64; 3], [f64; 2], f64), mesh: MeshId, material: MaterialId) -> Instance {
    let h = 0.5 * (b.2 + 5.0);
    Instance { mesh, material, transform: Transform { pos: [b.0[0], b.2 - h, b.0[2]], rot: [0.0, 0.0, 0.0, 1.0], scale: [b.1[0] as f32, h as f32, b.1[1] as f32] } }
}

fn reference<'a>(desc: &TerrainDesc, cam: &Camera, sun: V) -> Ref<'a> {
    let boxes = BOXES.iter().map(|b| Box3 { lo: [b.0[0] - b.1[0], -5.0, b.0[2] - b.1[1]], hi: [b.0[0] + b.1[0], b.2, b.0[2] + b.1[1]] }).collect();
    Ref { clip: RefClip::new(desc, cam.eye, &Hills), boxes, sun: norm(sun) }
}

/// straight down on a square of the land `high` metres high about (x, z)
fn above(x: f64, z: f64, high: f64) -> Camera {
    Camera { eye: [x, 200.0, z], forward: [0.0, -1.0, 0.0], up: [0.0, 0.0, -1.0], fov_y: 1.0, aspect: W as f64 / H as f64, near: 1.0, far: 260.0, ortho: Some(high) }
}

fn along(eye: V, yaw: f64, down: f64) -> Camera {
    let ((s, c), (sd, cd)) = (cpu::sincos(yaw), cpu::sincos(down));
    Camera { eye, forward: [s * cd, -sd, -c * cd], up: [s * sd, cd, -c * sd], fov_y: 0.9, aspect: W as f64 / H as f64, near: 0.2, far: f64::INFINITY, ortho: None }
}

impl Ready {
    fn look(&mut self, t: &mut T, cam: &Camera) -> Option<()> {
        self.s.set_camera(cam);
        self.s.set_origin([floor(cam.eye[0] / 16.0) * 16.0, 0.0, floor(cam.eye[2] / 16.0) * 16.0]);
        t.res(self.s.update_terrain(&Fed(&Hills)), "update_terrain").map(|_| ())
    }

    fn shot(&mut self, t: &mut T, dev: &Device, what: &str) -> Option<Vec<u8>> {
        shot_clear(t, dev, &mut self.off, &mut self.r, &mut self.s, what, CLEAR)
    }

    /// frames until the maps are made
    fn settle(&mut self, t: &mut T, dev: &Device) -> Option<()> {
        for _ in 0..40 {
            self.shot(t, dev, "a frame")?;
            if !self.s.far_shadow_stats().busy {
                return Some(());
            }
        }
        t.ok(false, "the maps are made within 40 frames");
        None
    }

    /// how much of the sun each pixel shows (below 0: the sun does not shine on it, or nothing is there): from the pictures with the
    /// shadows, without any, without the sun
    fn shares(&mut self, t: &mut T, dev: &Device, sun: V) -> Option<Vec<f32>> {
        self.s.set_sun(&light(sun, true));
        self.settle(t, dev)?;
        let with = self.shot(t, dev, "with the shadows")?;
        let (far, near) = (self.s.far_shadows(), self.s.shadows());
        t.res(self.s.set_far_shadows(None), "without")?;
        t.res(self.s.set_shadows(None), "without")?;
        let without = self.shot(t, dev, "without")?;
        self.s.set_sun(&light(sun, false));
        let dark = self.shot(t, dev, "without the sun")?;
        self.s.set_sun(&light(sun, true));
        t.res(self.s.set_shadows(near.as_ref()), "with again")?;
        t.res(self.s.set_far_shadows(far.as_ref()), "with again")?;
        Some((0..with.len() / 4).map(|i| {
            let v = |p: &[u8]| p[4 * i] as f32;
            let all = v(&without) - v(&dark);
            if all < 14.0 { -1.0 } else { (v(&with) - v(&dark)) / all }
        }).collect())
    }
}

/// what a comparison found: pixels compared, of them in shadow, wrong ones, the first of those
struct Found {
    n: usize,
    dark: usize,
    wrong: usize,
    first: String,
}

/// every pixel's share of the sun against the ray's of the point it shows, where all the land within `reach` metres of it is alike
fn compare(rf: &Ref, cam: &Camera, shares: &[f32], reach: &dyn Fn(f64) -> f64) -> Found {
    let rc = ref_camera(cam);
    let mut f = Found { n: 0, dark: 0, wrong: 0, first: String::new() };
    for y in (0..H).step_by(2) {
        for x in (0..W).step_by(2) {
            let share = shares[(y * W + x) as usize];
            if share < 0.0 {
                continue;
            }
            let at = (x as f64 + 0.5, y as f64 + 0.5);
            let (o, d) = (rc.origin(at.0, at.1, W, H), rc.ray(at.0, at.1, W, H));
            let Some((p, up)) = rf.meets(o, norm(d)) else { continue };
            if !up {
                continue;
            }
            let lit = rf.lit(p);
            let far = sqrt((p[0] - cam.eye[0]) * (p[0] - cam.eye[0]) + (p[2] - cam.eye[2]) * (p[2] - cam.eye[2]));
            let r = reach(far);
            let alike = (0..12).all(|k| {
                let (s, c) = cpu::sincos(k as f64 * core::f64::consts::TAU / 8.0);
                let r = if k < 8 { r } else { 0.5 * r };
                rf.lit_at(p[0] + r * c, p[2] + r * s) == Some(lit)
            });
            if !alike {
                continue;
            }
            f.n += 1;
            f.dark += usize::from(!lit);
            if (share - if lit { 1.0 } else { 0.0 }).abs() > 0.25 {
                f.wrong += 1;
                if f.first.is_empty() {
                    f.first = format!("{x},{y} at {:.1} {:.1} {:.1}: {share:.2}, the ray says {lit}", p[0], p[1], p[2]);
                }
            }
        }
    }
    f
}

// ---------------------------------------------------------------- the tests

pub fn farshadow(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        let _ = rays(t, dev, level);
        let _ = calm(t, dev, level);
        let _ = off(t, dev, level);
    });
}

fn rays(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut g = ready(t, dev)?;
    t.res(g.s.set_far_shadows(Some(&maps())), "set_far_shadows")?;
    let low = sun_at(0.21, 0.6);
    // (the reach about a point: two and a half texels of the map it is looked up in, and the soft edge of a shadow's far end, which
    // a low sun draws out over the land; the near map fades out at 110 m)
    let near = |_: f64| 4.5;
    let far = |_: f64| 14.0;
    let both = |d: f64| if d < 100.0 { 4.0 } else { 13.0 };
    type Case<'a> = (&'a str, Camera, V, &'a dyn Fn(f64) -> f64);
    let cases: [Case; 5] = [("from above, the sun 12 degrees up", above(0.0, 0.0, 150.0), low, &near), ("from above, the sun 26 degrees up", above(0.0, 0.0, 150.0), sun_at(0.45, 3.9), &near),
                            ("from above far about, the sun 12 degrees up", above(40.0, 0.0, 620.0), low, &far), ("from above far about, the sun 14 degrees up", above(0.0, 40.0, 620.0), sun_at(0.24, 2.2), &far),
                            ("along the land, the sun 15 degrees up", along([60.0, 50.0, -150.0], 3.55, 0.3), sun_at(0.26, 2.5), &both)];
    for (name, cam, sun, reach) in &cases {
        g.look(t, cam)?;
        let shares = g.shares(t, dev, *sun)?;
        let f = compare(&reference(&g.desc, cam, *sun), cam, &shares, *reach);
        t.ok(f.n > 1200 && f.dark > 40 && f.wrong * 400 <= f.n, &format!("{level}, {name}: {} pixels against their rays, {} in shadow, {} wrong ({})", f.n, f.dark, f.wrong, f.first));
    }
    // a box that does not cast far
    t.res(g.r.set_far_caster(g.cube, false), "set_far_caster")?;
    g.look(t, &cases[1].1)?;
    let shares = g.shares(t, dev, cases[1].2)?;
    let mut rf = reference(&g.desc, &cases[1].1, cases[1].2);
    let f = compare(&rf, &cases[1].1, &shares, &near);
    rf.boxes.clear();
    let alone = compare(&rf, &cases[1].1, &shares, &near);
    t.ok(!g.r.is_far_caster(g.cube) && f.wrong > 20 && alone.wrong * 400 <= alone.n, &format!("{level}: meshes that are no far casters throw no shadow: {} pixels lit where their rays meet a box, {} wrong without them", f.wrong, alone.wrong));
    t.res(g.r.set_far_caster(g.cube, true), "set_far_caster")?;
    // the seam: cascades up to 130 m, then the far maps
    let cam = along([60.0, 50.0, -150.0], 3.55, 0.3);
    let sun = sun_at(0.26, 2.5);
    g.look(t, &cam)?;
    t.res(g.s.set_shadows(Some(&Shadows { distance: 130.0, size: 1024, cascades: 2, reach: 60.0, ..Shadows::DEFAULT })), "cascades")?;
    t.res(g.s.set_soft_shadows(Some(&SoftShadows::new(0.02))), "soft shadows")?;
    let rf = reference(&g.desc, &cam, sun);
    let shares = g.shares(t, dev, sun)?;
    let f = compare(&rf, &cam, &shares, &both);
    t.ok(f.n > 1200 && f.dark > 60 && f.wrong * 400 <= f.n, &format!("{level}, cascades to 130 m and the far maps: {} pixels against their rays, {} in shadow, {} wrong ({})", f.n, f.dark, f.wrong, f.first));
    let maps = g.s.far_shadows();
    t.res(g.s.set_far_shadows(None), "cascades alone")?;
    let shares = g.shares(t, dev, sun)?;
    let f = compare(&rf, &cam, &shares, &both);
    t.ok(f.wrong > 10, &format!("{level}: the cascades alone leave {} pixels lit that lie in shadow", f.wrong));
    t.res(g.s.set_far_shadows(maps.as_ref()), "both")?;
    Some(())
}

fn calm(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut g = ready(t, dev)?;
    let sun = sun_at(0.3, 2.5);
    g.s.set_sun(&light(sun, true));
    t.res(g.s.set_far_shadows(Some(&maps())), "set_far_shadows")?;
    let home = along([0.0, 30.0, 100.0], 0.1, 0.3);
    let at = |dx: f64| Camera { eye: [home.eye[0] + dx, home.eye[1], home.eye[2]], ..home };
    g.look(t, &home)?;
    g.shot(t, dev, "the first frame")?;
    let first = g.s.far_shadow_stats();
    g.settle(t, dev)?;
    t.ok(first.ready == [false, true] && g.s.far_shadow_stats().ready == [true, true] && g.s.far_shadow_stats().made == [1, 1], &format!("{level}: the far map with the first frame, the near one with the second"));
    let a = g.shot(t, dev, "at home")?;
    // a little way, a turn, another thing that moves, a caster that moves by 20 cm: nothing is made anew
    let other = t.res(g.r.add_mesh(&cube().data()), "a mesh")?;
    let ball = t.res(g.s.add(Instance { mesh: other, material: g.white, transform: Transform::at([10.0, 20.0, 60.0]) }), "add")?;
    for k in 0..6 {
        g.look(t, &Camera { forward: along(home.eye, 0.1 + 0.5 * k as f64, 0.3).forward, up: along(home.eye, 0.1 + 0.5 * k as f64, 0.3).up, ..at(4.0 * k as f64) })?;
        t.res(g.s.set_transform(ball, &Transform::at([10.0 + k as f64, 20.0, 60.0])), "set_transform")?;
        g.shot(t, dev, "on the way")?;
    }
    let mut q = boxed(&BOXES[0], g.cube, g.white).transform;
    q.pos[0] += 0.2;
    t.res(g.s.set_transform(g.boxes[0], &q), "set_transform")?;
    g.shot(t, dev, "20 cm")?;
    t.ok(g.s.far_shadow_stats().made == [1, 1] && !g.s.far_shadow_stats().busy, &format!("{level}: the camera goes 20 m and turns, another instance moves, a caster by 20 cm: no map is made anew"));
    q.pos[0] -= 0.2;
    t.res(g.s.set_transform(g.boxes[0], &q), "set_transform")?;
    t.res(g.s.remove(ball), "remove")?;
    g.look(t, &home)?;
    let b = g.shot(t, dev, "at home again")?;
    t.ok(a == b, &format!("{level}: home again: the same picture"));
    // farther: made anew about another place, the same land under the same camera
    let there = at(28.0);
    g.look(t, &there)?;
    g.settle(t, dev)?;
    let c = g.shot(t, dev, "28 m on, the old maps")?;
    let before = g.s.far_shadow_stats().made;
    g.look(t, &at(64.0))?;
    g.settle(t, dev)?;
    g.look(t, &there)?;
    g.settle(t, dev)?;
    let d = g.shot(t, dev, "28 m on, newer maps")?;
    let worst = c.iter().zip(&d).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    let many = c.chunks_exact(4).zip(d.chunks_exact(4)).filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 6)).count();
    t.ok(g.s.far_shadow_stats().made[0] > before[0] && many <= (W * H / 200) as usize, &format!("{level}: the near map anew about another place: {many} pixels differ by more than 6 steps (largest {worst})"));
    // a caster goes and comes back, the sun moves
    g.look(t, &home)?;
    g.settle(t, dev)?;
    let made = g.s.far_shadow_stats().made;
    g.s.invalidate_far_shadows([-1e4; 2], [1e4; 2]);
    g.settle(t, dev)?;
    g.settle(t, dev)?;
    let made = made.map(|n| n + 1);
    let whole = g.shot(t, dev, "with the box")?;
    t.res(g.s.remove(g.boxes[0]), "remove")?;
    g.settle(t, dev)?;
    g.settle(t, dev)?;
    let gone = g.shot(t, dev, "without the box")?;
    t.ok(g.s.far_shadow_stats().made == [made[0] + 1, made[1] + 1] && gone != whole, &format!("{level}: a caster goes: both maps once more ({made:?} -> {:?})", g.s.far_shadow_stats().made));
    g.boxes[0] = t.res(g.s.add(boxed(&BOXES[0], g.cube, g.white)), "add")?;
    g.settle(t, dev)?;
    g.settle(t, dev)?;
    let back = g.shot(t, dev, "with the box again")?;
    let n = back.chunks_exact(4).zip(whole.chunks_exact(4)).filter(|(a, b)| a != b).count();
    t.ok(n == 0, &format!("{level}: it comes back: {n} pixels differ"));
    let made = g.s.far_shadow_stats().made;
    g.s.set_sun(&light(sun_at(0.3, 2.6), true));
    g.settle(t, dev)?;
    g.settle(t, dev)?;
    t.ok(g.s.far_shadow_stats().made == [made[0] + 1, made[1] + 1], &format!("{level}: the sun moved: both maps once more"));
    // two scenes of one renderer: each has its own shadows
    let mut s2 = t.res(Scene::new(&g.r), "Scene::new")?;
    s2.set_tonemap(Tonemap::None);
    s2.set_camera(&home);
    s2.set_sun(&light(sun, true));
    t.res(s2.set_sky_light(Some(&render3d::SkyLight::new([0.2; 3], [0.1; 3]))), "sky")?;
    t.res(s2.add(Instance { mesh: g.cube, material: g.white, transform: Transform { pos: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [80.0, 1.0, 80.0] } }), "a floor")?;
    let alone = shot_clear(t, dev, &mut g.off, &mut g.r, &mut s2, "another scene", CLEAR)?;
    g.settle(t, dev)?;
    let one = g.shot(t, dev, "the first scene")?;
    let again = shot_clear(t, dev, &mut g.off, &mut g.r, &mut s2, "the other scene", CLEAR)?;
    g.settle(t, dev)?;
    let two = g.shot(t, dev, "the first scene again")?;
    t.ok(alone == again && one == two, &format!("{level}: another scene of the same renderer without them: both as they were"));
    Some(())
}

fn off(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut g = ready(t, dev)?;
    let cam = along([0.0, 30.0, 100.0], 0.1, 0.3);
    g.s.set_sun(&light(sun_at(0.3, 2.5), true));
    g.look(t, &cam)?;
    t.res(g.s.set_shadows(Some(&Shadows { distance: 60.0, size: 512, cascades: 2, ..Shadows::DEFAULT })), "cascades")?;
    for look in [false, true] {
        t.res(g.s.set_sky_light(look.then(|| render3d::SkyLight::new([0.3, 0.35, 0.45], [0.2, 0.18, 0.12])).as_ref()), "sky")?;
        let a = g.shot(t, dev, "before")?;
        t.res(g.s.set_far_shadows(Some(&maps())), "set_far_shadows")?;
        g.settle(t, dev)?;
        let b = g.shot(t, dev, "with them")?;
        t.res(g.s.set_far_shadows(None), "off")?;
        let c = g.shot(t, dev, "after")?;
        t.ok(a == c && a != b && g.s.far_shadows().is_none(), &format!("{level}: without them as before, byte for byte ({})", if look { "look.wgsl's picture" } else { "draw.wgsl's" }));
    }
    // a sun at the horizon or under it
    t.res(g.s.set_far_shadows(Some(&maps())), "set_far_shadows")?;
    for up in [0.0, -0.2, 1.5707] {
        g.s.set_sun(&light(sun_at(up, 1.0), true));
        g.shot(t, dev, "a sun at an end")?;
    }
    t.ok(true, &format!("{level}: a sun on the horizon, under it, at the zenith"));
    // refusals
    let bad = [maps().with_size(300), maps().with_size(128), maps().with_spacing([1.0, 1.5]), maps().with_spacing([0.0, 4.0]), FarShadows::new(10.0, 10.0), FarShadows::new(f64::NAN, 10.0)];
    let refused = vec![bad.iter().filter(|d| g.s.set_far_shadows(Some(d)).is_err()).count(), usize::from(g.r.set_far_caster(MeshId(9999), true).is_err())];
    t.ok(refused == [bad.len(), 1] && g.s.far_shadows() == Some(maps()), &format!("{level}: {} descriptions out of range and a mesh the renderer does not have are refused", bad.len()));
    Some(())
}

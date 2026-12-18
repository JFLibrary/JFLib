// lookgallery -- (GAME2 wave 2b) the gallery's picture of style 1, drawn by --dump and in the browser (web.rs,
// tests/engine_web.mjs): every part at once on a small scene (a floor, a wall, columns, a box, a bright ball): ambient
// occlusion at half resolution, soft shadows with blended cascades, the sky light, bloom, an automatic exposure, a
// grading table.  (Engine wave 1) And the air: sky, clouds with their shadows, fog with the sun's shafts between columns that go into
// the distance, a pane seen through it

use render3d::effects::{Dose, Effect, Effects, Source};
use render3d::{Air, Antialias, Ao, AutoExposure, Bloom, Camera, Clouds, Fog, Grade, Instance, Light, Material, MaterialDesc, Renderer, Scene, Shadows, SkyLight, SmokeDetail, SoftShadows, Sun, Transform};

use crate::common::{GALLERY_H, GALLERY_W, arena_camera, arena_in, arena_scene, cube, prism};

/// their names in the gallery
pub const LOOK: [&str; 2] = ["look", "air"];

/// (engine wave 1) the galleries of smoke, dust and fire: `smoke` in the scene above (in linear light before the tone mapper, the layer at half
/// the size), `puffs` in the arena of common.rs (straight into the target before FXAA, the layer as large as the picture)
pub const SMOKE: [&str; 2] = ["smoke", "puffs"];

pub fn smoke_gallery(name: &str, r: &mut Renderer, format: gpu::Format) -> gpu::Result<Scene> {
    r.set_size(GALLERY_W, GALLERY_H)?;
    let mut d = SmokeDetail::new();
    (d.tile, d.frames) = (64, 8);
    let mut s = if name == "smoke" {
        look_gallery(r)?
    } else {
        d.half = false;
        let (mut s, _) = arena_in(r, &arena_scene(None), &arena_camera(GALLERY_W as f64 / GALLERY_H as f64), &Sun::DEFAULT, false)?;
        // (FXAA takes no 32-bit float target)
        if format != gpu::Format::Rgba32Float {
            s.set_antialias(Antialias::Fxaa);
        }
        s
    };
    let eye = s.camera().eye;
    s.set_wind([0.6, 0.2]);
    s.set_particles(1024)?;
    let mut fx = Effects::new(&mut s, Some(&d), &[Effect::Chimney, Effect::Fire, Effect::Dust, Effect::Explosion])?;
    // (in the arena in its free corner, away from the figures)
    let at = |x: f64, y: f64, z: f64| if name == "smoke" { [x, y, z] } else { [x + 4.6, y, z + 4.2] };
    let what = [(Effect::Chimney, at(-1.8, 0.1, 0.9), 0.5), (Effect::Fire, at(0.2, 0.05, 1.0), 0.5), (Effect::Dust, at(2.2, 0.1, 1.6), 0.5)];
    let mut from = what.map(|w| Source::new(w.0));
    let mut lights: alloc::vec::Vec<Light> = alloc::vec::Vec::new();
    for k in 0..40 {
        s.set_time(1.0 + 0.05 * k as f64);
        for (w, q) in what.iter().zip(from.iter_mut()) {
            fx.run(&mut s, q, &Dose::towards(w.1, [0.1, 1.0, 0.0]).sized(w.2).over_ground(0.0), 0.05)?;
        }
        if k == 32 {
            fx.once(&mut s, Effect::Explosion, &Dose::new(at(-0.6, 0.1, -0.9)).sized(0.35).over_ground(0.0))?;
        }
        lights = fx.frame(&mut s, 0.05, eye, 4)?;
    }
    s.set_lights(&lights)?;
    Ok(s)
}

pub fn look_gallery(r: &mut Renderer) -> gpu::Result<Scene> {
    let cube = r.add_mesh(&cube().data())?;
    let column = r.add_mesh(&prism(16, 1.0).data())?;
    let floor = r.add_material(&Material::color(0.55, 0.5, 0.45))?;
    let wall = r.add_material(&Material::color(0.85, 0.78, 0.66))?;
    let stone = r.add_material(&Material::color(0.7, 0.62, 0.5))?;
    let mut lamp = Material::color(0.0, 0.0, 0.0);
    lamp.emissive = [9.0, 7.0, 4.0];
    let lamp = r.add_material(&lamp)?;
    let mut s = Scene::new(r)?;
    let at = |p: [f64; 3], k: [f32; 3]| Transform { pos: p, rot: [0.0, 0.0, 0.0, 1.0], scale: k };
    s.add(Instance { mesh: cube, material: floor, transform: at([0.0, -0.5, 0.0], [10.0, 0.5, 10.0]) })?;
    s.add(Instance { mesh: cube, material: wall, transform: at([0.0, 1.5, -1.8], [5.0, 1.5, 0.3]) })?;
    for i in 0..4 {
        s.add(Instance { mesh: column, material: stone, transform: at([-2.1 + 1.4 * i as f64, 1.1, -0.2], [0.22, 1.1, 0.22]) })?;
    }
    s.add(Instance { mesh: cube, material: stone, transform: at([1.6, 0.35, 1.1], [0.5, 0.35, 0.4]) })?;
    s.add(Instance { mesh: cube, material: lamp, transform: at([-1.4, 0.25, 1.2], [0.12, 0.12, 0.12]) })?;
    s.set_camera(&Camera::look_at([1.2, 2.2, 5.6], [0.0, 0.8, -0.4], [0.0, 1.0, 0.0], 0.8, GALLERY_W as f64 / GALLERY_H as f64, 0.05, f64::INFINITY));
    s.set_sun(&Sun { direction: [0.7, 0.55, 0.45], color: [3.1, 2.9, 2.6], ambient: [0.0; 3] });
    let mut sky = SkyLight::new([0.25, 0.3, 0.42], [0.14, 0.12, 0.1]);
    sky.glow = [0.08, 0.06, 0.04];
    s.set_sky_light(Some(&sky))?;
    s.set_shadows(Some(&Shadows { cascades: 2, size: 1024, distance: 40.0, ..Shadows::DEFAULT }))?;
    s.set_soft_shadows(Some(&SoftShadows::new(0.03)))?;
    let mut ao = Ao::new(1.0);
    ao.half = true;
    s.set_ao(Some(&ao))?;
    s.set_bloom(Some(&Bloom::new(0.2)))?;
    s.set_auto_exposure(Some(&AutoExposure::new(0.3)))?;
    let mut g = Grade::NEUTRAL;
    g.saturation = 1.1;
    g.warmth = 0.1;
    s.set_grading(Some(&g.lut(17)?))?;
    Ok(s)
}

pub fn air_gallery(r: &mut Renderer) -> gpu::Result<Scene> {
    let cube = r.add_mesh(&cube().data())?;
    let column = r.add_mesh(&prism(16, 1.0).data())?;
    let land = r.add_material(&Material::color(0.28, 0.36, 0.16))?;
    let stone = r.add_material(&Material::color(0.75, 0.68, 0.55))?;
    let mut glass = MaterialDesc::new(Material::color(0.5, 0.65, 0.8));
    glass.material.base_color[3] = 0.45;
    glass.blend = true;
    let glass = r.add_material_desc(&glass)?;
    let mut s = Scene::new(r)?;
    let at = |p: [f64; 3], k: [f32; 3]| Transform { pos: p, rot: [0.0, 0.0, 0.0, 1.0], scale: k };
    s.add(Instance { mesh: cube, material: land, transform: at([0.0, -0.5, 0.0], [2500.0, 0.5, 2500.0]) })?;
    for i in 0..9 {
        let z = -6.0 * (i * i) as f64 - 4.0;
        s.add(Instance { mesh: column, material: stone, transform: at([-3.0 - 1.5 * i as f64, 3.0, z], [0.7, 3.0, 0.7]) })?;
        s.add(Instance { mesh: column, material: stone, transform: at([3.5 + 2.0 * i as f64, 3.0, z], [0.7, 3.0, 0.7]) })?;
    }
    s.add(Instance { mesh: cube, material: glass, transform: at([0.6, 1.4, -9.0], [1.6, 1.4, 0.05]) })?;
    s.set_camera(&Camera::look_at([0.0, 1.7, 6.0], [0.4, 3.0, -10.0], [0.0, 1.0, 0.0], 0.9, GALLERY_W as f64 / GALLERY_H as f64, 0.05, f64::INFINITY));
    let sun = [-0.5, 0.42, -0.75];
    let mut air = Air::new([4.4, 4.5, 4.9]);
    air.haze = 1.5e-4;
    air.fog = Some(Fog::new(120.0, 0.0, 3.0));
    air.clouds = Some(Clouds::new(0.35));
    s.set_air(Some(&air))?;
    let light = s.air_light(sun).ok_or(gpu::GpuError::Invalid("air"))?;
    s.set_sun(&Sun { direction: sun, color: light.sun, ambient: [0.0; 3] });
    s.set_sky_light(Some(&light.sky))?;
    s.set_shadows(Some(&Shadows { cascades: 2, size: 1024, distance: 60.0, ..Shadows::DEFAULT }))?;
    let mut ao = Ao::new(1.0);
    ao.half = true;
    s.set_ao(Some(&ao))?;
    Ok(s)
}

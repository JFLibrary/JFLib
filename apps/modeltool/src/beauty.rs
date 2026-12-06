// beauty -- (GAME2 wave 2c) the pictures for people (modeltool --beauty): the model in perspective with its generated
// textures (texgen.rs), posed where it has a pose (skinning.rs, deformed on the CPU), lit by a sun with the shadows of
// render3d's cascades and a sky's light (spherical harmonics and a prefiltered cube), on a ground plane; the views
// front, side, three-quarter and close (a script's camera "close" replaces the default one) as one sheet, and every
// camera of model.camera at its own size.  Drawn at twice the size and averaged down.  The look of game 2's final
// render (ambient occlusion, soft shadows, bloom, GPU skinning) comes with wave 2's other two stages; this is the
// current render3d.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::Vec3;
use gpu::*;
use render3d::{Camera, Instance, Material, MaterialDesc, MaterialId, Renderer, RendererDesc, Sampling, Scene, Shadows, Sky, Sun, TextureData, TextureRef, Tonemap, Transform};

use crate::export::srgb_to_linear;
use crate::host::Model;
use crate::render::{Off, bounds_of, png, upload};
use crate::texgen::{self, TexMaps};

/// drawn at this many times the size
const SUPER: u32 = 2;

/// the generated maps of every texture of a run, by its key
pub type TexCache = BTreeMap<String, TexMaps>;

/// the maps of a material's texture at `size` texels, generated once per key
pub fn maps<'c>(cache: &'c mut TexCache, t: &texgen::TexSpec, size: usize) -> &'c TexMaps {
    let key = format!("{} {}", t.key(), size);
    cache.entry(key).or_insert_with(|| texgen::generate(t, size))
}

/// render3d's materials for the model's: textured ones with their three maps (albedo sRGB, normal, occlusion /
/// roughness / metallic), the others by their factors; alpha below 1 blended
pub fn materials(r: &mut Renderer, model: &Model, cache: &mut TexCache, tex_size: usize) -> Result<Vec<MaterialId>> {
    let mut out = Vec::with_capacity(model.materials.len());
    for m in &model.materials {
        let lin = [srgb_to_linear(m.color[0]) as f32, srgb_to_linear(m.color[1]) as f32, srgb_to_linear(m.color[2]) as f32];
        let mut mat = Material::color(lin[0], lin[1], lin[2]);
        mat.roughness = m.roughness as f32;
        mat.metallic = m.metallic as f32;
        if let Some(t) = &m.texture {
            let tm = maps(cache, t, tex_size).clone();
            let n = tm.size as u32;
            let tex = |r: &mut Renderer, rgba: &[u8], srgb: bool| -> Result<TextureRef> {
                let id = r.add_texture(&TextureData { width: n, height: n, rgba, srgb, nearest: false })?;
                Ok(TextureRef { texture: id, sampling: Sampling::LINEAR })
            };
            let albedo = tex(r, &tm.albedo, true)?;
            let normal = tex(r, &tm.normal, false)?;
            let orm = tex(r, &tm.orm, false)?;
            mat = Material::textured(albedo);
            mat.normal_texture = Some(normal);
            mat.normal_scale = 1.0;
            mat.metallic_roughness_texture = Some(orm);
            mat.occlusion_texture = Some(orm);
            mat.occlusion_strength = 1.0;
            mat.roughness = 1.0;
            mat.metallic = 1.0;
            if tm.cutout {
                mat.alpha_cutoff = Some(0.5);
            }
        }
        let mut d = MaterialDesc::new(mat);
        if m.alpha < 1.0 {
            d.material.base_color[3] = m.alpha as f32;
            d.blend = true;
            d.double_sided = true;
        }
        out.push(r.add_material_desc(&d)?);
    }
    Ok(out)
}

/// a view of the beauty pictures
pub struct View {
    pub name: String,
    pub cam: Camera,
    pub width: u32,
    pub height: u32,
}

/// the default views of a model with bounds `b`: front, side, three-quarter, close (each square)
fn default_views(model: &Model, b: geom::Aabb, size: u32) -> Vec<View> {
    let (c, s) = (b.center(), b.size());
    let diag = s.length().max(1e-3);
    let fov: f64 = 30.0;
    let half = geom::math::sin_cos_deg(fov * 0.5);
    let dist = diag * 0.5 * 1.1 / half.0;
    let at = |yaw: f64, pitch: f64, d: f64, target: Vec3| -> Camera {
        let (sa, ca) = geom::math::sin_cos_deg(yaw);
        let (se, ce) = geom::math::sin_cos_deg(pitch);
        let eye = target + Vec3::new(sa * ce, se, ca * ce) * d;
        Camera::look_at(eye.into(), target.into(), [0.0, 1.0, 0.0], fov * core::f64::consts::PI / 180.0, 1.0, (d * 0.02).max(0.01), f64::INFINITY)
    };
    let mut v = vec![
        View { name: String::from("front"), cam: at(0.0, 6.0, dist, c), width: size, height: size },
        View { name: String::from("side"), cam: at(90.0, 6.0, dist, c), width: size, height: size },
        View { name: String::from("34"), cam: at(35.0, 18.0, dist, c), width: size, height: size },
    ];
    // the close-up: the script's camera "close", else the upper part from the front right, a third of the distance
    match model.cameras.iter().find(|k| k.name == "close") {
        Some(k) => v.push(View { name: String::from("close"), cam: Camera::look_at(k.eye.into(), k.target.into(), [0.0, 1.0, 0.0], k.fov * core::f64::consts::PI / 180.0, 1.0, 0.01, f64::INFINITY), width: size, height: size }),
        None => {
            let t = Vec3::new(c.x, b.min.y + s.y * 0.75, c.z);
            v.push(View { name: String::from("close"), cam: at(25.0, 10.0, dist * 0.35, t), width: size, height: size });
        }
    }
    v
}

/// the views of the script's cameras (but "close", which is in the sheet)
fn script_views(model: &Model) -> Vec<View> {
    model
        .cameras
        .iter()
        .filter(|k| k.name != "close")
        .map(|k| {
            let aspect = k.width as f64 / k.height as f64;
            View { name: k.name.clone(), cam: Camera::look_at(k.eye.into(), k.target.into(), [0.0, 1.0, 0.0], k.fov * core::f64::consts::PI / 180.0, aspect, 0.05, f64::INFINITY), width: k.width, height: k.height }
        })
        .collect()
}

/// a box filter of SUPER x SUPER
fn down(px: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (ow, oh) = (w / SUPER, h / SUPER);
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    for y in 0..oh {
        for x in 0..ow {
            for ch in 0..4 {
                let mut s = 0u32;
                for dy in 0..SUPER {
                    for dx in 0..SUPER {
                        s += px[(((y * SUPER + dy) * w + x * SUPER + dx) * 4 + ch) as usize] as u32;
                    }
                }
                out[((y * ow + x) * 4 + ch) as usize] = ((s + SUPER * SUPER / 2) / (SUPER * SUPER)) as u8;
            }
        }
    }
    out
}

/// what --beauty wrote: (file name, PNG)
pub struct Beauty {
    pub files: Vec<(String, Vec<u8>)>,
    pub adapter: String,
}

/// Draw the beauty pictures of a model: the sheet (front | side over three-quarter | close, each `size` pixels) and
/// every script camera; textures at `tex_size` texels.  Err with the reason when there is no GPU.
pub fn beauty(model: &Model, size: u32, tex_size: usize, only_cameras: bool) -> core::result::Result<Beauty, String> {
    let inst = gpu::Instance::with(&InstanceDesc { app_name: "modeltool", validate: false }).map_err(|e| format!("keine GPU: {e}"))?;
    let adapter = inst.adapter().map_err(|e| format!("keine GPU: {e}"))?;
    let name = adapter.info().name.clone();
    let dev = adapter.create_device(&DeviceDesc::DEFAULT).map_err(|e| format!("GPU: {e}"))?;
    let files = draw(&dev, model, size, tex_size, only_cameras).map_err(|e| format!("Zeichnen: {e}"))?;
    Ok(Beauty { files, adapter: name })
}

fn draw(dev: &Device, model: &Model, size: u32, tex_size: usize, only_cameras: bool) -> Result<Vec<(String, Vec<u8>)>> {
    let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm))?;
    let mut cache = TexCache::new();
    let mats = materials(&mut r, model, &mut cache, tex_size)?;
    let posed = crate::skinning::posed_meshes(model);
    let mut parts = Vec::with_capacity(posed.len());
    for (p, m) in model.parts.iter().zip(&posed) {
        if let Some(id) = upload(&mut r, m)? {
            parts.push((id, mats[p.material]));
        }
    }
    let b = bounds_of(model);
    let s = b.size();
    let diag = s.length().max(1.0);
    // the ground: a plate far beyond the model, just under it
    let reach = diag * 30.0;
    let ground = geom::cuboid(reach, 0.02, reach).map(|g| g.translated(Vec3::new(b.center().x, b.min.y - 0.025, b.center().z))).unwrap_or_default();
    let ground_mat = {
        let mut m = Material::color(srgb_to_linear(0.52) as f32, srgb_to_linear(0.5) as f32, srgb_to_linear(0.45) as f32);
        m.roughness = 0.95;
        r.add_material(&m)?
    };
    let gid = upload(&mut r, &ground)?;
    let light = model.light.clone().unwrap_or(crate::host::LightDef { dir: Vec3::new(0.55, 0.75, 0.45), strength: 1.0, sky: 1.0 });
    let sun_dir = light.dir.try_normalize().unwrap_or(Vec3::Y);
    r.set_environment(&render3d::EnvironmentData::Sky(Sky { zenith: [0.32, 0.5, 0.85], horizon: [0.85, 0.88, 0.9], ground: [0.32, 0.29, 0.25], sun: sun_dir.into(), glow: [1.6, 1.45, 1.2] }))?;
    let sun = Sun { direction: sun_dir.into(), color: [(2.9 * light.strength) as f32, (2.75 * light.strength) as f32, (2.45 * light.strength) as f32], ambient: [0.3; 3] };
    let mut views = if only_cameras { Vec::new() } else { default_views(model, b, size) };
    views.extend(script_views(model));
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut sheet_parts: Vec<Vec<u8>> = Vec::new();
    for v in &views {
        let (w, h) = (v.width * SUPER, v.height * SUPER);
        r.set_size(w, h)?;
        let mut off = Off::new(dev, w, h)?;
        let mut scene = Scene::new(&r)?;
        for &(m, mat) in &parts {
            scene.add(Instance { mesh: m, material: mat, transform: Transform::at([0.0; 3]) })?;
        }
        if let Some(g) = gid {
            scene.add(Instance { mesh: g, material: ground_mat, transform: Transform::at([0.0; 3]) })?;
        }
        scene.set_camera(&v.cam);
        scene.set_sun(&sun);
        scene.set_environment(Some(light.sky as f32));
        scene.set_tonemap(Tonemap::Neutral);
        scene.set_exposure(1.0);
        // shadows over what the view sees: the model's size, a little more
        let reach = geom::math::abs(v.cam.eye[0] - b.center().x).max(geom::math::abs(v.cam.eye[2] - b.center().z)) + diag * 1.5;
        scene.set_shadows(Some(&Shadows { cascades: 4, size: 2048, distance: reach.max(diag * 2.0), split: 0.7, reach: diag * 2.0 + 20.0 }))?;
        let big = off.shot_clear(&mut r, &mut scene, [0.62, 0.74, 0.88, 1.0])?;
        let img = down(&big, w, h);
        if v.width == size && v.height == size && sheet_parts.len() < 4 && !only_cameras && ["front", "side", "34", "close"].contains(&v.name.as_str()) {
            sheet_parts.push(img.clone());
        }
        out.push((format!("beauty_{}.png", v.name), png(&img, v.width, v.height)));
    }
    if sheet_parts.len() == 4 {
        let seam = 4u32;
        let sw = size * 2 + seam;
        let mut sheet = vec![40u8; (sw * sw * 4) as usize];
        for (i, img) in sheet_parts.iter().enumerate() {
            let (ox, oy) = ((i as u32 % 2) * (size + seam), (i as u32 / 2) * (size + seam));
            for y in 0..size {
                let src = &img[(y * size * 4) as usize..((y + 1) * size * 4) as usize];
                let at = (((oy + y) * sw + ox) * 4) as usize;
                sheet[at..at + src.len()].copy_from_slice(src);
            }
        }
        out.push((String::from("beauty_sheet.png"), png(&sheet, sw, sw)));
    }
    Ok(out)
}

// park -- (GAME2 wave 4b) modeltool --park DIR: game 2's plants (apps/game2/content/pflanzen) in an avenue and a park, drawn as
// a game draws them: a few variants (species and seeds, built from pflanze.jfs) as instances that share their meshes, each
// part's levels of detail from geom::simplify (gruppen.rs), the last level of the crown an impostor (render3d::impostor) and
// of the other parts none at the same distance (their thresholds scaled by their spheres), the levels' cross-fade, the shadow
// cascades' test of their casters; in the light of the style sample (sample_look.rs).
//
//   modeltool --park DIR [--res WxH] [--tex N] [--light morgen,abend] [--views a,b] [--ohne-vergleich] [--fade B] [--weg voll|stufen]
//        the pictures DIR/VIEW_LIGHT.png in the game's way; DIR/vergleich_VIEW.png: the same view with every tree a mesh of full
//        detail (left), as drawn (right); the numbers of the variants, levels and impostors on the console
//   modeltool --park DIR --bench [--views a,b] [--frames N] [--warmup N] [--runden N]
//        the GPU's time per frame of each view, in turns: every tree a full mesh, levels to none, levels and impostors, with
//        the cross-fade, with the casters' test
//   modeltool --park DIR ... --pflanzen ORDNER
//        (GAME2 round after wave 4) the plants from another folder (an older state beside the new: pictures of both)
//   modeltool --park DIR --uebergang
//        DIR/uebergang.png: a lime through the switch to its impostor (rows: full mesh, without the cross-fade, with it); the
//        shadows of each view with the casters' test and without: the pixels that differ (0)
//
// The ways share one renderer: their meshes are copies of the variants' (the levels are a mesh's), the materials and textures
// the variants' glTF put up once.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use gpu::{DeviceDesc, Format, GpuError, InstanceDesc, Level, TextureDesc, TextureUsage};
use render3d::impostor::{ImpostorPart, bake};
use render3d::{Instance, Lod, MaterialId, MeshData, MeshId, Quality, Renderer, RendererDesc, Scene, Shadows, TextureData, Transform};

use crate::out;
use crate::render::{Off, png};
use crate::sample_look::{self, ALL, Daylight, View, arg};

/// the variants: species and seed
const VARIANTEN: [(&str, u32); 10] = [("linde", 1), ("linde", 2), ("linde", 3), ("kastanie", 1), ("kastanie", 2), ("platane", 1), ("platane", 2), ("apfel", 1),
                                      ("birne", 1), ("busch", 1)];

/// the projected size (render3d's: a sphere's radius times fy over its distance) below which a tree's crown is its impostor
const IMP_SIZE: f64 = 0.12;
/// the levels' cross-fade
const FADE: f32 = 0.15;

/// the views: name, eye, target, fov
const SICHTEN: [(&str, [f64; 3], [f64; 3], f64); 5] = [
    ("allee", [-150.0, 1.7, 1.5], [0.0, 4.0, 0.0], 50.0),
    ("park", [0.0, 1.7, 14.0], [10.0, 6.0, 120.0], 55.0),
    ("hoch", [-90.0, 48.0, -70.0], [10.0, 0.0, 90.0], 50.0),
    ("fern", [-330.0, 9.0, -170.0], [0.0, 6.0, 90.0], 35.0),
    ("nah", [-106.0, 1.7, 2.0], [-96.0, 6.5, 8.0], 60.0),
];

/// a variant as the renderer holds it for a way: its parts (mesh, material) and the triangles of its full detail
struct Pflanze {
    parts: Vec<(MeshId, MaterialId)>,
}

/// how the plants are drawn
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Art {
    /// every part its full mesh
    Voll,
    /// levels, the last none
    Stufen,
    /// levels, the crown's last its impostor
    Impostor,
}

/// a variant's glTF from pflanze.jfs on the disk (in `folder`)
fn doc_of(folder: &str, art: &str, seed: u32, tex: usize) -> Result<gltf::Document, String> {
    let file = &format!("{}/pflanze.jfs", folder.trim_end_matches(['/', '\\']));
    let src = plat::read_file(file).and_then(|b| String::from_utf8(b).ok()).ok_or_else(|| format!("kann {file} nicht lesen (aus dem Ordner des Repositorys starten)"))?;
    let dir = crate::run::script_dir(file);
    let mut loader = |p: &str| crate::run::file_loader(&dir, p);
    let params = vec![(String::from("art"), String::from(art)), (String::from("samen"), format!("{seed}"))];
    crate::cellbake::script_doc(file, &src, &params, &mut loader, tex)
}

/// a primitive's mesh in geom (positions, normals, uv; its own topology welded)
fn geom_of(p: &gltf::Primitive) -> geom::Mesh {
    let n = p.positions.len();
    let raw = geom::Mesh {
        positions: p.positions.iter().map(|q| geom::Vec3::new(q[0] as f64, q[1] as f64, q[2] as f64)).collect(),
        normals: p.normals.iter().map(|q| geom::Vec3::new(q[0] as f64, q[1] as f64, q[2] as f64)).collect(),
        uvs: p.uvs.iter().map(|u| [u[0] as f64, u[1] as f64]).collect(),
        points: (0..n as u32).collect(),
        indices: p.indices.clone(),
    };
    raw.weld(0.0)
}

fn add(r: &mut Renderer, m: &geom::Mesh) -> Result<Option<MeshId>, String> {
    if m.triangle_count() == 0 {
        return Ok(None);
    }
    let (p, n, u) = (m.positions_f32(), m.normals_f32(), m.uvs_f32());
    r.add_mesh(&MeshData { positions: &p, normals: &n, uvs: &u, indices: &m.indices }).map(Some).map_err(|e| format!("add_mesh: {e}"))
}

/// the impostor of a variant: its primitives with their materials' colour, base colour texture and cutoff
fn impostor_of(doc: &gltf::Document) -> Option<render3d::impostor::ImpostorBake> {
    let mut parts: Vec<ImpostorPart> = Vec::new();
    for m in &doc.meshes {
        for p in &m.primitives {
            let mat = p.material.and_then(|k| doc.materials.get(k));
            let tex = mat.and_then(|x| x.base_color_texture).and_then(|t| doc.textures.get(t.texture)).and_then(|t| t.image).and_then(|i| doc.images.get(i));
            parts.push(ImpostorPart {
                positions: &p.positions,
                normals: &p.normals,
                uvs: &p.uvs,
                indices: &p.indices,
                base_color: mat.map_or([1.0; 4], |x| x.base_color_factor),
                texture: tex.map(|i| TextureData { width: i.width, height: i.height, rgba: &i.rgba, srgb: true, nearest: true }),
                alpha_cutoff: mat.filter(|x| x.alpha_mode == gltf::AlphaMode::Mask).map(|x| x.alpha_cutoff),
            });
        }
    }
    bake(&parts, 8, 128)
}

/// a variant for a way: mesh copies (with the way's levels) on the materials of `imported`
fn pflanze(r: &mut Renderer, doc: &gltf::Document, imported: &render3d::gltf::Imported, art: Art, imp: Option<MeshId>, st: &mut [usize; 4]) -> Result<Pflanze, String> {
    let o = crate::gruppen::Opts::default();
    // the crown carries the impostor: the part of the largest sphere
    let mut biggest = (0usize, 0usize, 0.0f64);
    for (mi, m) in doc.meshes.iter().enumerate() {
        for (pi, _) in m.primitives.iter().enumerate() {
            let r0 = r.mesh_info(imported.meshes[mi][pi]).map_or(0.0, |x| x.radius);
            if r0 > biggest.2 {
                biggest = (mi, pi, r0);
            }
        }
    }
    // every part with its levels; the crown first (its sphere, the impostor's included, sets the distance of the switch)
    let mut order: Vec<(usize, usize)> = Vec::new();
    order.push((biggest.0, biggest.1));
    for (mi, m) in doc.meshes.iter().enumerate() {
        for pi in 0..m.primitives.len() {
            if (mi, pi) != (biggest.0, biggest.1) {
                order.push((mi, pi));
            }
        }
    }
    let mut parts = Vec::new();
    let mut crown_sphere = biggest.2.max(1e-9);
    for (mi, pi) in order {
        let p = &doc.meshes[mi].primitives[pi];
        let material = match p.material {
            Some(k) => imported.materials[k],
            None => imported.default_material.ok_or("kein Material")?,
        };
        let g = geom_of(p);
        let base = add(r, &g)?.ok_or("ein leerer Teil")?;
        st[0] += g.triangle_count();
        if art != Art::Voll {
            let radius = r.mesh_info(base).map_or(1.0, |x| x.radius);
            let crown = (mi, pi) == (biggest.0, biggest.1);
            // the projected size render3d takes is the sphere's that holds every level (Renderer::cull_sphere: the crown's
            // holds its impostor, larger than the crown); every part switches where the crown does: at the distance at which
            // the crown's sphere is IMP_SIZE, the others a little later (their centres lie elsewhere: their last level
            // overlaps the impostor instead of leaving a gap)
            let floor = |sphere: f64| if crown { IMP_SIZE } else { 0.92 * IMP_SIZE * sphere / crown_sphere };
            let mut lods = Vec::new();
            for l in crate::gruppen::levels_above(&g, radius, &o, floor(radius), None) {
                st[1] += l.mesh.triangle_count();
                lods.push(Lod { mesh: add(r, &l.mesh)?, below: l.below as f32 });
            }
            let last = if crown && art == Art::Impostor { imp } else { None };
            if last.is_some() {
                st[2] += 1;
            }
            lods.push(Lod { mesh: last, below: floor(radius) as f32 });
            r.set_lods(base, &lods).map_err(|e| format!("set_lods: {e}"))?;
            // (its sphere with its levels: the threshold again from it)
            let sphere = r.cull_sphere(base).map_or(radius, |x| x.1);
            if crown {
                crown_sphere = sphere;
            } else if !lods.is_empty() {
                let f = floor(sphere) as f32;
                if lods.len() < 2 || f < lods[lods.len() - 2].below {
                    let n = lods.len();
                    lods[n - 1].below = f;
                    r.set_lods(base, &lods).map_err(|e| format!("set_lods: {e}"))?;
                }
            }
            st[3] += lods.len();
        }
        parts.push((base, material));
    }
    Ok(Pflanze { parts })
}

/// the places: an avenue of limes along x at z = +-8 (12 m apart), a park beyond it (a jittered grid of 18 m, every variant),
/// bushes along the park's edge; (variant, position, turn in degrees, scale)
fn plaetze() -> Vec<(usize, [f64; 3], f64, f32)> {
    let mut out = Vec::new();
    let mut z: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut rnd = || {
        z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((z >> 11) as f64) / 9007199254740992.0
    };
    for k in 0..25 {
        for side in [-8.0, 8.0] {
            let v = (k % 3) as usize;
            out.push((v, [-144.0 + 12.0 * k as f64, 0.0, side], rnd() * 360.0, (0.92 + 0.12 * rnd()) as f32));
        }
    }
    for gz in 0..11 {
        for gx in 0..17 {
            if rnd() < 0.15 {
                continue;
            }
            let v = 3 + (rnd() * 6.0) as usize;
            let p = [-144.0 + 18.0 * gx as f64 + (rnd() - 0.5) * 9.0, 0.0, 30.0 + 18.0 * gz as f64 + (rnd() - 0.5) * 9.0];
            out.push((v.min(8), p, rnd() * 360.0, (0.85 + 0.25 * rnd()) as f32));
        }
    }
    for k in 0..60 {
        out.push((9, [-150.0 + 5.0 * k as f64 + rnd() * 2.0, 0.0, 18.0 + rnd() * 3.0], rnd() * 360.0, (0.8 + 0.4 * rnd()) as f32));
    }
    out
}

/// a quaternion about y
fn about_y(deg: f64) -> [f32; 4] {
    let (s, c) = geom::math::sin_cos_deg(deg * 0.5);
    [0.0, s as f32, 0.0, c as f32]
}

/// modeltool --park DIR ...: 0 done, 1 a script failed, 2 no GPU or a file not written
pub fn run(dir: &str, args: &[String]) -> i32 {
    match run_in(dir, args) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}

fn run_in(dir: &str, args: &[String]) -> Result<(), String> {
    let dir = dir.trim_end_matches(['/', '\\']);
    let bench = args.iter().any(|a| a == "--bench");
    let (mut w, mut h) = (1920u32, 1080u32);
    if let Some(r) = arg(args, "--res") {
        let mut p = r.split('x').filter_map(|x| x.parse::<u32>().ok());
        w = p.next().unwrap_or(w).clamp(64, 7680);
        h = p.next().unwrap_or(h).clamp(64, 4320);
    }
    let tex = arg(args, "--tex").and_then(|v| v.parse::<usize>().ok()).unwrap_or(512).clamp(16, 2048).next_power_of_two();
    let t0 = plat::time_us();
    // the variants' glTF
    let mut docs = Vec::new();
    let folder = arg(args, "--pflanzen").unwrap_or("apps/game2/content/pflanzen");
    for (art, seed) in VARIANTEN {
        docs.push(doc_of(folder, art, seed, tex)?);
    }
    let t1 = plat::time_us();
    out(&format!("{} Spielarten gebaut in {:.1} s (Texturen {tex})\n", docs.len(), (t1 - t0) as f64 / 1e6));
    let e = |w: &str, x: GpuError| format!("{w}: {x}");
    let inst = gpu::Instance::with(&InstanceDesc { app_name: "modeltool", validate: false }).map_err(|x| e("keine GPU", x))?;
    let adapter = inst.adapter().map_err(|x| e("keine GPU", x))?;
    let dev = adapter.create_device(&DeviceDesc::DEFAULT).map_err(|x| e("GPU", x))?;
    let q = Quality::of(&dev);
    let mut r = Renderer::new(&dev, &RendererDesc::new(Format::Rgba8Unorm)).map_err(|x| e("Renderer", x))?;
    // per variant: its glTF up (materials, textures), its impostor, a copy of its meshes for each way
    let ways = [Art::Voll, Art::Stufen, Art::Impostor];
    let mut per_way: Vec<Vec<Pflanze>> = (0..3).map(|_| Vec::new()).collect();
    let mut st = [[0usize; 4]; 3];
    let mut imps = 0usize;
    for doc in &docs {
        let imported = render3d::gltf::upload(&mut r, doc, None).map_err(|x| e("gltf::upload", x))?;
        let imp = match impostor_of(doc) {
            Some(b) => Some(r.add_impostor(&b).map_err(|x| e("add_impostor", x))?),
            None => None,
        };
        imps += imp.is_some() as usize;
        for (k, &art) in ways.iter().enumerate() {
            per_way[k].push(pflanze(&mut r, doc, &imported, art, imp, &mut st[k])?);
        }
        for per in &imported.meshes {
            for &m in per {
                let _ = r.remove_mesh(m);
            }
        }
    }
    let t2 = plat::time_us();
    out(&format!("  Stufen und {imps} Impostoren in {:.1} s; je Spielart in voller Auflösung zusammen {} Dreiecke, ihre Stufen {} Dreiecke in {} Listen\n",
                 (t2 - t1) as f64 / 1e6, st[0][0], st[1][1], st[1][3]));
    // the scenes: the same places in each way, a ground (grass) and the avenue's road
    let places = plaetze();
    let grass = crate::render::material(&mut r, [0.27, 0.36, 0.17], 0.95, 0.0).map_err(|x| e("Boden", x))?;
    let road = crate::render::material(&mut r, [0.5, 0.47, 0.42], 0.9, 0.0).map_err(|x| e("Boden", x))?;
    let ground = geom::cuboid(1400.0, 0.02, 1400.0).map(|g| g.translated(geom::Vec3::new(0.0, -0.02, 60.0))).map_err(|x| format!("Boden: {}", x.message()))?;
    let strip = geom::cuboid(320.0, 0.02, 9.0).map_err(|x| format!("Straße: {}", x.message()))?;
    let (gm, sm) = (add(&mut r, &ground)?.ok_or("Boden")?, add(&mut r, &strip)?.ok_or("Straße")?);
    let mut scenes: Vec<Scene> = Vec::new();
    let mut counts = [0usize; 2];
    for (k, plants) in per_way.iter().enumerate() {
        let mut s = Scene::new(&r).map_err(|x| e("Scene", x))?;
        s.add(Instance { mesh: gm, material: grass, transform: Transform::at([0.0; 3]) }).map_err(|x| e("add", x))?;
        s.add(Instance { mesh: sm, material: road, transform: Transform::at([0.0, 0.0, 0.0]) }).map_err(|x| e("add", x))?;
        for &(v, p, turn, sc) in &places {
            for &(mesh, material) in &plants[v].parts {
                s.add(Instance { mesh, material, transform: Transform { pos: p, rot: about_y(turn), scale: [sc; 3] } }).map_err(|x| e("add", x))?;
                if k == 0 {
                    counts[1] += 1;
                }
            }
            if k == 0 {
                counts[0] += 1;
            }
        }
        scenes.push(s);
    }
    out(&format!("  {} Pflanzen ({} Instanzen) auf {} ({:?}, Klasse {:?})\n", counts[0], counts[1], adapter.info().name, dev.level(), q.class));
    let views: Vec<(&str, [f64; 3], [f64; 3], f64)> = SICHTEN.iter().copied().filter(|v| arg(args, "--views").is_none_or(|x| x.split(',').any(|n| n == v.0))).collect();
    let configure = |s: &mut Scene, l: &sample_look::Light, eye: [f64; 3], target: [f64; 3], fade: bool, casters: bool, parts: sample_look::Parts| -> Result<(), String> {
        sample_look::configure(s, &q, l, parts).map_err(|x| e("configure", x))?;
        crate::szene::schatten_fuer(s, &q, eye, target, args).map_err(|x| e("Schatten", x))?;
        // (the far view's shadows reach as far as its trees)
        let base = q.shadows.unwrap_or(Shadows::for_level(Level::Voll));
        let d = geom::math::sqrt((0..3).map(|k| (target[k] - eye[k]) * (target[k] - eye[k])).sum::<f64>());
        let reach = (d * 2.5).clamp(90.0, 400.0);
        s.set_shadows(Some(&Shadows { distance: reach, split: 0.75, reach: reach * 1.4, ..base })).map_err(|x| e("Schatten", x))?;
        let band = arg(args, "--fade").and_then(|v| v.parse::<f32>().ok()).unwrap_or(FADE);
        s.set_lod_fade(if fade { band } else { 0.0 });
        s.set_shadow_casters(casters);
        Ok(())
    };
    if bench {
        r.set_size(w, h).map_err(|x| e("set_size", x))?;
        let color = dev.create_texture(&TextureDesc::d2(w, h, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)).map_err(|x| e("Ziel", x))?;
        let num = |k: &str, d: usize| arg(args, k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(d);
        let (frames, warmup, rounds) = (num("--frames", 180), num("--warmup", 40), num("--runden", 2).max(1));
        let l = sample_look::light_with(Daylight::Morning, args);
        let mut first = true;
        // (scene, fade, casters)
        let tests: [(&str, usize, bool, bool); 5] = [("alles voll", 0, false, false), ("Stufen", 1, false, false), ("Stufen, Impostoren", 2, false, false),
                                                     ("+ Überblenden", 2, true, false), ("+ Werfer-Test", 2, true, true)];
        out(&format!("  Messung: {w} x {h}, {rounds} Runden zu {frames} Bildern nach {warmup}, Morgen, FXAA\n"));
        for &(name, eye, target, fov) in &views {
            let cam = sample_look::camera(&View { name: "park", eye, target, fov }, w as f64 / h as f64);
            let mut got: Vec<Vec<crate::vergleich::Mass>> = (0..tests.len()).map(|_| Vec::new()).collect();
            for _ in 0..rounds {
                for (k, &(_, sc, fade, casters)) in tests.iter().enumerate() {
                    let s = &mut scenes[sc];
                    s.set_camera(&cam);
                    configure(s, &l, eye, target, fade, casters, ALL)?;
                    got[k].push(crate::vergleich::mass(&dev, &mut r, s, &color, &mut first, frames, warmup, l.clear)?);
                }
            }
            out(&format!("  {name}\n"));
            for (k, t) in tests.iter().enumerate() {
                out(&format!("    {}\n", crate::vergleich::zeile(t.0, &got[k])));
            }
        }
        return Ok(());
    }
    if !plat::mkdir(dir) {
        return Err(format!("kann den Ordner {dir} nicht anlegen"));
    }
    let mut off = Off::new(&dev, w, h).map_err(|x| e("Ziel", x))?;
    // (--uebergang) the first lime of the avenue through the switch to its impostor, the camera stepping back from it (from 0.6
    // to 1.6 times the distance D of the switch; the cross-fade from 0.87 D): rows every tree a full mesh, levels and
    // impostors without the cross-fade, with it; then each view with the casters' test and without (the same pixels)
    if args.iter().any(|a| a == "--uebergang") {
        let l = sample_look::light_with(Daylight::Morning, args);
        let (v, pos, _, sc) = places[0];
        // the crown's sphere (the largest of the variant's parts, its impostor included)
        let (mut centre, mut radius) = ([0.0f64; 3], 0.0f64);
        for &(m, _) in &per_way[2][v].parts {
            if let Some((c, rr)) = r.cull_sphere(m) {
                if rr > radius {
                    (centre, radius) = (c, rr);
                }
            }
        }
        let sc = sc as f64;
        let target = [pos[0] + centre[0] * sc, pos[1] + centre[1] * sc, pos[2] + centre[2] * sc];
        let fov = 50.0f64;
        let (si, co) = geom::math::sin_cos_deg(fov * 0.5);
        let fy = co / si;
        let dd = radius * sc * fy / IMP_SIZE;
        let steps = [0.6, 0.75, 0.84, 0.88, 0.91, 0.94, 0.97, 1.0, 1.04, 1.15, 1.35, 1.6];
        let (cw, ch) = (200u32, 200u32);
        let rows: [(usize, bool); 3] = [(0, false), (2, false), (2, true)];
        let (sw, sh) = (cw * steps.len() as u32, ch * rows.len() as u32);
        let mut strip = vec![0u8; (sw * sh * 4) as usize];
        let n = geom::math::sqrt(0.29 * 0.29 + 0.05 * 0.05 + 1.0);
        for (ri, &(scene, fade)) in rows.iter().enumerate() {
            for (k, &f) in steps.iter().enumerate() {
                let d = f * dd;
                let eye = [target[0] - 0.29 / n * d, target[1] + 0.05 / n * d, target[2] - 1.0 / n * d];
                let cam = sample_look::camera(&View { name: "park", eye, target, fov }, w as f64 / h as f64);
                let s = &mut scenes[scene];
                s.set_camera(&cam);
                configure(s, &l, eye, target, fade, fade, ALL)?;
                let px = sample_look::shoot(&mut off, &mut r, s, l.clear).map_err(|x| e("Bild", x))?;
                for y in 0..ch {
                    for x in 0..cw {
                        let src = (((h / 2 - ch / 2 + y) * w + (w / 2 - cw / 2 + x)) * 4) as usize;
                        let dst = (((ri as u32 * ch + y) * sw + k as u32 * cw + x) * 4) as usize;
                        strip[dst..dst + 4].copy_from_slice(&px[src..src + 4]);
                    }
                }
            }
        }
        let file = format!("{dir}/uebergang.png");
        if !plat::write_file(&file, &png(&strip, sw, sh)) {
            return Err(format!("kann {file} nicht schreiben"));
        }
        out(&format!("  {file}: die Linde bei {:.0} m (D = {dd:.0} m, Kugel {:.2} m) bis {:.0} m; oben alles voll, Mitte ohne, unten mit Überblenden\n",
                     steps[0] * dd, radius * sc, steps[steps.len() - 1] * dd));
        for &(name, eye, target, fov) in &views {
            let cam = sample_look::camera(&View { name: "park", eye, target, fov }, w as f64 / h as f64);
            let s = &mut scenes[2];
            s.set_camera(&cam);
            let mut shots = Vec::new();
            for casters in [false, true] {
                configure(s, &l, eye, target, true, casters, sample_look::Parts(1))?;
                shots.push(sample_look::shoot(&mut off, &mut r, s, l.clear).map_err(|x| e("Bild", x))?);
            }
            let differ = shots[0].chunks_exact(4).zip(shots[1].chunks_exact(4)).filter(|(a, b)| a != b).count();
            // (path 1: soft shadows and the sky light without the exposure that adapts over the frames, which made every pixel
            // of the second picture differ)
            out(&format!("  {name}: Schatten mit und ohne Werfer-Test (Weg 1): {differ} Pixel anders\n"));
        }
        return Ok(());
    }
    let lights: Vec<Daylight> = match arg(args, "--light") {
        Some(v) => [Daylight::Morning, Daylight::Evening].into_iter().filter(|d| v.split(',').any(|n| n == d.name())).collect(),
        None => vec![Daylight::Morning, Daylight::Evening],
    };
    let compare = !args.iter().any(|a| a == "--ohne-vergleich");
    for &d in &lights {
        let l = sample_look::light_with(d, args);
        for &(name, eye, target, fov) in &views {
            let cam = sample_look::camera(&View { name: "park", eye, target, fov }, w as f64 / h as f64);
            // (--weg voll|stufen: the pictures in another way, for comparisons)
            let way = match arg(args, "--weg") {
                Some("voll") => 0,
                Some("stufen") => 1,
                _ => 2,
            };
            let s = &mut scenes[way];
            s.set_camera(&cam);
            configure(s, &l, eye, target, true, true, ALL)?;
            let px = sample_look::shoot(&mut off, &mut r, s, l.clear).map_err(|x| e("Bild", x))?;
            let file = format!("{dir}/{name}_{}.png", d.name());
            if !plat::write_file(&file, &png(&px, w, h)) {
                return Err(format!("kann {file} nicht schreiben"));
            }
            out(&format!("  {file}\n"));
            if compare && d == Daylight::Morning {
                // the same view with every tree a full mesh (left) and as drawn (right)
                let f = &mut scenes[0];
                f.set_camera(&cam);
                configure(f, &l, eye, target, false, false, ALL)?;
                let full = sample_look::shoot(&mut off, &mut r, f, l.clear).map_err(|x| e("Bild", x))?;
                let (mut n, mut big) = (0u64, 0u64);
                for (a, b) in full.chunks_exact(4).zip(px.chunks_exact(4)) {
                    let dmax = (0..3).map(|q| (a[q] as i32 - b[q] as i32).abs()).max().unwrap_or(0);
                    if dmax > 0 {
                        n += 1;
                    }
                    if dmax > 24 {
                        big += 1;
                    }
                }
                let half = w / 2;
                let mut side = vec![0u8; (w * h * 4) as usize];
                for y in 0..h {
                    for x in 0..w {
                        let src = if x < half { &full } else { &px };
                        let k = ((y * w + x) * 4) as usize;
                        side[k..k + 4].copy_from_slice(&src[k..k + 4]);
                        if x == half {
                            side[k..k + 4].copy_from_slice(&[255, 255, 255, 255]);
                        }
                    }
                }
                let file = format!("{dir}/vergleich_{name}.png");
                if !plat::write_file(&file, &png(&side, w, h)) {
                    return Err(format!("kann {file} nicht schreiben"));
                }
                out(&format!("  {file}: {n} von {} Pixeln anders als mit voller Auflösung, {big} um mehr als 24\n", w * h));
            }
        }
    }
    out(&format!("  {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    Ok(())
}

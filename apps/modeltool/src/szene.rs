// szene -- (GAME2 wave 3b) modeltool --szene FILE.jfs --out DIR: any scene script in game 2's picture, as --stilprobe
// draws the built-in street corner (sample_look.rs, whose light, exposure, grade, occlusion and shadow settings it takes
// unchanged): the script built from its file (its modules from its folder and the folders it shares, run.rs SHARED_FILE),
// written as a .glb with the generated textures (export_rich.rs) and read back as a game reads it (render3d::gltf::upload),
// drawn at the device's Quality with FXAA from the script's cameras (model.camera) or a view of one's own, in the morning
// and/or the evening light of the style sample.  The cascades of the sun's shadows reach as far as the view needs (the
// style sample's 70 m are one street corner; a quarter is wider).  A scene with skins draws them unposed (the style
// sample's figure has its own path in --stilprobe).
//
//   modeltool --szene FILE.jfs --out DIR [--views a,b] [--light morgen,abend] [--res WxH] [--tex N] [--param K=V ...]
//             [--eye X,Y,Z --target X,Y,Z [--fov DEG] [--name NAME]] [--kameras FILE] [--schatten M] [--alt]
//   (game 2 after wave 4) --kameras FILE: views of one's own from a text file, a line each `NAME X,Y,Z X,Y,Z [FOV]` (eye,
//   target; # a comment), all drawn from one build of the scene (pictures before and after, close-ups of findings)
//   modeltool --szene FILE.jfs --bench [--views a] [--frames N] [--warmup N]   the GPU's time per frame of each view
//   (GAME2 wave 4b) the parts merged by material in squares of 16 m with levels of detail (gruppen.rs); --einzeln: every part
//   its own instance as before, --keine-stufen: merged without levels, --gruppe M: squares of M metres
//
// Exit code 0: drawn; 1: the script failed; 2: no GPU, no file, a file not written; 3: a view drawn on another path than
// it should take (render3d's look_path: 3 with everything, 2 without occlusion on a device without it).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::Vec3;
use gpu::*;
use render3d::{Instance, Quality, Renderer, RendererDesc, Scene, Shadows, Transform};

use crate::out;
use crate::render::{Off, png, upload};
use crate::sample_look::{self, ALL, Daylight, OLD, View, arg};

/// a view of the scene: its name, eye, target, vertical field of view
struct Sicht {
    name: String,
    eye: [f64; 3],
    target: [f64; 3],
    fov: f64,
}

fn drei(args: &[String], k: &str) -> Option<[f64; 3]> {
    let v: Vec<f64> = arg(args, k)?.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
    (v.len() == 3).then(|| [v[0], v[1], v[2]])
}

/// the parameters of the command line (--param K=V)
fn params(args: &[String]) -> Vec<(String, String)> {
    let mut p: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if (args[i] == "--param" || args[i] == "-p") && i + 1 < args.len() {
            if let Some((k, v)) = args[i + 1].split_once('=') {
                p.retain(|(n, _)| n != k);
                p.push((String::from(k), String::from(v)));
            }
            i += 2;
            continue;
        }
        i += 1;
    }
    p
}

/// the scene in a renderer: every instance of the file (or, GAME2 wave 4b, its parts merged by material and square with
/// levels of detail: gruppen.rs), and a plate far below as the ground beyond the scene
fn buehne(dev: &Device, doc: &gltf::Document, b: &geom::Aabb, g: Option<&crate::gruppen::Opts>) -> core::result::Result<(Renderer, Scene, usize, usize), String> {
    let e = |w: &str, x: GpuError| format!("{w}: {x}");
    let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm)).map_err(|x| e("Renderer", x))?;
    let imported = render3d::gltf::upload(&mut r, doc, None).map_err(|x| e("gltf::upload", x))?;
    for n in imported.notes.iter() {
        out(&format!("  glTF: {n}\n"));
    }
    let mut s = Scene::new(&r).map_err(|x| e("Scene", x))?;
    let (mut triangles, mut instances) = (0usize, 0usize);
    if let Some(o) = g {
        let (groups, st) = crate::gruppen::groups(doc, o);
        out(&format!("  {}\n", crate::gruppen::line(&st)));
        triangles = st.triangles;
        instances = crate::gruppen::upload(&mut r, &mut s, &imported, &groups)?;
    } else {
        for (i, inst) in doc.instances(None).iter().zip(&imported.instances) {
            triangles += doc.meshes[i.mesh].primitives[i.primitive].indices.len() / 3;
            s.add(*inst).map_err(|x| e("Scene::add", x))?;
            instances += 1;
        }
    }
    // the ground beyond the scene: a plate 5 cm under its lowest point, 2 km wide
    let c = Vec3::new(0.5 * (b.min.x + b.max.x), b.min.y - 0.07, 0.5 * (b.min.z + b.max.z));
    let ground = geom::cuboid(2000.0, 0.02, 2000.0).map(|g| g.translated(c)).map_err(|x| format!("Boden: {}", x.message()))?;
    let gm = crate::render::material(&mut r, [0.46, 0.43, 0.38], 0.95, 0.0).map_err(|x| e("Boden", x))?;
    if let Some(g) = upload(&mut r, &ground).map_err(|x| e("Boden", x))? {
        s.add(Instance { mesh: g, material: gm, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Scene::add", x))?;
    }
    Ok((r, s, triangles, instances))
}

/// the cascades' reach for a view: the style sample's settings, as far as the view's target is away (times 2.5, at
/// least 70 m) or --schatten M
fn schatten(s: &mut Scene, q: &Quality, v: &Sicht, args: &[String]) -> Result<()> {
    schatten_fuer(s, q, v.eye, v.target, args)
}

/// the same for a view from eye to target (vergleich.rs)
pub fn schatten_fuer(s: &mut Scene, q: &Quality, eye: [f64; 3], target: [f64; 3], args: &[String]) -> Result<()> {
    let d = geom::math::sqrt((0..3).map(|k| (target[k] - eye[k]) * (target[k] - eye[k])).sum::<f64>());
    let weit = arg(args, "--schatten").and_then(|x| x.parse::<f64>().ok()).unwrap_or((d * 2.5).max(70.0));
    let base = q.shadows.unwrap_or(Shadows::for_level(Level::Voll));
    s.set_shadows(Some(&Shadows { distance: weit, split: 0.75, reach: weit * 1.4, ..base }))
}

/// modeltool --szene FILE.jfs ...: 0 drawn, 1 the script failed, 2 no GPU or a file not written, 3 a view on another path
pub fn run(file: &str, args: &[String]) -> i32 {
    let file = file.replace('\\', "/");
    let bench = args.iter().any(|a| a == "--bench");
    let dir = match arg(args, "--out") {
        Some(d) => String::from(d.trim_end_matches(['/', '\\'])),
        None => format!("{}.szene", file.strip_suffix(".jfs").unwrap_or(&file)),
    };
    let (mut w, mut h) = (1920u32, 1080u32);
    if let Some(r) = arg(args, "--res") {
        let mut p = r.split('x').filter_map(|x| x.parse::<u32>().ok());
        w = p.next().unwrap_or(w).clamp(64, 7680);
        h = p.next().unwrap_or(h).clamp(64, 4320);
    }
    let tex = arg(args, "--tex").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1024).clamp(16, 2048).next_power_of_two();
    let Some(bytes) = plat::read_file(&file) else {
        out(&format!("modeltool: kann {file} nicht lesen\n"));
        return 2;
    };
    let Ok(src) = String::from_utf8(bytes) else {
        out(&format!("modeltool: {file} ist kein UTF-8\n"));
        return 2;
    };
    // the scene from its script, as a .glb, read back
    let t0 = plat::time_us();
    let sdir = crate::run::script_dir(&file);
    let mut loader = |p: &str| crate::run::file_loader(&sdir, p);
    let run = crate::run::run_script(&file, &src, &params(args), &mut loader);
    let mut sources = alloc::vec![(file.clone(), src.clone())];
    sources.extend(run.imports.iter().cloned());
    if !run.ok() {
        for p in &run.problems {
            out(&crate::run::format_problem(p, &sources));
        }
        return 1;
    }
    for l in run.output.lines() {
        out(&format!("  {l}\n"));
    }
    let mut lo = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut hi = Vec3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in &run.model.parts {
        if let Some(b) = p.mesh.bounds() {
            lo = Vec3::new(lo.x.min(b.min.x), lo.y.min(b.min.y), lo.z.min(b.min.z));
            hi = Vec3::new(hi.x.max(b.max.x), hi.y.max(b.max.y), hi.z.max(b.max.z));
        }
    }
    let bounds = geom::Aabb { min: lo, max: hi };
    // the views: the script's cameras (--views filters them), or one of one's own
    let mut views: Vec<Sicht> = Vec::new();
    match (drei(args, "--eye"), drei(args, "--target")) {
        (Some(eye), Some(target)) => views.push(Sicht {
            name: String::from(arg(args, "--name").unwrap_or("frei")),
            eye,
            target,
            fov: arg(args, "--fov").and_then(|v| v.parse::<f64>().ok()).unwrap_or(50.0).clamp(1.0, 150.0),
        }),
        // (with --kameras only those, unless --views names some of the script's)
        _ if arg(args, "--kameras").is_some() && arg(args, "--views").is_none() => {}
        _ => {
            for c in &run.model.cameras {
                if arg(args, "--views").is_none_or(|v| v.split(',').any(|n| n == c.name)) {
                    views.push(Sicht { name: c.name.clone(), eye: [c.eye.x, c.eye.y, c.eye.z], target: [c.target.x, c.target.y, c.target.z], fov: c.fov });
                }
            }
        }
    }
    // (game 2 after wave 4) views from a file: NAME X,Y,Z X,Y,Z [FOV]
    if let Some(kf) = arg(args, "--kameras") {
        let Some(text) = plat::read_file(kf).and_then(|b| String::from_utf8(b).ok()) else {
            out(&format!("modeltool: kann {kf} nicht lesen\n"));
            return 2;
        };
        for l in text.lines() {
            let w: Vec<&str> = l.split('#').next().unwrap_or("").split_whitespace().collect();
            if w.is_empty() {
                continue;
            }
            let p3 = |s: &str| -> Option<[f64; 3]> {
                let v: Vec<f64> = s.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
                (v.len() == 3).then(|| [v[0], v[1], v[2]])
            };
            match (w.get(1).and_then(|s| p3(s)), w.get(2).and_then(|s| p3(s))) {
                (Some(eye), Some(target)) => {
                    let fov = w.get(3).and_then(|s| s.parse::<f64>().ok()).unwrap_or(50.0).clamp(1.0, 150.0);
                    views.push(Sicht { name: String::from(w[0]), eye, target, fov });
                }
                _ => {
                    out(&format!("modeltool: {kf}: keine Ansicht: {l}\n"));
                    return 2;
                }
            }
        }
    }
    if views.is_empty() {
        out("modeltool: keine Ansicht (model.camera im Skript, --views oder --eye/--target)\n");
        return 2;
    }
    let lights: Vec<Daylight> = match arg(args, "--light") {
        Some(v) => [Daylight::Morning, Daylight::Evening].into_iter().filter(|d| v.split(',').any(|n| n == d.name())).collect(),
        None => alloc::vec![Daylight::Morning],
    };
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
            out(&format!("modeltool: das glTF der Szene: {e:?}\n"));
            return 2;
        }
    };
    let t2 = plat::time_us();
    out(&format!("{file}: gebaut in {:.1} s, glTF ({} MB, Texturen {tex}) in {:.1} s; {} Teile\n", (t1 - t0) as f64 / 1e6, glb.len() / 1_000_000, (t2 - t1) as f64 / 1e6,
                 run.model.parts.len()));
    let inst = match gpu::Instance::with(&InstanceDesc { app_name: "modeltool", validate: false }) {
        Ok(i) => i,
        Err(e) => {
            out(&format!("modeltool: keine GPU: {e}\n"));
            return 2;
        }
    };
    let Ok(adapter) = inst.adapter() else {
        out("modeltool: keine GPU\n");
        return 2;
    };
    let dev = match adapter.create_device(&DeviceDesc::DEFAULT) {
        Ok(d) => d,
        Err(e) => {
            out(&format!("modeltool: GPU: {e}\n"));
            return 2;
        }
    };
    let q = Quality::of(&dev);
    let grouping = crate::gruppen::Opts {
        lod: !args.iter().any(|a| a == "--keine-stufen"),
        cell: arg(args, "--gruppe").and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.5).unwrap_or(16.0),
        ..Default::default()
    };
    let single = args.iter().any(|a| a == "--einzeln");
    // (GAME2 wave 4b) several ways in turns: vergleich.rs
    if let (true, Some(ways)) = (bench, arg(args, "--vergleich")) {
        let vs: Vec<crate::vergleich::Sicht> = views.iter().map(|v| crate::vergleich::Sicht { name: &v.name, eye: v.eye, target: v.target, fov: v.fov }).collect();
        out(&format!("  {} ({:?}, Klasse {:?})\n", adapter.info().name, dev.level(), q.class));
        return crate::vergleich::run(&dev, &doc, &bounds, &q, &vs, w, h, args, ways);
    }
    let (mut r, mut s, triangles, instances) = match buehne(&dev, &doc, &bounds, (!single).then_some(&grouping)) {
        Ok(x) => x,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            return 2;
        }
    };
    out(&format!("  {} ({:?}, Klasse {:?}); {} Dreiecke in {} Instanzen\n", adapter.info().name, dev.level(), q.class, triangles, instances));
    if bench {
        return match messen(&dev, &mut r, &mut s, &q, &views, w, h, args) {
            Ok(()) => 0,
            Err(e) => {
                out(&format!("modeltool: {e}\n"));
                2
            }
        };
    }
    if !plat::mkdir(&dir) {
        out(&format!("modeltool: kann den Ordner {dir} nicht anlegen\n"));
        return 2;
    }
    let mut off = match Off::new(&dev, w, h) {
        Ok(o) => o,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            return 2;
        }
    };
    let alt = args.iter().any(|a| a == "--alt");
    let mut fails = 0;
    for &d in &lights {
        let l = sample_look::light_with(d, args);
        for v in &views {
            let cam = sample_look::camera(&View { name: "szene", eye: v.eye, target: v.target, fov: v.fov }, w as f64 / h as f64);
            s.set_camera(&cam);
            for all in [true, false] {
                if !all && !alt {
                    continue;
                }
                let px = match sample_look::configure(&mut s, &q, &l, if all { ALL } else { OLD })
                    .and_then(|_| schatten(&mut s, &q, v, args))
                    .and_then(|_| sample_look::shoot(&mut off, &mut r, &mut s, l.clear))
                {
                    Ok(px) => px,
                    Err(e) => {
                        out(&format!("modeltool: {e}\n"));
                        return 2;
                    }
                };
                let path = s.look_path();
                let name = format!("{dir}/{}_{}{}.png", v.name, d.name(), if all { "" } else { "_alt" });
                if !plat::write_file(&name, &png(&px, w, h)) {
                    out(&format!("modeltool: kann {name} nicht schreiben\n"));
                    return 2;
                }
                let want = if all { if q.ao.is_some() { 3 } else { 2 } } else { 0 };
                out(&format!("  {} {name} (Weg {path})\n", if path == want { "ok  " } else { "FEHLER" }));
                if path != want {
                    fails += 1;
                }
            }
        }
    }
    out(&format!("  {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    if fails > 0 { 3 } else { 0 }
}

/// --bench: per view the GPU's time per frame (median and 95th percentile of the timestamps; the frames' interval where
/// there are none), everything on, in the morning light; as sample_look's measurement of the style sample
#[allow(clippy::too_many_arguments)]
fn messen(dev: &Device, r: &mut Renderer, s: &mut Scene, q: &Quality, views: &[Sicht], w: u32, h: u32, args: &[String]) -> core::result::Result<(), String> {
    let num = |k: &str, d: usize| arg(args, k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(d);
    let (frames, warmup) = (num("--frames", 240), num("--warmup", 60));
    let e = |x: GpuError| format!("{x}");
    r.set_size(w, h).map_err(e)?;
    let color = dev.create_texture(&TextureDesc::d2(w, h, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)).map_err(e)?;
    out(&format!("  Messung: {w} x {h}, {frames} Bilder nach {warmup}, Morgen, FXAA\n"));
    let l = sample_look::light_with(Daylight::Morning, args);
    let mut first = true;
    for v in views {
        s.set_camera(&sample_look::camera(&View { name: "szene", eye: v.eye, target: v.target, fov: v.fov }, w as f64 / h as f64));
        sample_look::configure(s, q, &l, ALL).map_err(e)?;
        schatten(s, q, v, args).map_err(e)?;
        s.set_stats(true);
        let _ = s.take_stats();
        let (mut interval, mut last) = (Vec::new(), 0u64);
        for k in 0..warmup + frames {
            s.wait_slot().map_err(e)?;
            let now = plat::time_us();
            if k > warmup {
                interval.push((now - last) as f64 / 1000.0);
            }
            last = now;
            s.set_time(k as f64 / 60.0);
            s.prepare(r).map_err(e)?;
            let mut enc = dev.encoder().map_err(e)?;
            let ca = ColorAttachment { view: color.view(), load: Load::Clear, clear: l.clear, store: true, before: if first { Layout::Undefined } else { Layout::ColorTarget },
                                       after: Layout::ColorTarget };
            first = false;
            r.record(&mut enc, s, ca, None).map_err(e)?;
            let id = dev.queue().submit([enc.finish().map_err(e)?]).map_err(e)?;
            s.submitted(id);
        }
        dev.wait_idle().map_err(e)?;
        s.collect_stats();
        let stats = s.take_stats();
        s.set_stats(false);
        let mut t: Vec<f64> = stats.iter().filter(|x| x.frame as usize >= warmup).filter_map(|x| x.stamps.map(|a| a[3] - a[0])).collect();
        let what = if t.is_empty() {
            t = interval;
            "Abstand"
        } else {
            "GPU"
        };
        t.sort_by(|a, b| a.total_cmp(b));
        let (m, p95) = if t.is_empty() { (0.0, 0.0) } else { (t[t.len() / 2], t[(t.len() * 95 / 100).min(t.len() - 1)]) };
        out(&format!("  {:<14} {what} {m:6.2} ms Median, {p95:6.2} ms 95. Perzentil (Weg {})\n", v.name, s.look_path()));
        // (GAME2 wave 4b) where the time goes: medians of the parts render3d stamps
        let med = |f: &dyn Fn(&render3d::FrameStats) -> f64| -> f64 {
            let mut v: Vec<f64> = stats.iter().filter(|x| x.frame as usize >= warmup && x.stamps.is_some()).map(f).collect();
            v.sort_by(|a, b| a.total_cmp(b));
            if v.is_empty() { 0.0 } else { v[v.len() / 2] }
        };
        let vis = med(&|x| x.visible as f64);
        let cull = med(&|x| x.stamps.map_or(0.0, |a| a[2] - a[1]) + x.cascades.iter().map(|c| c[0]).sum::<f64>());
        let shadow = med(&|x| x.cascades.iter().map(|c| c[1]).sum::<f64>());
        let p1 = med(&|x| x.draw - x.occlusion[2]);
        let rest = med(&|x| x.occlusion[2]);
        let hiz = med(&|x| x.occlusion[0] + x.occlusion[1]);
        out(&format!("  {:<14}     Sicht {cull:5.2}, Schatten {shadow:5.2}, Phase 1 {p1:5.2}, Pyramide + Sicht 2 {hiz:5.2}, Phase 2 + danach {rest:5.2} ms; {vis:.0} sichtbar\n", ""));
    }
    Ok(())
}

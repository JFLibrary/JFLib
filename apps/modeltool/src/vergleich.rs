// vergleich -- (GAME2 wave 4b) modeltool --szene FILE.jfs --bench --vergleich A,B,...: the GPU's time per frame of several ways
// to draw the same scene, measured in turns in one process (one renderer, one scene per way), so that the load of other
// programs on the GPU falls on all of them alike.  A way: `einzeln` (every part its own instance, as before wave 4b),
// `gruppen` (parts merged by material in squares with levels of detail, gruppen.rs), `gruppen-flach` (merged without
// levels); with `+fade` the levels' cross-fade (Scene::set_lod_fade 0.15), with `+schattenwurf` the casters' test against the
// view swept toward the sun (Scene::set_shadow_casters), with `+vorpass` a depth pre-pass (Scene::set_depth_prepass, where the
// renderer has it).  Per view and way: the median over --runden rounds (2) of the medians of --frames frames after
// --warmup, and where the time goes.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use gpu::*;
use render3d::{Instance, Quality, Renderer, RendererDesc, Scene, Transform};

use crate::out;
use crate::render::upload;
use crate::sample_look::{self, ALL, Daylight, View, arg};

/// a view: name, eye, target, fov
pub struct Sicht<'a> {
    pub name: &'a str,
    pub eye: [f64; 3],
    pub target: [f64; 3],
    pub fov: f64,
}

/// the medians of a run: total, culling, shadows, phase 1, pyramid and phase 2's culling, phase 2 and after; visible
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Mass {
    total: f64,
    cull: f64,
    shadow: f64,
    p1: f64,
    hiz: f64,
    rest: f64,
    visible: f64,
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    if v.is_empty() { 0.0 } else { v[v.len() / 2] }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn mass(dev: &Device, r: &mut Renderer, s: &mut Scene, color: &Texture, first: &mut bool, frames: usize, warmup: usize, clear: [f32; 4]) -> core::result::Result<Mass, String> {
    let e = |x: GpuError| format!("{x}");
    s.set_stats(true);
    let _ = s.take_stats();
    for k in 0..warmup + frames {
        s.wait_slot().map_err(e)?;
        s.set_time(k as f64 / 60.0);
        s.prepare(r).map_err(e)?;
        let mut enc = dev.encoder().map_err(e)?;
        let ca = ColorAttachment { view: color.view(), load: Load::Clear, clear, store: true, before: if *first { Layout::Undefined } else { Layout::ColorTarget },
                                   after: Layout::ColorTarget };
        *first = false;
        r.record(&mut enc, s, ca, None).map_err(e)?;
        let id = dev.queue().submit([enc.finish().map_err(e)?]).map_err(e)?;
        s.submitted(id);
    }
    dev.wait_idle().map_err(e)?;
    s.collect_stats();
    let st = s.take_stats();
    s.set_stats(false);
    let keep: Vec<&render3d::FrameStats> = st.iter().filter(|x| x.frame as usize >= warmup && x.stamps.is_some()).collect();
    let m = |f: &dyn Fn(&render3d::FrameStats) -> f64| median(keep.iter().map(|x| f(x)).collect());
    Ok(Mass {
        total: m(&|x| x.stamps.map_or(0.0, |a| a[3] - a[0])),
        cull: m(&|x| x.stamps.map_or(0.0, |a| a[2] - a[1]) + x.cascades.iter().map(|c| c[0]).sum::<f64>()),
        shadow: m(&|x| x.cascades.iter().map(|c| c[1]).sum::<f64>()),
        p1: m(&|x| x.draw - x.occlusion[2]),
        hiz: m(&|x| x.occlusion[0] + x.occlusion[1]),
        rest: m(&|x| x.occlusion[2]),
        visible: m(&|x| x.visible as f64),
    })
}

/// the render3d features a way names beyond the levels' cross-fade (the depth pre-pass: not built)
fn extra(s: &mut Scene, casters: bool, _prepass: bool) {
    s.set_shadow_casters(casters);
}

/// the medians over rounds of a way's runs as a line: total (its spread over the rounds) and where the time goes
pub(crate) fn zeile(name: &str, got: &[Mass]) -> String {
    let pick = |f: &dyn Fn(&Mass) -> f64| median(got.iter().map(f).collect());
    let spread = got.iter().map(|x| x.total).fold(0.0f64, f64::max) - got.iter().map(|x| x.total).fold(f64::INFINITY, f64::min);
    format!("{:<28} {:6.2} ms (Runden ±{:4.2})  Sicht {:4.2}  Schatten {:5.2}  Phase 1 {:5.2}  Pyramide {:4.2}  Phase 2 + danach {:5.2}; {:.0} sichtbar", name,
            pick(&|x| x.total), spread, pick(&|x| x.cull), pick(&|x| x.shadow), pick(&|x| x.p1), pick(&|x| x.hiz), pick(&|x| x.rest), pick(&|x| x.visible))
}

/// a way to draw: its name and the scene
struct Weg {
    name: String,
    scene: Scene,
    fade: bool,
    casters: bool,
    prepass: bool,
}

/// --vergleich: see the module header -> 0, or 2 when something failed
#[allow(clippy::too_many_arguments)]
pub fn run(dev: &Device, doc: &gltf::Document, b: &geom::Aabb, q: &Quality, views: &[Sicht], w: u32, h: u32, args: &[String], ways: &str) -> i32 {
    match run_in(dev, doc, b, q, views, w, h, args, ways) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_in(dev: &Device, doc: &gltf::Document, b: &geom::Aabb, q: &Quality, views: &[Sicht], w: u32, h: u32, args: &[String], ways: &str) -> core::result::Result<(), String> {
    let e = |w: &str, x: GpuError| format!("{w}: {x}");
    let num = |k: &str, d: usize| arg(args, k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(d);
    let (frames, warmup, rounds) = (num("--frames", 180), num("--warmup", 40), num("--runden", 2).max(1));
    let mut r = Renderer::new(dev, &RendererDesc::new(Format::Rgba8Unorm)).map_err(|x| e("Renderer", x))?;
    let imported = render3d::gltf::upload(&mut r, doc, None).map_err(|x| e("gltf::upload", x))?;
    // the ground beyond the scene, in every way
    let c = geom::Vec3::new(0.5 * (b.min.x + b.max.x), b.min.y - 0.07, 0.5 * (b.min.z + b.max.z));
    let ground = geom::cuboid(2000.0, 0.02, 2000.0).map(|g| g.translated(c)).map_err(|x| format!("Boden: {}", x.message()))?;
    let gm = crate::render::material(&mut r, [0.46, 0.43, 0.38], 0.95, 0.0).map_err(|x| e("Boden", x))?;
    let gmesh = upload(&mut r, &ground).map_err(|x| e("Boden", x))?;
    let cell = arg(args, "--gruppe").and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.5).unwrap_or(16.0);
    let mut grouped: Option<Vec<crate::gruppen::Group>> = None;
    let mut flat: Option<Vec<crate::gruppen::Group>> = None;
    let mut list: Vec<Weg> = Vec::new();
    let mut copies: Option<Vec<Vec<render3d::MeshId>>> = None;
    for tok in ways.split(',').filter(|t| !t.is_empty()) {
        let mut parts = tok.split('+');
        let base = parts.next().unwrap_or("einzeln");
        let mods: Vec<&str> = parts.collect();
        let mut s = Scene::new(&r).map_err(|x| e("Scene", x))?;
        match base {
            "einzeln" => {
                for inst in &imported.instances {
                    s.add(*inst).map_err(|x| e("Scene::add", x))?;
                }
            }
            "einzeln-stufen" => {
                // (copies of the meshes with the levels: the way `einzeln` keeps its meshes without)
                if copies.is_none() {
                    let (st, table) = crate::gruppen::part_levels(&mut r, doc, &imported, &crate::gruppen::Opts::default(), true)?;
                    out(&format!("  einzeln-stufen: {}\n", crate::gruppen::line(&st)));
                    copies = Some(table);
                }
                if let Some(table) = &copies {
                    for (i, inst) in doc.instances(None).iter().zip(&imported.instances) {
                        let mesh = table.get(i.mesh).and_then(|v| v.get(i.primitive)).copied().unwrap_or(inst.mesh);
                        s.add(Instance { mesh, ..*inst }).map_err(|x| e("Scene::add", x))?;
                    }
                }
            }
            "gruppen" | "gruppen-flach" => {
                let lod = base == "gruppen";
                let slot = if lod { &mut grouped } else { &mut flat };
                if slot.is_none() {
                    let (g, st) = crate::gruppen::groups(doc, &crate::gruppen::Opts { lod, cell, ..Default::default() });
                    out(&format!("  {base}: {}\n", crate::gruppen::line(&st)));
                    *slot = Some(g);
                }
                if let Some(g) = slot {
                    crate::gruppen::upload_keep(&mut r, &mut s, &imported, g)?;
                }
            }
            x => return Err(format!("--vergleich: kein Weg {x} (einzeln, einzeln-stufen, gruppen, gruppen-flach; +fade, +schattenwurf)")),
        }
        if let Some(g) = gmesh {
            s.add(Instance { mesh: g, material: gm, transform: Transform::at([0.0; 3]) }).map_err(|x| e("Scene::add", x))?;
        }
        list.push(Weg { name: String::from(tok), scene: s, fade: mods.contains(&"fade"), casters: mods.contains(&"schattenwurf"), prepass: mods.contains(&"vorpass") });
    }
    r.set_size(w, h).map_err(|x| e("set_size", x))?;
    let color = dev.create_texture(&TextureDesc::d2(w, h, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC)).map_err(|x| e("Ziel", x))?;
    out(&format!("  Vergleich: {w} x {h}, {} Runden zu {frames} Bildern nach {warmup}, Morgen, FXAA; Wege {}\n", rounds, list.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ")));
    let l = sample_look::light_with(Daylight::Morning, args);
    let mut first = true;
    let mut sums: Vec<f64> = alloc::vec![0.0; list.len()];
    for v in views {
        let cam = sample_look::camera(&View { name: "szene", eye: v.eye, target: v.target, fov: v.fov }, w as f64 / h as f64);
        let mut got: Vec<Vec<Mass>> = (0..list.len()).map(|_| Vec::new()).collect();
        for _ in 0..rounds {
            for (k, way) in list.iter_mut().enumerate() {
                let s = &mut way.scene;
                s.set_camera(&cam);
                sample_look::configure(s, q, &l, ALL).map_err(|x| e("configure", x))?;
                crate::szene::schatten_fuer(s, q, v.eye, v.target, args).map_err(|x| e("Schatten", x))?;
                s.set_lod_fade(if way.fade { 0.15 } else { 0.0 });
                extra(s, way.casters, way.prepass);
                got[k].push(mass(dev, &mut r, s, &color, &mut first, frames, warmup, l.clear)?);
            }
        }
        out(&format!("  {}\n", v.name));
        for (k, way) in list.iter().enumerate() {
            let pick = |f: &dyn Fn(&Mass) -> f64| median(got[k].iter().map(f).collect());
            let m = Mass { total: pick(&|x| x.total), cull: pick(&|x| x.cull), shadow: pick(&|x| x.shadow), p1: pick(&|x| x.p1), hiz: pick(&|x| x.hiz), rest: pick(&|x| x.rest),
                           visible: pick(&|x| x.visible) };
            let spread = got[k].iter().map(|x| x.total).fold(0.0f64, f64::max) - got[k].iter().map(|x| x.total).fold(f64::INFINITY, f64::min);
            sums[k] += m.total;
            out(&format!("    {:<28} {:6.2} ms (Runden ±{:4.2})  Sicht {:4.2}  Schatten {:5.2}  Phase 1 {:5.2}  Pyramide {:4.2}  Phase 2 + danach {:5.2}; {:.0} sichtbar\n",
                         way.name, m.total, spread, m.cull, m.shadow, m.p1, m.hiz, m.rest, m.visible));
        }
    }
    out("  Summe über die Ansichten:\n");
    for (k, way) in list.iter().enumerate() {
        out(&format!("    {:<28} {:7.2} ms\n", way.name, sums[k]));
    }
    Ok(())
}

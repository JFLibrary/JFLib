// cellshow -- (GAME2 wave 3a) modeltool --zellen OUT --zeigen DIR: a baked world (cellbake.rs) streamed into render3d as a
// game loads it (lib/game's Streamer, game_render3d's CellScene, Loading::Background), measured and drawn
//
//   modeltool --zellen OUT --zeigen DIR [--vergleich OUT_RGBA] [--views markt,ecke,...] [--res WxH] [--no-pictures] [--no-flight]
//                                          [--texturen-je-bild N] [--bytes-je-bild N] [--reservieren SIZE] [--stufen [--fade B]]
//        (GAME2 wave 4b: at most N bytes of textures per frame, CellScene::set_bytes_per_update; the arrays' room for every
//        texture of SIZE texels made first, CellScene::reserve_textures; the levels of a world baked with --stufen,
//        CellScene::set_lods, and their cross-fade, Scene::set_lod_fade)
//
// Measured (the console): per cell its file, the time to read it, to decode it (CellData::decode) and to build its collision
// (Cell::build: the meshes' trees), the memory it then holds (Cell::memory_bytes) and its vertices and indices on the GPU;
// the textures' bytes on the GPU (Renderer::texture_bytes) with compression and without; the frames while the cells stream
// in around a camera that flies over the world (each frame: the streamer, the colliders into a physics world, CellScene,
// the origin, prepare, record, submit, wait: the time of each, the worst frame and what it did).
//
// Drawn (DIR, 1920 x 1080 unless set, the style sample's morning light and look, sample_look.rs): each view of the style
// sample and two close views (nah_fenster: a ground-floor window of the corner house at 0.8 m, where 3 cm are about 50 pixels; nah_balken:
// its beams above) as the style sample draws its whole scene (NAME_gross.png: its glTF, RGBA8 textures, the figure left out:
// a figure is an entity, not part of the world) and as the cells draw it (NAME_zellen.png: BC7 on a renderer with compressed
// textures); the pixels that differ are counted.  The same cells on a renderer without compressed textures (the decode on
// the CPU) must give the BC7 picture exactly; a world baked without compression (--vergleich) the big scene's picture; a
// rebase of the origin by whole steps the same picture.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{CellData, Pack, cell_path};
use game::cells::{Cell, CellColliders, CellEvent, Origin, StreamParams, Streamer};
use game_render3d::cells::{CellScene, follow};
use gpu::*;
use render3d::{Quality, Renderer, RendererDesc, Scene};

use crate::out;
use crate::render::{Off, png};
use crate::sample_look::{ALL, Daylight, VIEWS, View, camera, configure, diff, light, shoot};

/// the close views: a ground-floor window of the corner house and the beams above (the style sample's frame)
const NEAR: [View; 2] = [
    View { name: "nah_fenster", eye: [-2.6, 1.55, 0.8], target: [-2.6, 1.5, 0.0], fov: 40.0 },
    View { name: "nah_balken", eye: [-3.4, 4.3, 2.2], target: [-3.4, 4.6, 0.4], fov: 40.0 },
];

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

/// a world streamed into a renderer: the streamer, the scene's cells, the physics world of their colliders
struct Streamed {
    st: Streamer,
    cs: CellScene,
    phys: physics::World,
    col: CellColliders,
    origin: Origin,
}

impl Streamed {
    fn new(pack: &Pack, base: &str, r: &Renderer, p: StreamParams) -> Streamed {
        Streamed {
            st: Streamer::new(pack, base, p, Loading::Background),
            cs: CellScene::new(pack, base, Loading::Background, r),
            phys: physics::World::new(),
            col: CellColliders::new(),
            origin: Origin::default(),
        }
    }

    /// one frame's streaming around `eye`: the events applied, the textures and cells up, the origin -> (shown, hidden,
    /// triangles put up, textures put up)
    fn frame(&mut self, eye: [f64; 3], r: &mut Renderer, s: &mut Scene) -> Result<(u32, u32, u64, u32)> {
        let e = game::Vec3::from(eye);
        let (mut shown, mut hidden) = (0, 0);
        for ev in self.st.update(&[e]) {
            match &ev {
                CellEvent::Show(_) => shown += 1,
                CellEvent::Hide(_) => hidden += 1,
                CellEvent::Failed(id, why) => out(&format!("  Zelle {id:?}: {why}\n")),
            }
            self.col.apply(&ev, &self.st, &mut self.phys);
            self.cs.apply(&ev, &self.st, r, s)?;
        }
        let st = self.cs.update(&self.st, r, s)?;
        self.origin.update(e);
        follow(&self.origin, s);
        Ok((shown, hidden, st.triangles_up, st.textures_up))
    }

    /// every cell around `eye` in the scene (waits for the threads)
    fn fill(&mut self, eye: [f64; 3], r: &mut Renderer, s: &mut Scene) -> Result<()> {
        for _ in 0..400 {
            self.frame(eye, r, s)?;
            let all = self.st.live().iter().all(|id| self.cs.is_shown(*id));
            let st = self.st.stats();
            if all && st.loading == 0 && st.ready == 0 && st.live > 0 {
                return Ok(());
            }
            self.st.wait_loaded(30_000_000);
            self.cs.wait_loaded(30_000_000);
        }
        Err(GpuError::Unsupported("the cells did not come within 400 frames"))
    }
}

/// per cell: read, decode, build, memory, GPU bytes -> the console's lines
fn measure_cells(dir: &str, pack: &Pack) -> String {
    let mut t = String::from("  Zelle      Datei   lesen  dekodieren  Kollision  Speicher  GPU (Ecken+Indizes)  Dreiecke\n");
    let (mut sum_read, mut sum_dec, mut sum_build, mut sum_mem, mut sum_gpu, mut sum_file) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    for c in &pack.cells {
        let t0 = plat::time_us();
        let Some(bytes) = plat::read_file(&format!("{dir}/{}", cell_path(c.id))) else {
            t.push_str(&format!("  {:?}: nicht lesbar\n", c.id));
            continue;
        };
        let t1 = plat::time_us();
        let Ok(data) = CellData::decode(&bytes) else {
            t.push_str(&format!("  {:?}: nicht dekodierbar\n", c.id));
            continue;
        };
        let t2 = plat::time_us();
        let gpu: u64 = data.meshes.iter().map(|m| m.positions.len() as u64 * 32 + m.indices.len() as u64 * if m.positions.len() <= 1 << 16 { 2 } else { 4 }).sum();
        let Ok(cell) = Cell::build(data, bytes.len()) else { continue };
        let t3 = plat::time_us();
        let mem = cell.memory_bytes() as u64;
        t.push_str(&format!(
            "  {:>3} {:>3}  {:>6.2} MB {:>5.1} ms {:>8.1} ms {:>8.1} ms {:>6.1} MB {:>12.1} MB {:>14}\n",
            c.id.x,
            c.id.z,
            bytes.len() as f64 / 1e6,
            (t1 - t0) as f64 / 1e3,
            (t2 - t1) as f64 / 1e3,
            (t3 - t2) as f64 / 1e3,
            mem as f64 / 1e6,
            gpu as f64 / 1e6,
            c.counts.instance_triangles
        ));
        sum_read += t1 - t0;
        sum_dec += t2 - t1;
        sum_build += t3 - t2;
        sum_mem += mem;
        sum_gpu += gpu;
        sum_file += bytes.len() as u64;
    }
    let n = pack.cells.len().max(1) as f64;
    t.push_str(&format!(
        "  Mittel     {:>6.2} MB {:>5.1} ms {:>8.1} ms {:>8.1} ms {:>6.1} MB {:>12.1} MB  ({} Zellen)\n",
        sum_file as f64 / n / 1e6,
        sum_read as f64 / n / 1e3,
        sum_dec as f64 / n / 1e3,
        sum_build as f64 / n / 1e3,
        sum_mem as f64 / n / 1e6,
        sum_gpu as f64 / n / 1e6,
        pack.cells.len()
    ));
    t
}

/// a renderer of the device, with compressed textures or without
fn renderer(dev: &Device, compressed: bool) -> Result<Renderer> {
    let mut d = RendererDesc::new(Format::Rgba8Unorm);
    d.compressed_textures = compressed;
    Renderer::new(dev, &d)
}

/// modeltool --zellen OUT --zeigen DIR: 0 done, 2 no GPU or a file, 3 a check failed
pub fn run(world: &str, dir: &str, args: &[String]) -> i32 {
    let world = world.trim_end_matches(['/', '\\']);
    let dir = dir.trim_end_matches(['/', '\\']);
    let Some(pb) = plat::read_file(&format!("{world}/world.pack")) else {
        out(&format!("modeltool: {world}/world.pack fehlt (zuerst: modeltool SZENE.jfs --zellen {world})\n"));
        return 2;
    };
    let pack = match Pack::decode(&pb) {
        Ok(p) => p,
        Err(e) => {
            out(&format!("modeltool: {world}/world.pack: {e}\n"));
            return 2;
        }
    };
    if !plat::mkdir(dir) {
        out(&format!("modeltool: kann den Ordner {dir} nicht anlegen\n"));
        return 2;
    }
    out(&format!("Welt {world}: {} Zellen zu {} m, {} Materialien, {} Texturen\n", pack.cells.len(), pack.cell_size, pack.materials.len(), pack.textures.len()));
    out(&measure_cells(world, &pack));
    let (mut w, mut h) = (1920u32, 1080u32);
    if let Some(r) = arg(args, "--res") {
        let mut p = r.split('x').filter_map(|x| x.parse::<u32>().ok());
        w = p.next().unwrap_or(w).clamp(64, 7680);
        h = p.next().unwrap_or(h).clamp(64, 4320);
    }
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
    out(&format!("  {} ({:?}), BC: {}\n", adapter.info().name, dev.level(), dev.features().texture_bc));
    match show(&dev, world, dir, &pack, w, h, args) {
        Ok(fails) => {
            if fails > 0 {
                3
            } else {
                0
            }
        }
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}

/// the frames while the cells stream in around a camera flying along the street and back, then the pictures
fn show(dev: &Device, world: &str, dir: &str, pack: &Pack, w: u32, h: u32, args: &[String]) -> core::result::Result<u32, String> {
    let e = |x: GpuError| format!("{x}");
    let q = Quality::of(dev);
    let aspect = w as f64 / h as f64;
    let mut fails = 0u32;
    let mut check = |ok: bool, what: &str| {
        out(&format!("  {} {what}\n", if ok { "ok  " } else { "FEHLER" }));
        if !ok {
            fails += 1;
        }
    };
    // ---- the frames while the cells stream in: the camera flies along the street and back (--texturen-je-bild N: at most N
    // textures go up per frame)
    if !args.iter().any(|a| a == "--no-flight") {
        let mut r = renderer(dev, true).map_err(e)?;
        let mut s = Scene::new(&r).map_err(e)?;
        configure(&mut s, &q, &light(Daylight::Morning), ALL).map_err(e)?;
        let size = pack.cell_size;
        // load within 1.5 cells, drop beyond 2.5 (at 128 m: the style sample comes as the camera nears it)
        let p = StreamParams { load_radius: 1.5 * size, unload_radius: 2.5 * size, requests_per_update: 2, shows_per_update: 1, show_triangles: 400_000 };
        let mut st = Streamed::new(pack, world, &r, p);
        if let Some(n) = arg(args, "--texturen-je-bild").and_then(|v| v.parse::<u32>().ok()) {
            st.cs.set_textures_per_update(n);
        }
        // (GAME2 wave 4b) at most N bytes of textures per frame; the arrays' room for all textures of SIZE texels made first
        if let Some(n) = arg(args, "--bytes-je-bild").and_then(|v| v.parse::<u64>().ok()) {
            st.cs.set_bytes_per_update(n);
        }
        if let Some(n) = arg(args, "--reservieren").and_then(|v| v.parse::<u32>().ok()) {
            st.cs.reserve_textures(&mut r, n).map_err(e)?;
        }
        // (GAME2 wave 4b) the cells' levels of detail (a world baked with --stufen), and their cross-fade
        if args.iter().any(|a| a == "--stufen") {
            st.cs.set_lods(true);
            s.set_lod_fade(arg(args, "--fade").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0));
        }
        let mut target = Target::new(dev, w, h).map_err(e)?;
        let frames = 720;
        let mut times: Vec<(f64, f64, u32, u32, u64, u32)> = Vec::with_capacity(frames);
        let path = |k: usize| -> ([f64; 3], [f64; 3]) {
            // from 3 cells east of the corner along the street to 3 cells west and back, 2 m above the pavement
            let t = k as f64 / frames as f64;
            let u = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
            let x = 3.0 * size - u * 6.0 * size;
            ([x, 2.0, 9.0], [x - 10.0, 2.5, 0.0])
        };
        for k in 0..frames {
            let (eye, look) = path(k);
            s.set_camera(&render3d::Camera::look_at(eye, look, [0.0, 1.0, 0.0], 50.0 * core::f64::consts::PI / 180.0, aspect, 0.05, f64::INFINITY));
            let t0 = plat::time_us();
            let (sh, hi, tris, texs) = st.frame(eye, &mut r, &mut s).map_err(e)?;
            let t1 = plat::time_us();
            target.frame(&mut r, &mut s).map_err(e)?;
            let t2 = plat::time_us();
            times.push(((t1 - t0) as f64 / 1e3, (t2 - t0) as f64 / 1e3, sh, hi, tris, texs));
            if k % 30 == 0 {
                // (the threads get their time)
                plat::sleep_ms(1);
            }
        }
        let worst = times.iter().enumerate().max_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).map(|(k, t)| (k, *t)).unwrap_or((0, (0.0, 0.0, 0, 0, 0, 0)));
        let worst_stream = times.iter().map(|t| t.0).fold(0.0, f64::max);
        // ((GAME2 wave 4b) the first frame makes the pipelines: the worst after it, and the worst of frames that put textures up)
        let worst_later = times.iter().skip(1).map(|t| t.1).fold(0.0, f64::max);
        let worst_tex = times.iter().skip(1).filter(|t| t.5 > 0).map(|t| t.1).fold(0.0, f64::max);
        let mut sorted: Vec<f64> = times.iter().map(|t| t.1).collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let quiet: Vec<f64> = times.iter().filter(|t| t.2 == 0 && t.3 == 0 && t.4 == 0 && t.5 == 0).map(|t| t.1).collect();
        let quiet_med = {
            let mut q = quiet.clone();
            q.sort_by(|a, b| a.total_cmp(b));
            q.get(q.len() / 2).copied().unwrap_or(0.0)
        };
        let shows: u32 = times.iter().map(|t| t.2).sum();
        let hides: u32 = times.iter().map(|t| t.3).sum();
        out(&format!(
            "  Nachladen im Flug ({frames} Bilder, {w} x {h}, jedes Bild bis die GPU fertig ist): Median {:.2} ms, 95 % {:.2} ms, Bilder ohne Nachladen Median {:.2} ms; schlechtestes Bild {:.2} ms (Bild {}: {} gezeigt, {} versteckt, {} Dreiecke und {} Texturen hoch, davon Nachladen {:.2} ms); das Nachladen allein höchstens {:.2} ms; {shows} Zellen gezeigt, {hides} versteckt, {} Ursprungswechsel\n",
            sorted[sorted.len() / 2],
            sorted[sorted.len() * 95 / 100],
            quiet_med,
            worst.1 .1,
            worst.0,
            worst.1 .2,
            worst.1 .3,
            worst.1 .4,
            worst.1 .5,
            worst.1 .0,
            worst_stream,
            st.origin.rebases()
        ));
        out(&format!("  nach dem ersten Bild höchstens {worst_later:.2} ms, Bilder mit Texturen höchstens {worst_tex:.2} ms\n"));
        out(&format!("  Texturen auf der GPU (BC7): {:.1} MB\n", r.texture_bytes() as f64 / 1e6));
    }
    if args.iter().any(|a| a == "--no-pictures") {
        return Ok(fails);
    }
    // ---- the pictures: the big scene (the style sample's glTF, RGBA8) and the cells, at the corner
    let views: Vec<&View> = match arg(args, "--views") {
        Some(v) => VIEWS.iter().chain(NEAR.iter()).filter(|x| v.split(',').any(|n| n == x.name)).collect(),
        None => VIEWS.iter().filter(|v| v.name != "figur").chain(NEAR.iter()).collect(),
    };
    let doc = crate::cellbake::stilprobe_doc(1024)?;
    let mut off = Off::new(dev, w, h).map_err(e)?;
    let l = light(Daylight::Morning);
    // the big scene: every static instance of the glTF (the figure's skinned parts left out)
    let mut rg = renderer(dev, false).map_err(e)?;
    let mut sg = Scene::new(&rg).map_err(e)?;
    let imported = render3d::gltf::upload(&mut rg, &doc, None).map_err(e)?;
    for (i, inst) in doc.instances(None).iter().zip(&imported.instances) {
        if doc.skin_of(i.node).is_none() {
            sg.add(*inst).map_err(e)?;
        }
    }
    configure(&mut sg, &q, &l, ALL).map_err(e)?;
    out(&format!("  das große Bild: Texturen RGBA8 {:.1} MB auf der GPU\n", rg.texture_bytes() as f64 / 1e6));
    // the cells on a renderer with compressed textures, and on one without (BC7 decoded on the CPU)
    let mut worlds: Vec<(&str, Renderer, Scene, Streamed)> = Vec::new();
    for (name, compressed) in [("zellen", true), ("zellen_cpu", false)] {
        let mut r = renderer(dev, compressed).map_err(e)?;
        let mut s = Scene::new(&r).map_err(e)?;
        let p = StreamParams { load_radius: 10_000.0, unload_radius: 10_000.0, requests_per_update: 64, shows_per_update: 64, show_triangles: u64::MAX };
        let mut st = Streamed::new(pack, world, &r, p);
        st.fill([0.0, 2.0, 0.0], &mut r, &mut s).map_err(e)?;
        configure(&mut s, &q, &l, ALL).map_err(e)?;
        out(&format!("  {name}: {} Zellen, Texturen {} auf der GPU {:.1} MB\n", st.st.live().len(), if r.compressed_textures() { "BC7" } else { "RGBA8 (BC7 auf der CPU dekodiert)" },
                     r.texture_bytes() as f64 / 1e6));
        worlds.push((name, r, s, st));
    }
    // optional: a world baked without compression
    if let Some(other) = arg(args, "--vergleich") {
        let other = other.trim_end_matches(['/', '\\']);
        let ob = plat::read_file(&format!("{other}/world.pack")).ok_or_else(|| format!("{other}/world.pack fehlt"))?;
        let op = Pack::decode(&ob).map_err(|x| format!("{other}/world.pack: {x}"))?;
        let mut r = renderer(dev, false).map_err(e)?;
        let mut s = Scene::new(&r).map_err(e)?;
        let p = StreamParams { load_radius: 10_000.0, unload_radius: 10_000.0, requests_per_update: 64, shows_per_update: 64, show_triangles: u64::MAX };
        let mut st = Streamed::new(&op, other, &r, p);
        st.fill([0.0, 2.0, 0.0], &mut r, &mut s).map_err(e)?;
        configure(&mut s, &q, &l, ALL).map_err(e)?;
        out(&format!("  zellen_rgba ({other}): Texturen RGBA8 {:.1} MB auf der GPU\n", r.texture_bytes() as f64 / 1e6));
        worlds.push(("zellen_rgba", r, s, st));
    }
    let all = (w * h) as usize;
    // every picture with a fresh automatic exposure (a scene keeps adapting it from the frames before: the pictures compared
    // must not depend on which view came first)
    let fresh = |s: &mut Scene| -> Result<()> {
        s.set_auto_exposure(None)?;
        configure(s, &q, &l, ALL)
    };
    for v in &views {
        let cam = camera(v, aspect);
        sg.set_camera(&cam);
        fresh(&mut sg).map_err(e)?;
        let big = shoot(&mut off, &mut rg, &mut sg, l.clear).map_err(e)?;
        let _ = plat::write_file(&format!("{dir}/{}_gross.png", v.name), &png(&big, w, h));
        let mut shots = Vec::new();
        for (name, r, s, _) in worlds.iter_mut() {
            s.set_camera(&cam);
            fresh(s).map_err(e)?;
            let px = shoot(&mut off, r, s, l.clear).map_err(e)?;
            if *name != "zellen_cpu" {
                let _ = plat::write_file(&format!("{dir}/{}_{name}.png", v.name), &png(&px, w, h));
            }
            shots.push((*name, px));
        }
        let (n8, most) = diff(&big, &shots[0].1, 8);
        let mean = mean_diff(&big, &shots[0].1);
        out(&format!("  {}: BC7-Zellen gegen das große Bild: {n8} von {all} Pixeln um mehr als 8 anders (größte {most}), im Mittel {mean:.3}\n", v.name));
        let (n0, m0) = diff(&shots[0].1, &shots[1].1, 0);
        check(n0 == 0, &format!("{}: BC7 auf der GPU und auf der CPU dekodiert: {n0} Pixel anders (größte {m0})", v.name));
        if let Some((_, px)) = shots.get(2) {
            // (the cells' vertices are relative to their corner: up to 4 µm from the big scene's, which moves edges by a
            // pixel here and there and decides where two faces of the scene lie in one plane (a sliver of plaster beside a
            // window post in nah_balken: NAME_unterschied.png))
            let (n, m) = diff(&big, px, 8);
            check(n * 500 <= all, &format!("{}: RGBA8-Zellen gegen das große Bild: {n} Pixel um mehr als 8 anders (größte {m}; höchstens 2 ‰)", v.name));
            // where they differ: red over the big picture, darkened
            let mut vis = big.clone();
            for (p, q) in vis.chunks_exact_mut(4).zip(px.chunks_exact(4)) {
                if (0..3).any(|c| p[c].abs_diff(q[c]) > 8) {
                    p.copy_from_slice(&[255, 0, 0, 255]);
                } else {
                    for c in p.iter_mut().take(3) {
                        *c /= 3;
                    }
                }
            }
            let _ = plat::write_file(&format!("{dir}/{}_unterschied.png", v.name), &png(&vis, w, h));
        }
    }
    // ---- a rebase: the origin a step away on an axis (128, 256, 512 m), as just before the camera's move takes it there: the
    // picture differs by what f32 resolves at that distance (8, 15, 61 µm, the camera's place too: an edge moves by thousandths
    // of a pixel, and a pixel at an edge or where two faces of the scene lie in one plane may turn; also without any part of
    // the look, and FXAA spreads it to the next pixel); a rebase itself (Scene::set_origin uploads every instance once) is timed
    // in the next frame's prepare
    if let Some((_, r, s, st)) = worlds.first_mut() {
        let v = &VIEWS[1];
        s.set_camera(&camera(v, aspect));
        let o0 = s.origin();
        st.origin.set(game::Vec3::ZERO);
        follow(&st.origin, s);
        fresh(s).map_err(e)?;
        let before = shoot(&mut off, r, s, l.clear).map_err(e)?;
        for step in [128.0, 256.0, 512.0] {
            let mut worst = (0usize, 0u8);
            let mut prep_us = 0u64;
            for o in [game::Vec3::new(step, 0.0, 0.0), game::Vec3::new(0.0, 0.0, -step), game::Vec3::new(-step, step, step)] {
                st.origin = Origin::new(step);
                st.origin.set(o);
                follow(&st.origin, s);
                let t0 = plat::time_us();
                s.prepare(r).map_err(e)?;
                prep_us = prep_us.max(plat::time_us() - t0);
                fresh(s).map_err(e)?;
                let after = shoot(&mut off, r, s, l.clear).map_err(e)?;
                let (n, m) = diff(&before, &after, 8);
                if n > worst.0 && step == 512.0 {
                    let mut vis = before.clone();
                    for (p, q) in vis.chunks_exact_mut(4).zip(after.chunks_exact(4)) {
                        if (0..3).any(|c| p[c].abs_diff(q[c]) > 8) {
                            p.copy_from_slice(&[255, 0, 0, 255]);
                        } else {
                            for c in p.iter_mut().take(3) {
                                *c /= 3;
                            }
                        }
                    }
                    let _ = plat::write_file(&format!("{dir}/ecke_ursprung_unterschied.png"), &png(&vis, w, h));
                }
                worst = (worst.0.max(n), worst.1.max(m));
            }
            out(&format!("  ecke: der Ursprung {step} m versetzt: {} von {all} Pixeln um mehr als 8 anders (größte {}); das Hochladen danach (prepare) höchstens {:.2} ms\n",
                         worst.0, worst.1, prep_us as f64 / 1e3));
            check(worst.0 * 100 <= all, &format!("ecke: ein Schritt von {step} m: höchstens 1 % der Pixel um mehr als 8 anders ({})", worst.0));
        }
        s.set_origin(o0);
    }
    Ok(fails)
}

/// the mean difference of the colour channels
fn mean_diff(a: &[u8], b: &[u8]) -> f64 {
    let (mut s, mut n) = (0u64, 0u64);
    for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        for c in 0..3 {
            s += p[c].abs_diff(q[c]) as u64;
            n += 1;
        }
    }
    if n == 0 { 0.0 } else { s as f64 / n as f64 }
}

/// a colour and a depth target for frames that are drawn and not read back
struct Target {
    color: Texture,
    depth: Texture,
    used: bool,
}

impl Target {
    fn new(dev: &Device, w: u32, h: u32) -> Result<Target> {
        Ok(Target {
            color: dev.create_texture(&TextureDesc::d2(w, h, Format::Rgba8Unorm, TextureUsage::COLOR_TARGET))?,
            depth: dev.create_texture(&TextureDesc::d2(w, h, Format::Depth32Float, TextureUsage::DEPTH_TARGET | TextureUsage::SAMPLED))?,
            used: false,
        })
    }

    /// one frame: prepare, record, submit, wait for the GPU
    fn frame(&mut self, r: &mut Renderer, s: &mut Scene) -> Result<()> {
        s.prepare(r)?;
        let dev = r.device().clone();
        let mut enc = dev.encoder()?;
        let color = ColorAttachment { view: self.color.view(), load: Load::Clear, clear: [0.45, 0.62, 0.86, 1.0], store: true,
                                      before: if self.used { Layout::ColorTarget } else { Layout::Undefined }, after: Layout::ColorTarget };
        let depth = DepthAttachment { view: self.depth.view(), load: Load::Clear, clear: render3d::DEPTH_CLEAR, store: true,
                                      before: if self.used { Layout::Sampled } else { Layout::Undefined }, after: Layout::Sampled };
        r.record(&mut enc, s, color, Some(depth))?;
        let id = dev.queue().submit([enc.finish()?])?;
        s.submitted(id);
        self.used = true;
        if !dev.wait(id, 20_000_000_000)? {
            return Err(GpuError::Unsupported("the GPU did not finish within 20 s"));
        }
        Ok(())
    }
}

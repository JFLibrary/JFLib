// cellshow -- (GAME2 wave 3a) modeltool --zellen OUT --zeigen DIR: a baked world (cellbake.rs) streamed into render3d as a
// game loads it (lib/game's Streamer, game_render3d's CellScene, Loading::Background), measured and drawn
//
//   modeltool --zellen OUT --zeigen DIR [--vergleich OUT_RGBA] [--views markt,ecke,...] [--res WxH] [--no-pictures] [--no-flight]
//                                          [--texturen-je-bild N] [--bytes-je-bild N] [--reservieren SIZE] [--stufen [--fade B]]
//                                          [--meshes-je-bild N] [--meshes-reservieren N] [--nebenher-freigeben] [--laden R,V]
//                                          [--bilder N] [--wiederholen N] [--freigeben]
//        (GAME2 wave 4b: at most N bytes of textures per frame, CellScene::set_bytes_per_update; the arrays' room for every
//        texture of SIZE texels made first, CellScene::reserve_textures; the levels of a world baked with --stufen,
//        CellScene::set_lods, and their cross-fade, Scene::set_lod_fade.  GAME2 before wave 5: at most N bytes of meshes per
//        frame, CellScene::set_mesh_bytes_per_update; --nebenher-freigeben: dropped cells and textures freed on a worker thread
//        (Streamer and CellScene::set_drop_off_thread); --meshes-reservieren N: room in the mesh pools for the N largest cells
//        first (CellScene::reserve_meshes); --laden R,V: load within R metres, drop beyond V (as the game: 260,380;
//        1.5 and 2.5 cells unless set); --bilder N: the flight's frames, 720 unless set; the memory the live cells hold at
//        most, Cell::memory_bytes.  GAME2 before wave 5, S31: --wiederholen N: a cell that failed is read again N frames
//        later (Streamer::set_retry_failed); --freigeben: the CPU copies of textures and meshes go once they are on the GPU
//        (CellScene::set_free_uploaded, release_meshes); the cells that failed are counted in the summary, and a flight with
//        failures fails)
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
//
// (GAME2 round after wave 4) The cells' table gives each file's version; for version 2 "Kollision" is what checking the
// stored trees takes (CellData::decode_with_trees and Cell::build_with_trees beyond the plain decode), "Laden" what lib/game's
// Streamer does with a file (decode, collision), "GPU q" what the vertices would take in a quantized vertex format (16 bytes:
// positions 3 x 16 bits and a pad, the normal 2 x 16 bits octahedral, uv 2 x 16 bits) beside render3d's 32 bytes.
//
//   modeltool --zellen WELT --zeigen DIR --gegen ANDERE_WELT [--sicht NAME:X,Y,Z:X,Y,Z[:FOV] ...] [--res WxH] [--light morgen,abend]
//        two worlds of the same scene (version 2 and version 1) streamed and drawn from the same views: DIR/NAME_v1.png (the
//        other world), NAME_v2.png, NAME_seite.png (both side by side, the other left), NAME_unterschied.png (where they
//        differ by more than 8: red over the darkened picture); the pixels that differ at all, by more than 8 and 24, the
//        largest and the mean difference on the console.  Without --sicht the market's views (markt.jfs's cameras).  (GAME2
//        before wave 5, S31) --laden R,V: only the cells within R of the first view (two worlds of the whole town are more
//        than a GPU holds); a world baked with --stufen draws its levels (without the cross-fade)
//   modeltool --zellen WELT --zeigen DIR --flug X,Y,Z:X,Y,Z [--flugbilder N] [--no-pictures]
//        the flight from the first point to the second and back, looking ahead and down, instead of the style sample's street (the cells within 1.5
//        cells of the camera loaded, beyond 2.5 dropped, as in a game); with --flugbilder N pictures DIR/flug_K.png on the way
//        out, each with the cells it shows (a world of several runs streaming as one: modeltool --zellen --anhaengen)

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
    /// ((GAME2 before wave 5) the last frame's parts (ms): the streamer's update, the colliders, CellScene's apply (shows and
    /// hides), its update
    parts: [f64; 4],
    /// ((GAME2 before wave 5, S31) cells that failed to load (Failed events), and those that did so for the first time; the
    /// CPU copies freed once on the GPU (--freigeben: CellScene::set_free_uploaded, release_meshes)
    failed: u32,
    failed_cells: Vec<game::cells::CellId>,
    free: bool,
    /// ((S31) since when (µs) each cell has been loading, the longest a load took that came to an end, the loads dropped before
    /// they finished)
    loading_since: alloc::collections::BTreeMap<game::cells::CellId, u64>,
    longest_load: u64,
    loads_dropped: u32,
    listed: Vec<game::cells::CellId>,
}

impl Streamed {
    fn new(pack: &Pack, base: &str, r: &Renderer, p: StreamParams) -> Streamed {
        Streamed {
            st: Streamer::new(pack, base, p, Loading::Background),
            cs: CellScene::new(pack, base, Loading::Background, r),
            phys: physics::World::new(),
            col: CellColliders::new(),
            origin: Origin::default(),
            parts: [0.0; 4],
            failed: 0,
            failed_cells: Vec::new(),
            free: false,
            loading_since: alloc::collections::BTreeMap::new(),
            longest_load: 0,
            loads_dropped: 0,
            listed: pack.cells.iter().map(|c| c.id).collect(),
        }
    }

    /// (S31) the cells' loads after an update: a cell that began loading is timed, one that ended is counted (dropped while
    /// loading: the streamer holds it no more) -> the longest load still running (µs)
    fn watch_loads(&mut self, now: u64) -> u64 {
        let mut running = 0;
        for k in 0..self.listed.len() {
            let id = self.listed[k];
            if self.st.state(id) == Some(game::cells::CellState::Loading) {
                self.loading_since.entry(id).or_insert(now);
            }
        }
        let ids: Vec<game::cells::CellId> = self.loading_since.keys().copied().collect();
        for id in ids {
            match self.st.state(id) {
                Some(game::cells::CellState::Loading) => running = running.max(now - self.loading_since[&id]),
                st => {
                    let t0 = self.loading_since.remove(&id).unwrap_or(now);
                    if st.is_none() {
                        self.loads_dropped += 1;
                    } else {
                        self.longest_load = self.longest_load.max(now - t0);
                    }
                }
            }
        }
        running
    }

    /// one frame's streaming around `eye`: the events applied, the textures and cells up, the origin -> (shown, hidden,
    /// triangles put up, textures put up, (GAME2 before wave 5) bytes of meshes put up)
    fn frame(&mut self, eye: [f64; 3], r: &mut Renderer, s: &mut Scene) -> Result<(u32, u32, u64, u32, u64)> {
        let e = game::Vec3::from(eye);
        let (mut shown, mut hidden) = (0, 0);
        let t0 = plat::time_us();
        let evs = self.st.update(&[e]);
        let t1 = plat::time_us();
        let (mut tc, mut ta) = (0u64, 0u64);
        for ev in evs {
            match &ev {
                CellEvent::Show(_) => shown += 1,
                CellEvent::Hide(_) => hidden += 1,
                CellEvent::Failed(id, why) => {
                    out(&format!("  Zelle {id:?}: {why}\n"));
                    self.failed += 1;
                    if !self.failed_cells.contains(id) {
                        self.failed_cells.push(*id);
                    }
                }
            }
            let a = plat::time_us();
            self.col.apply(&ev, &self.st, &mut self.phys);
            let b = plat::time_us();
            self.cs.apply(&ev, &self.st, r, s)?;
            tc += b - a;
            ta += plat::time_us() - b;
        }
        let t2 = plat::time_us();
        let st = self.cs.update(&self.st, r, s)?;
        // ((S31) the loads: how long each takes, which are dropped before they finish)
        let _ = self.watch_loads(plat::time_us());
        // ((S31) --freigeben: the meshes of the cells just put up leave the CPU)
        if self.free {
            self.cs.release_meshes(&mut self.st);
        }
        self.parts = [(t1 - t0) as f64 / 1e3, tc as f64 / 1e3, ta as f64 / 1e3, (plat::time_us() - t2) as f64 / 1e3];
        self.origin.update(e);
        follow(&self.origin, s);
        Ok((shown, hidden, st.triangles_up, st.textures_up, st.mesh_bytes_up))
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
pub fn measure_cells(dir: &str, pack: &Pack) -> String {
    let mut t = String::from("  Zelle   V     Datei   lesen  dekodieren  Kollision     Laden  Speicher  GPU (Ecken+Indizes)  GPU q   Dreiecke\n");
    let (mut sum_read, mut sum_dec, mut sum_build, mut sum_load, mut sum_mem, mut sum_gpu, mut sum_q, mut sum_file) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    for c in &pack.cells {
        let t0 = plat::time_us();
        let Some(bytes) = plat::read_file(&format!("{dir}/{}", cell_path(c.id))) else {
            t.push_str(&format!("  {:?}: nicht lesbar\n", c.id));
            continue;
        };
        let version = game::cellfile::cell_version(&bytes).unwrap_or(0);
        let t1 = plat::time_us();
        let Ok(data) = CellData::decode(&bytes) else {
            t.push_str(&format!("  {:?}: nicht dekodierbar\n", c.id));
            continue;
        };
        let t2 = plat::time_us();
        let gpu: u64 = data.meshes.iter().map(|m| m.positions.len() as u64 * 32 + m.indices.len() as u64 * if m.positions.len() <= 1 << 16 { 2 } else { 4 }).sum();
        let gpu_q: u64 = data.meshes.iter().map(|m| m.positions.len() as u64 * 16 + m.indices.len() as u64 * if m.positions.len() <= 1 << 16 { 2 } else { 4 }).sum();
        let built = Cell::build(data, bytes.len());
        let t3 = plat::time_us();
        // (what the streamer does with the file: version 2 takes the stored trees)
        let loaded = CellData::decode_with_trees(&bytes).and_then(|(d, tr)| Cell::build_with_trees(d, tr, bytes.len()));
        let t4 = plat::time_us();
        let (Ok(_), Ok(cell)) = (built, loaded) else { continue };
        let mem = cell.memory_bytes() as u64;
        let coll = if version == 2 { (t4 - t3).saturating_sub(t2 - t1) } else { t3 - t2 };
        t.push_str(&format!(
            "  {:>3} {:>3} {:>2}  {:>6.2} MB {:>5.1} ms {:>8.1} ms {:>8.1} ms {:>6.1} ms {:>6.1} MB {:>12.1} MB {:>6.1} MB {:>10}\n",
            c.id.x,
            c.id.z,
            version,
            bytes.len() as f64 / 1e6,
            (t1 - t0) as f64 / 1e3,
            (t2 - t1) as f64 / 1e3,
            coll as f64 / 1e3,
            (t4 - t3) as f64 / 1e3,
            mem as f64 / 1e6,
            gpu as f64 / 1e6,
            gpu_q as f64 / 1e6,
            c.counts.instance_triangles
        ));
        sum_read += t1 - t0;
        sum_dec += t2 - t1;
        sum_build += coll;
        sum_load += t4 - t3;
        sum_mem += mem;
        sum_gpu += gpu;
        sum_q += gpu_q;
        sum_file += bytes.len() as u64;
    }
    let n = pack.cells.len().max(1) as f64;
    t.push_str(&format!(
        "  Mittel        {:>6.2} MB {:>5.1} ms {:>8.1} ms {:>8.1} ms {:>6.1} ms {:>6.1} MB {:>12.1} MB {:>6.1} MB  ({} Zellen, zusammen {:.2} MB)\n",
        sum_file as f64 / n / 1e6,
        sum_read as f64 / n / 1e3,
        sum_dec as f64 / n / 1e3,
        sum_build as f64 / n / 1e3,
        sum_load as f64 / n / 1e3,
        sum_mem as f64 / n / 1e6,
        sum_gpu as f64 / n / 1e6,
        sum_q as f64 / n / 1e6,
        pack.cells.len(),
        sum_file as f64 / 1e6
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
    // (GAME2 round after wave 4) two worlds from the same views
    if let Some(other) = arg(args, "--gegen") {
        return match compare_worlds(&dev, world, other.trim_end_matches(['/', '\\']), dir, &pack, w, h, args) {
            Ok(()) => 0,
            Err(e) => {
                out(&format!("modeltool: {e}\n"));
                2
            }
        };
    }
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
        // load within 1.5 cells, drop beyond 2.5 (at 128 m: the style sample comes as the camera nears it); (GAME2 before
        // wave 5) --laden R,V as a game does
        let mut p = StreamParams { load_radius: 1.5 * size, unload_radius: 2.5 * size, requests_per_update: 2, shows_per_update: 1, show_triangles: 400_000 };
        if let Some(v) = arg(args, "--laden") {
            let v: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
            if v.len() == 2 && v[0] > 0.0 && v[1] > v[0] {
                p.load_radius = v[0];
                p.unload_radius = v[1];
            }
        }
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
        // (GAME2 before wave 5) at most N bytes of meshes per frame; what goes freed on a worker
        if let Some(n) = arg(args, "--meshes-je-bild").and_then(|v| v.parse::<u64>().ok()) {
            st.cs.set_mesh_bytes_per_update(n);
        }
        // (room in the mesh pools for the N largest cells first: Renderer::reserve_meshes)
        if let Some(n) = arg(args, "--meshes-reservieren").and_then(|v| v.parse::<usize>().ok()) {
            st.cs.reserve_meshes(&mut r, n).map_err(e)?;
        }
        if args.iter().any(|a| a == "--nebenher-freigeben") {
            st.st.set_drop_off_thread(true);
            st.cs.set_drop_off_thread(true);
        }
        // ((GAME2 before wave 5, S31) --wiederholen N: a failed cell is read again N frames later; --freigeben: the CPU copies
        // of textures and meshes go once they are on the GPU)
        if let Some(n) = arg(args, "--wiederholen").and_then(|v| v.parse::<u32>().ok()) {
            st.st.set_retry_failed(n);
        }
        if args.iter().any(|a| a == "--freigeben") {
            st.cs.set_free_uploaded(true);
            st.free = true;
        }
        // (GAME2 wave 4b) the cells' levels of detail (a world baked with --stufen), and their cross-fade
        if args.iter().any(|a| a == "--stufen") {
            st.cs.set_lods(true);
            s.set_lod_fade(arg(args, "--fade").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0));
        }
        let mut target = Target::new(dev, w, h).map_err(e)?;
        let frames = arg(args, "--bilder").and_then(|v| v.parse::<usize>().ok()).unwrap_or(720).clamp(2, 100_000);
        let mut times: Vec<(f64, f64, u32, u32, u64, u32)> = Vec::with_capacity(frames);
        let mut parts: Vec<[f64; 4]> = Vec::with_capacity(frames);
        // ((GAME2 before wave 5) each frame's bytes of meshes put up)
        let mut mesh_mb: Vec<f64> = Vec::with_capacity(frames);
        // ((GAME2 before wave 5) the most bytes of meshes in a frame, the most memory the live cells held)
        let (mut most_mesh, mut most_mem, mut most_live, mut most_tex) = (0u64, 0u64, 0usize, 0u32);
        // (GAME2 round after wave 4) --flug A:B: from A to B and back, looking ahead
        let flight: Option<([f64; 3], [f64; 3])> = arg(args, "--flug").and_then(|f| {
            let pts: Vec<Vec<f64>> = f.split(':').map(|q| q.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect()).collect();
            (pts.len() == 2 && pts[0].len() == 3 && pts[1].len() == 3).then(|| ([pts[0][0], pts[0][1], pts[0][2]], [pts[1][0], pts[1][1], pts[1][2]]))
        });
        let path = |k: usize| -> ([f64; 3], [f64; 3]) {
            let t = k as f64 / frames as f64;
            let u = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
            if let Some((a, b)) = flight {
                let p = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
                let dir = if t < 0.5 { [b[0] - a[0], b[2] - a[2]] } else { [a[0] - b[0], a[2] - b[2]] };
                let l = geom::math::sqrt(dir[0] * dir[0] + dir[1] * dir[1]).max(1e-9);
                return (p, [p[0] + dir[0] / l * 30.0, p[1] - 0.45 * p[1].max(2.0), p[2] + dir[1] / l * 30.0]);
            }
            // from 3 cells east of the corner along the street to 3 cells west and back, 2 m above the pavement
            let x = 3.0 * size - u * 6.0 * size;
            ([x, 2.0, 9.0], [x - 10.0, 2.5, 0.0])
        };
        let shots = arg(args, "--flugbilder").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(12);
        let mut flight_off = if shots > 0 { Some(Off::new(dev, w, h).map_err(e)?) } else { None };
        for k in 0..frames {
            let (eye, look) = path(k);
            s.set_camera(&render3d::Camera::look_at(eye, look, [0.0, 1.0, 0.0], 50.0 * core::f64::consts::PI / 180.0, aspect, 0.05, f64::INFINITY));
            let t0 = plat::time_us();
            let (sh, hi, tris, texs, mb) = st.frame(eye, &mut r, &mut s).map_err(e)?;
            let t1 = plat::time_us();
            target.frame(&mut r, &mut s).map_err(e)?;
            let t2 = plat::time_us();
            times.push(((t1 - t0) as f64 / 1e3, (t2 - t0) as f64 / 1e3, sh, hi, tris, texs));
            parts.push(st.parts);
            most_mesh = most_mesh.max(mb);
            mesh_mb.push(mb as f64 / 1e6);
            most_tex = most_tex.max(r.texture_count());
            if sh > 0 || k % 30 == 0 {
                let live = st.st.live();
                most_live = most_live.max(live.len());
                most_mem = most_mem.max(live.iter().filter_map(|id| st.st.cell(*id)).map(|c| c.memory_bytes() as u64).sum());
            }
            // (pictures on the way out: the cells shown then, their textures all up)
            if let Some(off) = flight_off.as_mut() {
                let every = (frames / 2) / shots.max(1);
                if k % every.max(1) == every / 2 && k < frames / 2 {
                    st.st.wait_loaded(30_000_000);
                    st.cs.wait_loaded(30_000_000);
                    for _ in 0..40 {
                        let _ = st.frame(eye, &mut r, &mut s).map_err(e)?;
                    }
                    s.set_auto_exposure(None).map_err(e)?;
                    configure(&mut s, &q, &light(Daylight::Morning), ALL).map_err(e)?;
                    let px = shoot(off, &mut r, &mut s, light(Daylight::Morning).clear).map_err(e)?;
                    let file = format!("{dir}/flug_{}.png", k / every.max(1));
                    let _ = plat::write_file(&file, &png(&px, w, h));
                    let live: Vec<String> = st.st.live().iter().map(|id| format!("{},{}", id.x, id.z)).collect();
                    out(&format!("  {file}: Auge {:.0} {:.0} {:.0}, gezeigt {}\n", eye[0], eye[1], eye[2], live.join(" ")));
                }
            }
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
        // ((GAME2 before wave 5, S31) cells that failed belong into the summary: a flight that showed 32 of 91 cells did not
        // say why, its lines of failures were filtered out of the measurement's log)
        out(&format!("  Zellen fehlgeschlagen: {} Mal, {} Zellen{}\n", st.failed, st.failed_cells.len(),
            if st.failed_cells.is_empty() { String::new() } else { format!(" ({})", st.failed_cells.iter().map(|c| format!("{},{}", c.x, c.z)).collect::<Vec<_>>().join(" ")) }));
        // ((S31) and loads that took long or were dropped before they ended: a load that never ends looks the same as one
        // that failed silently)
        let running = st.watch_loads(plat::time_us());
        out(&format!("  Laden: das längste {:.2} s, noch laufend höchstens {:.2} s, {} Zellen vor dem Ende ihres Ladens verworfen\n",
            st.longest_load as f64 / 1e6, running as f64 / 1e6, st.loads_dropped));
        if st.failed > 0 {
            check(false, "jede Zelle des Flugs geladen");
        }
        out(&format!(
            "  Nachladen im Flug ({frames} Bilder, {w} x {h}, jedes Bild bis die GPU fertig ist): Median {:.2} ms, 95 % {:.2} ms, Bilder ohne Nachladen Median {:.2} ms; schlechtestes Bild {:.2} ms (Bild {}: {} gezeigt, {} versteckt, {} Dreiecke und {} Texturen hoch, davon Nachladen {:.2} ms); das Nachladen allein höchstens {:.2} ms; {shows} Zellen gezeigt, {hides} versteckt, {} fehlgeschlagen, {} Ursprungswechsel\n",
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
            st.failed,
            st.origin.rebases()
        ));
        out(&format!("  nach dem ersten Bild höchstens {worst_later:.2} ms, Bilder mit Texturen höchstens {worst_tex:.2} ms\n"));
        // ((GAME2 before wave 5) the worst frame's parts, the meshes in a frame, the cells' memory)
        if let Some(p) = parts.get(worst.0) {
            out(&format!("  das schlechteste Bild: Streamer {:.2} ms, Kollision {:.2} ms, CellScene::apply {:.2} ms, CellScene::update {:.2} ms\n", p[0], p[1], p[2], p[3]));
        }
        let hide_worst = times.iter().zip(&parts).filter(|(t, _)| t.3 > 0).map(|(t, p)| (t.1, *p)).fold((0.0, [0.0; 4]), |a, b| if b.0 > a.0 { b } else { a });
        out(&format!("  Bilder mit verworfenen Zellen höchstens {:.2} ms (Streamer {:.2}, Kollision {:.2}, apply {:.2}, update {:.2})\n", hide_worst.0, hide_worst.1[0], hide_worst.1[1], hide_worst.1[2], hide_worst.1[3]));
        let over = |ms: f64| times.iter().skip(1).filter(|t| t.1 > ms).count();
        // (the streaming's own time per frame: what the machine's other load touches least)
        let mut strom: Vec<f64> = times.iter().skip(1).map(|t| t.0).collect();
        strom.sort_by(|a, b| a.total_cmp(b));
        let q = |v: &[f64], f: f64| v.get(((v.len() as f64 * f) as usize).min(v.len().saturating_sub(1))).copied().unwrap_or(0.0);
        let with: Vec<(f64, f64)> = times.iter().zip(&mesh_mb).skip(1).filter(|(_, m)| **m > 0.0).map(|(t, m)| (t.0, *m)).collect();
        let (ws, wm) = with.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        out(&format!("  das Nachladen je Bild: Median {:.2} ms, 95 % {:.2}, 99 % {:.2}, höchstens {:.2}; {} Bilder mit Meshes, im Mittel {:.2} ms bei {:.2} MB ({:.2} ms je MB)\n",
            q(&strom, 0.5), q(&strom, 0.95), q(&strom, 0.99), q(&strom, 1.0), with.len(), ws / with.len().max(1) as f64, wm / with.len().max(1) as f64, if wm > 0.0 { ws / wm } else { 0.0 }));
        out(&format!("  Meshes höchstens {:.1} MB in einem Bild; Bilder über 16,7 ms: {}, über 33,3 ms: {}; höchstens {most_live} Zellen geladen, ihr Speicher höchstens {:.0} MB, höchstens {most_tex} Texturen oben\n",
            most_mesh as f64 / 1e6, over(16.667), over(33.333), most_mem as f64 / 1e6));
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

/// the market's views (markt.jfs's cameras): name, eye, target, fov
const MARKT: [(&str, [f64; 3], [f64; 3], f64); 6] = [
    ("markt_hoch", [-300.0, 70.0, 75.0], [-255.0, 0.0, -14.0], 50.0),
    ("markt_mittel", [-205.0, 16.0, 8.0], [-262.0, 4.0, -12.0], 58.0),
    ("markt_auge", [-212.0, 1.7, 7.0], [-285.0, 5.0, 10.0], 60.0),
    ("markt_nord", [-282.0, 1.7, 8.0], [-222.0, 6.0, -44.0], 60.0),
    ("brunnen", [-256.0, 1.7, -36.0], [-262.0, 1.4, -30.0], 50.0),
    ("haltestelle", [-251.0, 1.7, -14.0], [-255.2, 2.2, -19.0], 50.0),
];

/// --sicht NAME:X,Y,Z:X,Y,Z[:FOV] (any number of them)
fn views_of(args: &[String]) -> Vec<(String, [f64; 3], [f64; 3], f64)> {
    let mut v = Vec::new();
    let three = |s: &str| -> Option<[f64; 3]> {
        let p: Vec<f64> = s.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
        (p.len() == 3).then(|| [p[0], p[1], p[2]])
    };
    for (i, a) in args.iter().enumerate() {
        if a != "--sicht" {
            continue;
        }
        let Some(spec) = args.get(i + 1) else { continue };
        let parts: Vec<&str> = spec.split(':').collect();
        if parts.len() < 3 {
            continue;
        }
        if let (Some(e), Some(t)) = (three(parts[1]), three(parts[2])) {
            let fov = parts.get(3).and_then(|f| f.parse::<f64>().ok()).unwrap_or(50.0);
            v.push((String::from(parts[0]), e, t, fov));
        }
    }
    if v.is_empty() {
        v = MARKT.iter().map(|m| (String::from(m.0), m.1, m.2, m.3)).collect();
    }
    v
}

/// (GAME2 round after wave 4) a world (version 2) and another of the same scene (version 1) from the same views: the
/// pictures and their differences (see the module header)
#[allow(clippy::too_many_arguments)]
fn compare_worlds(dev: &Device, world: &str, other: &str, dir: &str, pack: &Pack, w: u32, h: u32, args: &[String]) -> core::result::Result<(), String> {
    let e = |x: GpuError| format!("{x}");
    let ob = plat::read_file(&format!("{other}/world.pack")).ok_or_else(|| format!("{other}/world.pack fehlt"))?;
    let op = Pack::decode(&ob).map_err(|x| format!("{other}/world.pack: {x}"))?;
    out(&format!("Welt {other}: {} Zellen\n", op.cells.len()));
    out(&measure_cells(other, &op));
    let q = Quality::of(dev);
    let aspect = w as f64 / h as f64;
    let views = views_of(args);
    let lights: Vec<Daylight> = match arg(args, "--light") {
        Some(v) => [Daylight::Morning, Daylight::Evening].into_iter().filter(|d| v.split(',').any(|n| n == d.name())).collect(),
        None => alloc::vec![Daylight::Morning],
    };
    let mut off = Off::new(dev, w, h).map_err(e)?;
    let mut p = StreamParams { load_radius: 10_000.0, unload_radius: 10_000.0, requests_per_update: 64, shows_per_update: 64, show_triangles: u64::MAX };
    // ((GAME2 before wave 5, S31) --laden R,V: only the cells around the first view (the whole town twice is more than a GPU
    // holds); a world baked with levels (cells/X_Z.lod) draws them, without the cross-fade (the same picture every time)
    if let Some(v) = arg(args, "--laden") {
        let v: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
        if v.len() == 2 && v[0] > 0.0 && v[1] >= v[0] {
            p.load_radius = v[0];
            p.unload_radius = v[1];
        }
    }
    let mut worlds: Vec<(Renderer, Scene, Streamed)> = Vec::new();
    for (pk, base) in [(&op, other), (pack, world)] {
        let mut r = renderer(dev, true).map_err(e)?;
        let mut s = Scene::new(&r).map_err(e)?;
        let mut st = Streamed::new(pk, base, &r, p);
        if pk.cells.first().is_some_and(|c| plat::file_exists(&format!("{base}/{}", game_render3d::cells::CellLods::path(c.id))) == 1) {
            st.cs.set_lods(true);
            out(&format!("  {base}: mit Stufen\n"));
        }
        let first = views.first().map_or([0.0, 2.0, 0.0], |v| v.1);
        st.fill(first, &mut r, &mut s).map_err(e)?;
        out(&format!("  {base}: {} Zellen gezeigt, Texturen {:.1} MB auf der GPU\n", st.st.live().len(), r.texture_bytes() as f64 / 1e6));
        worlds.push((r, s, st));
    }
    let all = (w * h) as u64;
    for &d in &lights {
        let l = light(d);
        for (name, eye, target, fov) in &views {
            let v = View { name: "vergleich", eye: *eye, target: *target, fov: *fov };
            let cam = camera(&v, aspect);
            let mut shots = Vec::new();
            for (r, s, _) in worlds.iter_mut() {
                s.set_camera(&cam);
                s.set_auto_exposure(None).map_err(e)?;
                configure(s, &q, &l, ALL).map_err(e)?;
                shots.push(shoot(&mut off, r, s, l.clear).map_err(e)?);
            }
            let (a, b) = (&shots[0], &shots[1]);
            let (mut n0, mut n8, mut n24, mut most, mut sum) = (0u64, 0u64, 0u64, 0u32, 0u64);
            let mut vis = a.clone();
            for (pa, (pb, pv)) in a.chunks_exact(4).zip(b.chunks_exact(4).zip(vis.chunks_exact_mut(4))) {
                let dmax = (0..3).map(|c| pa[c].abs_diff(pb[c]) as u32).max().unwrap_or(0);
                sum += (0..3).map(|c| pa[c].abs_diff(pb[c]) as u64).sum::<u64>();
                most = most.max(dmax);
                n0 += (dmax > 0) as u64;
                n8 += (dmax > 8) as u64;
                n24 += (dmax > 24) as u64;
                if dmax > 8 {
                    pv.copy_from_slice(&[255, 0, 0, 255]);
                } else {
                    for c in pv.iter_mut().take(3) {
                        *c /= 3;
                    }
                }
            }
            let tag = if lights.len() > 1 { format!("{name}_{}", d.name()) } else { name.clone() };
            let mut side = alloc::vec![0u8; (w * 2 * h * 4) as usize];
            for y in 0..h as usize {
                let row = w as usize * 4;
                side[y * 2 * row..y * 2 * row + row].copy_from_slice(&a[y * row..(y + 1) * row]);
                side[y * 2 * row + row..(y + 1) * 2 * row].copy_from_slice(&b[y * row..(y + 1) * row]);
            }
            let files = [(format!("{dir}/{tag}_v1.png"), png(a, w, h)), (format!("{dir}/{tag}_v2.png"), png(b, w, h)), (format!("{dir}/{tag}_seite.png"), png(&side, w * 2, h)),
                         (format!("{dir}/{tag}_unterschied.png"), png(&vis, w, h))];
            for (f, bytes) in files {
                if !plat::write_file(&f, &bytes) {
                    return Err(format!("kann {f} nicht schreiben"));
                }
            }
            out(&format!(
                "  {tag}: {n0} von {all} Pixeln anders ({:.3} %), {n8} um mehr als 8, {n24} um mehr als 24, größte {most}, im Mittel {:.4}\n",
                n0 as f64 * 100.0 / all as f64,
                sum as f64 / (all * 3) as f64
            ));
        }
    }
    Ok(())
}

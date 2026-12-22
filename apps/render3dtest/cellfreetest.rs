// cellfreetest -- (GAME2 before wave 5, S31) the test "cellfree": the CPU's copies of a streamed world freed once they are on
// the GPU (game_render3d's CellScene::set_free_uploaded and release_meshes: in game 2's whole town about half of 4.3 GB)
//
//   3 x 3 cells of 16 m, each a ground plate (a checker texture and a normal map through KTX2 files) and boxes of two
//   colours, streamed with Loading::Frames from nothing:
//   - kept (as before) and freed: the same picture, pixel for pixel; freed, every cell in the scene has given up its meshes
//     (Cell::meshes_released, the bytes they held), its colliders stay, the textures' files are no longer held (nothing
//     loading, the store empty once the update after them ran);
//   - a new renderer and scene for the cells that are live (a lost device: game 2 builds its scene again, CellScene::show
//     for each live cell): the cells read their files again for their meshes and their textures, and draw the same picture;
//     the streamer's cells stay without meshes;
//   - every cell hidden: nothing left on the renderer or in the scene;
//   - (GAME2 L2, R9) a walk to and fro with a short reach, six times: cells come one by one and name textures that are up
//     already; no texture's file stays held, and the heap in use does not grow from the second lap to the last.
//   Voll and Basis

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{CellCollider, CellData, CellInstance, CellMesh, ColliderShape, Pack, PackCell, PackMaterial, PackTexture, TexSlot, cell_path, texture_path};
use game::cells::{CellId, StreamParams, Streamer};
use game_render3d::cells::{CellScene, mesh_bytes};
use gpu::*;
use render3d::ktx2::Ktx2;
use render3d::{Camera, Renderer, Scene, Sun, TexelFormat, TextureData};

use crate::common::{Off, diff, linear_desc};
use crate::tests::{T, on_levels, shot};

const DIR: &str = "mem://render3dtest/cellfree/";
const CELL: f64 = 16.0;

/// a box with its lower corner at `at`
fn boxmesh(at: [f64; 3], size: [f64; 3]) -> CellMesh {
    let hi = [at[0] + size[0], at[1] + size[1], at[2] + size[2]];
    let (mut p, mut n, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for axis in 0..3 {
        for side in [false, true] {
            let mut nn = [0.0f32; 3];
            nn[axis] = if side { 1.0 } else { -1.0 };
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let base = p.len() as u32;
            for (a, b) in [(false, false), (true, false), (true, true), (false, true)] {
                let mut q = [0.0f64; 3];
                q[axis] = if side { hi[axis] } else { at[axis] };
                q[u] = if a { hi[u] } else { at[u] };
                q[v] = if b { hi[v] } else { at[v] };
                p.push([q[0] as f32, q[1] as f32, q[2] as f32]);
                n.push(nn);
                uv.push([(q[u] / 4.0) as f32, (q[v] / 4.0) as f32]);
            }
            if side {
                ix.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            } else {
                ix.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
            }
        }
    }
    CellMesh { positions: p, normals: n, uvs: uv, indices: ix }
}

/// a texture of 128 texels (the smallest class of render3d's arrays): a checker (sRGB) or a bumpy normal map (linear)
fn texels(kind: usize) -> Vec<u8> {
    let mut px = vec![0u8; 128 * 128 * 4];
    for y in 0..128 {
        for x in 0..128 {
            let o = (y * 128 + x) * 4;
            let q = (x * 7 + y * 13) % 31;
            if kind == 0 {
                let c = if (x / 16 + y / 16) % 2 == 0 { 210 } else { 80 };
                px[o..o + 4].copy_from_slice(&[c as u8, (c / 2 + q) as u8, 70, 255]);
            } else {
                px[o..o + 4].copy_from_slice(&[(128 + q) as u8, (128 - q) as u8, 230, 255]);
            }
        }
    }
    px
}

/// the 3 x 3 cells around the origin and their two textures in DIR -> the pack
fn write_world() -> Pack {
    let mut pack = Pack::new(CELL);
    pack.textures.push(PackTexture { name: String::from("karo"), srgb: true });
    pack.textures.push(PackTexture { name: String::from("beulen"), srgb: false });
    for (k, srgb) in [(0usize, true), (1, false)] {
        let levels = render3d::mip_chain(&TextureData { width: 128, height: 128, rgba: &texels(k), srgb, nearest: false });
        let b = Ktx2 { format: TexelFormat::Rgba8, srgb, size: 128, levels }.write().unwrap_or_default();
        plat::write_file(&format!("{DIR}{}", texture_path(&pack.textures[k].name)), &b);
    }
    let mut m = PackMaterial::color("boden", [1.0; 4]);
    m.base_color_texture = TexSlot::linear(0);
    m.normal_texture = TexSlot::linear(1);
    pack.materials.push(m);
    pack.materials.push(PackMaterial::color("rot", [0.8, 0.2, 0.15, 1.0]));
    pack.materials.push(PackMaterial::color("blau", [0.2, 0.3, 0.8, 1.0]));
    for z in -1..=1 {
        for x in -1..=1 {
            let id = CellId { x, z };
            let mut c = CellData::new(id, CELL);
            c.meshes.push(boxmesh([0.0, -0.5, 0.0], [CELL, 0.5, CELL]));
            c.instances.push(CellInstance { mesh: 0, material: 0, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
            // (the ground's collider: it stays when the meshes go)
            c.colliders.push(CellCollider { pos: [CELL / 2.0, -0.25, CELL / 2.0], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: ColliderShape::Box { half: [CELL / 2.0, 0.25, CELL / 2.0] } });
            for b in 0..(3 + ((x + 2) * 3 + z + 2) as usize % 4) {
                let m = c.meshes.len() as u32;
                c.meshes.push(boxmesh([1.0 + (b % 3) as f64 * 4.5, 0.0, 1.5 + (b / 3) as f64 * 6.0], [1.5, 1.0 + 0.5 * b as f64, 1.75]));
                c.instances.push(CellInstance { mesh: m, material: 1 + (b % 2) as u32, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
            }
            let b = c.encode();
            plat::write_file(&format!("{DIR}{}", cell_path(id)), &b);
            pack.cells.push(PackCell { id, bytes: b.len() as u64, counts: c.counts(), bounds: c.bounds() });
        }
    }
    pack.cells.sort_by_key(|c| c.id);
    plat::write_file(&format!("{DIR}world.pack"), &pack.encode());
    pack
}

/// the test "cellfree"
pub fn cellfree(t: &mut T) {
    let pack = write_world();
    on_levels(t, &mut |t, dev, level| {
        let _ = run(t, dev, level, &pack);
    });
}

fn params() -> StreamParams {
    StreamParams { load_radius: 100.0, unload_radius: 150.0, requests_per_update: 9, shows_per_update: 9, show_triangles: u64::MAX }
}

/// a renderer and a scene looking at the cells
fn stage(t: &mut T, dev: &Device) -> Option<(Renderer, Scene)> {
    let r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
    let mut s = t.res(Scene::new(&r), "scene")?;
    s.set_sun(&Sun { direction: [0.4, 0.8, 0.45], color: [2.5, 2.4, 2.2], ambient: [0.25, 0.27, 0.3] });
    s.set_camera(&Camera::look_at([-28.0, 24.0, -30.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.9, 16.0 / 9.0, 0.1, 200.0));
    Some((r, s))
}

/// updates of the streamer and the scene until all nine cells are in (free: the CPU's copies go) -> the bytes of meshes freed
fn stream_in(t: &mut T, st: &mut Streamer, cs: &mut CellScene, r: &mut Renderer, s: &mut Scene, free: bool) -> Option<u64> {
    let mut freed = 0;
    for _ in 0..200 {
        for e in st.update(&[game::Vec3::new(8.0, 0.0, 8.0)]) {
            t.res(cs.apply(&e, st, r, s), "CellScene::apply")?;
        }
        let x = t.res(cs.update(st, r, s), "CellScene::update")?;
        if free {
            freed += cs.release_meshes(st);
        }
        if x.shown == 9 && x.waiting == 0 && st.stats().live == 9 {
            // (one update more: the stores let go of what nobody holds)
            t.res(cs.update(st, r, s), "CellScene::update")?;
            return Some(freed);
        }
    }
    let x = cs.stats();
    t.ok(false, &format!("the cells did not come within 200 updates: {} shown, {} waiting, {} textures up, {} failed, {} loading; streamer {:?}", x.shown, x.waiting, x.textures, x.failed, x.loading, st.stats()));
    None
}

fn run(t: &mut T, dev: &Device, level: &str, pack: &Pack) -> Option<()> {
    let (w, h) = (320u32, 180u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let all_mesh_bytes: u64 = pack.cells.iter().filter_map(|pc| plat::read_file(&format!("{DIR}{}", cell_path(pc.id))).and_then(|b| CellData::decode(&b).ok()))
        .map(|c| c.meshes.iter().map(mesh_bytes).sum::<u64>()).sum();
    // kept
    let (mut r, mut s) = stage(t, dev)?;
    let mut st = Streamer::new(pack, DIR, params(), Loading::Frames { budget_us: u64::MAX });
    let mut cs = CellScene::new(pack, DIR, Loading::Frames { budget_us: u64::MAX }, &r);
    stream_in(t, &mut st, &mut cs, &mut r, &mut s, false)?;
    let kept = shot(t, dev, &mut off, &mut r, &mut s, "kept")?;
    let memory_kept: usize = st.live().iter().filter_map(|id| st.cell(*id)).map(|c| c.memory_bytes()).sum();
    // freed
    let (mut r, mut s) = stage(t, dev)?;
    let mut st = Streamer::new(pack, DIR, params(), Loading::Frames { budget_us: u64::MAX });
    let mut cs = CellScene::new(pack, DIR, Loading::Frames { budget_us: u64::MAX }, &r);
    cs.set_free_uploaded(true);
    let freed = stream_in(t, &mut st, &mut cs, &mut r, &mut s, true)?;
    let pic = shot(t, dev, &mut off, &mut r, &mut s, "freed")?;
    let (n, m) = diff(&kept, &pic);
    t.ok(n == 0, &format!("{level}: kept and freed: {n} pixels differ (by up to {m})"));
    let live = st.live();
    let released = live.iter().filter(|id| st.cell(**id).is_some_and(|c| c.meshes_released() && !c.bodies.is_empty())).count();
    let memory_freed: usize = live.iter().filter_map(|id| st.cell(*id)).map(|c| c.memory_bytes()).sum();
    t.ok(released == 9 && freed > 0 && memory_freed + freed as usize == memory_kept,
         &format!("{level}: freed: {released} of 9 cells without meshes, colliders kept; {freed} bytes freed (the files' meshes {all_mesh_bytes} on the GPU), memory {memory_kept} -> {memory_freed}"));
    let stats = cs.stats();
    t.ok(stats.textures == 2 && stats.loading == 0, &format!("{level}: freed: {} textures up, {} loading", stats.textures, stats.loading));
    // a new device's scene (as game 2 builds it again): the live cells shown anew read their files
    let (mut r2, mut s2) = stage(t, dev)?;
    let mut cs2 = CellScene::new(pack, DIR, Loading::Frames { budget_us: u64::MAX }, &r2);
    cs2.set_free_uploaded(true);
    for id in &live {
        if let Some(c) = st.cell(*id) {
            t.res(cs2.show(*id, c), "show again")?;
        }
    }
    let mut again = None;
    for _ in 0..50 {
        let x = t.res(cs2.update(&st, &mut r2, &mut s2), "CellScene::update")?;
        if x.shown == 9 && x.waiting == 0 {
            again = Some(x);
            break;
        }
    }
    t.ok(again.is_some(), &format!("{level}: a new scene: the cells whose meshes went came again from their files"));
    let pic2 = shot(t, dev, &mut off, &mut r2, &mut s2, "again")?;
    let (n, m) = diff(&kept, &pic2);
    t.ok(n == 0, &format!("{level}: a new scene from the files read again: {n} pixels differ from kept (by up to {m})"));
    let still = live.iter().filter(|id| st.cell(**id).is_some_and(|c| c.meshes_released())).count();
    t.ok(still == 9 && cs2.release_meshes(&mut st) == 0, &format!("{level}: the streamer's cells stay without meshes ({still} of 9)"));
    // everything hidden: nothing left
    for id in &live {
        t.res(cs2.hide(*id, &mut r2, &mut s2), "hide")?;
        t.res(cs.hide(*id, &mut r, &mut s), "hide")?;
    }
    t.ok(r2.mesh_count() == 0 && r2.material_count() == 0 && r2.texture_count() == 0 && s2.len() == 0 && r.mesh_count() == 0 && s.len() == 0,
         &format!("{level}: after hiding {} + {} meshes, {} materials, {} textures, {} instances", r.mesh_count(), r2.mesh_count(), r2.material_count(), r2.texture_count(), s2.len()));
    walk(t, dev, level, pack)
}

/// (GAME2 L2, R9) a walk to and fro across the cells with a short reach: cells come one after the other and name textures that
/// are up already.  No texture's file may stay held (in game 2's town each such cell read the file again and kept it: 380 MB
/// after 90 s of walking), and the heap may not grow from lap to lap
fn walk(t: &mut T, dev: &Device, level: &str, pack: &Pack) -> Option<()> {
    let (mut r, mut s) = stage(t, dev)?;
    let near = StreamParams { load_radius: 12.0, unload_radius: 20.0, ..params() };
    let mut st = Streamer::new(pack, DIR, near, Loading::Frames { budget_us: u64::MAX });
    let mut cs = CellScene::new(pack, DIR, Loading::Frames { budget_us: u64::MAX }, &r);
    cs.set_free_uploaded(true);
    let (mut held, mut came) = (0u32, 0u32);
    let mut heap = Vec::new();
    for lap in 0..6 {
        for k in 0..80 {
            // (from x = -20 to 36 and back, along the middle row)
            let x = if k < 40 { -20.0 + 1.4 * k as f64 } else { 36.0 - 1.4 * (k - 40) as f64 };
            for e in st.update(&[game::Vec3::new(x, 0.0, 8.0)]) {
                came += matches!(e, game::cells::CellEvent::Show(_)) as u32;
                t.res(cs.apply(&e, &st, &mut r, &mut s), "CellScene::apply")?;
            }
            let x = t.res(cs.update(&st, &mut r, &mut s), "CellScene::update")?;
            cs.release_meshes(&mut st);
            // (a file that is not up yet may be held: those of textures that are up may not)
            let (h, _, _) = cs.texture_files();
            if x.loading == 0 && x.waiting == 0 {
                held = held.max(h);
            }
        }
        let hs = rt::heap::stats();
        heap.push(hs.small_in_use() + hs.runs);
        let _ = lap;
    }
    t.ok(held == 0 && came > 9, &format!("{level}: walking: {came} cells came; texture files held once their textures were up: {held}"));
    // (rt's allocator: what is in use after the second lap and after the last; 0 where the program's allocator is another)
    let grew = heap[5].saturating_sub(heap[1]);
    t.ok(grew <= 256 << 10, &format!("{level}: walking: the heap in use after lap 2 {} bytes, after lap 6 {} (grew {grew})", heap[1], heap[5]));
    Some(())
}

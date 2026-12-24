// cellmeshtest -- (GAME2 before wave 5, S22) the test "cellmeshes": a streamed world's meshes put up within a byte budget per
// update (game_render3d's CellScene::set_mesh_bytes_per_update), as a dense cell of the town needs (128 MB in one frame took
// 107 ms)
//
//   3 x 3 cells of 16 m, each a ground plate and boxes of three materials, the middle one also a rolling field of 8192
//   triangles (larger than the budget), streamed with Loading::Frames from nothing:
//   - without a budget every cell goes in with the update its meshes are ready (as before);
//   - with a budget of about five boxes no update puts up more than the budget, but for the field, which goes alone; the
//     meshes' bytes add up to the cells' (mesh_bytes); a cell is in the scene only with every mesh of it up and all of its
//     instances at once (the scene's instances are always whole cells'); the cells partly up count as waiting and uploading;
//     once all are in, the picture is the one without a budget, pixel for pixel;
//   - cells hidden while their meshes are partly up take those meshes along: nothing left on the renderer or in the scene;
//   - CellScene::reserve_meshes for the nine cells (Renderer::reserve_meshes): streaming them in grows no pool, a smaller
//     reserve shrinks none.
//   Voll and Basis

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{CellData, CellInstance, CellMesh, Pack, PackCell, PackMaterial, cell_path};
use game::cells::{CellId, StreamParams, Streamer};
use game_render3d::cells::{CellScene, mesh_bytes};
use gpu::*;
use render3d::{Camera, MeshData, Renderer, Scene, Sun};

use crate::common::{Off, diff, linear_desc};
use crate::tests::{T, on_levels, shot};

const DIR: &str = "mem://render3dtest/cellmeshes/";
const CELL: f64 = 16.0;

/// a box with its lower corner at `at` (whole and quarter metres: exact in either frame)
pub(crate) fn boxmesh(at: [f64; 3], size: [f64; 3]) -> CellMesh {
    let lo = at;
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
                q[axis] = if side { hi[axis] } else { lo[axis] };
                q[u] = if a { hi[u] } else { lo[u] };
                q[v] = if b { hi[v] } else { lo[v] };
                p.push([q[0] as f32, q[1] as f32, q[2] as f32]);
                n.push(nn);
                uv.push([a as u32 as f32, b as u32 as f32]);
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

/// a rolling field of 64 x 64 quads on 8 x 8 m, its heights on a grid of 1/256 m (8192 triangles, 4225 vertices)
fn field(at: [f64; 3]) -> CellMesh {
    let k = 64usize;
    let (mut p, mut n, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for j in 0..=k {
        for i in 0..=k {
            let (x, z) = (i as f64 / 8.0, j as f64 / 8.0);
            let h = ((physics::math::sin(x * 1.3) * physics::math::cos(z * 0.9) * 0.6 + 0.8) * 256.0) as i64 as f64 / 256.0;
            p.push([(at[0] + x) as f32, (at[1] + h) as f32, (at[2] + z) as f32]);
            n.push([0.0, 1.0, 0.0]);
            uv.push([x as f32, z as f32]);
        }
    }
    for j in 0..k {
        for i in 0..k {
            let a = (j * (k + 1) + i) as u32;
            let (b, c, d) = (a + 1, a + (k + 1) as u32, a + (k + 2) as u32);
            ix.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    CellMesh { positions: p, normals: n, uvs: uv, indices: ix }
}

/// the 3 x 3 cells around the origin in DIR -> the pack
fn write_world() -> Pack {
    let mut pack = Pack::new(CELL);
    pack.materials.push(PackMaterial::color("boden", [0.4, 0.45, 0.35, 1.0]));
    pack.materials.push(PackMaterial::color("rot", [0.8, 0.2, 0.15, 1.0]));
    pack.materials.push(PackMaterial::color("blau", [0.2, 0.3, 0.8, 1.0]));
    for z in -1..=1 {
        for x in -1..=1 {
            let id = CellId { x, z };
            let mut c = CellData::new(id, CELL);
            c.meshes.push(boxmesh([0.0, -0.5, 0.0], [CELL, 0.5, CELL]));
            c.instances.push(CellInstance { mesh: 0, material: 0, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
            // boxes of several sizes, a few cells with more of them
            let boxes = 4 + ((x + 2) * 3 + z + 2) as usize % 5;
            for b in 0..boxes {
                let (bx, bz) = (1.0 + (b % 4) as f64 * 3.5, 1.25 + (b / 4) as f64 * 4.5);
                let m = c.meshes.len() as u32;
                c.meshes.push(boxmesh([bx, 0.0, bz], [1.5 + 0.25 * (b % 3) as f64, 1.0 + 0.5 * b as f64, 1.5]));
                c.instances.push(CellInstance { mesh: m, material: 1 + (b % 2) as u32, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
            }
            if (x, z) == (0, 0) {
                let m = c.meshes.len() as u32;
                c.meshes.push(field([4.0, 0.0, 4.0]));
                c.instances.push(CellInstance { mesh: m, material: 0, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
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

fn sun() -> Sun {
    Sun { direction: [0.4, 0.8, 0.45], color: [2.5, 2.4, 2.2], ambient: [0.25, 0.27, 0.3] }
}

/// the test "cellmeshes"
pub fn cellmeshes(t: &mut T) {
    let pack = write_world();
    on_levels(t, &mut |t, dev, level| {
        let _ = budget(t, dev, level, &pack);
    });
}

/// per update of a run: (meshes up, their bytes, cells put into the scene, the scene's instances after it, cells uploading)
type Update = (u32, u64, u32, u32, u32);

fn budget(t: &mut T, dev: &Device, level: &str, pack: &Pack) -> Option<()> {
    let (w, h) = (320u32, 180u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let cam = Camera::look_at([-30.0, 26.0, -30.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.9, w as f64 / h as f64, 0.1, 200.0);
    let one_box = mesh_bytes(&boxmesh([0.0; 3], [1.0; 3]));
    let field_bytes = mesh_bytes(&field([0.0; 3]));
    let all_bytes: u64 = {
        let mut s = 0;
        for pc in &pack.cells {
            let b = plat::read_file(&format!("{DIR}{}", cell_path(pc.id)))?;
            let c = CellData::decode(&b).ok()?;
            s += c.meshes.iter().map(mesh_bytes).sum::<u64>();
        }
        s
    };
    let limit = 5 * one_box;
    let mut pictures = Vec::new();
    for b in [0u64, limit] {
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
        let mut s = t.res(Scene::new(&r), "scene")?;
        s.set_sun(&sun());
        s.set_camera(&cam);
        let p = StreamParams { load_radius: 100.0, unload_radius: 150.0, requests_per_update: 9, shows_per_update: 9, show_triangles: u64::MAX };
        let mut st = Streamer::new(pack, DIR, p, Loading::Frames { budget_us: u64::MAX });
        let mut cs = CellScene::new(pack, DIR, Loading::Frames { budget_us: u64::MAX }, &r);
        cs.set_mesh_bytes_per_update(b);
        let mut ups: Vec<Update> = Vec::new();
        // every instance in the scene belongs to a cell shown whole
        let mut whole = true;
        let mut partly_shown = 0;
        for _ in 0..400 {
            for e in st.update(&[game::Vec3::new(8.0, 0.0, 8.0)]) {
                t.res(cs.apply(&e, &st, &mut r, &mut s), "CellScene::apply")?;
            }
            let x = t.res(cs.update(&st, &mut r, &mut s), "CellScene::update")?;
            let mut shown_instances = 0u32;
            for pc in &pack.cells {
                let n = st.cell(pc.id).map_or(0, |c| c.data.meshes.len());
                if cs.is_shown(pc.id) {
                    shown_instances += pc.counts.instances;
                    if cs.meshes_up(pc.id) != n {
                        partly_shown += 1;
                    }
                }
            }
            whole &= s.len() == shown_instances;
            if x.meshes_up > 0 || x.cells_up > 0 {
                ups.push((x.meshes_up, x.mesh_bytes_up, x.cells_up, s.len(), x.uploading));
            }
            if x.shown == 9 && x.waiting == 0 && st.stats().live == 9 {
                break;
            }
        }
        let shown = pack.cells.iter().filter(|c| cs.is_shown(c.id)).count();
        let instances: u32 = pack.cells.iter().map(|c| c.counts.instances).sum();
        t.ok(shown == 9 && s.len() == instances, &format!("{level}: budget {b}: {shown} of 9 cells shown, {} of {instances} instances", s.len()));
        t.ok(whole && partly_shown == 0, &format!("{level}: budget {b}: the scene's instances are always whole cells' ({whole}), a cell shown before all its meshes were up {partly_shown} times"));
        let bytes: u64 = ups.iter().map(|u| u.1).sum();
        t.ok(bytes == all_bytes, &format!("{level}: budget {b}: {bytes} bytes of meshes put up, the cells' meshes are {all_bytes}"));
        if b == 0 {
            // (as before: each cell's meshes in the update it goes in, none partly up)
            t.ok(ups.iter().all(|u| u.2 > 0 && u.4 == 0), &format!("{level}: without a budget the meshes went up as {ups:?} (meshes, bytes, cells, instances, uploading)"));
        } else {
            let over: Vec<&Update> = ups.iter().filter(|u| u.1 > b).collect();
            t.ok(over.len() == 1 && over[0].0 == 1 && over[0].1 == field_bytes,
                 &format!("{level}: budget {b}: updates over it {:?} (only the field of {field_bytes} bytes, alone)", over));
            let most = ups.iter().filter(|u| u.1 <= b).map(|u| u.1).max().unwrap_or(0);
            t.ok(ups.len() as u64 >= (all_bytes - field_bytes) / b && most + one_box > b,
                 &format!("{level}: budget {b}: {} updates with meshes, the fullest {most} bytes (a box is {one_box})", ups.len()));
            t.ok(ups.iter().any(|u| u.4 > 0), &format!("{level}: budget {b}: some update left a cell partly up (uploading)"));
        }
        pictures.push(shot(t, dev, &mut off, &mut r, &mut s, "cells")?);
        // everything hidden: nothing left
        for id in st.live() {
            t.res(cs.hide(id, &mut r, &mut s), "hide")?;
        }
        t.ok(r.mesh_count() == 0 && r.material_count() == 0 && s.len() == 0, &format!("{level}: budget {b}: after hiding {} meshes, {} materials, {} instances", r.mesh_count(), r.material_count(), s.len()));
    }
    let (n, m) = diff(&pictures[0], &pictures[1]);
    t.ok(n == 0, &format!("{level}: with and without a mesh budget: {n} pixels differ (by up to {m})"));
    // (reserve_meshes) room for the world's cells first: streaming them in grows no pool; a smaller reserve shrinks nothing
    {
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
        let mut s = t.res(Scene::new(&r), "scene")?;
        let p = StreamParams { load_radius: 100.0, unload_radius: 150.0, requests_per_update: 9, shows_per_update: 9, show_triangles: u64::MAX };
        let mut st = Streamer::new(pack, DIR, p, Loading::Frames { budget_us: u64::MAX });
        let mut cs = CellScene::new(pack, DIR, Loading::Frames { budget_us: u64::MAX }, &r);
        t.res(cs.reserve_meshes(&mut r, 9), "reserve_meshes")?;
        let before = r.pool_use();
        for _ in 0..8 {
            for e in st.update(&[game::Vec3::new(8.0, 0.0, 8.0)]) {
                t.res(cs.apply(&e, &st, &mut r, &mut s), "CellScene::apply")?;
            }
            t.res(cs.update(&st, &mut r, &mut s), "CellScene::update")?;
        }
        let after = r.pool_use();
        t.res(r.reserve_meshes(16, 16, 16), "reserve_meshes small")?;
        let caps = |u: [(u32, u32, u32); 3]| [u[0].1, u[1].1, u[2].1];
        let vertices: u64 = pack.cells.iter().map(|c| c.counts.vertices).sum();
        t.ok(pack.cells.iter().all(|c| cs.is_shown(c.id)) && caps(before) == caps(after) && caps(r.pool_use()) == caps(before) && before[0].1 as u64 >= vertices && after[0].0 as u64 == vertices,
             &format!("{level}: reserve_meshes for the 9 cells: pools {:?} before, {:?} after streaming them in ({vertices} vertices), a smaller reserve leaves them",
                      caps(before), caps(after)));
    }
    // a pool that is full while the device has no room for twice as much beside it: it grows by less, what it held stays
    #[cfg(any(windows, target_os = "linux"))]
    {
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
        t.res(r.reserve_meshes(1 << 20, 1 << 20, 16), "reserve_meshes")?;
        let n = 60_000usize;
        let p: Vec<[f32; 3]> = (0..n).map(|k| [(k % 300) as f32, 0.0, (k / 300) as f32]).collect();
        let (nn, uv) = (vec![[0.0f32, 1.0, 0.0]; n], vec![[0.0f32; 2]; n]);
        let mesh = MeshData { positions: &p, normals: &nn, uvs: &uv, indices: &[0, 1, 300] };
        while r.pool_use()[0].0 as usize + n <= r.pool_use()[0].1 as usize {
            t.res(r.add_mesh(&mesh), "add_mesh")?;
        }
        let full = r.pool_use()[0];
        // (vk_mem.rs asks 21 times on Windows, once elsewhere, and does not wait again right after)
        dev.test_refuse_memory(if cfg!(windows) { 21 } else { 1 });
        let one = r.add_mesh(&mesh);
        dev.test_refuse_memory(0);
        let now = r.pool_use()[0];
        t.ok(one.is_ok() && now.0 == full.0 + n as u32 && now.1 >= now.0 && now.1 < 2 * full.1, &format!("{level}: twice the pool refused: {full:?} -> {now:?} (elements, room, holes), {:?}", one.err()));
        // (and nothing at all given: an error, the pool as it was)
        while r.pool_use()[0].0 as usize + n <= r.pool_use()[0].1 as usize {
            t.res(r.add_mesh(&mesh), "add_mesh")?;
        }
        let full = r.pool_use()[0];
        dev.test_refuse_memory(u32::MAX);
        let one = r.add_mesh(&mesh);
        dev.test_refuse_memory(0);
        t.ok(matches!(one, Err(gpu::GpuError::OutOfMemory)) && r.pool_use()[0] == full, &format!("{level}: no memory at all: {:?}, the pool {:?}", one.err(), r.pool_use()[0]));
        t.ok(r.add_mesh(&mesh).is_ok(), &format!("{level}: with memory again the mesh goes up"));
    }
    // hidden while partly up: the meshes that went up go again
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
    let mut s = t.res(Scene::new(&r), "scene")?;
    let p = StreamParams { load_radius: 100.0, unload_radius: 150.0, requests_per_update: 9, shows_per_update: 9, show_triangles: u64::MAX };
    let mut st = Streamer::new(pack, DIR, p, Loading::Frames { budget_us: u64::MAX });
    let mut cs = CellScene::new(pack, DIR, Loading::Frames { budget_us: u64::MAX }, &r);
    cs.set_mesh_bytes_per_update(2 * one_box);
    let mut uploading = 0;
    for _ in 0..3 {
        for e in st.update(&[game::Vec3::new(8.0, 0.0, 8.0)]) {
            t.res(cs.apply(&e, &st, &mut r, &mut s), "CellScene::apply")?;
        }
        uploading = t.res(cs.update(&st, &mut r, &mut s), "CellScene::update")?.uploading;
    }
    let partly = r.mesh_count();
    for id in st.live() {
        t.res(cs.hide(id, &mut r, &mut s), "hide")?;
    }
    t.ok(uploading > 0 && partly > 0 && r.mesh_count() == 0 && s.len() == 0,
         &format!("{level}: hidden while {uploading} cells were partly up ({partly} meshes): {} meshes, {} instances left", r.mesh_count(), s.len()));
    Some(())
}

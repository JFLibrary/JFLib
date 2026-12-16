// cells3_t -- (GAME2 before wave 5, S31) the group "cells3": what the whole town of game 2 needed of lib/game's cells
// (docs/GAMECORE.md "Die ganze Stadt als eine Welt")
//
//   retry      a cell whose file cannot be read for a while (a dense cell's 20 MB when the memory for it is not there):
//              without Streamer::set_retry_failed it stays failed while it is in reach (the old way: a flight over the town
//              lost every dense cell of its pass); with it, read again every n updates, each failure reported once, it comes
//              as soon as its file is back; the same with threads (Background), files of a world taken away and given back
//              while the focus flies to and fro over it: in the end every cell in reach is live
//   release    Streamer::cell_mut, Cell::release_meshes: the meshes leave, instances and colliders stay, the memory drops by
//              what they held; a cell dropped and loaded again has its meshes; Assets::get_mut on a ready value
//   release_threads  Streamer::release_meshes with threads (Background), freed on a worker (set_drop_off_thread) and in the
//              call: the same bytes as Cell::release_meshes counts, the cell without meshes, its instances and colliders
//              kept, a second call and a cell not held 0; the streamer goes on loading and dropping as before
//
//   by_content (GAME2 foundation round, S35) Streamer::set_distance_by_content: cells loaded and dropped by the distance to what is in
//              them; off, the distance to their squares as before (the same cells as Grid::cells_within)
//
// The files lie in mem:// (plat's VFS).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::assets::{Asset, Assets, Loading};
use game::cellfile::cell_path;
use game::cells::{CellEvent, CellId, CellState, StreamParams, Streamer};
use physics::Vec3;

use crate::cells_t::{random_cell, write_world};
use crate::{Ctx, Rng, out};

const DIR: &str = "mem://gametest/cells/";

pub fn run(c: &mut Ctx) {
    retry(c);
    retry_threads(c);
    release(c);
    release_threads(c);
    get_mut(c);
    by_content(c);
}

/// a world whose cells' content reaches beyond them: three squares of 10 m side by side, the first holds a street 25 m long
fn by_content(c: &mut Ctx) {
    let mesh = |x0: f32, x1: f32| game::cellfile::CellMesh {
        positions: alloc::vec![[x0, 0.0, 1.0], [x1, 0.0, 1.0], [x1, 0.0, 3.0], [x0, 0.0, 3.0]],
        normals: alloc::vec![[0.0, 1.0, 0.0]; 4],
        uvs: alloc::vec![[0.0, 0.0]; 4],
        indices: alloc::vec![0, 2, 1, 0, 3, 2],
    };
    let mut cells = Vec::new();
    for (x, bis) in [(0, 25.0), (1, 4.0), (2, 4.0)] {
        let mut d = game::cellfile::CellData::new(CellId::new(x, 0), 10.0);
        d.meshes.push(mesh(1.0, bis));
        d.instances.push(game::cellfile::CellInstance { mesh: 0, material: 0, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
        cells.push(d);
    }
    let pack = write_world("bc", &cells, 10.0);
    let p = StreamParams { load_radius: 4.0, unload_radius: 6.0, requests_per_update: 8, shows_per_update: 8, show_triangles: u64::MAX };
    for an in [false, true] {
        let mut s = Streamer::new(&pack, &format!("{DIR}bc"), p, Loading::Frames { budget_us: u64::MAX });
        s.set_distance_by_content(an);
        let mut seen = Vec::new();
        for x in [-2.0, 22.0, 28.0, 34.0, 60.0] {
            for _ in 0..6 {
                let _ = s.update(&[Vec3::new(x, 5.0, 2.0)]);
            }
            seen.push(s.live().iter().map(|i| i.x).collect::<Vec<i32>>());
        }
        // (at 22 the street of cell 0, which ends at 25, is there; at 34 cell 2's content, 21 to 24, is 10 m away, its square 4)
        let want: [&[i32]; 5] = if an { [&[0], &[0, 2], &[0, 2], &[], &[]] } else { [&[0], &[1, 2], &[2], &[2], &[]] };
        c.check(seen.iter().zip(want).all(|(a, b)| a == b), || format!("by content {an}: live {seen:?}, want {want:?}"));
        let d = s.distance_sq(CellId::new(0, 0), Vec3::new(27.0, 0.0, 2.0));
        c.check((d - if an { 4.0 } else { 289.0 }).abs() < 1e-9, || format!("by content {an}: the distance squared {d}"));
        c.check(s.ready_around(Vec3::new(60.0, 0.0, 2.0), 3.0), || format!("by content {an}: nothing within 3 m of 60, so all of it is ready"));
    }
    out("  cells3: cells loaded by the distance to their content\n");
    // a radius over the whole world and far beyond it: every cell, at once (the squares within it are a hundred thousand million)
    let (pack, _) = world("alles", 35);
    let p = StreamParams { load_radius: 5.0e6, unload_radius: 6.0e6, requests_per_update: 64, shows_per_update: 64, show_triangles: u64::MAX };
    let mut s = Streamer::new(&pack, &format!("{DIR}alles"), p, Loading::Frames { budget_us: u64::MAX });
    let t0 = plat::time_us();
    for _ in 0..4 {
        let _ = s.update(&[Vec3::new(40.0, 0.0, 40.0)]);
    }
    c.check(s.live().len() == pack.cells.len() && s.ready_around(Vec3::ZERO, 5.0e6), || format!("a radius over everything: {} of {} cells live", s.live().len(), pack.cells.len()));
    c.check(plat::time_us() - t0 < 2_000_000, || format!("a radius over everything took {} ms", (plat::time_us() - t0) / 1000));
}

/// a world of 5 x 5 random cells of 32 m (seed `seed`) as mem://.../NAME -> the pack and the cells' files
fn world(name: &str, seed: u64) -> (game::cellfile::Pack, Vec<(CellId, Vec<u8>)>) {
    let mut rng = Rng::new(seed);
    let mut cells = Vec::new();
    for x in 0..5 {
        for z in 0..5 {
            cells.push(random_cell(&mut rng, CellId::new(x, z), 32.0, false));
        }
    }
    let pack = write_world(name, &cells, 32.0);
    let files = cells.iter().map(|d| (d.id, d.encode())).collect();
    (pack, files)
}

fn params() -> StreamParams {
    StreamParams { load_radius: 40.0, unload_radius: 60.0, requests_per_update: 3, shows_per_update: 2, show_triangles: u64::MAX }
}

/// Frames: a cell's file away from the start and back after 30 updates, without and with retry
fn retry(c: &mut Ctx) {
    let (pack, files) = world("r", 31);
    let lost = CellId::new(2, 2);
    let path = format!("{DIR}r/{}", cell_path(lost));
    let spot = [Vec3::new(80.0, 0.0, 80.0)];
    for wiederholen in [0u32, 10] {
        // (the file back where it was, then away for this run)
        plat::write_file(&path, &files.iter().find(|f| f.0 == lost).unwrap().1);
        plat::delete(&path);
        let mut s = Streamer::new(&pack, &format!("{DIR}r"), params(), Loading::Frames { budget_us: u64::MAX });
        s.set_retry_failed(wiederholen);
        let mut failed = 0;
        let mut first_live = None;
        for k in 0..120 {
            if k == 30 {
                plat::write_file(&path, &files.iter().find(|f| f.0 == lost).unwrap().1);
            }
            for e in s.update(&spot) {
                match e {
                    CellEvent::Failed(id, _) => {
                        c.check(id == lost, || format!("retry {wiederholen}: {id:?} failed"));
                        failed += 1;
                    }
                    CellEvent::Show(id) if id == lost => first_live = Some(k),
                    _ => {}
                }
            }
        }
        if wiederholen == 0 {
            // the old way: failed once, failed for good while in reach
            c.check(failed == 1 && s.state(lost) == Some(CellState::Failed) && first_live.is_none(), || format!("no retry: {failed} failures, {:?}", s.state(lost)));
        } else {
            // read again every 10 updates: a failure each time until the file is back at update 30, live soon after
            c.check((2..=5).contains(&failed), || format!("retry 10: {failed} failures while the file was away for 30 updates"));
            c.check(first_live.is_some_and(|k| (30..=42).contains(&k)) && s.state(lost) == Some(CellState::Live), || format!("retry 10: live at {first_live:?}, {:?}", s.state(lost)));
        }
        // everything else in reach came in either way
        let mut want: Vec<CellId> = pack.cells.iter().map(|p| p.id).filter(|id| s.grid().distance_sq(*id, spot[0]) <= 40.0 * 40.0).collect();
        if wiederholen == 0 {
            want.retain(|id| *id != lost);
        }
        want.sort();
        c.check(s.live() == want, || format!("retry {wiederholen}: live {:?}, want {want:?}", s.live()));
    }
    out(&format!("  cells3: a file away for 30 updates: without retry failed for good, with retry every 10 updates live\n"));
}

/// Background with the drop of values on a worker: the focus flies to and fro over the world while files go away and come
/// back; with retry every cell in reach is live at the end, without it the cells that failed are missing
fn retry_threads(c: &mut Ctx) {
    let (pack, files) = world("rt", 32);
    let gone: Vec<CellId> = [(1, 1), (3, 1), (2, 3), (4, 4), (0, 3)].iter().map(|&(x, z)| CellId::new(x, z)).collect();
    for wiederholen in [0u32, 5] {
        for (id, b) in &files {
            plat::write_file(&format!("{DIR}rt/{}", cell_path(*id)), b);
        }
        let mut s = Streamer::new(&pack, &format!("{DIR}rt"), params(), Loading::Background);
        s.set_drop_off_thread(true);
        s.set_retry_failed(wiederholen);
        let mut failed = 0u32;
        let mut shown = 0u32;
        let n = 400;
        let mut at = Vec3::ZERO;
        for k in 0..n {
            // the files of some cells away from update 20 to 120 (and every cell that fails then is a cell of them)
            if k == 20 {
                for id in &gone {
                    plat::delete(&format!("{DIR}rt/{}", cell_path(*id)));
                }
            }
            if k == 120 {
                for (id, b) in files.iter().filter(|f| gone.contains(&f.0)) {
                    plat::write_file(&format!("{DIR}rt/{}", cell_path(*id)), b);
                }
            }
            // to and fro along the diagonal, 1.2 m an update, resting at the middle for the last 80
            let t = if k < n - 80 { (k % 200) as f64 / 200.0 } else { 0.5 };
            let u = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
            at = Vec3::new(10.0 + 140.0 * u, 0.0, 10.0 + 140.0 * u);
            for e in s.update(&[at]) {
                match e {
                    CellEvent::Failed(id, _) => {
                        c.check(gone.contains(&id), || format!("threads: {id:?} failed"));
                        failed += 1;
                    }
                    CellEvent::Show(_) => shown += 1,
                    CellEvent::Hide(_) => {}
                }
            }
            if !s.wait_loaded(10_000_000) {
                c.check(false, || String::from("threads: the cells did not load within 10 s"));
                break;
            }
        }
        // a last few updates for what finished in the last wait
        for _ in 0..20 {
            s.update(&[at]);
            s.wait_loaded(10_000_000);
        }
        let want: Vec<CellId> = pack.cells.iter().map(|p| p.id).filter(|id| s.grid().distance_sq(*id, at) <= 40.0 * 40.0).collect();
        let missing: Vec<CellId> = want.iter().copied().filter(|id| s.state(*id) != Some(CellState::Live)).collect();
        if wiederholen == 0 {
            c.check(failed > 0, || String::from("threads, no retry: no cell failed while its file was away"));
        } else {
            c.check(missing.is_empty(), || format!("threads, retry 5: {} of {} cells in reach not live: {missing:?}", missing.len(), want.len()));
        }
        out(&format!("  cells3: threads, retry {wiederholen}: {shown} shows, {failed} failures, {} of {} cells in reach not live at the end\n", missing.len(), want.len()));
    }
}

/// Streamer::cell_mut and Cell::release_meshes
fn release(c: &mut Ctx) {
    let (pack, _) = world("rl", 33);
    let mut s = Streamer::new(&pack, &format!("{DIR}rl"), params(), Loading::Frames { budget_us: u64::MAX });
    let spot = [Vec3::new(80.0, 0.0, 80.0)];
    for _ in 0..30 {
        s.update(&spot);
    }
    let live = s.live();
    c.check(!live.is_empty(), || String::from("release: nothing live"));
    let (mut freed, mut released) = (0usize, 0usize);
    for id in &live {
        let (before, meshes, insts, bodies) = match s.cell(*id) {
            Some(cell) => (cell.memory_bytes(), cell.data.meshes.len(), cell.data.instances.len(), cell.bodies.len()),
            None => continue,
        };
        let Some(cell) = s.cell_mut(*id) else {
            c.check(false, || format!("release: no cell_mut for {id:?}"));
            continue;
        };
        let n = cell.release_meshes();
        let after = cell.memory_bytes();
        c.check(cell.data.meshes.is_empty() && cell.data.instances.len() == insts && cell.bodies.len() == bodies, || format!("release {id:?}: meshes {}, instances {}, bodies {}", cell.data.meshes.len(), cell.data.instances.len(), cell.bodies.len()));
        c.check(after + n == before || meshes == 0, || format!("release {id:?}: memory {before} -> {after}, {n} freed"));
        c.check(cell.meshes_released() == (insts > 0), || format!("release {id:?}: meshes_released {}", cell.meshes_released()));
        // a second release frees nothing
        c.check(cell.release_meshes() == 0, || format!("release {id:?}: twice"));
        freed += n;
        released += 1;
    }
    // dropped and loaded again: its meshes are there (the file is read anew)
    let away = [Vec3::new(1000.0, 0.0, 1000.0)];
    for _ in 0..3 {
        s.update(&away);
    }
    for _ in 0..30 {
        s.update(&spot);
    }
    let back = s.live().iter().filter(|id| s.cell(**id).is_some_and(|x| !x.meshes_released() && !x.data.meshes.is_empty())).count();
    c.check(back == s.live().len() && back > 0, || format!("release: {back} of {} cells with meshes after loading again", s.live().len()));
    out(&format!("  cells3: release_meshes: {released} cells, {freed} bytes of meshes freed; loaded again with their meshes\n"));
}

/// Streamer::release_meshes with threads, the vectors dropped on a worker and in the call
fn release_threads(c: &mut Ctx) {
    let (pack, _) = world("rlt", 34);
    for off in [true, false] {
        let mut s = Streamer::new(&pack, &format!("{DIR}rlt"), params(), Loading::Background);
        s.set_drop_off_thread(off);
        let spot = [Vec3::new(80.0, 0.0, 80.0)];
        for _ in 0..40 {
            s.update(&spot);
            s.wait_loaded(10_000_000);
        }
        let live = s.live();
        c.check(!live.is_empty(), || format!("release_threads ({off}): nothing live"));
        let (mut freed, mut n_cells) = (0usize, 0usize);
        for id in &live {
            let Some((before, insts, bodies, want)) = s.cell(*id).map(|x| {
                let want = x.data.meshes.iter().map(|m| m.positions.capacity() * 12 + m.normals.capacity() * 12 + m.uvs.capacity() * 8 + m.indices.capacity() * 4).sum::<usize>();
                (x.memory_bytes(), x.data.instances.len(), x.bodies.len(), want)
            }) else {
                continue;
            };
            let n = s.release_meshes(*id);
            let Some(x) = s.cell(*id) else {
                c.check(false, || format!("release_threads ({off}) {id:?}: the cell went"));
                continue;
            };
            c.check(n == want, || format!("release_threads ({off}) {id:?}: {n} bytes freed, the meshes held {want}"));
            c.check(x.data.meshes.is_empty() && x.data.instances.len() == insts && x.bodies.len() == bodies,
                    || format!("release_threads ({off}) {id:?}: meshes {}, instances {}, bodies {}", x.data.meshes.len(), x.data.instances.len(), x.bodies.len()));
            c.check(x.memory_bytes() + n == before, || format!("release_threads ({off}) {id:?}: memory {before} -> {}, {n} freed", x.memory_bytes()));
            c.check(s.release_meshes(*id) == 0, || format!("release_threads ({off}) {id:?}: twice"));
            freed += n;
            n_cells += 1;
        }
        c.check(s.release_meshes(CellId::new(99, 99)) == 0, || format!("release_threads ({off}): a cell not held"));
        // away and back: dropped (on the worker too), loaded again with their meshes
        for _ in 0..3 {
            s.update(&[Vec3::new(1000.0, 0.0, 1000.0)]);
        }
        for _ in 0..40 {
            s.update(&spot);
            s.wait_loaded(10_000_000);
        }
        let back = s.live().iter().filter(|id| s.cell(**id).is_some_and(|x| !x.data.meshes.is_empty())).count();
        c.check(back == s.live().len() && back > 0, || format!("release_threads ({off}): {back} of {} cells with meshes after loading again", s.live().len()));
        out(&format!("  cells3: release_meshes with threads, off the thread {off}: {n_cells} cells, {freed} bytes; loaded again with their meshes\n"));
    }
}

/// an asset to change in place
struct Zahl(u32);

impl Asset for Zahl {
    fn decode(bytes: &[u8], _files: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> core::result::Result<Self, String> {
        Ok(Zahl(bytes.len() as u32))
    }
}

/// Assets::get_mut: a ready value changes in place, get sees it; None before it is ready and for a handle of a gone entry's
/// generation
fn get_mut(c: &mut Ctx) {
    plat::write_file(&format!("{DIR}zahl.bin"), &[1, 2, 3]);
    let mut a: Assets<Zahl> = Assets::new(Loading::Frames { budget_us: u64::MAX });
    let h = a.load(&format!("{DIR}zahl.bin"));
    c.check(a.get_mut(&h).is_none(), || String::from("get_mut before the decode"));
    a.update();
    if let Some(z) = a.get_mut(&h) {
        z.0 += 40;
    }
    c.check(a.get(&h).map(|z| z.0) == Some(43), || format!("get_mut: {:?}", a.get(&h).map(|z| z.0)));
    let id = h.id();
    drop(h);
    a.update();
    let h2 = a.load(&format!("{DIR}zahl.bin"));
    c.check(h2.id() != id || a.get_id(id).is_none(), || String::from("get_mut: an old generation"));
    a.update();
    c.check(a.get_mut(&h2).map(|z| z.0) == Some(3), || String::from("get_mut: the new entry"));
}

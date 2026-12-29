// celllodtest -- (GAME2 wave 4b) the test "celllods": a streamed world's levels of detail and its texture uploads
//
//   levels      CellLods (cells/X_Z.lod) written and read back; every truncation, a wrong magic, too many levels, a size not
//               above 0, sizes that rise, bytes left over: refused.  Two cells of 16 m (a ground plate, a box whose levels
//               are a taller box and none) streamed with CellScene::set_lods: near, at the middle distance and far, the same
//               pixels as the same meshes added to one scene directly with Renderer::set_lods; without set_lods the box stays
//               itself (another picture at the middle distance and far); a .lod naming a mesh the cell lacks leaves that mesh
//               without levels; a world without .lod files shows its cells all the same
//   uploads     a cell of three materials with six textures: CellScene::set_bytes_per_update of one texture puts up one per
//               update (without: four, TEXTURES_PER_UPDATE); reserve_textures makes the arrays' room before (texture_bytes
//               the same before and after the six)

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{CellData, CellInstance, CellMesh, Pack, PackCell, PackMaterial, PackTexture, TexSlot, cell_path, texture_path};
use game::cells::{CellId, StreamParams, Streamer};
use game_render3d::cells::{CellLods, CellScene};
use gpu::*;
use render3d::ktx2::Ktx2;
use render3d::{Camera, Instance, Lod, MaterialDesc, MeshData, Patience, Renderer, Scene, Sun, TexelFormat, TextureData, Transform};

use crate::common::{Off, diff, linear_desc};
use crate::tests::{T, on_levels, shot};

const DIR: &str = "mem://render3dtest/celllods/";
const DIR_BARE: &str = "mem://render3dtest/celllods_bare/";
const DIR_BAD: &str = "mem://render3dtest/celllods_bad/";
const DIR_TEX: &str = "mem://render3dtest/celllods_tex/";
const CELL: f64 = 16.0;

type Box3 = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>);

/// a box with its lower corner at `at` (whole metres: exact in either frame)
fn boxmesh(at: [f64; 3], size: [f64; 3]) -> Box3 {
    let lo = at;
    let hi = [at[0] + size[0], at[1] + size[1], at[2] + size[2]];
    let mut p = Vec::new();
    let mut n = Vec::new();
    let mut uv = Vec::new();
    let mut ix = Vec::new();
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
    (p, n, uv, ix)
}

fn cell_mesh(b: Box3) -> CellMesh {
    CellMesh { positions: b.0, normals: b.1, uvs: b.2, indices: b.3 }
}

/// the levels of the box (mesh 1 of each cell): the taller box (mesh 2) below 0.5, none below 0.08
fn levels() -> CellLods {
    CellLods { meshes: vec![(1, vec![(Some(2), 0.5), (None, 0.08)])] }
}

/// the box's cells: ground (mesh 0, material 0), the box (mesh 1, material 1) and its level (mesh 2) in cells (0, 0) and
/// (1, 0); `lods`: their .lod files (Some(bad): with a level naming mesh 9)
fn write_world(dir: &str, lods: Option<bool>) -> Pack {
    let mut pack = Pack::new(CELL);
    pack.materials.push(PackMaterial::color("boden", [0.4, 0.45, 0.35, 1.0]));
    pack.materials.push(PackMaterial::color("rot", [0.8, 0.2, 0.15, 1.0]));
    for x in 0..2 {
        let id = CellId { x, z: 0 };
        let mut c = CellData::new(id, CELL);
        c.meshes.push(cell_mesh(boxmesh([0.0, -0.5, 0.0], [CELL, 0.5, CELL])));
        c.meshes.push(cell_mesh(boxmesh([6.0, 0.0, 6.0], [2.0, 2.0, 2.0])));
        c.meshes.push(cell_mesh(boxmesh([6.0, 0.0, 6.0], [2.0, 4.0, 2.0])));
        c.instances.push(CellInstance { mesh: 0, material: 0, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
        c.instances.push(CellInstance { mesh: 1, material: 1, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
        let b = c.encode();
        plat::write_file(&format!("{dir}{}", cell_path(id)), &b);
        pack.cells.push(PackCell { id, bytes: b.len() as u64, counts: c.counts(), bounds: c.bounds() });
        if let Some(bad) = lods {
            let mut l = levels();
            if bad && x == 1 {
                l.meshes[0].1[0].0 = Some(9);
            }
            plat::write_file(&format!("{dir}{}", CellLods::path(id)), &l.encode());
        }
    }
    plat::write_file(&format!("{dir}world.pack"), &pack.encode());
    pack
}

/// the same in one scene, the levels set directly
fn direct(t: &mut T, r: &mut Renderer) -> Option<Scene> {
    let mut s = t.res(Scene::new(r), "scene")?;
    let boden = t.res(r.add_material_desc(&MaterialDesc::new(render3d::Material::color(0.4, 0.45, 0.35))), "material")?;
    let rot = t.res(r.add_material_desc(&MaterialDesc::new(render3d::Material::color(0.8, 0.2, 0.15))), "material")?;
    let add = |t: &mut T, r: &mut Renderer, b: Box3| t.res(r.add_mesh(&MeshData { positions: &b.0, normals: &b.1, uvs: &b.2, indices: &b.3 }), "mesh");
    for x in 0..2 {
        let o = x as f64 * CELL;
        let g = add(t, r, boxmesh([o, -0.5, 0.0], [CELL, 0.5, CELL]))?;
        let b = add(t, r, boxmesh([o + 6.0, 0.0, 6.0], [2.0, 2.0, 2.0]))?;
        let tall = add(t, r, boxmesh([o + 6.0, 0.0, 6.0], [2.0, 4.0, 2.0]))?;
        t.res(r.set_lods(b, &[Lod { mesh: Some(tall), below: 0.5 }, Lod { mesh: None, below: 0.08 }]), "set_lods")?;
        t.res(s.add(Instance { mesh: g, material: boden, transform: Transform::at([0.0; 3]) }), "instance")?;
        t.res(s.add(Instance { mesh: b, material: rot, transform: Transform::at([0.0; 3]) }), "instance")?;
    }
    Some(s)
}

fn sun() -> Sun {
    Sun { direction: [0.4, 0.8, 0.45], color: [2.5, 2.4, 2.2], ambient: [0.25, 0.27, 0.3] }
}

/// the test "celllods"
pub fn celllods(t: &mut T) {
    file_format(t);
    let packs = [write_world(DIR, Some(false)), write_world(DIR_BARE, None), write_world(DIR_BAD, Some(true))];
    let tex = write_textured();
    on_levels(t, &mut |t, dev, level| {
        let _ = streamed(t, dev, level, &packs);
        let _ = uploads(t, dev, level, &tex);
    });
}

fn file_format(t: &mut T) {
    let l = CellLods { meshes: vec![(1, vec![(Some(2), 0.5), (None, 0.08)]), (4, vec![(Some(7), 0.3)])] };
    let b = l.encode();
    t.ok(CellLods::decode(&b).as_ref() == Ok(&l), &format!("CellLods: written and read back ({} bytes)", b.len()));
    let cut = (0..b.len()).filter(|&n| CellLods::decode(&b[..n]).is_ok()).count();
    t.ok(cut == 0, &format!("CellLods: {cut} truncations read"));
    let mut bad: Vec<(&str, Vec<u8>)> = Vec::new();
    let mut m = b.clone();
    m[0] = b'X';
    bad.push(("a wrong magic", m));
    let mut more = b.clone();
    more.push(0);
    bad.push(("a byte left over", more));
    let many = CellLods { meshes: vec![(0, (0..render3d::LODS_MAX + 1).map(|k| (None, 1.0 / (k + 1) as f32)).collect())] };
    bad.push(("more than LODS_MAX levels", many.encode()));
    bad.push(("a size of 0", CellLods { meshes: vec![(0, vec![(None, 0.0)])] }.encode()));
    bad.push(("a size not finite", CellLods { meshes: vec![(0, vec![(None, f32::NAN)])] }.encode()));
    bad.push(("rising sizes", CellLods { meshes: vec![(0, vec![(Some(1), 0.2), (None, 0.4)])] }.encode()));
    let mut big = b.clone();
    big[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    bad.push(("a forged count", big));
    for (what, bytes) in &bad {
        t.ok(CellLods::decode(bytes).is_err(), &format!("CellLods: refuses {what}"));
    }
    t.ok(CellLods::path(CellId { x: -3, z: 7 }) == "cells/-3_7.lod", "CellLods: the file beside the cell's");
}

/// a world streamed into a scene until every cell is shown
fn stream_in(t: &mut T, pack: &Pack, dir: &str, lods: bool, rs: &mut Renderer, s: &mut Scene) -> Option<(Streamer, CellScene)> {
    let p = StreamParams { load_radius: 200.0, unload_radius: 300.0, requests_per_update: 8, shows_per_update: 8, show_triangles: u64::MAX };
    let mut st = Streamer::new(pack, dir, p, Loading::Frames { budget_us: u64::MAX });
    let mut cs = CellScene::new(pack, dir, Loading::Frames { budget_us: u64::MAX }, rs);
    cs.set_lods(lods);
    for _ in 0..6 {
        for e in st.update(&[game::Vec3::new(16.0, 0.0, 8.0)]) {
            t.res(cs.apply(&e, &st, rs, s), "CellScene::apply")?;
        }
        t.res(cs.update(&st, rs, s), "CellScene::update")?;
    }
    Some((st, cs))
}

fn streamed(t: &mut T, dev: &Device, level: &str, packs: &[Pack; 3]) -> Option<()> {
    let (w, h) = (320u32, 180u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let mut rd = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
    let mut sd = direct(t, &mut rd)?;
    // the world with levels, without .lod files, with a bad one in cell (1, 0); and with levels not read
    let mut worlds = Vec::new();
    for (k, (dir, lods)) in [(DIR, true), (DIR_BARE, true), (DIR_BAD, true), (DIR, false)].into_iter().enumerate() {
        let pack = &packs[[0, 1, 2, 0][k]];
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
        let mut s = t.res(Scene::new(&r), "scene")?;
        let (st, cs) = stream_in(t, pack, dir, lods, &mut r, &mut s)?;
        let shown = st.live().iter().filter(|id| cs.is_shown(**id)).count();
        t.ok(shown == 2 && s.len() == 4, &format!("{level}: world {k}: {shown} of 2 cells shown, {} instances", s.len()));
        worlds.push((r, s, st, cs));
    }
    // the levels on the renderer: the cells' meshes that have them
    let counts: Vec<usize> = worlds
        .iter()
        .map(|(r, _, st, cs)| st.live().iter().flat_map(|id| cs.cell_meshes(*id).iter()).filter(|m| !r.lods(**m).is_empty()).count())
        .collect();
    t.ok(counts == [2, 0, 1, 0], &format!("{level}: meshes with levels: {counts:?} (with .lod 2, without 0, a bad one 1, not read 0)"));
    let aspect = w as f64 / h as f64;
    // the projected size of the box (its sphere: the taller box's included, radius 3.45): near 1.2 (the box), middle 0.36 (the
    // taller box), far 0.064 (none); the second cell's box out of the near view
    let views = [("near", [7.0, 2.0, 2.0], [7.0, 1.0, 7.0]), ("middle", [16.0, 3.0, -8.0], [16.0, 0.0, 7.0]), ("far", [16.0, 10.0, -90.0], [16.0, 0.0, 7.0])];
    for (name, eye, at) in views {
        let cam = Camera::look_at(eye, at, [0.0, 1.0, 0.0], 1.0, aspect, 0.1, 200.0);
        sd.set_sun(&sun());
        sd.set_camera(&cam);
        let want = shot(t, dev, &mut off, &mut rd, &mut sd, "direct")?;
        let mut d = Vec::new();
        for (r, s, _, _) in worlds.iter_mut() {
            s.set_sun(&sun());
            s.set_camera(&cam);
            let got = shot(t, dev, &mut off, r, s, "streamed")?;
            d.push(diff(&want, &got).0);
        }
        // with levels: the direct picture; without .lod files and not read: the box itself (the direct picture near only)
        let same_far = name == "near";
        t.ok(d[0] == 0, &format!("{level}: {name}: the streamed levels against set_lods directly: {} pixels differ", d[0]));
        t.ok((d[1] == 0) == same_far && (d[3] == 0) == same_far && d[1] == d[3],
             &format!("{level}: {name}: without levels {} and {} pixels differ from them ({})", d[1], d[3], if same_far { "none near" } else { "the box stays" }));
        t.ok(d[2] > 0 || same_far, &format!("{level}: {name}: a bad .lod in one cell: {} pixels differ (its box without levels)", d[2]));
    }
    // hidden: the level meshes go with their cells
    for (r, s, st, cs) in worlds.iter_mut() {
        for id in st.live() {
            t.res(cs.hide(id, r, s), "hide")?;
        }
        t.res(cs.update(st, r, s), "update")?;
    }
    let left: Vec<u32> = worlds.iter().map(|w| w.0.mesh_count()).collect();
    t.ok(left.iter().all(|&n| n == 0), &format!("{level}: after hiding every cell meshes left {left:?}"));
    Some(())
}

/// a cell of three materials, each with a colour and a normal texture of 128 texels (six textures, RGBA8 in KTX2)
fn write_textured() -> Pack {
    let mut pack = Pack::new(CELL);
    for k in 0..6usize {
        let srgb = k % 2 == 0;
        pack.textures.push(PackTexture { name: format!("t{k}"), srgb });
        let rgba: Vec<u8> = (0..128 * 128).flat_map(|i| [(i * 7 + k * 40) as u8, (i / 128 * 3) as u8, (k * 50) as u8, 255]).collect();
        let levels = render3d::mip_chain(&TextureData { width: 128, height: 128, rgba: &rgba, srgb, nearest: false });
        let b = Ktx2 { format: TexelFormat::Rgba8, srgb, size: 128, levels }.write().unwrap_or_default();
        plat::write_file(&format!("{DIR_TEX}{}", texture_path(&pack.textures[k].name)), &b);
    }
    let id = CellId { x: 0, z: 0 };
    let mut c = CellData::new(id, CELL);
    for m in 0..3u32 {
        let mut pm = PackMaterial::color(&format!("m{m}"), [1.0; 4]);
        pm.base_color_texture = TexSlot::linear(2 * m);
        pm.normal_texture = TexSlot::linear(2 * m + 1);
        pack.materials.push(pm);
        c.meshes.push(cell_mesh(boxmesh([2.0 + 4.0 * m as f64, 0.0, 6.0], [2.0, 2.0, 2.0])));
        c.instances.push(CellInstance { mesh: m, material: m, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
    }
    let b = c.encode();
    plat::write_file(&format!("{DIR_TEX}{}", cell_path(id)), &b);
    pack.cells.push(PackCell { id, bytes: b.len() as u64, counts: c.counts(), bounds: c.bounds() });
    plat::write_file(&format!("{DIR_TEX}world.pack"), &pack.encode());
    pack
}

fn uploads(t: &mut T, dev: &Device, level: &str, pack: &Pack) -> Option<()> {
    // one texture's levels: 128 x 128 x 4 and its mips
    let one: u64 = (0..8u32).map(|l| ((128u64 >> l).max(1)).pow(2) * 4).sum();
    let mut runs: Vec<(Vec<u32>, u64, u64)> = Vec::new();
    for budget in [0u64, one] {
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
        let mut s = t.res(Scene::new(&r), "scene")?;
        let p = StreamParams { load_radius: 200.0, unload_radius: 300.0, requests_per_update: 8, shows_per_update: 8, show_triangles: u64::MAX };
        let mut st = Streamer::new(pack, DIR_TEX, p, Loading::Frames { budget_us: u64::MAX });
        let mut cs = CellScene::new(pack, DIR_TEX, Loading::Frames { budget_us: u64::MAX }, &r);
        cs.set_bytes_per_update(budget);
        if budget > 0 {
            t.res(cs.reserve_textures(&mut r, 128), "reserve_textures")?;
        }
        let reserved = r.texture_bytes();
        // per update: the textures put up; the update the cell was shown in
        let mut ups = Vec::new();
        for _ in 0..12 {
            for e in st.update(&[game::Vec3::new(8.0, 0.0, 8.0)]) {
                t.res(cs.apply(&e, &st, &mut r, &mut s), "CellScene::apply")?;
            }
            t.res(cs.update(&st, &mut r, &mut s), "CellScene::update")?;
            let x = cs.stats();
            if x.textures_up > 0 {
                ups.push(x.textures_up);
            }
        }
        t.ok(r.texture_count() == 6 && s.len() == 3, &format!("{level}: budget {budget}: {} textures up, {} instances", r.texture_count(), s.len()));
        runs.push((ups, reserved, r.texture_bytes()));
    }
    let (free, spread) = (&runs[0], &runs[1]);
    t.ok(free.0.iter().sum::<u32>() == 6 && free.0.len() < 6, &format!("{level}: without a byte budget the textures went up as {:?}", free.0));
    t.ok(spread.0 == [1, 1, 1, 1, 1, 1], &format!("{level}: with a budget of one texture ({one} bytes): {:?} per update", spread.0));
    t.ok(free.1 == 0 && spread.1 > 0 && spread.1 == spread.2,
         &format!("{level}: reserve_textures: {} bytes of arrays before the textures, {} after (without: {} before)", spread.1, spread.2, free.1));
    // the refusal of a size that is no class
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
    t.ok(matches!(r.reserve_textures(100, true, 4), Err(GpuError::Invalid(_))), &format!("{level}: reserve_textures refuses 100 texels"));
    // (the terrain wave) exactly the room that was asked for, also where there is an array already
    let platz = |r: &Renderer| r.texture_classes().iter().find(|c| (c.0, c.1) == (256, true)).map_or(0, |c| c.3);
    let mut da = Vec::new();
    for n in [10, 13, 5] {
        t.res(r.reserve_textures(256, true, n), "reserve_textures")?;
        da.push(platz(&r));
    }
    t.ok(da == [10, 13, 13], &format!("{level}: room for 10, 13 and 5 textures asked for: {da:?} layers"));
    // Renderer::trim: the room is gone from the device when it returns, not some frames later (the browser cannot wait)
    if !cfg!(target_arch = "wasm32") {
        for size in [256, 512] {
            t.res(r.reserve_textures(size, true, 64), "reserve_textures")?;
        }
        let (room, held) = (r.texture_bytes(), dev.memory_reserved());
        let freed = t.res(r.trim(), "trim")?;
        let gone = held.saturating_sub(dev.memory_reserved());
        t.ok(freed > room / 2 && gone > freed / 2, &format!("{level}: trim: {freed} of {room} bytes of arrays freed, the device holds {gone} bytes less at once"));
        // (the graphics card busy with something else for longer than a turn of its patience: one turn is too short and an error, many wait until it is done)
        let viel = |t: &mut T| -> Option<SubmitId> {
            let d = BufferDesc { size: 64 << 20, usage: BufferUsage::NONE, memory: MemoryKind::Device };
            let (a, b) = (t.res(dev.create_buffer(&d), "a buffer")?, t.res(dev.create_buffer(&d), "a buffer")?);
            let mut e = t.res(dev.encoder(), "encoder")?;
            for _ in 0..300 {
                e.copy_buffer(&a, 0, &b, 0, 64 << 20);
                e.barrier(Access::COPY_WRITE, Access::COPY_WRITE);
            }
            let c = t.res(e.finish(), "finish")?;
            t.res(dev.queue().submit([c]), "submit")
        };
        t.ok(Patience::default().turns as u64 * Patience::default().turn_ns >= 120_000_000_000, &format!("{level}: a renderer waits two minutes and more for a busy graphics card"));
        for (turns, geht) in [(1, false), (100_000, true)] {
            // (one turn is only too short while the copies are under way.  A card in software destroys an image view under the lock its queue holds
            // while it copies: a submission that got rid of the array before came back only as the copies ended, 18 s were seen, at times just before
            // they counted as done, and trim found nothing to wait for.  So what was let go of goes first.  A machine full of other work may still
            // hold this thread for that long: when the copies were done before trim began or by the time it was through, it tries again.  On the last
            // try an Ok counts only if they were done before it began: a trim that waits longer than its patience has them done every time)
            for versuch in 1..=3 {
                t.res(r.reserve_textures(512, true, 64), "reserve_textures")?;
                t.res(dev.queue().flush(), "flush")?;
                t.res(dev.wait_idle(), "wait_idle")?;
                r.set_patience(Patience { turn_ns: 100_000, turns });
                let arbeit = viel(t)?;
                let vorbei = dev.is_done(arbeit);
                let aus = r.trim();
                let dabei = !vorbei && aus.is_ok() && dev.is_done(arbeit);
                t.res(dev.wait(arbeit, 60_000_000_000), "wait")?;
                t.res(dev.wait_idle(), "wait_idle")?;
                if !geht && (vorbei || dabei) && versuch < 3 {
                    continue;
                }
                // (with nothing to wait for one turn may still be too short for what trim itself submits)
                let gut = if geht { aus.is_ok() } else { matches!(aus, Err(GpuError::Timeout)) || vorbei && aus.is_ok() };
                let war = if vorbei { " (done before it began)" } else if dabei && !geht { " (done by the time it was through)" } else { "" };
                t.ok(gut, &format!("{level}: trim beside other work{war}, {turns} turns of a tenth of a millisecond: {aus:?}"));
                break;
            }
        }
    }
    Some(())
}

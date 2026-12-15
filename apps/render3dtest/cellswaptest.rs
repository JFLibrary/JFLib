// cellswaptest -- (GAME2 before wave 5, S33) the test "cellswap": a streamed world baked anew while it is drawn (lib/game's
// worldstate.rs and Streamer::replace_world, game_render3d's CellScene::set_state, replace_world and swap)
//
//   3 x 3 cells of 16 m, each a ground plate and boxes; five materials, each with a texture of its own (RGBA8, 32 texels, stripes),
//   levels of detail for the boxes (a world with .lod files), streamed with Loading::Frames, a mesh budget and the CPU's copies
//   freed as game 2 draws its town:
//   - a new bake that numbers its materials and textures differently and renames the textures, the cells otherwise the same:
//     every frame is the picture from before, pixel for pixel, nothing goes up or down, the pack's numbers lead to the same
//     materials;
//   - one cell baked differently (a box more, another material and a texture no cell had before): every frame while it comes is the
//     old picture whole or the new one whole, never one without the cell; the new one is the picture of a scene that loads the new
//     world from nothing;
//   - the same with the new bake's texture file or levels not there yet: the old cell stays as long;
//   - a texture whose file changed under its old name: the cells that show it swap, the others keep theirs;
//   - a cell that waited for its textures when the new bake came goes in with the new one's;
//   - ten swaps with the numbers turned each time, two of them begun while the one before is going up: meshes, materials, textures
//     and instances on the renderer as before the first; the cell hidden in the middle of a swap leaves nothing; cleared, the
//     renderer has nothing left.
//   Voll and Basis

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{CellData, CellHeader, CellInstance, Pack, PackCell, PackMaterial, PackTexture, TexSlot, cell_path, texture_path};
use game::cells::{CellId, StreamParams, Streamer};
use game::worldstate::{CellStamp, WorldChange, WorldState, stamp};
use game_render3d::cells::{CellLods, CellScene};
use gpu::*;
use render3d::ktx2::Ktx2;
use render3d::{Camera, Renderer, Scene, Sun, TexelFormat, TextureData};

use crate::cellmeshtest::boxmesh;
use crate::common::{Off, diff, linear_desc};
use crate::tests::{T, on_levels, shot};

const DIR: &str = "mem://render3dtest/cellswap/";
const CELL: f64 = 16.0;
const AT: game::Vec3 = game::Vec3::new(8.0, 0.0, 8.0);

/// a world before it is numbered: per cell its boxes' materials; the materials it has; the place of material 0 in the pack; the
/// shade of a material's texture (another: its file changes); how much lower the boxes' levels are (metres)
#[derive(Clone)]
struct Plan {
    cells: BTreeMap<CellId, Vec<u32>>,
    materials: u32,
    turn: u32,
    shade: BTreeMap<u32, u8>,
    lower: f64,
}

impl Plan {
    fn new() -> Plan {
        let mut cells = BTreeMap::new();
        for x in -1..=1 {
            for z in -1..=1 {
                cells.insert(CellId::new(x, z), vec![(x + 1) as u32, ((z + 1) as u32 + 1) % 4, 3]);
            }
        }
        Plan { cells, materials: 4, turn: 0, shade: BTreeMap::new(), lower: 0.1 }
    }

    fn number(&self, m: u32) -> u32 {
        (m + self.turn) % self.materials
    }

    /// the texture of a material: stripes in its colour
    fn texture(&self, m: u32) -> Vec<u8> {
        let shade = self.shade.get(&m).copied().unwrap_or(0);
        let mut px = Vec::new();
        for y in 0..32u32 {
            for x in 0..32u32 {
                let on = (x / (2 + m) + y / 8) % 2 == 0;
                let c = [(60 + 45 * m) as u8, 200u8.wrapping_sub((40 * m) as u8), 90 + shade];
                px.extend_from_slice(&if on { [c[0], c[1], c[2], 255] } else { [c[2], c[0], c[1], 255] });
            }
        }
        let levels = render3d::mip_chain(&TextureData { width: 32, height: 32, rgba: &px, srgb: true, nearest: false });
        // (resampled to 128, the smallest a renderer takes)
        Ktx2 { format: TexelFormat::Rgba8, srgb: true, size: 128, levels }.write().expect("a KTX2 of 128 texels")
    }

    /// the world's files -> its pack and state.  `later`: files left out (written by the caller)
    fn write(&self, later: &[String]) -> (Pack, WorldState) {
        let put = |p: &str, b: &[u8]| {
            if !later.iter().any(|l| l == p) {
                plat::write_file(&format!("{DIR}{p}"), b);
            }
        };
        let mut pack = Pack::new(CELL);
        let mut st = WorldState::default();
        for k in 0..self.materials {
            let m = (k + self.materials - self.turn % self.materials) % self.materials;
            let mut pm = PackMaterial::color(&format!("m{m}"), [1.0; 4]);
            pm.base_color_texture = TexSlot { texture: k, sampling: 0x80 };
            pack.materials.push(pm);
            let b = self.texture(m);
            pack.textures.push(PackTexture { name: format!("t{k}"), srgb: true });
            put(&texture_path(&format!("t{k}")), &b);
            st.textures.insert(format!("t{k}"), stamp(&b));
        }
        for (id, boxes) in &self.cells {
            let mut c = CellData::new(*id, CELL);
            let one = |material: u32, mesh: u32| CellInstance { mesh, material, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };
            c.meshes.push(boxmesh([0.0, -0.5, 0.0], [CELL, 0.5, CELL]));
            c.instances.push(one(self.number(3), 0));
            let mut lods = CellLods::default();
            for (b, m) in boxes.iter().enumerate() {
                let k = c.meshes.len() as u32;
                let at = [1.5 + 3.5 * b as f64, 0.0, 4.0 + (b % 2) as f64 * 4.0];
                c.meshes.push(boxmesh(at, [2.0, 1.5 + b as f64, 2.0]));
                c.instances.push(one(self.number(*m), k));
                // (a level a little lower, shown at every distance: below ten times the picture's height)
                c.meshes.push(boxmesh(at, [2.0, 1.5 + b as f64 - self.lower, 2.0]));
                lods.meshes.push((k, vec![(Some(k + 1), 10.0)]));
            }
            let b = c.encode();
            put(&cell_path(*id), &b);
            let l = lods.encode();
            put(&CellLods::path(*id), &l);
            pack.cells.push(PackCell { id: *id, bytes: b.len() as u64, counts: c.counts(), bounds: c.bounds() });
            let mut content = format!("{boxes:?}").into_bytes();
            for m in boxes.iter().chain(&[3]) {
                content.push(self.shade.get(m).copied().unwrap_or(0));
            }
            st.cells.insert(*id, CellStamp { content: stamp(&content), file: CellHeader::read(&b).map_or(0, |h| h.hash), levels: stamp(&l) });
        }
        pack.cells.sort_by_key(|c| c.id);
        st.pack = stamp(&pack.encode());
        (pack, st)
    }
}

/// the test "cellswap"
pub fn cellswap(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        let _ = swaps(t, dev, level);
    });
}

/// a game's side: the streamer, the cells in the scene, the pack and state it plays with
struct Play {
    r: Renderer,
    s: Scene,
    st: Streamer,
    cs: CellScene,
    pack: Pack,
    state: WorldState,
}

impl Play {
    fn new(t: &mut T, dev: &Device, (pack, state): (Pack, WorldState), cam: &Camera, textures_per_update: u32) -> Option<Play> {
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "renderer")?;
        let mut s = t.res(Scene::new(&r), "scene")?;
        s.set_sun(&Sun { direction: [0.4, 0.8, 0.45], color: [2.5, 2.4, 2.2], ambient: [0.25, 0.27, 0.3] });
        s.set_camera(cam);
        let p = StreamParams { load_radius: 100.0, unload_radius: 150.0, requests_per_update: 9, shows_per_update: 9, show_triangles: u64::MAX };
        let mode = Loading::Frames { budget_us: u64::MAX };
        let mut st = Streamer::new(&pack, DIR, p, mode);
        st.set_state(&state);
        st.set_retry_failed(2);
        let mut cs = CellScene::new(&pack, DIR, mode, &r);
        cs.set_state(&state);
        cs.set_lods(true);
        cs.set_free_uploaded(true);
        cs.set_textures_per_update(textures_per_update);
        // (a few boxes an update: a swap takes several)
        cs.set_mesh_bytes_per_update(3 * 840);
        let _ = &mut r;
        Some(Play { r, s, st, cs, pack, state })
    }

    /// a frame's update: the streamer's events and swaps into the scene -> cells waiting
    fn frame(&mut self, t: &mut T) -> Option<u32> {
        for e in self.st.update(&[AT]) {
            t.res(self.cs.apply(&e, &self.st, &mut self.r, &mut self.s), "apply")?;
        }
        for id in self.st.take_swapped() {
            if let Some(c) = self.st.cell(id) {
                t.res(self.cs.swap(id, c, &mut self.r, &mut self.s), "swap")?;
            }
        }
        let x = t.res(self.cs.update(&self.st, &mut self.r, &mut self.s), "update")?;
        self.cs.release_meshes(&mut self.st);
        Some(x.waiting)
    }

    /// frames until nothing waits (at most n) -> how many
    fn settle(&mut self, t: &mut T, n: usize) -> Option<usize> {
        for k in 0..n {
            if self.frame(t)? == 0 && self.st.stats().live == self.pack.cells.len() as u32 && !self.pack.cells.iter().any(|c| self.st.is_swapping(c.id)) {
                return Some(k + 1);
            }
        }
        Some(n)
    }

    /// a new bake taken over
    fn take(&mut self, t: &mut T, (pack, state): (Pack, WorldState)) -> Option<WorldChange> {
        let c = match WorldChange::between(&self.pack, &self.state, &pack, &state) {
            Ok(c) => c,
            Err(e) => {
                t.ok(false, &e);
                return None;
            }
        };
        self.st.replace_world(&c);
        t.res(self.cs.replace_world(&c, &mut self.r, &mut self.s), "replace_world")?;
        (self.pack, self.state) = (pack, state);
        Some(c)
    }

    /// textures, materials, meshes of the cells; meshes and materials of the renderer; instances of the scene
    fn held(&self) -> [usize; 6] {
        let (a, b, c) = self.cs.held();
        [a, b, c, self.r.mesh_count() as usize, self.r.material_count() as usize, self.s.len() as usize]
    }
}

fn swaps(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let (w, h) = (320u32, 180u32);
    let mut off = t.res(Off::new(dev, w, h, Format::Rgba8Unorm), "target")?;
    let cam = Camera::look_at([-22.0, 20.0, -22.0], [6.0, 0.0, 6.0], [0.0, 1.0, 0.0], 0.9, w as f64 / h as f64, 0.1, 200.0);
    let mut plan = Plan::new();
    let mut p = Play::new(t, dev, plan.write(&[]), &cam, 1)?;
    let n = p.settle(t, 300)?;
    let before = p.held();
    t.ok(n < 300 && before[0] == 4 && before[1] == 4 && before[5] == 9 * 4, &format!("{level}: the world in after {n} frames, {before:?}"));
    let first = shot(t, dev, &mut off, &mut p.r, &mut p.s, "before")?;
    // ---- only other numbers: nothing to see, nothing to load
    plan.turn = 3;
    let c = {
        let w = plan.write(&[]);
        p.take(t, w)?
    };
    t.ok(c.changed.is_empty() && c.materials == [Some(3), Some(0), Some(1), Some(2)], &format!("{level}: numbered anew: {:?} {:?}", c.changed, c.materials));
    let mut off_by = 0;
    for _ in 0..4 {
        p.frame(t)?;
        let now = shot(t, dev, &mut off, &mut p.r, &mut p.s, "numbers")?;
        off_by = off_by.max(diff(&first, &now).0);
    }
    t.ok(off_by == 0 && p.held() == before, &format!("{level}: numbered anew: {off_by} pixels differ, {:?}", p.held()));
    let same = (0..4u32).all(|k| p.cs.material(k).is_some() && p.cs.texture(k).is_some());
    t.ok(same, &format!("{level}: the pack's new numbers lead to what is up"));
    // ---- one cell baked differently, with a material and a texture that are new; its texture comes late
    plan.cells.insert(CellId::new(0, 0), vec![2, 4, 1, 4]);
    plan.materials = 5;
    plan.turn = 2;
    let late = texture_path(&format!("t{}", plan.number(4)));
    plat::delete(&format!("{DIR}{late}"));
    let c = {
        let w = plan.write(&[late.clone()]);
        p.take(t, w)?
    };
    t.ok(c.changed == [CellId::new(0, 0)], &format!("{level}: changed {:?}", c.changed));
    let mut held_old = true;
    for _ in 0..6 {
        p.frame(t)?;
        let now = shot(t, dev, &mut off, &mut p.r, &mut p.s, "late")?;
        held_old &= diff(&first, &now).0 == 0 && p.cs.is_shown(CellId::new(0, 0));
    }
    t.ok(held_old && p.cs.swapping() == 1, &format!("{level}: the old cell stays while the new one's texture is not there ({} swaps wait)", p.cs.swapping()));
    // (the file comes with a bake that is whole; the same state once more, as the next look of the game finds it)
    let world = plan.write(&[]);
    let c = p.take(t, world.clone())?;
    t.ok(c.is_empty(), &format!("{level}: the same bake again changes nothing"));
    let fresh = {
        let mut q = Play::new(t, dev, world, &cam, 0)?;
        let n = q.settle(t, 300)?;
        t.ok(n < 300, &format!("{level}: the new world from nothing: {n} frames"));
        shot(t, dev, &mut off, &mut q.r, &mut q.s, "fresh")?
    };
    let seen = diff(&first, &fresh).0;
    t.ok(seen > 200, &format!("{level}: the new cell shows ({seen} pixels)"));
    let (mut old, mut new, mut other) = (0, 0, 0);
    for _ in 0..40 {
        p.frame(t)?;
        let now = shot(t, dev, &mut off, &mut p.r, &mut p.s, "swap")?;
        if diff(&fresh, &now).0 == 0 {
            new += 1;
        } else if diff(&first, &now).0 == 0 && new == 0 {
            old += 1;
        } else {
            other += 1;
        }
    }
    t.ok(other == 0 && old > 0 && new > 0, &format!("{level}: while the cell is swapped: {old} frames of the old picture, {new} of the new, {other} of neither"));
    t.ok(p.held()[..2] == [5, 5] && p.held()[5] == 9 * 4 + 1, &format!("{level}: after the swap {:?}", p.held()));
    // ---- the file of one texture changed under its name: the cells that show material 0 swap
    plan.shade.insert(0, 120);
    let c = {
        let w = plan.write(&[]);
        p.take(t, w.clone())?
    };
    let with: Vec<CellId> = plan.cells.iter().filter(|(_, b)| b.contains(&0)).map(|(id, _)| *id).collect();
    t.ok(c.changed == with && with.len() >= 3, &format!("{level}: another texture: changed {:?}, the cells that show it {with:?}", c.changed));
    let n = p.settle(t, 300)?;
    let now = shot(t, dev, &mut off, &mut p.r, &mut p.s, "texture")?;
    let fresh = {
        let w = plan.write(&[]);
        let mut q = Play::new(t, dev, w, &cam, 0)?;
        q.settle(t, 300)?;
        shot(t, dev, &mut off, &mut q.r, &mut q.s, "fresh texture")?
    };
    let d = diff(&fresh, &now).0;
    t.ok(n < 300 && d == 0 && p.held()[..2] == [5, 5], &format!("{level}: after another texture {d} pixels differ from a fresh scene, {:?}", p.held()));
    // ---- ten swaps, the numbers turned each time; an odd one begins while the one before is going up
    let held = p.held();
    let id = CellId::new(1, 0);
    for k in 1..=10u32 {
        plan.turn = k * 2;
        plan.cells.insert(id, vec![k % 5, (k + 1) % 4, 3]);
        let w = plan.write(&[]);
        p.take(t, w)?;
        for _ in 0..2 {
            p.frame(t)?;
        }
        if k % 4 != 1 {
            let n = p.settle(t, 300)?;
            t.ok(n < 300, &format!("{level}: swap {k}: {n} frames"));
        }
    }
    t.ok(p.held() == held, &format!("{level}: ten swaps: {held:?} (textures, materials, meshes, the renderer's meshes and materials, instances) became {:?}", p.held()));
    // ---- gone in the middle of a swap; then everything gone
    plan.cells.insert(id, vec![0, 0, 0]);
    let w = plan.write(&[]);
    p.take(t, w)?;
    p.frame(t)?;
    p.frame(t)?;
    let waiting = p.cs.swapping();
    t.res(p.cs.hide(id, &mut p.r, &mut p.s), "hide")?;
    t.ok(waiting == 1 && p.cs.swapping() == 0 && p.cs.instances(id).is_empty() && p.s.len() as usize == held[5] - 4, &format!("{level}: hidden while swapped ({waiting} waited): {} instances, {} before", p.s.len(), held[5]));
    t.res(p.cs.clear(&mut p.r, &mut p.s), "clear")?;
    t.ok(p.held() == [0; 6], &format!("{level}: cleared: {:?}", p.held()));
    // ---- cells that wait for their textures when the new bake comes
    let mut plan = Plan::new();
    // (a level can be seen)
    plan.lower = 1.0;
    let mut q = Play::new(t, dev, plan.write(&[]), &cam, 1)?;
    q.frame(t)?;
    let waiting = q.cs.stats().waiting;
    plan.turn = 1;
    // (a box more: the levels' file it waited with is not the new one's)
    plan.cells.insert(CellId::new(0, 0), vec![0, 1, 2, 1]);
    let w = plan.write(&[]);
    q.take(t, w)?;
    let n = q.settle(t, 300)?;
    let now = shot(t, dev, &mut off, &mut q.r, &mut q.s, "waited")?;
    let w = plan.write(&[]);
    let mut f = Play::new(t, dev, w, &cam, 0)?;
    f.settle(t, 300)?;
    let fresh = shot(t, dev, &mut off, &mut f.r, &mut f.s, "fresh waited")?;
    // (that a level of the new cell's that does not come would be seen)
    let w = plan.write(&[]);
    let mut g = Play::new(t, dev, w, &cam, 0)?;
    g.cs.set_lods(false);
    g.settle(t, 300)?;
    let without = shot(t, dev, &mut off, &mut g.r, &mut g.s, "waited, no levels")?;
    let d = diff(&fresh, &without).0;
    t.ok(d > 200, &format!("{level}: the boxes' levels show ({d} pixels)"));
    let d = diff(&fresh, &now).0;
    t.ok(waiting > 0 && n < 300 && d == 0 && q.held() == f.held(), &format!("{level}: {waiting} cells waited when the new bake came: {d} pixels differ from a fresh scene, {:?} and {:?}", q.held(), f.held()));
    Some(())
}

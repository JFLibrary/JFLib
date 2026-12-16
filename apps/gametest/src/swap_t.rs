// swap_t -- (GAME2 before wave 5, S33) the group "swap": a streamed world baked anew while a game plays in it (lib/game's
// worldstate.rs, Streamer::replace_world, CellColliders::swap, cellfile::renumber_materials)
//
//   numbers    renumber_materials gives the file encode / encode_compact writes for the cell with those materials, in both
//              versions and codecs; a material beyond the map, a flipped byte, a missing codec: refused
//   state      WorldState written and read; what is cut short or forged refused, never a panic
//   change     WorldChange::between: a pack that only numbers differently changes no cell and maps every material and texture
//              (a texture renamed too); a cell whose content changed, one more, one less
//   live       cells in the world when the new bake comes: the old data stays until the new has come, one swap per changed cell,
//              none for the others, whose instances name the same materials by the new numbers; a figure walking over the swapped
//              cell's ground (unchanged) steps the same bits as in a world that never swapped
//   loading    the new bake comes while cells are read, decoded or waiting to be handed over: they come in with the new data
//   outside    a cell out of reach when its file changed: the new data when it comes into reach
//   listed     cells the new pack has no more are hidden, new ones in reach come
//   broken     a file that is not the one the state names, or not readable: the old cell stays, one line why; with
//              set_retry_failed it is taken once it is right.  Files of a new bake under an old pack are not taken
//   waiting    a cell that is read but not handed over yet when the new bake comes, its new file broken: it fails as one read for
//              the first time, is tried again, and the old data never comes in
//   often      ten bakes with the numbers turned each time, a second one while the first is being read: what the streamer and the
//              world hold is the same before and after
//
// The files lie in mem:// (plat's VFS); loading in frames and, for live and loading, on threads.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{CellCodec, CellCollider, CellData, CellHeader, CellInstance, CellMesh, ColliderShape, CompactOptions, Pack, PackCell, PackMaterial, PackTexture, TexSlot, cell_path, renumber_materials};
use game::cells::{CellColliders, CellEvent, CellId, CellState, StreamParams, Streamer};
use game::worldstate::{CellStamp, WorldChange, WorldState, stamp};
use physics::{CharacterController, CharacterParams, CharacterState, Filter, Vec3, World};

use crate::cells_t::{random_cell, walk_input};
use crate::{Ctx, Rng};

const DIR: &str = "mem://gametest/swap/";
const SIZE: f64 = 32.0;
const MATERIALS: usize = 7;

pub fn run(c: &mut Ctx) {
    numbers(c);
    state(c);
    change(c);
    live(c);
    loading(c);
    outside(c);
    listed(c);
    broken(c);
    waiting(c);
    often(c);
}

/// a world before it is numbered: per cell the materials of its instances (by their names' numbers) and how high its block is
#[derive(Clone)]
struct Plan {
    cells: BTreeMap<CellId, (Vec<u32>, f64)>,
    /// the place of material 0 in the pack (the others follow, around the end)
    turn: usize,
}

impl Plan {
    /// n x n cells around the origin, each with three of the seven materials
    fn new(n: i32) -> Plan {
        let mut cells = BTreeMap::new();
        for x in -n..n {
            for z in -n..n {
                let k = (x * 5 + z * 3).rem_euclid(MATERIALS as i32) as u32;
                cells.insert(CellId::new(x, z), (alloc::vec![k, (k + 2) % MATERIALS as u32, (k + 5) % MATERIALS as u32], 1.0));
            }
        }
        Plan { cells, turn: 0 }
    }

    fn number(&self, m: u32) -> u32 {
        (m as usize + self.turn).rem_euclid(MATERIALS) as u32
    }

    fn cell(&self, id: CellId) -> CellData {
        let (mats, high) = &self.cells[&id];
        let mut d = CellData::new(id, SIZE);
        d.meshes.push(CellMesh { positions: alloc::vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], normals: alloc::vec![[0.0, 1.0, 0.0]; 3], uvs: alloc::vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], indices: alloc::vec![0, 2, 1] });
        for (k, m) in mats.iter().enumerate() {
            d.instances.push(CellInstance { mesh: 0, material: self.number(*m), pos: [k as f64, *high, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
        }
        // the ground, and a block in the cell's corner whose height may change
        let half = SIZE / 2.0;
        let flat = [0.0, 0.0, 0.0, 1.0];
        d.colliders.push(CellCollider { pos: [half, -0.5, half], rot: flat, layers: 1, shape: ColliderShape::Box { half: [half, 0.5, half] } });
        d.colliders.push(CellCollider { pos: [2.0, high / 2.0, 2.0], rot: flat, layers: 1, shape: ColliderShape::Box { half: [1.0, high / 2.0, 1.0] } });
        d
    }

    /// the world's files into DIR/name -> its pack and state
    fn write(&self, name: &str) -> (Pack, WorldState) {
        let dir = format!("{DIR}{name}/");
        let mut pack = Pack::new(SIZE);
        let mut st = WorldState::default();
        // (a texture per material, its name by its place, so it is renamed when the numbers turn; its file the material's)
        for k in 0..MATERIALS {
            let m = (k + MATERIALS - self.turn % MATERIALS) % MATERIALS;
            pack.textures.push(PackTexture { name: format!("t{k}"), srgb: true });
            st.textures.insert(format!("t{k}"), 1000 + m as u64);
            let mut mat = PackMaterial::color(&format!("m{m}"), [m as f32 / 8.0, 0.5, 0.5, 1.0]);
            mat.base_color_texture = TexSlot { texture: k as u32, sampling: 0 };
            pack.materials.push(mat);
        }
        for (id, (mats, high)) in &self.cells {
            let d = self.cell(*id);
            let b = d.encode();
            plat::write_file(&format!("{dir}{}", cell_path(*id)), &b);
            pack.cells.push(PackCell { id: *id, bytes: b.len() as u64, counts: d.counts(), bounds: d.bounds() });
            let content = stamp(format!("{mats:?} {high}").as_bytes());
            st.cells.insert(*id, CellStamp { content, file: CellHeader::read(&b).map_or(0, |h| h.hash), levels: 0 });
        }
        pack.cells.sort_by_key(|c| c.id);
        st.pack = stamp(&pack.encode());
        (pack, st)
    }
}

/// the materials' names of a held cell's instances, as its pack's numbers say
fn names(s: &Streamer, pack: &Pack, id: CellId) -> Vec<String> {
    s.cell(id).map(|c| c.data.instances.iter().map(|i| pack.materials.get(i.material as usize).map_or(String::from("?"), |m| m.name.clone())).collect()).unwrap_or_default()
}

fn want(p: &Plan, id: CellId) -> Vec<String> {
    p.cells[&id].0.iter().map(|m| format!("m{m}")).collect()
}

/// the height a held cell was baked with
fn high(s: &Streamer, id: CellId) -> Option<f64> {
    s.cell(id).and_then(|c| c.data.instances.first()).map(|i| i.pos[1])
}

const NEAR: StreamParams = StreamParams { load_radius: 40.0, unload_radius: 70.0, requests_per_update: 99, shows_per_update: 99, show_triangles: u64::MAX };
const AT: Vec3 = Vec3::new(8.0, 0.0, 8.0);
const FRAMES: Loading = Loading::Frames { budget_us: u64::MAX };

fn start(name: &str, plan: &Plan, p: StreamParams, mode: Loading) -> (Streamer, Pack, WorldState) {
    let (pack, st) = plan.write(name);
    let mut s = Streamer::new(&pack, &format!("{DIR}{name}"), p, mode);
    s.set_state(&st);
    (s, pack, st)
}

/// updates until nothing is loading -> every event and every swap
fn settle(s: &mut Streamer, at: Vec3) -> (Vec<CellEvent>, Vec<CellId>) {
    let (mut ev, mut sw) = (Vec::new(), Vec::new());
    for _ in 0..200 {
        ev.extend(s.update(&[at]));
        sw.extend(s.take_swapped());
        s.wait_loaded(5_000_000);
        let x = s.stats();
        if x.loading == 0 && x.ready == 0 && s.live().iter().all(|&id| !s.is_swapping(id)) {
            break;
        }
    }
    (ev, sw)
}

fn numbers(c: &mut Ctx) {
    let mut rng = Rng::new(330);
    for k in 0..c.n(60).max(12) {
        let d = random_cell(&mut rng, CellId::new(k as i32 - 3, 2), SIZE, false);
        let most = d.instances.iter().map(|i| i.material).max().unwrap_or(0) as usize + 1;
        // (several materials may become one: the header counts them anew)
        let map: Vec<u32> = (0..most).map(|_| rng.below(5) as u32 + 3).collect();
        let mut want = d.clone();
        for i in &mut want.instances {
            i.material = map[i.material as usize];
        }
        c.check(renumber_materials(&d.encode(), &map, None).as_ref() == Ok(&want.encode()), || format!("case {k}: version 1 numbered anew is another file"));
        for codec in [CellCodec::Lz4, CellCodec::Zstd(3), CellCodec::Zstd(9)] {
            let o = CompactOptions { codec, ..CompactOptions::default() };
            let b = d.encode_compact(&o);
            c.check(renumber_materials(&b, &map, Some(codec)).as_ref() == Ok(&want.encode_compact(&o)), || format!("case {k}: version 2 ({codec:?}) numbered anew is another file"));
            if !d.instances.is_empty() {
                c.check(renumber_materials(&b, &map, None).is_err(), || String::from("version 2 without its codec"));
                c.check(renumber_materials(&b, &map[..most - 1], Some(codec)).is_err(), || String::from("a material beyond the map"));
            }
            let mut f = b.clone();
            let at = rng.below(f.len());
            f[at] ^= 1 << rng.below(8);
            c.check(renumber_materials(&f, &map, Some(codec)).is_err(), || format!("a flipped bit at {at}"));
        }
    }
}

fn state(c: &mut Ctx) {
    let (_, st) = Plan::new(2).write("state");
    let t = st.encode();
    c.check(WorldState::decode(&t).as_ref() == Ok(&st), || String::from("a state read back is another one"));
    c.check(WorldState::decode(&t.replace('\n', "\r\n")).as_ref() == Ok(&st), || String::from("a state with CR LF"));
    c.check(WorldState::decode(&format!("{t}later 1 2 3\n")).as_ref() == Ok(&st), || String::from("a line this version does not know"));
    let last = t.len() - 22;
    let mut rng = Rng::new(331);
    for _ in 0..c.n(400).max(80) {
        let cut = rng.below(last);
        c.check(WorldState::decode(&t[..cut]).is_err(), || format!("a state cut at {cut} is whole"));
        let mut b = t.clone().into_bytes();
        let at = rng.below(b.len());
        b[at] = b' ' + rng.below(90) as u8;
        // (another number may still be a state: no panic is what counts)
        let _ = WorldState::decode(&String::from_utf8_lossy(&b));
    }
    for bad in ["", "world 2\npack 1\n", "world 1\ncell 1 2 3\npack 1\n", "world 1\npack x\n", "pack 1\n"] {
        c.check(WorldState::decode(bad).is_err(), || format!("{bad:?} is no state"));
    }
}

fn change(c: &mut Ctx) {
    let a = Plan::new(2);
    let (pa, sa) = a.write("change");
    let same = WorldChange::between(&pa, &sa, &pa, &sa);
    c.check(same.as_ref().is_ok_and(|x| x.is_empty()), || String::from("a world against itself changed"));
    let mut b = a.clone();
    b.turn = 3;
    let (pb, sb) = b.write("change");
    match WorldChange::between(&pa, &sa, &pb, &sb) {
        Ok(x) => {
            c.check(x.changed.is_empty() && x.added.is_empty() && x.removed.is_empty() && !x.is_empty(), || format!("only numbered anew: {:?} {:?} {:?}", x.changed, x.added, x.removed));
            let ok = (0..MATERIALS).all(|k| x.materials[k].is_some_and(|n| pb.materials[n as usize].name == pa.materials[k].name) && x.textures[k] == x.materials[k]);
            c.check(ok, || format!("the maps {:?} {:?}", x.materials, x.textures));
        }
        Err(e) => {
            c.check(false, || e);
        }
    }
    // one cell of another content, one gone, one new; a texture whose file changed takes its material along
    let (one, gone, new) = (CellId::new(0, 0), CellId::new(-2, 1), CellId::new(5, 5));
    b.cells.get_mut(&one).unwrap().1 = 2.0;
    b.cells.remove(&gone);
    b.cells.insert(new, (alloc::vec![1], 1.0));
    let (pb, mut sb) = b.write("change");
    let x = WorldChange::between(&pa, &sa, &pb, &sb).unwrap();
    c.check(x.changed == [one] && x.removed == [gone] && x.added == [new], || format!("changed {:?}, removed {:?}, added {:?}", x.changed, x.removed, x.added));
    *sb.textures.get_mut("t3").unwrap() = 77;
    let x = WorldChange::between(&pa, &sa, &pb, &sb).unwrap();
    c.check(x.materials.iter().filter(|m| m.is_none()).count() == 1 && x.textures.iter().filter(|m| m.is_none()).count() == 1, || format!("another texture: {:?}", x.materials));
    let mut other = pb.clone();
    other.cell_size = 64.0;
    c.check(WorldChange::between(&pa, &sa, &other, &sb).is_err(), || String::from("cells of another size"));
}

fn live(c: &mut Ctx) {
    for mode in [FRAMES, Loading::Background] {
        let mut plan = Plan::new(3);
        let (mut s, pack, st) = start("live", &plan, NEAR, mode);
        let (mut w, mut never) = (World::new(), World::new());
        let (mut col, mut col2) = (CellColliders::new(), CellColliders::new());
        for e in settle(&mut s, AT).0 {
            col.apply(&e, &s, &mut w);
            col2.apply(&e, &s, &mut never);
        }
        let held = s.live();
        // a figure walks over the cells, in the world that swaps and in one that does not
        let ctl = CharacterController::new(CharacterParams::default());
        let mut a = CharacterState::new(Vec3::new(8.0, 0.01, 8.0));
        let mut b = a;
        let here = CellId::new(0, 0);
        let mut swapped = Vec::new();
        for k in 0..240 {
            if k == 60 {
                // the new bake: the figure's cell with a higher block, every number turned
                plan.cells.get_mut(&here).unwrap().1 = 3.0;
                plan.turn = 2;
                let (pn, sn) = plan.write("live");
                let x = WorldChange::between(&pack, &st, &pn, &sn).unwrap();
                s.replace_world(&x);
                c.check(s.is_swapping(here) && high(&s, here) == Some(1.0) && s.state(here) == Some(CellState::Live), || String::from("the old cell does not stay while the new one is read"));
                for id in &held {
                    c.check(*id == here || (names(&s, &pn, *id) == want(&plan, *id) && !s.is_swapping(*id)), || format!("{id:?} after the new numbers: {:?}", names(&s, &pn, *id)));
                }
            }
            // (cells come and go as it walks; the one it started on only swaps)
            let ev = s.update(&[a.position]);
            c.check(!ev.iter().any(|e| matches!(e, CellEvent::Show(id) | CellEvent::Hide(id) if *id == here) || matches!(e, CellEvent::Failed(..))), || format!("tick {k}: {ev:?}"));
            for e in &ev {
                col.apply(e, &s, &mut w);
                col2.apply(e, &s, &mut never);
            }
            for id in s.take_swapped() {
                swapped.push(id);
                let before = w.bodies().count();
                let n = col.swap(id, s.cell(id).unwrap(), &mut w);
                c.check(n == 2 && w.bodies().count() == before, || format!("swapped {n} bodies, {} in the world, {before} before", w.bodies().count()));
            }
            if k == 100 {
                s.wait_loaded(5_000_000);
            }
            let inp = walk_input(k % 50);
            a = ctl.step(&a, &w, &Filter::ALL, &inp, 1.0 / 60.0).0;
            b = ctl.step(&b, &never, &Filter::ALL, &inp, 1.0 / 60.0).0;
            let bits = |v: Vec3| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()];
            c.check(bits(a.position) == bits(b.position), || format!("tick {k}: {:?}, without the swap {:?}", a.position, b.position));
        }
        c.check(swapped == [here] && high(&s, here) == Some(3.0), || format!("swapped {swapped:?}, the height {:?}", high(&s, here)));
        let (pn, _) = plan.write("live");
        c.check(names(&s, &pn, here) == want(&plan, here), || format!("the new cell names {:?}", names(&s, &pn, here)));
        // the block is the new one in the world: 2.5 m up something is hit
        let hit = |w: &World| w.ray_cast(Vec3::new(-5.0, 2.5, 2.0), Vec3::new(1.0, 0.0, 0.0), 10.0, &Filter::ALL).is_some();
        c.check(hit(&w) && !hit(&never), || String::from("the new block is not in the world"));
        c.check(s.take_swap_failures().is_empty() && s.stats().failures == 0, || String::from("a failure without one"));
    }
}

fn loading(c: &mut Ctx) {
    for (mode, shows) in [(Loading::Frames { budget_us: 0 }, 1u32), (FRAMES, 1), (Loading::Background, 2)] {
        for after in 0..6 {
            let mut plan = Plan::new(3);
            // (few at a time: when the new bake comes some cells are live, some decoded, some being read, some not asked for)
            let p = StreamParams { requests_per_update: 3, shows_per_update: shows, ..NEAR };
            let (mut s, pack, st) = start("loading", &plan, p, mode);
            for _ in 0..after {
                s.update(&[AT]);
            }
            let before = s.live();
            plan.turn = 4;
            for x in plan.cells.values_mut() {
                x.1 = 2.0;
            }
            // (a cell that only gets new numbers among them)
            let only = CellId::new(0, 0);
            plan.cells.get_mut(&only).unwrap().1 = 1.0;
            let (pn, sn) = plan.write("loading");
            s.replace_world(&WorldChange::between(&pack, &st, &pn, &sn).unwrap());
            let (ev, sw) = settle(&mut s, AT);
            let shown = ev.iter().filter(|e| matches!(e, CellEvent::Show(_))).count();
            let live = s.live();
            c.check(shown + before.len() == live.len() && live.len() >= 9 && !ev.iter().any(|e| !matches!(e, CellEvent::Show(_))), || format!("{mode:?} after {after}: {shown} shown, {} before, {} live", before.len(), live.len()));
            let mut a = sw.clone();
            a.sort();
            let wants: Vec<CellId> = before.iter().copied().filter(|&id| id != only).collect();
            c.check(a == wants, || format!("{mode:?} after {after}: swapped {sw:?}, live before {before:?}"));
            for id in live {
                c.check(names(&s, &pn, id) == want(&plan, id) && high(&s, id) == Some(plan.cells[&id].1), || format!("{mode:?} after {after}: {id:?} has {:?} at {:?}", names(&s, &pn, id), high(&s, id)));
            }
        }
    }
}

fn outside(c: &mut Ctx) {
    let mut plan = Plan::new(5);
    let (mut s, pack, st) = start("outside", &plan, NEAR, FRAMES);
    settle(&mut s, AT);
    let far = CellId::new(4, 0);
    c.check(s.state(far).is_none(), || String::from("the far cell is held"));
    plan.cells.get_mut(&far).unwrap().1 = 5.0;
    plan.turn = 1;
    let (pn, sn) = plan.write("outside");
    s.replace_world(&WorldChange::between(&pack, &st, &pn, &sn).unwrap());
    let (ev, sw) = settle(&mut s, AT);
    c.check(ev.is_empty() && sw.is_empty(), || format!("a change out of reach: {ev:?} {sw:?}"));
    settle(&mut s, Vec3::new(4.5 * SIZE, 0.0, 8.0));
    c.check(high(&s, far) == Some(5.0) && names(&s, &pn, far) == want(&plan, far), || format!("in reach: {:?} {:?}", high(&s, far), names(&s, &pn, far)));
    // a swap that comes when its cell has gone: nothing to swap
    let (p1, s1) = (pn, sn);
    plan.cells.get_mut(&far).unwrap().1 = 6.0;
    let (pn, sn) = plan.write("outside");
    s.replace_world(&WorldChange::between(&p1, &s1, &pn, &sn).unwrap());
    let (_, sw) = settle(&mut s, AT);
    c.check(sw.is_empty() && s.state(far).is_none(), || format!("swapped out of reach: {sw:?}"));
}

fn listed(c: &mut Ctx) {
    let mut plan = Plan::new(3);
    let (mut s, pack, st) = start("listed", &plan, NEAR, FRAMES);
    let (mut w, mut col) = (World::new(), CellColliders::new());
    for e in settle(&mut s, AT).0 {
        col.apply(&e, &s, &mut w);
    }
    let gone = CellId::new(-1, 0);
    let kept = plan.cells.remove(&gone);
    let (p1, s1) = plan.write("listed");
    s.replace_world(&WorldChange::between(&pack, &st, &p1, &s1).unwrap());
    let (ev, sw) = settle(&mut s, AT);
    for e in &ev {
        col.apply(e, &s, &mut w);
    }
    c.check(ev == [CellEvent::Hide(gone)] && sw.is_empty() && s.state(gone).is_none() && col.bodies(gone).is_empty(), || format!("a cell less: {ev:?} {sw:?}"));
    plan.cells.insert(gone, kept.unwrap());
    plan.turn = 6;
    let (p2, s2) = plan.write("listed");
    s.replace_world(&WorldChange::between(&p1, &s1, &p2, &s2).unwrap());
    let (ev, _) = settle(&mut s, AT);
    c.check(ev == [CellEvent::Show(gone)] && names(&s, &p2, gone) == want(&plan, gone), || format!("a cell more: {ev:?}"));
    // gone with one bake and there again, another one, with the next, before the streamer looks: its new data, not what was held
    let kept = plan.cells.remove(&gone);
    let (p3, s3) = plan.write("listed");
    s.replace_world(&WorldChange::between(&p2, &s2, &p3, &s3).unwrap());
    plan.cells.insert(gone, (kept.unwrap().0, 7.0));
    plan.turn = 2;
    let (p4, s4) = plan.write("listed");
    s.replace_world(&WorldChange::between(&p3, &s3, &p4, &s4).unwrap());
    let (ev, sw) = settle(&mut s, AT);
    let right = high(&s, gone) == Some(7.0) && names(&s, &p4, gone) == want(&plan, gone);
    c.check(ev == [CellEvent::Hide(gone), CellEvent::Show(gone)] && sw.is_empty() && right, || format!("gone and there again: {ev:?} {sw:?}, {:?} {:?}", high(&s, gone), names(&s, &p4, gone)));
}

fn broken(c: &mut Ctx) {
    let mut plan = Plan::new(3);
    let (mut s, pack, st) = start("broken", &plan, NEAR, FRAMES);
    s.set_retry_failed(5);
    settle(&mut s, AT);
    let id = CellId::new(0, -1);
    plan.cells.get_mut(&id).unwrap().1 = 4.0;
    let (pn, sn) = plan.write("broken");
    let path = format!("{DIR}broken/{}", cell_path(id));
    let right = plat::read_file(&path).unwrap_or_default();
    // half a file, a file of another bake (whole, but not the one the state names), none at all
    let other = plan.cell(CellId::new(1, 1)).encode();
    plat::write_file(&path, &right[..right.len() / 2]);
    s.replace_world(&WorldChange::between(&pack, &st, &pn, &sn).unwrap());
    let mut lines = Vec::new();
    for k in 0..40 {
        if k == 12 {
            plat::write_file(&path, &other);
        }
        if k == 24 {
            plat::delete(&path);
        }
        let ev = s.update(&[AT]);
        c.check(ev.is_empty() && s.take_swapped().is_empty() && high(&s, id) == Some(1.0) && s.state(id) == Some(CellState::Live), || format!("update {k}: the old cell does not stay: {ev:?}"));
        lines.extend(s.take_swap_failures());
    }
    c.check(lines.len() >= 5 && lines.iter().all(|l| l.0 == id && !l.1.is_empty()), || format!("{} failures said", lines.len()));
    c.check(lines.iter().any(|l| l.1.contains("another file")) && lines.iter().any(|l| l.1.contains("not readable")), || format!("{:?}", lines.iter().map(|l| l.1.clone()).collect::<Vec<_>>()));
    plat::write_file(&path, &right);
    let mut sw = Vec::new();
    for _ in 0..12 {
        s.update(&[AT]);
        sw.extend(s.take_swapped());
    }
    c.check(sw == [id] && high(&s, id) == Some(4.0), || format!("once the file is right: {sw:?} {:?}", high(&s, id)));
    // the files of the next bake under the pack of this one: no cell of it comes in, until the pack is the new one
    let (p1, s1) = (pn, sn);
    plan.turn = 5;
    let (pn, sn) = plan.write("broken");
    let there = Vec3::new(2.6 * SIZE, 0.0, 8.0);
    let new = CellId::new(2, 0);
    let mut failed = 0;
    for _ in 0..20 {
        for e in s.update(&[there]) {
            match e {
                CellEvent::Failed(..) => failed += 1,
                CellEvent::Show(x) => {
                    c.check(false, || format!("{x:?} of another bake came in"));
                }
                CellEvent::Hide(_) => {}
            }
        }
    }
    c.check(failed > 0 && s.state(new) == Some(CellState::Failed), || format!("{failed} refused, {:?}", s.state(new)));
    s.replace_world(&WorldChange::between(&p1, &s1, &pn, &sn).unwrap());
    settle(&mut s, there);
    c.check(s.state(new) == Some(CellState::Live) && names(&s, &pn, new) == want(&plan, new), || format!("with its pack: {:?}", names(&s, &pn, new)));
}

fn waiting(c: &mut Ctx) {
    for mode in [FRAMES, Loading::Background] {
        let mut plan = Plan::new(3);
        let (mut s, pack, st) = start("waiting", &plan, StreamParams { shows_per_update: 1, ..NEAR }, mode);
        s.set_retry_failed(5);
        for _ in 0..2 {
            s.update(&[AT]);
            s.wait_loaded(5_000_000);
        }
        let Some(id) = plan.cells.keys().copied().find(|&id| s.state(id) == Some(CellState::Ready)) else {
            c.check(false, || format!("{mode:?}: no cell is read and waits"));
            continue;
        };
        plan.cells.get_mut(&id).unwrap().1 = 4.0;
        plan.turn = 3;
        let (pn, sn) = plan.write("waiting");
        let path = format!("{DIR}waiting/{}", cell_path(id));
        let right = plat::read_file(&path).unwrap_or_default();
        plat::write_file(&path, &right[..right.len() / 2]);
        s.replace_world(&WorldChange::between(&pack, &st, &pn, &sn).unwrap());
        let mut failed = 0;
        for k in 0..30 {
            for e in s.update(&[AT]) {
                match e {
                    CellEvent::Failed(x, why) => {
                        c.check(x == id && !why.is_empty(), || format!("{mode:?}: {x:?} failed: {why}"));
                        failed += 1;
                    }
                    e => {
                        c.check(e != CellEvent::Show(id), || format!("{mode:?}: the old cell came in at update {k}"));
                    }
                }
            }
            c.check(s.take_swapped().is_empty() && s.cell(id).is_none(), || format!("{mode:?}: update {k}: the old data is held"));
            s.wait_loaded(5_000_000);
        }
        c.check(failed >= 3, || format!("{mode:?}: a broken file of a waiting cell said {failed} times, the cell is {:?}", s.state(id)));
        plat::write_file(&path, &right);
        for _ in 0..12 {
            s.update(&[AT]);
            s.wait_loaded(5_000_000);
        }
        c.check(s.state(id) == Some(CellState::Live) && high(&s, id) == Some(4.0) && names(&s, &pn, id) == want(&plan, id), || format!("{mode:?}: once the file is right: {:?} {:?}", s.state(id), high(&s, id)));
    }
}

fn often(c: &mut Ctx) {
    let mut plan = Plan::new(3);
    let (mut s, mut pack, mut st) = start("often", &plan, NEAR, FRAMES);
    let (mut w, mut col) = (World::new(), CellColliders::new());
    for e in settle(&mut s, AT).0 {
        col.apply(&e, &s, &mut w);
    }
    let held = (s.live().len(), s.assets().len(), w.bodies().count());
    for k in 1..=10 {
        for step in 0..1 + k % 2 {
            plan.turn = k * 3 + step;
            // (two cells swapped each time, different ones)
            for id in [CellId::new(0, 0), CellId::new((k % 3) as i32 - 1, 1)] {
                plan.cells.get_mut(&id).unwrap().1 = 1.0 + (k * 2 + step) as f64;
            }
            let (pn, sn) = plan.write("often");
            // (the second bake of an odd round while the first is being read)
            s.replace_world(&WorldChange::between(&pack, &st, &pn, &sn).unwrap());
            (pack, st) = (pn, sn);
        }
        let (ev, sw) = settle(&mut s, AT);
        c.check(ev.is_empty() && sw.len() == 2 || k % 3 == 1 && sw.len() <= 2, || format!("round {k}: {ev:?} {sw:?}"));
        for id in sw {
            col.swap(id, s.cell(id).unwrap(), &mut w);
        }
        for id in s.live() {
            c.check(names(&s, &pack, id) == want(&plan, id) && high(&s, id) == Some(plan.cells[&id].1), || format!("round {k}: {id:?} {:?} {:?}", names(&s, &pack, id), high(&s, id)));
        }
    }
    let now = (s.live().len(), s.assets().len(), w.bodies().count());
    c.check(now == held, || format!("ten swaps: {held:?} cells, assets, bodies became {now:?}"));
}

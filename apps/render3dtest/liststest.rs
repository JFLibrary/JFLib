// liststest -- (GAME2 before wave 5, S32) render3dtest --test lists: a scene keeps its lists from one prepare to the next and
// works out only what changed (docs/RENDER3D.md "Listen von Bild zu Bild"); a list that went stale would show here.
//
// A random sequence with a fixed seed, 90 steps per device level: cells come (a few meshes with up to three detail levels,
// instances of them with opaque, MASK, double-sided and blended materials, some mirrored) with their levels set before the
// instances, after them, or some steps later; cells go (instances, then meshes: their places serve the next cell's); the
// cross-fade's band goes on and off and changes; levels change on meshes that have instances; an instance takes another
// material, mesh or side, moves; a material changes its class; the bias, the shadows, the camera's distance change.  After
// each step two frames (the occlusion test's second sees what the first found) against a new scene with the same instances
// in the same renderer:
//   - the picture, byte for byte;
//   - the lists with room (mesh, side, class, faces, instances, room), the same in both;
//   - no list smaller than its room, no two lists' places overlapping, the draw records a permutation in their order;
//   - the camera's visible entries (which instance, in which list, with which share of the fade), the same in both;
//   - a step that changes nothing about the lists (a move, the camera, the bias, a band from one value to another) does not
//     send them again, and one that changes levels sends only the instances of those meshes, not every slot.
// A second scene of the renderer is prepared only now and then (it falls many removals and levels behind) and is compared
// the same way; at the end everything goes and one cell comes again.
// Then the levels made anew when more than 1024 of them are unused, and lists without levels taking instances again.
// Voll and Basis.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use gpu::*;
use render3d::{AlphaClass, Camera, Instance, InstanceId, Lod, Material, MaterialDesc, MaterialId, MeshId, Renderer, Scene, Shadows, Transform};

use crate::common::*;
use crate::cpu;
use crate::tests::{T, on_levels, shot, sun_of};

pub fn lists(t: &mut T) {
    on_levels(t, &mut |t, dev, level| {
        let _ = run(t, dev, level);
        let _ = anew(t, dev, level);
    });
}

const W: u32 = 240;
const H: u32 = 135;
const PLACES: usize = 48;

/// an instance as the model knows it: its id in each of the two long-lived scenes
#[derive(Clone, Copy)]
struct Inst {
    ids: [InstanceId; 2],
    mesh: MeshId,
    material: MaterialId,
    t: Transform,
    place: usize,
}

/// a cell: its meshes with the levels they are to have, its instances
struct Zelle {
    bases: Vec<(MeshId, Vec<MeshId>)>,
    inst: Vec<Inst>,
    /// its levels are not set yet
    late: bool,
}

#[derive(Clone, Copy)]
struct Set {
    band: f32,
    bias: f32,
    shadows: bool,
    far: f64,
}

fn place(k: usize, jitter: f64, mirror: bool, scale: f64) -> Transform {
    let s = scale as f32;
    Transform {
        pos: [(k % 8) as f64 * 2.3 - 8.05 + jitter, (k / 8) as f64 * 2.1 - 5.25, -(((k * 5) % 7) as f64) * 3.1],
        rot: quat(cpu::norm([0.4, 1.0, 0.2]), 0.3 + k as f64 * 0.37),
        scale: if mirror { [-s, s, s] } else { [s; 3] },
    }
}

fn apply(s: &mut Scene, set: &Set) -> gpu::Result<()> {
    s.set_sun(&sun_of());
    s.set_lod_fade(set.band);
    s.set_lod_bias(set.bias);
    let sh = Shadows { cascades: 2, size: 512, distance: 60.0, ..Shadows::DEFAULT };
    s.set_shadows(set.shadows.then_some(&sh))?;
    s.set_camera(&Camera::look_at([0.6, 0.9, set.far], [0.0, 0.0, -9.0], [0.0, 1.0, 0.0], 0.9, W as f64 / H as f64, 0.1, f64::INFINITY));
    Ok(())
}

/// (mesh, mirrored, class, double-sided, instances, room) of the lists with room, sorted
type Rows = Vec<(u32, bool, usize, bool, u32, u32)>;

fn class_no(c: AlphaClass) -> usize {
    match c {
        AlphaClass::Opaque => 0,
        AlphaClass::Mask => 1,
        _ => 2,
    }
}

fn rows(s: &Scene) -> Rows {
    let mut v: Rows = s.lists().iter().zip(s.list_kinds()).filter(|(l, _)| l.room > 0).map(|(l, k)| (l.mesh.0, l.mirrored, class_no(l.class), k.double_sided, l.count, l.room)).collect();
    v.sort_unstable();
    v
}

/// the lists fit what may land in them and lie apart; their records are 0 .. n by width of indices, class, faces and side
fn sound(r: &Renderer, s: &Scene) -> bool {
    let (l, k) = (s.lists(), s.list_kinds());
    let mut at: Vec<(u32, u32)> = l.iter().filter(|x| x.class != AlphaClass::Blend && x.capacity > 0).map(|x| (x.first, x.capacity)).collect();
    at.sort_unstable();
    let apart = at.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0);
    let fits = l.iter().all(|x| x.class == AlphaClass::Blend || x.room <= x.capacity);
    let mut order: Vec<usize> = (0..l.len()).collect();
    order.sort_by_key(|&i| l[i].record);
    let key = |i: usize| (r.mesh_info(l[i].mesh).is_some_and(|m| m.wide), class_no(l[i].class), k[i].double_sided, l[i].mirrored);
    let live: Vec<usize> = order.iter().copied().filter(|&i| l[i].room > 0).collect();
    apart && fits && order.iter().enumerate().all(|(n, &i)| l[i].record == n as u32) && live.windows(2).all(|w| key(w[0]) <= key(w[1]))
}

/// the camera's visible entries of both phases: (the instance's number in the model, mesh, mirrored, class, double-sided,
/// the fade's byte), sorted
fn entries(t: &mut T, dev: &Device, s: &Scene, number: &dyn Fn(u32) -> u32) -> Option<Vec<(u32, u32, bool, usize, bool, u32)>> {
    let (l, k) = (s.lists(), s.list_kinds());
    let mut out = Vec::new();
    for (draws, visible) in [(s.draws_buffer(), s.visible_buffer()), s.late_buffers()] {
        let mut d = vec![0u32; draws.size() as usize / 4];
        let mut v = vec![0u32; visible.size() as usize / 4];
        t.res(dev.queue().read_buffer(draws, 0, &mut d), "read draws")?;
        t.res(dev.queue().read_buffer(visible, 0, &mut v), "read visible")?;
        for (x, kind) in l.iter().zip(&k) {
            if x.class == AlphaClass::Blend {
                continue;
            }
            for n in 0..d[x.record as usize * 5 + 1].min(x.capacity) {
                let e = v[(x.first + n) as usize];
                out.push((number(e & 0xff_ffff), x.mesh.0, x.mirrored, class_no(x.class), kind.double_sided, e >> 24));
            }
        }
    }
    out.sort_unstable();
    Some(out)
}

struct Welt {
    r: Renderer,
    s: [Scene; 2],
    cells: Vec<Zelle>,
    materials: Vec<(MaterialId, MaterialDesc)>,
    free: Vec<usize>,
    set: Set,
    rng: Rng,
}

/// what a step may make prepare send
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sends {
    /// nothing of the lists
    NoLists,
    /// the lists, but not every slot
    NotAll,
    Anything,
}

/// the thresholds of up to three levels and of none after them (an instance's size goes from about 0.03 to 0.3 here)
const BELOW: [f32; 4] = [0.16, 0.1, 0.062, 0.038];

fn lods_of(levels: &[MeshId], none: bool) -> Vec<Lod> {
    let mut v: Vec<Lod> = levels.iter().zip(BELOW).map(|(&m, below)| Lod { mesh: Some(m), below }).collect();
    if none {
        v.push(Lod { mesh: None, below: BELOW[levels.len()] });
    }
    v
}

impl Welt {
    fn new(t: &mut T, dev: &Device) -> Option<Welt> {
        let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
        let mut materials = Vec::new();
        for k in 0..8u32 {
            let c = |a: u32| 0.25 + 0.7 * ((k * a + 3) % 8) as f32 / 8.0;
            let mut d = MaterialDesc::new(Material::color(c(3), c(5), c(7)));
            match k % 4 {
                1 => d.material.alpha_cutoff = Some(0.5),
                2 => d.double_sided = true,
                3 => {
                    d.blend = true;
                    d.material.base_color[3] = 0.6;
                }
                _ => {}
            }
            materials.push((t.res(r.add_material_desc(&d), "add_material")?, d));
        }
        let s = [t.res(Scene::new(&r), "Scene::new")?, t.res(Scene::new(&r), "Scene::new")?];
        Some(Welt { r, s, cells: Vec::new(), materials, free: (0..PLACES).rev().collect(), set: Set { band: 0.4, bias: 1.0, shadows: false, far: 14.0 }, rng: Rng(40_961) })
    }

    /// a cell comes; when: 0 its levels before its instances, 1 after them, 2 in a later step
    fn kommt(&mut self, t: &mut T, when: u32) -> Option<()> {
        let mut z = Zelle { bases: Vec::new(), inst: Vec::new(), late: when == 2 };
        for _ in 0..2 + self.rng.below(2) {
            let n = 10 + 2 * self.rng.below(4);
            let wide = self.rng.below(9) == 0;
            let geo = |k: u32| if wide && k == 12 { beyond_16_bits(ball(k / 2, k)) } else { ball(k / 2, k) };
            let base = t.res(self.r.add_mesh(&geo(n).data()), "add_mesh")?;
            let mut levels = Vec::new();
            for k in 0..self.rng.below(4) {
                levels.push(t.res(self.r.add_mesh(&ball(5 - k, 8 - k).data()), "add_mesh")?);
            }
            z.bases.push((base, levels));
        }
        if when == 0 {
            self.stufen(t, &z)?;
        }
        for k in 0..z.bases.len() + 1 {
            let Some(p) = self.free.pop() else { break };
            let m = z.bases[k % z.bases.len()].0;
            let mat = self.materials[self.rng.below(self.materials.len() as u32) as usize].0;
            let tr = place(p, self.rng.range(-0.1, 0.1), self.rng.below(4) == 0, self.rng.range(0.55, 0.95));
            let i = Instance { mesh: m, material: mat, transform: tr };
            let ids = [t.res(self.s[0].add(i), "add")?, t.res(self.s[1].add(i), "add")?];
            z.inst.push(Inst { ids, mesh: m, material: mat, t: tr, place: p });
        }
        if when == 1 {
            self.stufen(t, &z)?;
        }
        self.cells.push(z);
        Some(())
    }

    fn stufen(&mut self, t: &mut T, z: &Zelle) -> Option<()> {
        for (k, (b, levels)) in z.bases.iter().enumerate() {
            t.res(self.r.set_lods(*b, &lods_of(levels, k == 1 && !levels.is_empty())), "set_lods")?;
        }
        Some(())
    }

    /// the cell k goes: its instances, its meshes, then their levels
    fn geht(&mut self, t: &mut T, k: usize) -> Option<()> {
        let z = self.cells.remove(k);
        for i in &z.inst {
            t.res(self.s[0].remove(i.ids[0]), "remove")?;
            t.res(self.s[1].remove(i.ids[1]), "remove")?;
            self.free.insert(0, i.place);
        }
        for (b, levels) in &z.bases {
            t.res(self.r.remove_mesh(*b), "remove_mesh")?;
            for l in levels {
                t.res(self.r.remove_mesh(*l), "remove_mesh")?;
            }
        }
        Some(())
    }

    /// one of the live instances (cell, place in it)
    fn einer(&mut self) -> Option<(usize, usize)> {
        let n: usize = self.cells.iter().map(|z| z.inst.len()).sum();
        if n == 0 {
            return None;
        }
        let mut k = self.rng.below(n as u32) as usize;
        for (c, z) in self.cells.iter().enumerate() {
            if k < z.inst.len() {
                return Some((c, k));
            }
            k -= z.inst.len();
        }
        None
    }

    /// a random step -> its name, what its frame may send
    fn schritt(&mut self, t: &mut T) -> Option<(&'static str, Sends)> {
        // (cells with levels that are still to come: now and then they do)
        if let Some(k) = self.cells.iter().position(|z| z.late) {
            if self.rng.below(3) == 0 {
                let z = core::mem::replace(&mut self.cells[k], Zelle { bases: Vec::new(), inst: Vec::new(), late: false });
                let ok = self.stufen(t, &z);
                self.cells[k] = Zelle { late: false, ..z };
                ok?;
                return Some(("levels set late", Sends::NotAll));
            }
        }
        let full = self.free.len() < 6;
        Some(match self.rng.below(16) {
            0..=3 if !full => {
                let when = self.rng.below(3);
                self.kommt(t, when)?;
                (["a cell comes, levels first", "a cell comes, then its levels", "a cell comes, levels later"][when as usize], Sends::Anything)
            }
            0..=4 if !self.cells.is_empty() => {
                let k = if self.rng.below(2) == 0 { 0 } else { self.rng.below(self.cells.len() as u32) as usize };
                self.geht(t, k)?;
                ("a cell goes", Sends::Anything)
            }
            5 | 6 => {
                let was = self.set.band;
                self.set.band = [0.0, 0.15, 0.4, 0.8][self.rng.below(4) as usize];
                // (the lists of the fade come and go with the band, not with its width)
                (if (was > 0.0) == (self.set.band > 0.0) { "the band's width" } else { "the band on or off" }, if (was > 0.0) == (self.set.band > 0.0) { Sends::NoLists } else { Sends::NotAll })
            }
            7 | 8 => {
                // fewer levels, none, or all of them again, on a mesh that has instances
                let Some((c, k)) = self.einer() else { return Some(("nothing", Sends::NoLists)) };
                let m = self.cells[c].inst[k].mesh;
                let Some((_, levels)) = self.cells[c].bases.iter().find(|b| b.0 == m) else { return Some(("nothing", Sends::NoLists)) };
                let n = self.rng.below(levels.len() as u32 + 1) as usize;
                let v = lods_of(&levels[levels.len() - n..], self.rng.below(5) == 0);
                t.res(self.r.set_lods(m, &v), "set_lods")?;
                ("other levels", Sends::NotAll)
            }
            9 => {
                let Some((c, k)) = self.einer() else { return Some(("nothing", Sends::NoLists)) };
                let m = self.materials[self.rng.below(self.materials.len() as u32) as usize].0;
                let i = &mut self.cells[c].inst[k];
                i.material = m;
                let ids = i.ids;
                t.res(self.s[0].set_material(ids[0], m), "set_material")?;
                t.res(self.s[1].set_material(ids[1], m), "set_material")?;
                ("another material", Sends::NotAll)
            }
            10 => {
                let Some((c, k)) = self.einer() else { return Some(("nothing", Sends::NoLists)) };
                let n = self.cells[c].bases.len() as u32;
                let m = self.cells[c].bases[self.rng.below(n) as usize].0;
                let i = &mut self.cells[c].inst[k];
                i.mesh = m;
                let ids = i.ids;
                t.res(self.s[0].set_mesh(ids[0], m), "set_mesh")?;
                t.res(self.s[1].set_mesh(ids[1], m), "set_mesh")?;
                ("another mesh", Sends::NotAll)
            }
            11 => {
                let Some((c, k)) = self.einer() else { return Some(("nothing", Sends::NoLists)) };
                let side = self.rng.below(2) == 0;
                let i = self.cells[c].inst[k];
                let was = i.t.scale[0] < 0.0;
                let tr = place(i.place, self.rng.range(-0.1, 0.1), was != side, self.rng.range(0.55, 0.95));
                self.cells[c].inst[k].t = tr;
                t.res(self.s[0].set_transform(i.ids[0], &tr), "set_transform")?;
                t.res(self.s[1].set_transform(i.ids[1], &tr), "set_transform")?;
                if side { ("the other side", Sends::NotAll) } else { ("a move", Sends::NoLists) }
            }
            12 => {
                // a material of another class: every instance of it changes its list
                let k = self.rng.below(self.materials.len() as u32) as usize;
                let (id, mut d) = self.materials[k];
                d.double_sided = !d.double_sided;
                if !d.blend {
                    d.material.alpha_cutoff = if d.material.alpha_cutoff.is_some() { None } else { Some(0.5) };
                }
                self.materials[k].1 = d;
                t.res(self.r.set_material_desc(id, &d), "set_material_desc")?;
                ("a material's class", Sends::Anything)
            }
            13 => {
                self.set.bias = [0.5, 1.0, 1.6][self.rng.below(3) as usize];
                ("the bias", Sends::NoLists)
            }
            14 => {
                self.set.shadows = !self.set.shadows;
                ("the shadows", Sends::NoLists)
            }
            _ => {
                self.set.far = self.rng.range(7.0, 46.0);
                ("the camera", Sends::NoLists)
            }
        })
    }
}

fn run(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    let mut w = Welt::new(t, dev)?;
    w.kommt(t, 0)?;
    w.kommt(t, 1)?;
    let (mut checks, mut faded, mut blended, mut full) = (0u32, 0usize, 0u32, 0u32);
    let mut bad = Vec::new();
    let mut first = [true; 2];
    const STEPS: usize = 90;
    for step in 0..=STEPS {
        let (what, sends) = match step {
            0 => ("the first cells", Sends::Anything),
            STEPS => {
                while !w.cells.is_empty() {
                    w.geht(t, 0)?;
                }
                w.kommt(t, 1)?;
                ("everything goes, a cell comes", Sends::Anything)
            }
            _ => w.schritt(t)?,
        };
        // the second scene only every ninth step
        for which in 0..2usize {
            if which == 1 && step % 9 != 8 && step != STEPS {
                continue;
            }
            let set = w.set;
            t.res(apply(&mut w.s[which], &set), "settings")?;
            let name = if which == 0 { "" } else { ", the scene prepared now and then" };
            shot(t, dev, &mut off, &mut w.r, &mut w.s[which], what)?;
            let sent = w.s[which].upload_info();
            if which == 0 && !first[0] {
                // (a set_lods moves the spheres of its mesh's instances: those go up, not the whole scene)
                let wrong = match sends {
                    Sends::NoLists => sent.lists || sent.full,
                    Sends::NotAll => sent.full,
                    Sends::Anything => false,
                };
                if wrong {
                    bad.push(format!("step {step} ({what}): sent {sent:?}, at most {sends:?}"));
                }
            }
            full += sent.full as u32;
            first[which] = false;
            let img = shot(t, dev, &mut off, &mut w.r, &mut w.s[which], what)?;
            let again = w.s[which].upload_info();
            if again.lists || again.full || again.changed > 0 {
                bad.push(format!("step {step} ({what}{name}): the second frame sent {again:?}"));
            }
            // the same instances in a new scene of the renderer
            let mut f = t.res(Scene::new(&w.r), "Scene::new")?;
            t.res(apply(&mut f, &set), "settings")?;
            let all: Vec<Inst> = w.cells.iter().flat_map(|z| z.inst.iter().copied()).collect();
            let mut ids = Vec::new();
            for i in &all {
                ids.push(t.res(f.add(Instance { mesh: i.mesh, material: i.material, transform: i.t }), "add")?);
            }
            let got = entries(t, dev, &w.s[which], &|slot| all.iter().position(|i| i.ids[which].slot == slot).map_or(u32::MAX, |k| k as u32))?;
            shot(t, dev, &mut off, &mut w.r, &mut f, what)?;
            let want_img = shot(t, dev, &mut off, &mut w.r, &mut f, what)?;
            let want = entries(t, dev, &f, &|slot| ids.iter().position(|i| i.slot == slot).map_or(u32::MAX, |k| k as u32))?;
            let (n, m) = diff(&img, &want_img);
            checks += 1;
            faded += got.iter().filter(|e| e.5 != 0).count();
            blended += w.s[which].blend_drawn() as u32;
            let (ra, rb) = (rows(&w.s[which]), rows(&f));
            if n != 0 || ra != rb || !sound(&w.r, &w.s[which]) || got != want {
                bad.push(format!("step {step} ({what}{name}): {n} pixels differ (largest {m}), lists {}, sound {}, entries {}", if ra == rb { "as a new scene's" } else { "differ" },
                                 sound(&w.r, &w.s[which]), if got == want { "the same" } else { "differ" }));
            }
        }
    }
    for b in bad.iter().take(8) {
        crate::tests::out(&format!("    {b}"));
    }
    t.ok(bad.is_empty() && checks as usize > STEPS, &format!("{level}: {checks} states of a scene whose cells, levels, band and instances change, each against a scene built anew: {} wrong", bad.len()));
    t.ok(faded > 200 && blended > 20, &format!("{level}: {faded} entries faded on the way, blended instances in {blended} states, every slot sent {full} times"));
    Some(())
}

/// More levels than a scene keeps unused (1024): 600 meshes with two detail levels each and an instance each, the instances
/// go, and the scene makes its levels anew.  Then two of those lists take instances again: one's mesh has no levels now,
/// the other's slot went to a new mesh without any.  A list without levels kept the place of its old ones beyond the new
/// end, and that prepare panicked; now both draw as in a new scene
fn anew(t: &mut T, dev: &Device, level: &str) -> Option<()> {
    const N: usize = 600;
    let mut off = t.res(Off::new(dev, W, H, Format::Rgba8Unorm), "target")?;
    let mut r = t.res(Renderer::new(dev, &linear_desc(Format::Rgba8Unorm)), "Renderer::new")?;
    let material = t.res(r.add_material_desc(&MaterialDesc::new(Material::color(0.8, 0.55, 0.3))), "add_material")?;
    let levels = [t.res(r.add_mesh(&ball(4, 8).data()), "add_mesh")?, t.res(r.add_mesh(&ball(3, 6).data()), "add_mesh")?];
    let set = Set { band: 0.0, bias: 1.0, shadows: false, far: 14.0 };
    let mut s = t.res(Scene::new(&r), "Scene::new")?;
    t.res(apply(&mut s, &set), "settings")?;
    let (mut bases, mut ids) = (Vec::new(), Vec::new());
    for k in 0..N {
        let m = t.res(r.add_mesh(&ball(6, 12).data()), "add_mesh")?;
        t.res(r.set_lods(m, &lods_of(&levels, false)), "set_lods")?;
        ids.push(t.res(s.add(Instance { mesh: m, material, transform: place(k % PLACES, 0.0, false, 0.4) }), "add")?);
        bases.push(m);
    }
    shot(t, dev, &mut off, &mut r, &mut s, "meshes with levels")?;
    for id in ids {
        t.res(s.remove(id), "remove")?;
    }
    shot(t, dev, &mut off, &mut r, &mut s, "their instances gone")?;
    let a = bases[N - 1];
    t.res(r.set_lods(a, &[]), "set_lods")?;
    t.res(r.remove_mesh(bases[N - 2]), "remove_mesh")?;
    let b = t.res(r.add_mesh(&ball(5, 10).data()), "add_mesh")?;
    let same_slot = b.0 & 0xff_ffff == bases[N - 2].0 & 0xff_ffff;
    let now = [(a, place(3, 0.0, false, 0.9)), (b, place(12, 0.0, false, 0.9))];
    for (mesh, transform) in now {
        t.res(s.add(Instance { mesh, material, transform }), "add")?;
    }
    shot(t, dev, &mut off, &mut r, &mut s, "two lists again, without levels")?;
    let img = shot(t, dev, &mut off, &mut r, &mut s, "two lists again, without levels")?;
    let mut f = t.res(Scene::new(&r), "Scene::new")?;
    t.res(apply(&mut f, &set), "settings")?;
    for (mesh, transform) in now {
        t.res(f.add(Instance { mesh, material, transform }), "add")?;
    }
    shot(t, dev, &mut off, &mut r, &mut f, "a new scene")?;
    let want = shot(t, dev, &mut off, &mut r, &mut f, "a new scene")?;
    let (n, m) = diff(&img, &want);
    let drawn = img.chunks_exact(4).filter(|p| p[..3] != CLEAR8).count();
    t.ok(n == 0 && drawn > 100 && same_slot && rows(&s) == rows(&f) && sound(&r, &s),
         &format!("{level}: the levels of {N} meshes made anew, then two of their lists without levels (one in a slot used again: {same_slot}): {n} pixels differ (largest {m}), {drawn} drawn, lists {}",
                  if rows(&s) == rows(&f) { "as a new scene's" } else { "differ" }));
    Some(())
}

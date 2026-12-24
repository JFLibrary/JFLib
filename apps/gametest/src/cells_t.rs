// cells_t -- (GAME2 wave 3a) the group "cells": lib/game's cells (docs/GAMECORE.md "Zellen und Nachladen") against
// references of their own
//
//   grid       cell_of, origin, distance and cells_within against integer arithmetic and a brute-force walk over cells
//   origin     Origin::update against the rule written out (an axis more than a step away: the eye rounded to the step)
//   format     cell files and packs: random ones written and read back equal; every truncation, every single flipped bit
//              of a small file, forged counts with a correct hash, random bodies: refused, never a panic
//   streamer   the streamer's events over a walk of two focus points against a model of its rules (brute force over the
//              pack), the loaded set at rest, the hysteresis at a border, the budgets, threads (Background), a broken file
//   walker     a figure (physics' character controller) walks and jumps 40 s across cell borders of the test landscape
//              (lib/geom) with crates on it while cells load and unload and the origin moves: the same bits every tick as
//              in one world that holds every cell; against one mesh of the whole landscape within a tolerance (the cells'
//              vertices are relative to their corner); the edges at the borders flat (physics::active_edge_flags)
//   sim        rigid bodies on a cell: their states bit for bit the same while far cells come and go (CellColliders on a
//              physics::Simulation)
//
// The files lie in mem:// (plat's VFS).  No GPU (the drawing side is render3dtest's group cells).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{AlphaMode, CellCollider, CellData, CellInstance, CellMesh, ColliderShape, FormatError, Pack, PackCell, PackMaterial, PackTexture, TexSlot, cell_path,
                     file_hash, CELL_HASH_AT, CELL_HEADER, PACK_HASH_AT};
use game::cells::{CellColliders, CellEvent, CellId, CellState, Grid, Origin, StreamParams, Streamer};
use physics::{CharacterController, CharacterInput, CharacterParams, CharacterState, Filter, Iso, Quat, RigidBody, Shape, Simulation, TriMesh, Vec3, World};

use crate::{Ctx, Rng, out};

const DIR: &str = "mem://gametest/cells/";

pub fn run(c: &mut Ctx) {
    grid(c);
    origin(c);
    format(c);
    streamer(c);
    walker(c);
    sim(c);
}

// ---------------------------------------------------------------- grid

fn grid(c: &mut Ctx) {
    let mut rng = Rng::new(31);
    for &size in &[128.0, 64.0, 1.0, 1024.0] {
        let g = Grid::new(size).unwrap();
        for k in 0..c.n(4000) {
            // whole multiples of the size, just below and above them, and anywhere
            let base = (rng.below(200) as f64 - 100.0) * size;
            let x = match k % 4 {
                0 => base,
                1 => base - size * 1e-9,
                2 => base + rng.range(0.0, size),
                _ => rng.range(-1.0e5, 1.0e5),
            };
            let z = rng.range(-3.0e4, 3.0e4);
            let id = g.cell_of(Vec3::new(x, rng.range(-50.0, 300.0), z));
            // the reference: the largest whole i with i * size <= x (powers of two: exact products)
            let want = |v: f64| -> i32 {
                let mut i = (v / size) as i64 - 2;
                while ((i + 1) as f64) * size <= v {
                    i += 1;
                }
                i as i32
            };
            c.check(id == CellId::new(want(x), want(z)), || format!("cell_of({x}, {z}) at {size} = {id:?}"));
            let o = g.origin(id);
            c.check(o.x <= x && x < o.x + size && o.z <= z && z < o.z + size && o.y == 0.0, || format!("origin of {id:?} = {o:?} for {x}, {z}"));
            c.check(g.distance_sq(id, Vec3::new(x, 0.0, z)) == 0.0, || format!("distance inside {id:?}"));
        }
        // distance and cells_within against a walk over a window of cells
        for _ in 0..c.n(300) {
            let p = Vec3::new(rng.range(-2000.0, 2000.0), 0.0, rng.range(-2000.0, 2000.0));
            let r = rng.range(0.0, 5.0 * size);
            let got = g.cells_within(p, r);
            let mut want = Vec::new();
            let lo = g.cell_of(Vec3::new(p.x - r - size, 0.0, p.z - r - size));
            let hi = g.cell_of(Vec3::new(p.x + r + size, 0.0, p.z + r + size));
            for x in lo.x..=hi.x {
                for z in lo.z..=hi.z {
                    let id = CellId::new(x, z);
                    // (the square's far edge as one number, x0 + size: the distance to it, rounded once)
                    let (x0, z0) = (x as f64 * size, z as f64 * size);
                    let (x1, z1) = (x0 + size, z0 + size);
                    let dx = if p.x < x0 { x0 - p.x } else if p.x > x1 { p.x - x1 } else { 0.0 };
                    let dz = if p.z < z0 { z0 - p.z } else if p.z > z1 { p.z - z1 } else { 0.0 };
                    let d2 = dx * dx + dz * dz;
                    c.check(g.distance_sq(id, p) == d2, || format!("distance_sq({id:?}, {p:?})"));
                    if d2 <= r * r {
                        want.push(id);
                    }
                }
            }
            c.check(got == want, || format!("cells_within({p:?}, {r}) at {size}: {} cells, want {}", got.len(), want.len()));
        }
    }
    c.check(Grid::new(0.0).is_none() && Grid::new(f64::NAN).is_none() && Grid::new(-1.0).is_none(), || String::from("Grid::new refuses no size"));
    let g = Grid::default();
    c.check(g.cell_of(Vec3::new(1e300, 0.0, -1e300)) == CellId::new(i32::MAX, i32::MIN), || String::from("cell_of far away clamps"));
    for id in [CellId::new(0, 0), CellId::new(-1, 7), CellId::new(i32::MIN, i32::MAX), CellId::new(123456, -98765)] {
        c.check(CellId::from_key(id.key()) == id, || format!("key of {id:?}"));
    }
}

// ---------------------------------------------------------------- origin

fn round_away(v: f64) -> f64 {
    // the nearest whole number, halves away from zero, by integers
    let t = v as i64;
    let f = v - t as f64;
    (if f >= 0.5 { t + 1 } else if f <= -0.5 { t - 1 } else { t }) as f64
}

fn origin(c: &mut Ctx) {
    let mut rng = Rng::new(32);
    for &step in &[512.0, 64.0, 128.0] {
        let mut o = Origin::new(step);
        let mut at = [0.0f64; 3];
        let mut eye = Vec3::ZERO;
        let mut moves = 0u64;
        for _ in 0..c.n(20000) {
            eye = eye + Vec3::new(rng.range(-9.0, 9.0), rng.range(-1.0, 1.0), rng.range(-9.0, 9.0));
            if rng.below(500) == 0 {
                eye = Vec3::new(rng.range(-1e5, 1e5), rng.range(-100.0, 400.0), rng.range(-1e5, 1e5));
            }
            let e = [eye.x, eye.y, eye.z];
            let far = (0..3).any(|k| (e[k] - at[k]).abs() > step);
            let before = at;
            if far {
                at = [round_away(e[0] / step) * step, round_away(e[1] / step) * step, round_away(e[2] / step) * step];
                if at != before {
                    moves += 1;
                }
            }
            let r = o.update(eye);
            c.check(r.is_some() == far, || format!("Origin::update({eye:?}) at {before:?} step {step}: {r:?}"));
            if let Some(r) = r {
                c.check(r.from == Vec3::from(before) && r.to == Vec3::from(at), || format!("rebase {r:?}, want {before:?} -> {at:?}"));
            }
            c.check(o.at() == Vec3::from(at), || format!("Origin at {:?}, want {at:?}", o.at()));
            // the eye relative to it is within a step on each axis, and a multiple of the step relative to it is exact
            let rel = o.relative(eye);
            c.check((0..3).all(|k| (rel[k] as f64).abs() <= step * 1.0001), || format!("relative eye {rel:?}"));
            let m = Vec3::new(o.at().x + 3.0 * step, o.at().y - step, o.at().z + 128.0);
            c.check(o.relative(m) == [(3.0 * step) as f32, -step as f32, 128.0], || String::from("relative of whole steps"));
        }
        c.check(o.rebases() == moves, || format!("rebases {} want {moves}", o.rebases()));
    }
    let mut o = Origin::new(0.25);
    c.check(o.step() == game::cells::ORIGIN_STEP, || String::from("a step below 1 is refused"));
    c.check(o.update(Vec3::new(f64::NAN, 0.0, 0.0)).is_none(), || String::from("an eye that is not finite moves nothing"));
}

// ---------------------------------------------------------------- format

/// a random cell: meshes (one past 65536 vertices with large), instances, mesh and box colliders
pub(crate) fn random_cell(rng: &mut Rng, id: CellId, size: f64, large: bool) -> CellData {
    let mut cell = CellData::new(id, size);
    let nm = 1 + rng.below(3);
    for m in 0..nm {
        let nv = if large && m == 0 { 65_600 } else { 3 + rng.below(40) };
        let mut mesh = CellMesh::default();
        for _ in 0..nv {
            mesh.positions.push([rng.range(-10.0, 140.0) as f32, rng.range(-5.0, 30.0) as f32, rng.range(-10.0, 140.0) as f32]);
            mesh.normals.push([rng.range(-1.0, 1.0) as f32, rng.range(-1.0, 1.0) as f32, rng.range(-1.0, 1.0) as f32]);
            mesh.uvs.push([rng.range(-4.0, 4.0) as f32, rng.range(-4.0, 4.0) as f32]);
        }
        for _ in 0..(1 + rng.below(30)) * 3 {
            mesh.indices.push(rng.below(nv) as u32);
        }
        cell.meshes.push(mesh);
    }
    for _ in 0..rng.below(6) {
        let q = Quat::from_yaw_pitch(rng.range(-3.0, 3.0), rng.range(-1.0, 1.0)).to_f32();
        cell.instances.push(CellInstance { mesh: rng.below(nm) as u32, material: rng.below(7) as u32, pos: [rng.range(0.0, size), rng.range(-2.0, 9.0), rng.range(0.0, size)], rot: q,
                                           scale: [1.0, rng.range(0.5, 2.0) as f32, 1.0] });
    }
    for k in 0..rng.below(4) {
        let q = Quat::from_yaw_pitch(rng.range(-3.0, 3.0), 0.0);
        let shape = if k % 2 == 0 {
            let nv = 3 + rng.below(20);
            let positions: Vec<[f32; 3]> = (0..nv).map(|_| [rng.range(0.0, 64.0) as f32, rng.range(0.0, 8.0) as f32, rng.range(0.0, 64.0) as f32]).collect();
            let nt = 1 + rng.below(12);
            let indices: Vec<u32> = (0..nt * 3).map(|_| rng.below(nv) as u32).collect();
            let flags = if rng.below(2) == 0 { (0..nt).map(|_| rng.below(64) as u8).collect() } else { Vec::new() };
            ColliderShape::Mesh { positions, indices, flags }
        } else {
            ColliderShape::Box { half: [rng.range(0.1, 3.0), rng.range(0.1, 3.0), rng.range(0.1, 3.0)] }
        };
        cell.colliders.push(CellCollider { pos: [rng.range(0.0, size), 0.0, rng.range(0.0, size)], rot: [q.x, q.y, q.z, q.w], layers: 1 + rng.below(4) as u32, shape });
    }
    cell
}

fn random_pack(rng: &mut Rng) -> Pack {
    let mut p = Pack::new(128.0);
    for x in -2..3 {
        for z in -1..2 {
            if rng.below(4) != 0 {
                let mut k = game::cellfile::CellCounts::default();
                k.instances = rng.below(100) as u32;
                k.triangles = rng.below(100000) as u64;
                p.cells.push(PackCell { id: CellId::new(x, z), bytes: rng.below(1 << 20) as u64, counts: k, bounds: ([0.0, -1.0, 0.0], [128.0, 20.0, 128.0]) });
            }
        }
    }
    for i in 0..rng.below(5) {
        p.textures.push(PackTexture { name: format!("tex_{i}-a"), srgb: i % 2 == 0 });
    }
    for i in 0..1 + rng.below(4) {
        let mut m = PackMaterial::color(&format!("Stoff {i} ä"), [0.5, 0.25, 0.125, 1.0]);
        m.alpha = [AlphaMode::Opaque, AlphaMode::Mask, AlphaMode::Blend][i % 3];
        m.double_sided = i % 2 == 1;
        if !p.textures.is_empty() {
            m.base_color_texture = TexSlot::linear(rng.below(p.textures.len()) as u32);
            m.normal_texture = TexSlot { texture: 0, sampling: 1 | 2 << 2 | 16 };
        }
        p.materials.push(m);
    }
    p
}

/// decode of a broken file: an error (a panic would end the program: that is the failure this catches)
fn refused_cell(b: &[u8]) -> bool {
    CellData::decode(b).is_err()
}

fn format(c: &mut Ctx) {
    let mut rng = Rng::new(33);
    // ---- round trips
    for k in 0..c.n(60) {
        let id = CellId::new(rng.below(20) as i32 - 10, rng.below(20) as i32 - 10);
        let cell = random_cell(&mut rng, id, 128.0, k == 0);
        let bytes = cell.encode();
        c.check(cell.encode() == bytes, || String::from("encode is not the same twice"));
        match CellData::decode(&bytes) {
            Ok(back) => {
                c.check(back == cell, || format!("cell {k}: read back differs"));
            }
            Err(e) => {
                c.check(false, || format!("cell {k}: refused its own file: {e}"));
            }
        }
        let head = game::cellfile::CellHeader::read(&bytes);
        c.check(head.as_ref().is_ok_and(|h| h.counts == cell.counts() && h.id == id && h.bounds == cell.bounds()), || format!("cell {k}: header {head:?}"));
    }
    for k in 0..c.n(40) {
        let p = random_pack(&mut rng);
        let b = p.encode();
        c.check(Pack::decode(&b).as_ref() == Ok(&p), || format!("pack {k}: read back differs"));
    }
    // ---- a small cell: every truncation, every bit flipped once
    let mut small = random_cell(&mut Rng::new(7), CellId::new(3, -2), 64.0, false);
    small.meshes.truncate(1);
    small.meshes[0].indices.truncate(6);
    small.instances.truncate(2);
    let b = small.encode();
    let mut ok = true;
    for n in 0..b.len() {
        if !refused_cell(&b[..n]) {
            ok = false;
        }
    }
    c.check(ok, || format!("a truncation of a {} byte cell was taken", b.len()));
    let mut taken = 0;
    for bit in 0..b.len() * 8 {
        let mut f = b.clone();
        f[bit / 8] ^= 1 << (bit % 8);
        if !refused_cell(&f) {
            taken += 1;
        }
    }
    c.check(taken == 0, || format!("{taken} of {} single flipped bits were taken", b.len() * 8));
    // the same for a pack
    let pb = random_pack(&mut Rng::new(9)).encode();
    let mut bad = 0;
    for n in 0..pb.len() {
        if Pack::decode(&pb[..n]).is_ok() {
            bad += 1;
        }
    }
    for bit in 0..pb.len() * 8 {
        let mut f = pb.clone();
        f[bit / 8] ^= 1 << (bit % 8);
        if Pack::decode(&f).is_ok() {
            bad += 1;
        }
    }
    c.check(bad == 0, || format!("a pack: {bad} broken files taken"));
    // ---- forged numbers with a correct hash: counts, lengths, indices; refused without a large allocation
    let reseal = |f: &mut Vec<u8>, at: usize| {
        let h = file_hash(f, at);
        f[at..at + 8].copy_from_slice(&h.to_le_bytes());
    };
    let mut refused = 0;
    let mut tried = 0;
    let body = CELL_HEADER;
    for _ in 0..c.n(3000) {
        let mut f = b.clone();
        let at = body + rng.below(b.len() - body);
        let v: u32 = match rng.below(4) {
            0 => u32::MAX,
            1 => 1 << 27,
            2 => rng.next_u64() as u32,
            _ => (u32::from_le_bytes([f[at & !3], f[(at & !3) + 1], f[(at & !3) + 2], f[(at & !3) + 3]])).wrapping_add(1),
        };
        let w = at & !3;
        if w + 4 > f.len() {
            continue;
        }
        f[w..w + 4].copy_from_slice(&v.to_le_bytes());
        reseal(&mut f, CELL_HASH_AT);
        tried += 1;
        match CellData::decode(&f) {
            Err(_) => refused += 1,
            // (a word inside a float may still make a valid cell: then it must be a different one, read whole)
            Ok(x) => {
                c.check(x.encode().len() == f.len() || x != small, || String::from("a forged file read as the original"));
            }
        }
    }
    c.check(refused * 2 > tried, || format!("forged words: only {refused} of {tried} refused"));
    // random bodies behind a valid header
    for _ in 0..c.n(2000) {
        let mut f = b[..body].to_vec();
        let n = rng.below(400);
        for _ in 0..n {
            f.push(rng.next_u64() as u8);
        }
        f[32..40].copy_from_slice(&(n as u64).to_le_bytes());
        reseal(&mut f, CELL_HASH_AT);
        let _ = CellData::decode(&f);
        let mut g = pb[..64.min(pb.len())].to_vec();
        for _ in 0..n {
            g.push(rng.next_u64() as u8);
        }
        if g.len() >= 64 {
            g[24..32].copy_from_slice(&(n as u64).to_le_bytes());
            reseal(&mut g, PACK_HASH_AT);
            let _ = Pack::decode(&g);
        }
    }
    c.check(CellData::decode(b"JFCELL\r\n").is_err() && CellData::decode(&[]).is_err() && Pack::decode(b"x").is_err(), || String::from("short files"));
    let mut v = b.clone();
    v[8] = 2;
    reseal(&mut v, CELL_HASH_AT);
    c.check(matches!(CellData::decode(&v), Err(FormatError::Version(_))), || String::from("another version"));
    // names: no paths
    for (n, ok) in [("brick_albedo", true), ("a-b_9", true), ("", false), ("../x", false), ("A", false), ("x/y", false), ("x.ktx2", false)] {
        c.check(game::cellfile::name_ok(n) == ok, || format!("name_ok({n})"));
    }
    let mut p = random_pack(&mut Rng::new(11));
    p.textures.push(PackTexture { name: String::from("../../secret"), srgb: false });
    c.check(Pack::decode(&p.encode()).is_err(), || String::from("a texture name with a path is taken"));
}

// ---------------------------------------------------------------- the streamer

/// a cell of the streamer test: a box collider and a mesh of 2 triangles at its corner
fn tiny_cell(id: CellId, size: f64) -> CellData {
    let mut c = CellData::new(id, size);
    c.meshes.push(CellMesh { positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0]], normals: vec![[0.0, 1.0, 0.0]; 4], uvs: vec![[0.0; 2]; 4],
                             indices: vec![0, 2, 1, 1, 2, 3] });
    c.instances.push(CellInstance { mesh: 0, material: 0, pos: [1.0, 0.0, 1.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
    c.colliders.push(CellCollider { pos: [size / 2.0, -0.5, size / 2.0], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: ColliderShape::Box { half: [size / 2.0, 0.5, size / 2.0] } });
    c
}

/// the cells of a world into mem://DIR/NAME/cells/ and its pack -> the pack
pub(crate) fn write_world(name: &str, cells: &[CellData], size: f64) -> Pack {
    let mut pack = Pack::new(size);
    pack.materials.push(PackMaterial::color("grau", [0.5, 0.5, 0.5, 1.0]));
    let mut sorted: Vec<&CellData> = cells.iter().collect();
    sorted.sort_by_key(|c| c.id);
    for cell in sorted {
        let b = cell.encode();
        plat::write_file(&format!("{DIR}{name}/{}", cell_path(cell.id)), &b);
        pack.cells.push(PackCell { id: cell.id, bytes: b.len() as u64, counts: cell.counts(), bounds: cell.bounds() });
    }
    plat::write_file(&format!("{DIR}{name}/world.pack"), &pack.encode());
    pack
}

/// the streamer's rules written out over every listed cell (brute force), the decodes finishing in the update they start
struct Model {
    p: StreamParams,
    size: f64,
    listed: Vec<CellId>,
    /// cell -> (state 0 ready / 1 live, nearest)
    held: BTreeMap<CellId, (u8, f64)>,
    tris: BTreeMap<CellId, u64>,
}

impl Model {
    fn d2(&self, id: CellId, foci: &[Vec3]) -> f64 {
        let mut best = f64::INFINITY;
        for p in foci {
            let (x0, z0) = (id.x as f64 * self.size, id.z as f64 * self.size);
            let (x1, z1) = (x0 + self.size, z0 + self.size);
            let dx = if p.x < x0 { x0 - p.x } else if p.x > x1 { p.x - x1 } else { 0.0 };
            let dz = if p.z < z0 { z0 - p.z } else if p.z > z1 { p.z - z1 } else { 0.0 };
            let d = dx * dx + dz * dz;
            if d < best {
                best = d;
            }
        }
        best
    }

    fn update(&mut self, foci: &[Vec3]) -> Vec<CellEvent> {
        let mut out = Vec::new();
        let (l2, u2) = (self.p.load_radius * self.p.load_radius, self.p.unload_radius * self.p.unload_radius);
        let ids: Vec<CellId> = self.held.keys().copied().collect();
        for id in ids {
            let d = self.d2(id, foci);
            if d > u2 {
                let (s, _) = self.held.remove(&id).unwrap();
                if s == 1 {
                    out.push(CellEvent::Hide(id));
                }
            } else {
                self.held.get_mut(&id).unwrap().1 = d;
            }
        }
        let mut want: Vec<(f64, CellId)> = self.listed.iter().filter(|id| !self.held.contains_key(id)).map(|&id| (self.d2(id, foci), id)).filter(|w| w.0 <= l2).collect();
        want.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for &(d, id) in want.iter().take(self.p.requests_per_update as usize) {
            self.held.insert(id, (0, d));
        }
        let mut ready: Vec<(f64, CellId)> = self.held.iter().filter(|(_, v)| v.0 == 0).map(|(&id, v)| (v.1, id)).collect();
        ready.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let (mut n, mut t) = (0u32, 0u64);
        for (_, id) in ready {
            let k = self.tris[&id];
            if n > 0 && (n >= self.p.shows_per_update || t + k > self.p.show_triangles) {
                break;
            }
            self.held.get_mut(&id).unwrap().0 = 1;
            out.push(CellEvent::Show(id));
            n += 1;
            t += k;
        }
        out
    }
}

fn streamer(c: &mut Ctx) {
    let size = 64.0;
    let mut cells = Vec::new();
    let mut rng = Rng::new(34);
    for x in -6..6 {
        for z in -6..6 {
            // a few holes: cells the pack does not list
            if (x * 7 + z * 3) % 11 != 5 {
                cells.push(tiny_cell(CellId::new(x, z), size));
            }
        }
    }
    let pack = write_world("s", &cells, size);
    let p = StreamParams { load_radius: 100.0, unload_radius: 170.0, requests_per_update: 3, shows_per_update: 2, show_triangles: 12 };
    let mut s = Streamer::new(&pack, &format!("{DIR}s"), p, Loading::Frames { budget_us: u64::MAX });
    let mut m = Model { p, size, listed: pack.cells.iter().map(|c| c.id).collect(), held: BTreeMap::new(), tris: pack.cells.iter().map(|c| (c.id, c.counts.instance_triangles + c.counts.collision_triangles)).collect() };
    // two focus points walking about
    let mut a = Vec3::new(10.0, 0.0, 10.0);
    let mut b = Vec3::new(-200.0, 0.0, 150.0);
    let (mut events, mut differ) = (0usize, 0usize);
    let mut world = World::new();
    let mut col = CellColliders::new();
    for k in 0..c.n(1500) {
        a = a + Vec3::new(rng.range(-6.0, 9.0), 0.0, rng.range(-7.0, 7.0));
        b = b + Vec3::new(rng.range(-5.0, 5.0), 0.0, rng.range(-8.0, 6.0));
        if k % 400 == 399 {
            a = Vec3::new(rng.range(-300.0, 300.0), 0.0, rng.range(-300.0, 300.0));
        }
        let foci: Vec<Vec3> = if k % 3 == 0 { vec![a] } else { vec![a, b] };
        let got = s.update(&foci);
        let want = m.update(&foci);
        events += got.len();
        if got != want {
            differ += 1;
            if differ <= 3 {
                c.check(false, || format!("update {k}: events {got:?}, the model's {want:?}"));
            }
        }
        for e in &got {
            col.apply(e, &s, &mut world);
        }
        // nothing live beyond the unload radius; the colliders are those of the live cells
        let u2 = p.unload_radius * p.unload_radius;
        let live = s.live();
        c.check(live.iter().all(|id| foci.iter().any(|f| s.grid().distance_sq(*id, *f) <= u2)), || format!("update {k}: a live cell beyond the unload radius"));
        c.check(col.cells() == live, || format!("update {k}: colliders of {} cells, {} live", col.cells().len(), live.len()));
        c.check(world.len() == live.len(), || format!("update {k}: {} bodies for {} live cells", world.len(), live.len()));
    }
    c.check(differ == 0, || format!("{differ} updates differ from the model ({events} events)"));
    // at rest: exactly the listed cells within the load radius are live
    let rest = [Vec3::new(30.0, 0.0, -20.0)];
    for _ in 0..40 {
        let ev = s.update(&rest);
        for e in &ev {
            col.apply(e, &s, &mut world);
        }
    }
    let mut want: Vec<CellId> = pack.cells.iter().map(|c| c.id).filter(|id| s.grid().distance_sq(*id, rest[0]) <= p.load_radius * p.load_radius).collect();
    want.sort();
    c.check(s.live() == want, || format!("at rest: {:?} live, want {:?}", s.live(), want));
    c.check(s.ready_around(rest[0], p.load_radius) && !s.ready_around(rest[0], p.unload_radius + 64.0), || String::from("ready_around"));
    let st = s.stats();
    c.check(st.failed == 0 && st.loading == 0 && st.ready == 0 && st.live as usize == want.len(), || format!("stats {st:?}"));
    // the hysteresis: walking to and fro by 60 m (less than unload - load) loads what each end wants once (the first round
    // trip), then nothing more is loaded or dropped
    let ends = [Vec3::new(60.0, 0.0, -20.0), Vec3::new(0.0, 0.0, -20.0)];
    let first: usize = (0..4).map(|k| s.update(&[ends[k % 2]]).len()).sum();
    let mut n = 0;
    for k in 0..200 {
        n += s.update(&[ends[k % 2]]).len();
    }
    c.check(n == 0 && first > 0, || format!("to and fro over 60 m: {first} events in the first round trip, {n} after it (hysteresis)"));
    // threads: the same walk with Loading::Background ends with the same live set; a broken cell fails once
    let mut bad = cells.iter().find(|x| x.id == CellId::new(1, 1)).unwrap().encode();
    let at = bad.len() - 3;
    bad[at] ^= 0x40;
    let pack2 = write_world("t", &cells, size);
    plat::write_file(&format!("{DIR}t/{}", cell_path(CellId::new(1, 1))), &bad);
    let mut t = Streamer::new(&pack2, &format!("{DIR}t"), p, Loading::Background);
    let spot = [Vec3::new(70.0, 0.0, 70.0)];
    let mut failed = Vec::new();
    for _ in 0..60 {
        for e in t.update(&spot) {
            if let CellEvent::Failed(id, why) = e {
                failed.push((id, why));
            }
        }
        if !t.wait_loaded(10_000_000) {
            c.check(false, || String::from("Background: the cells did not load within 10 s"));
            break;
        }
    }
    let mut want: Vec<CellId> = pack2.cells.iter().map(|c| c.id).filter(|id| t.grid().distance_sq(*id, spot[0]) <= p.load_radius * p.load_radius && *id != CellId::new(1, 1)).collect();
    want.sort();
    c.check(t.live() == want, || format!("Background: {:?} live, want {:?}", t.live(), want));
    c.check(failed.len() == 1 && failed[0].0 == CellId::new(1, 1) && t.state(CellId::new(1, 1)) == Some(CellState::Failed), || format!("the broken cell: {failed:?}"));
    c.check(!t.ready_around(spot[0], 10.0), || String::from("ready_around with a failed cell"));
    out(&format!("  cells: streamer {events} events over the walk, the model's; Background {} cells live\n", t.live().len()));
}

// ---------------------------------------------------------------- the walker

/// the test landscape in cells of `size` metres: each a mesh collider with the active edges of the whole surface, and
/// crates (boxes) at fixed places, each in the cell of its centre; and the same as one mesh with the crates
pub(crate) struct Land {
    pub(crate) cells: Vec<CellData>,
    whole: TriMesh,
    crates: Vec<(Vec3, Vec3, f64)>,
}

pub(crate) fn land(n: usize, size: usize) -> Land {
    let mut l = geom::height::Landscape::new(5);
    l.size = (n * size) as f64;
    let hf = l.generate().unwrap();
    let side = n * size;
    // the whole surface in world coordinates (whole metres: exact in f32)
    let whole_mesh = hf.mesh(0, 0, side, side).unwrap();
    let wp: Vec<[f32; 3]> = whole_mesh.positions.iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect();
    let flags = physics::active_edge_flags(&wp, &whole_mesh.indices, physics::ACTIVE_EDGE_COS).unwrap();
    let whole = TriMesh::new(&wp, &whole_mesh.indices).unwrap();
    // crates: some near the borders, a step high, some higher (walls)
    let mut crates = Vec::new();
    let mut rng = Rng::new(35);
    for k in 0..60 {
        let x = if k % 3 == 0 { (rng.below(n - 1) + 1) as f64 * size as f64 + rng.range(-1.5, 1.5) } else { rng.range(20.0, side as f64 - 20.0) };
        let z = rng.range(20.0, side as f64 - 20.0);
        let half = Vec3::new(rng.range(0.4, 1.5), if k % 2 == 0 { 0.15 } else { rng.range(0.4, 1.5) }, rng.range(0.4, 1.5));
        let y = hf.height(x, z);
        crates.push((Vec3::new(x, y + half.y - 0.05, z), half, rng.range(-1.0, 1.0)));
    }
    let mut cells = Vec::new();
    for cz in 0..n {
        for cx in 0..n {
            let id = CellId::new(cx as i32, cz as i32);
            let mut cell = CellData::new(id, size as f64);
            let (i0, j0) = (cx * size, cz * size);
            let m = hf.mesh(i0, j0, i0 + size, j0 + size).unwrap();
            let o = [(cx * size) as f64, 0.0, (cz * size) as f64];
            let positions: Vec<[f32; 3]> = m.positions.iter().map(|p| [(p.x - o[0]) as f32, p.y as f32, (p.z - o[2]) as f32]).collect();
            // this cell's triangles are the whole surface's of rows j0 .. j0 + size, columns i0 .. i0 + size
            let mut cf = Vec::with_capacity(size * size * 2);
            for j in 0..size {
                for i in 0..size {
                    let t = 2 * ((j0 + j) * side + i0 + i);
                    cf.push(flags[t]);
                    cf.push(flags[t + 1]);
                }
            }
            cell.colliders.push(CellCollider { pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: ColliderShape::Mesh { positions, indices: m.indices.clone(), flags: cf } });
            for (ctr, half, yaw) in &crates {
                if Grid::new(size as f64).unwrap().cell_of(*ctr) == id {
                    let q = Quat::from_yaw_pitch(*yaw, 0.0);
                    cell.colliders.push(CellCollider { pos: [ctr.x - o[0], ctr.y, ctr.z - o[2]], rot: [q.x, q.y, q.z, q.w], layers: 2, shape: ColliderShape::Box { half: [half.x, half.y, half.z] } });
                }
            }
            cells.push(cell);
        }
    }
    Land { cells, whole, crates }
}

/// the walk's input at tick k: a heading that turns, running, a jump now and then
pub(crate) fn walk_input(k: usize) -> CharacterInput {
    let yaw = 0.3 + 0.9 * physics::math::sin(k as f64 * 0.004) + 0.25 * physics::math::sin(k as f64 * 0.031);
    let (s, co) = physics::math::sincos(yaw);
    CharacterInput { wish: Vec3::new(s, 0.0, co), run: k % 700 < 600, jump: k % 173 == 0, crouch: k % 900 > 860 }
}

fn walker(c: &mut Ctx) {
    let (n, size) = (8usize, 64usize);
    let t0 = plat::time_us();
    let l = land(n, size);
    let t1 = plat::time_us();
    let pack = write_world("w", &l.cells, size as f64);
    let ctl = CharacterController::new(CharacterParams::default());
    let dt = 1.0 / 60.0;
    let start = Vec3::new(60.0, 300.0, 70.0);
    // A: streamed; the cells within 80 m are loaded, beyond 140 m dropped; the origin moves in steps of 64 m
    let p = StreamParams { load_radius: 80.0, unload_radius: 140.0, requests_per_update: 4, shows_per_update: 4, show_triangles: u64::MAX };
    let mut s = Streamer::new(&pack, &format!("{DIR}w"), p, Loading::Frames { budget_us: u64::MAX });
    let mut wa = World::new();
    let mut col = CellColliders::new();
    let mut origin = Origin::new(64.0);
    // B: every cell at once, in the order of their ids
    let mut wb = World::new();
    let mut all = CellColliders::new();
    let mut cells_b = Vec::new();
    for cd in &l.cells {
        let cell = game::cells::Cell::build(cd.clone(), 0).unwrap();
        all.add(cd.id, &cell, &mut wb);
        cells_b.push(cell);
    }
    // C: one mesh of the whole landscape and the crates in the world's frame
    let mut wc = World::new();
    wc.add(Shape::mesh(l.whole.clone()), Iso::IDENTITY);
    for (ctr, half, yaw) in &l.crates {
        let id = wc.add_with_layers(Shape::cuboid(*half), Iso::new(*ctr, Quat::from_yaw_pitch(*yaw, 0.0)), 2);
        let _ = id;
    }
    let mut sa = CharacterState::new(start);
    let (mut sb, mut sc) = (sa, sa);
    let (mut shown, mut hidden, mut waits) = (0usize, 0usize, 0usize);
    let mut same = true;
    let (mut worst_c, mut worst_tick) = (0.0f64, 0usize);
    let mut cells_seen = Vec::new();
    let ticks = c.n(2400).max(600);
    for k in 0..ticks {
        // the streamer, until the cells around the figure are live (with Frames and no limit: at once, or within a few
        // updates of the budget)
        let mut tries = 0;
        loop {
            for e in s.update(&[sa.position]) {
                match &e {
                    CellEvent::Show(_) => shown += 1,
                    CellEvent::Hide(_) => hidden += 1,
                    CellEvent::Failed(id, why) => {
                        c.check(false, || format!("cell {id:?} failed: {why}"));
                    }
                }
                col.apply(&e, &s, &mut wa);
            }
            if s.ready_around(sa.position, 8.0) || tries > 50 {
                break;
            }
            tries += 1;
            waits += 1;
        }
        origin.update(sa.position + Vec3::new(0.0, 1.6, 0.0));
        let inp = walk_input(k);
        sa = ctl.step(&sa, &wa, &Filter::ALL, &inp, dt).0;
        sb = ctl.step(&sb, &wb, &Filter::ALL, &inp, dt).0;
        sc = ctl.step(&sc, &wc, &Filter::ALL, &inp, dt).0;
        let bits = |v: Vec3| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()];
        if same && (bits(sa.position) != bits(sb.position) || bits(sa.velocity) != bits(sb.velocity) || sa.grounded != sb.grounded) {
            same = false;
            let (pa, pb) = (sa.position, sb.position);
            c.check(false, || format!("tick {k}: streamed {pa:?}, every cell {pb:?}"));
        }
        let d = (sa.position - sc.position).length();
        if d > worst_c {
            worst_c = d;
            worst_tick = k;
        }
        let cell = Grid::new(size as f64).unwrap().cell_of(sa.position);
        if cells_seen.last() != Some(&cell) {
            cells_seen.push(cell);
        }
    }
    let t2 = plat::time_us();
    let travelled = (sa.position - start).length();
    c.check(same, || String::from("the streamed walk is not the walk in one world of every cell"));
    c.check(sa.position.y > 50.0 && sa.position.is_finite(), || format!("the figure fell: {:?}", sa.position));
    c.check(cells_seen.len() >= 6, || format!("the walk crossed {} cells", cells_seen.len()));
    c.check(hidden >= 4 && origin.rebases() >= 4, || format!("cells hidden {hidden}, rebases {}", origin.rebases()));
    // against one mesh: the cells' vertices are relative to their corner and the world's mesh is one tree; the hits are
    // the same within the rounding of the frames (1e-9 m) unless a branch of the controller turns on a last bit.  In a walk of
    // 40 s that is the rule, not the exception: of 60 walks 41 parted, by 4.6 mm at most (before the physics of 2026-12-23
    // 36, by 8.6 mm), and the figure goes on beside its other self
    c.check(worst_c < 0.01, || format!("against one mesh of the whole landscape: {worst_c:.3e} m apart at tick {worst_tick}"));
    out(&format!(
        "  cells: walker {ticks} ticks over {} cells ({travelled:.0} m), {shown} shown, {hidden} hidden, {} rebases, {waits} waits; the same bits as every cell at once; one mesh: {worst_c:.2e} m at most (tick {worst_tick}); landscape {} ms, walk {} ms\n",
        cells_seen.len(),
        origin.rebases(),
        (t1 - t0) / 1000,
        (t2 - t1) / 1000
    ));
    // the borders' edges: flat in the cells as in the whole (a cell with its own edges has them open, active)
    let own = TriMesh::new(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], &[0, 2, 1]).unwrap();
    c.check(own.edge_flags(0) == Some(0x3f), || String::from("an open triangle's edges are active"));
    if let (Some(cell), game::cellfile::ColliderShape::Mesh { .. }) = (cells_b.first(), &l.cells[0].colliders[0].shape) {
        if let Shape::Mesh(m) = &cell.bodies[0].shape {
            // a triangle at the cell's east border (column size - 1, row 3): its edge there is flat (0 bits on it)
            let t = (2 * (3 * size + size - 1)) as u32;
            let (a, b) = (m.edge_flags(t), m.edge_flags(t + 1));
            let whole = l.whole.edge_flags(2 * (3 * (n * size) + size - 1) as u32);
            c.check(a == whole && a.is_some() && b.is_some(), || format!("a border triangle's flags {a:?}, the whole mesh's {whole:?}"));
        }
    }
}

/// (gametest --cellsum) the streamed walk of the group as one number: FNV-1a over the bits of the figure's position and
/// velocity every tick and of the events' cells; the same on every target
pub fn checksum() -> (u64, usize) {
    let (n, size) = (8usize, 64usize);
    let l = land(n, size);
    let pack = write_world("sum", &l.cells, size as f64);
    let ctl = CharacterController::new(CharacterParams::default());
    let p = StreamParams { load_radius: 80.0, unload_radius: 140.0, requests_per_update: 4, shows_per_update: 4, show_triangles: u64::MAX };
    let mut s = Streamer::new(&pack, &format!("{DIR}sum"), p, Loading::Frames { budget_us: u64::MAX });
    let mut world = World::new();
    let mut col = CellColliders::new();
    let mut origin = Origin::new(64.0);
    let mut st = CharacterState::new(Vec3::new(60.0, 300.0, 70.0));
    let (mut h, mut values) = (0xcbf2_9ce4_8422_2325u64, 0usize);
    let mut put = |v: u64| {
        h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3);
        values += 1;
    };
    for k in 0..2400 {
        for _ in 0..50 {
            for e in s.update(&[st.position]) {
                if let CellEvent::Show(id) | CellEvent::Hide(id) = &e {
                    put(id.key());
                }
                col.apply(&e, &s, &mut world);
            }
            if s.ready_around(st.position, 8.0) {
                break;
            }
        }
        if let Some(r) = origin.update(st.position) {
            put(r.to.x.to_bits() ^ r.to.z.to_bits().rotate_left(17));
        }
        st = ctl.step(&st, &world, &Filter::ALL, &walk_input(k), 1.0 / 60.0).0;
        for v in [st.position.x, st.position.y, st.position.z, st.velocity.x, st.velocity.y, st.velocity.z] {
            put(v.to_bits());
        }
    }
    (h, values)
}

// ---------------------------------------------------------------- rigid bodies

fn sim(c: &mut Ctx) {
    let (n, size) = (4usize, 32usize);
    let l = land(n, size);
    let built: Vec<game::cells::Cell> = l.cells.iter().map(|cd| game::cells::Cell::build(cd.clone(), 0).unwrap()).collect();
    // two simulations of the same boxes falling onto cell (1, 1); in the second the far cells come and go
    let make = || {
        let mut sim = Simulation::new();
        let mut col = CellColliders::new();
        col.add(built[5].data.id, &built[5], &mut sim);
        let mut boxes = Vec::new();
        for k in 0..6 {
            let x = 40.0 + 3.0 * (k % 3) as f64;
            let z = 44.0 + 3.0 * (k / 3) as f64;
            let rb = RigidBody::dynamic(Shape::cuboid(Vec3::new(0.4, 0.3, 0.5)), Iso::new(Vec3::new(x, 140.0 + k as f64, z), Quat::from_yaw_pitch(0.3 * k as f64, 0.2)));
            boxes.push(sim.add(rb).unwrap());
        }
        (sim, col, boxes)
    };
    let (mut s1, _c1, b1) = make();
    let (mut s2, mut c2, b2) = make();
    let far = [0usize, 3, 12, 15];
    for k in 0..c.n(900).max(300) {
        if k % 37 == 0 {
            let cell = &built[far[(k / 37) % far.len()]];
            if c2.bodies(cell.data.id).is_empty() {
                c2.add(cell.data.id, cell, &mut s2);
            } else {
                c2.remove(cell.data.id, &mut s2);
            }
        }
        s1.step(1.0 / 60.0);
        s2.step(1.0 / 60.0);
    }
    let mut same = true;
    for (a, b) in b1.iter().zip(&b2) {
        let (ia, ib) = (s1.iso(*a).unwrap(), s2.iso(*b).unwrap());
        let (va, vb) = (s1.velocity(*a).unwrap(), s2.velocity(*b).unwrap());
        if ia.pos.to_array().map(f64::to_bits) != ib.pos.to_array().map(f64::to_bits) || va.0.to_array().map(f64::to_bits) != vb.0.to_array().map(f64::to_bits) {
            same = false;
        }
    }
    let rest = s1.iso(b1[0]).unwrap().pos;
    c.check(same, || String::from("rigid bodies differ while far cells come and go"));
    c.check(rest.y < 139.0 && rest.y > 50.0, || format!("the boxes did not land: {rest:?}"));
}

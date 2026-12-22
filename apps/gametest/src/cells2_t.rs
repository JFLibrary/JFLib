// cells2_t -- (GAME2 round after wave 4, S15) the group "cells2": version 2 of the cell file (lib/game cellfile/compact.rs)
// against references of its own
//
//   round      random cells written in version 2 and read back: instances and colliders exact, every position within half
//              a step of its mesh's grid (the step 2^k, k the smallest with the mesh's widest extent within 65534 steps and its
//              largest coordinate within 2^24 - 2^16 steps: the error below max(extent / 65534, |coordinate| / (2^24 - 2^16))) and on the
//              grid exactly, normals of unit length within the octahedral map's cell (16 and 8 bits: the largest angle
//              measured), uv within half a step or exact (f32 where the step would be coarser than 2^-11), indices exact; the
//              same bytes twice; version 1 untouched
//   trees      the colliders' meshes made from their stored trees (TriMesh::with_tree) equal the built ones, the boxes bit
//              for bit (zeros of both signs on a box's side); the landscape's cells: the time to build against the time to
//              check
//   walk       the streamed walk of the group cells over the same cells in version 2: the same sum as over version 1
//              (the physics sees the same bits)
//   fuzz       every truncation and every flipped bit of a small file refused; sections decompressed, a word forged,
//              compressed again behind a correct hash and lengths: refused or read whole, never a panic; random sections;
//              forged trees refused; the versions
//
// The files lie in mem:// (plat's VFS).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::assets::Loading;
use game::cellfile::{CellCodec, CellCollider, CellData, CellMesh, ColliderShape, CompactOptions, FormatError, Pack, PackCell, PackMaterial, cell_path, file_hash, grid_exponent,
                     CELL_HASH_AT, CELL_HEADER};
use game::cells::{CellColliders, CellEvent, CellId, Origin, StreamParams, Streamer};
use physics::{CharacterController, CharacterParams, CharacterState, Filter, MeshOptions, TriMesh, Vec3, World};

use crate::cells_t::{land, random_cell, walk_input};
use crate::{Ctx, Rng, out};

const DIR: &str = "mem://gametest/cells2/";

pub fn run(c: &mut Ctx) {
    round(c);
    trees(c);
    walk(c);
    fuzz(c);
}

/// the options the group writes with: the default (16-bit normals, Zstandard 3, trees), 8-bit normals with LZ4, no trees
fn options() -> [CompactOptions; 3] {
    let d = CompactOptions::default();
    [d, CompactOptions { normal_bits: 8, codec: CellCodec::Lz4, ..d }, CompactOptions { trees: false, codec: CellCodec::Zstd(9), ..d }]
}

/// 2^k
fn pow2(k: i32) -> f64 {
    let mut v = 1.0f64;
    for _ in 0..k.unsigned_abs() {
        v = if k > 0 { v * 2.0 } else { v * 0.5 };
    }
    v
}

/// a mesh's position grid as the format defines it, written out: 16 bits with the exponent of the widest axis, or where its
/// step would be coarser than 2^-12, 24 bits with 2^-12 or what the mesh's largest coordinate and extent need in 2^24 - 2
/// steps -> (k, bits); checked against position_grid
fn mesh_k(m: &CellMesh) -> (i32, u8) {
    let axis = |a: usize| {
        let lo = m.positions.iter().fold(f64::INFINITY, |x, p| x.min(p[a] as f64));
        let hi = m.positions.iter().fold(f64::NEG_INFINITY, |x, p| x.max(p[a] as f64));
        (lo, hi)
    };
    let k16 = (0..3).map(|a| grid_exponent(axis(a).0, axis(a).1)).max().unwrap_or(0);
    if k16 <= -12 {
        return (k16, 16);
    }
    let mut k = -12;
    for a in 0..3 {
        let (lo, hi) = axis(a);
        let need = lo.abs().max(hi.abs()).max(hi - lo) / 16_777_214.0;
        while pow2(k) < need {
            k += 1;
        }
    }
    (k, 24)
}

/// the angle between two directions (degrees)
fn angle(a: [f32; 3], b: [f32; 3]) -> f64 {
    let (a, b) = ([a[0] as f64, a[1] as f64, a[2] as f64], [b[0] as f64, b[1] as f64, b[2] as f64]);
    let la = physics::math::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]);
    let lb = physics::math::sqrt(b[0] * b[0] + b[1] * b[1] + b[2] * b[2]);
    let d = ((a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (la * lb)).clamp(-1.0, 1.0);
    // acos through atan2 of the cross product's length (exact enough near 0)
    let cx = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let s = physics::math::sqrt(cx[0] * cx[0] + cx[1] * cx[1] + cx[2] * cx[2]) / (la * lb);
    physics::math::atan2(s, d) * 180.0 / core::f64::consts::PI
}

/// the worst errors of a cell read back from version 2 against the cell written: (positions in steps, normals in degrees,
/// uv in steps) or a message for what is not as it should be
fn compare(cell: &CellData, back: &CellData, o: &CompactOptions) -> Result<(f64, f64, f64), String> {
    if back.id != cell.id || back.size != cell.size || back.meshes.len() != cell.meshes.len() {
        return Err(String::from("the cell's frame"));
    }
    if back.instances != cell.instances || back.colliders != cell.colliders {
        return Err(String::from("instances or colliders not exact"));
    }
    let (mut wp, mut wn, mut wu) = (0.0f64, 0.0f64, 0.0f64);
    for (m, b) in cell.meshes.iter().zip(&back.meshes) {
        if m.indices != b.indices || m.positions.len() != b.positions.len() || b.normals.len() != b.positions.len() || b.uvs.len() != b.positions.len() {
            return Err(String::from("a mesh's counts or indices"));
        }
        let (k, bits) = mesh_k(m);
        let step = pow2(k);
        let lo3 = [0, 1, 2].map(|a| m.positions.iter().fold(f64::INFINITY, |x, p| x.min(p[a] as f64)));
        let hi3 = [0, 1, 2].map(|a| m.positions.iter().fold(f64::NEG_INFINITY, |x, p| x.max(p[a] as f64)));
        if !m.positions.is_empty() && game::cellfile::position_grid(lo3, hi3) != (k, bits) {
            return Err(format!("position_grid {:?}, written out ({k}, {bits})", game::cellfile::position_grid(lo3, hi3)));
        }
        let extent = (0..3)
            .map(|a| m.positions.iter().fold(f64::NEG_INFINITY, |x, p| x.max(p[a] as f64)) - m.positions.iter().fold(f64::INFINITY, |x, p| x.min(p[a] as f64)))
            .fold(0.0, f64::max);
        let maxabs = m.positions.iter().flat_map(|p| p.iter()).fold(0.0f64, |x, v| x.max((*v as f64).abs()));
        // (16 bits: below max(extent / 65534, |coordinate| / (2^24 - 2^16)); 24 bits: 2^-13 or the coordinate's share)
        let bound = if bits == 16 { (extent / 65534.0).max(maxabs / 16_711_680.0) } else { (pow2(-13) * 1.000001).max(maxabs / 16_777_214.0).max(extent / 16_777_214.0) };
        for (p, q) in m.positions.iter().zip(&b.positions) {
            for a in 0..3 {
                let e = (q[a] as f64 - p[a] as f64).abs();
                let on_grid = q[a] as f64 / step;
                if e > step * 0.5 || e >= bound.max(f64::MIN_POSITIVE) && e > 0.0 || on_grid != (on_grid as i64) as f64 {
                    return Err(format!("a position {p:?} read as {q:?} (step 2^{k}, bound {bound:e})"));
                }
                wp = wp.max(e / step);
            }
        }
        for (n, q) in m.normals.iter().zip(&b.normals) {
            let l = (q[0] as f64) * (q[0] as f64) + (q[1] as f64) * (q[1] as f64) + (q[2] as f64) * (q[2] as f64);
            if (l - 1.0).abs() > 1e-6 {
                return Err(format!("a normal of length^2 {l}"));
            }
            wn = wn.max(angle(*n, *q));
        }
        let axis = |a: usize| {
            let lo = m.uvs.iter().fold(f64::INFINITY, |x, t| x.min(t[a] as f64));
            let hi = m.uvs.iter().fold(f64::NEG_INFINITY, |x, t| x.max(t[a] as f64));
            grid_exponent(lo, hi)
        };
        let (ku, kv) = (axis(0), axis(1));
        let raw = ku > o.uv_step_log2 || kv > o.uv_step_log2;
        for (t, q) in m.uvs.iter().zip(&b.uvs) {
            for (a, k) in [(0, ku), (1, kv)] {
                let e = (q[a] as f64 - t[a] as f64).abs();
                if raw && e != 0.0 || !raw && e > pow2(k) * 0.5 {
                    return Err(format!("a uv {t:?} read as {q:?} (2^{ku}, 2^{kv}, raw {raw})"));
                }
                if !raw {
                    wu = wu.max(e / pow2(k));
                }
            }
        }
    }
    Ok((wp, wn, wu))
}

fn round(c: &mut Ctx) {
    let mut rng = Rng::new(41);
    let opts = options();
    let mut worst = [(0.0f64, 0.0f64, 0.0f64); 3];
    let mut sizes = [0usize; 4];
    for k in 0..c.n(60) {
        let id = CellId::new(rng.below(20) as i32 - 10, rng.below(20) as i32 - 10);
        let mut cell = random_cell(&mut rng, id, 128.0, k == 0);
        // (every fourth cell: a mesh whose uv are too wide for 16-bit steps of 2^-11, and a small mesh far out)
        if k % 4 == 1 {
            for t in &mut cell.meshes[0].uvs {
                t[0] *= 40.0;
            }
            for p in &mut cell.meshes[0].positions {
                p[0] = p[0] * 0.001 + 3000.0;
            }
        }
        // (every eighth: a mesh of 300 m, in 24 bits)
        if k % 8 == 5 {
            for p in &mut cell.meshes[0].positions {
                p[0] *= 2.0;
            }
        }
        // (a small mesh just below a power of two: its origin near 2^24 steps, the steps must still fit)
        if k % 4 == 3 {
            for p in &mut cell.meshes[0].positions {
                p[2] = p[2] * 0.0005 + 4095.9;
            }
        }
        let v1 = cell.encode();
        sizes[0] += v1.len();
        for (j, o) in opts.iter().enumerate() {
            let b = cell.encode_compact(o);
            sizes[j + 1] += b.len();
            c.check(cell.encode_compact(o) == b, || format!("cell {k}: version 2 not the same bytes twice"));
            c.check(game::cellfile::cell_version(&b) == Ok(2), || format!("cell {k}: not version 2"));
            match CellData::decode(&b) {
                Ok(back) => match compare(&cell, &back, o) {
                    Ok(w) => {
                        worst[j] = (worst[j].0.max(w.0), worst[j].1.max(w.1), worst[j].2.max(w.2));
                    }
                    Err(e) => {
                        c.check(false, || format!("cell {k} options {j}: {e}"));
                    }
                },
                Err(e) => {
                    c.check(false, || format!("cell {k} options {j}: refused its own file: {e}"));
                }
            }
            let head = game::cellfile::CellHeader::read(&b);
            c.check(head.as_ref().is_ok_and(|h| h.counts == cell.counts() && h.id == id && h.bounds == cell.bounds()), || format!("cell {k}: header {head:?}"));
        }
        // version 1 as it was
        c.check(CellData::decode(&v1).as_ref() == Ok(&cell) && game::cellfile::cell_version(&v1) == Ok(1), || format!("cell {k}: version 1"));
    }
    // the bounds of the normals: 16 bits within 0.005 degrees, 8 bits within 1 degree
    c.check(worst[0].1 < 0.005 && worst[2].1 < 0.005, || format!("16-bit normals: {:.5} degrees", worst[0].1));
    c.check(worst[1].1 < 1.0, || format!("8-bit normals: {:.4} degrees", worst[1].1));
    out(&format!(
        "  cells2: round trips: positions at most {:.3} steps, normals 16 bit {:.5} deg, 8 bit {:.4} deg, uv {:.3} steps; bytes v1 {} / v2 zstd {} / 8-bit lz4 {} / no trees zstd 9 {}\n",
        worst[0].0, worst[0].1, worst[1].1, worst[0].2, sizes[0], sizes[1], sizes[2], sizes[3]
    ));
    // a grid's exponent: the smallest k that holds the range in 65534 steps and the largest value in 2^24
    for &(lo, hi, want) in &[(0.0, 65534.0, 0), (0.0, 65535.0, 1), (0.0, 1.0, -15), (-64.0, 64.0, -8), (1000.0, 1000.0, -14), (0.0, 0.0, -100)] {
        c.check(grid_exponent(lo, hi) == want, || format!("grid_exponent({lo}, {hi}) = {}, want {want}", grid_exponent(lo, hi)));
    }
}

/// a mesh collider of `n` x `n` quads at y = 0, the zeros of both signs (the boxes of a tree on its floor)
fn signed_floor(n: usize, rng: &mut Rng) -> ColliderShape {
    let mut positions = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let y = if rng.below(2) == 0 { 0.0f32 } else { -0.0f32 };
            positions.push([i as f32 * 0.75 - 3.0, y, j as f32 * 0.5 - 1.0]);
        }
    }
    let mut indices = Vec::new();
    let w = (n + 1) as u32;
    for j in 0..n as u32 {
        for i in 0..n as u32 {
            let a = j * w + i;
            indices.extend_from_slice(&[a, a + w, a + 1, a + 1, a + w, a + w + 1]);
        }
    }
    // (one triangle without area: left out of the tree)
    indices.extend_from_slice(&[0, 1, 2]);
    ColliderShape::Mesh { positions, indices, flags: Vec::new() }
}

/// a built mesh and one from a tree: equal, the nodes' boxes bit for bit
fn same_mesh(a: &TriMesh, b: &TriMesh) -> bool {
    let bits = |m: &TriMesh| -> Vec<u32> { m.nodes().iter().flat_map(|n| n.min.iter().chain(n.max.iter()).map(|v| v.to_bits()).collect::<Vec<_>>()).collect() };
    a == b && bits(a) == bits(b) && a.tree_order() == b.tree_order()
}

fn trees(c: &mut Ctx) {
    let mut rng = Rng::new(42);
    let (mut meshes, mut zeros) = (0usize, 0usize);
    for k in 0..c.n(40) {
        let mut cell = random_cell(&mut rng, CellId::new(k as i32, 1), 64.0, false);
        cell.colliders.push(CellCollider { pos: [1.0, 0.0, 2.0], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: signed_floor(4 + rng.below(12), &mut rng) });
        let b = cell.encode_compact(&CompactOptions::default());
        let Ok((back, built)) = CellData::decode_with_trees(&b) else {
            c.check(false, || format!("trees {k}: refused"));
            continue;
        };
        c.check(built.len() == back.colliders.len(), || format!("trees {k}: {} trees for {} colliders", built.len(), back.colliders.len()));
        for (col, t) in back.colliders.iter().zip(&built) {
            match (&col.shape, t) {
                (ColliderShape::Mesh { positions, indices, flags }, Some(t)) => {
                    let opt = MeshOptions::default();
                    let m = if flags.is_empty() { TriMesh::with_options(positions, indices, &opt) } else { TriMesh::with_edge_flags(positions, indices, flags, &opt) };
                    c.check(m.as_ref().is_ok_and(|m| same_mesh(m, t)), || format!("trees {k}: the mesh from its tree is not the built one"));
                    meshes += 1;
                    zeros += t.nodes().iter().filter(|n| n.min[1] == 0.0 && n.min[1].is_sign_negative()).count();
                }
                (ColliderShape::Mesh { .. }, None) => {
                    c.check(false, || format!("trees {k}: a mesh without its tree"));
                }
                (ColliderShape::Box { .. }, t) => {
                    c.check(t.is_none(), || format!("trees {k}: a box with a tree"));
                }
            }
        }
        let plain = CellData::decode(&b);
        c.check(plain.as_ref() == Ok(&back), || format!("trees {k}: decode and decode_with_trees read other cells"));
    }
    c.check(zeros > 0, || String::from("no box with a side at -0: the case is not tested"));
    // the landscape's cells: build against check
    let l = land(4, 64);
    let (mut t_build, mut t_tree, mut t_dec1, mut t_dec2, mut n) = (0u64, 0u64, 0u64, 0u64, 0usize);
    for cd in &l.cells {
        let v1 = cd.encode();
        let v2 = cd.encode_compact(&CompactOptions::default());
        let t0 = plat::time_us();
        let a = CellData::decode(&v1).and_then(|d| game::cells::Cell::build(d, v1.len()));
        let t1 = plat::time_us();
        let b = CellData::decode_with_trees(&v2).and_then(|(d, t)| game::cells::Cell::build_with_trees(d, t, v2.len()));
        let t2 = plat::time_us();
        let _ = CellData::decode(&v1);
        let t3 = plat::time_us();
        let _ = CellData::decode(&v2);
        let t4 = plat::time_us();
        t_build += t1 - t0;
        t_tree += t2 - t1;
        t_dec1 += t3 - t2;
        t_dec2 += t4 - t3;
        n += 1;
        match (a, b) {
            (Ok(a), Ok(b)) => {
                let ok = a.bodies.len() == b.bodies.len()
                    && a.bodies.iter().zip(&b.bodies).all(|(x, y)| match (&x.shape, &y.shape) {
                        (physics::Shape::Mesh(p), physics::Shape::Mesh(q)) => same_mesh(p, q) && x.iso == y.iso,
                        (p, q) => format!("{p:?}") == format!("{q:?}") && x.iso == y.iso,
                    });
                c.check(ok, || format!("landscape cell {:?}: the bodies differ", cd.id));
            }
            _ => {
                c.check(false, || format!("landscape cell {:?}: refused", cd.id));
            }
        }
    }
    out(&format!(
        "  cells2: {meshes} trees equal to their meshes ({zeros} boxes with a floor at -0); landscape {n} cells: v1 decode {} ms + build {} ms, v2 decode {} ms, with trees {} ms in all\n",
        t_dec1 / 1000,
        (t_build.saturating_sub(t_dec1)) / 1000,
        t_dec2 / 1000,
        t_tree / 1000
    ));
}

/// the cells of a world into mem://DIR/NAME/ in version 2 and its pack -> the pack
fn write_world2(name: &str, cells: &[CellData], size: f64, o: &CompactOptions) -> Pack {
    let mut pack = Pack::new(size);
    pack.materials.push(PackMaterial::color("grau", [0.5, 0.5, 0.5, 1.0]));
    let mut sorted: Vec<&CellData> = cells.iter().collect();
    sorted.sort_by_key(|c| c.id);
    for cell in sorted {
        let b = cell.encode_compact(o);
        plat::write_file(&format!("{DIR}{name}/{}", cell_path(cell.id)), &b);
        pack.cells.push(PackCell { id: cell.id, bytes: b.len() as u64, counts: cell.counts(), bounds: cell.bounds() });
    }
    plat::write_file(&format!("{DIR}{name}/world.pack"), &pack.encode());
    pack
}

/// the walk of cells_t::checksum over a world in version 2 (the same numbers in the same order)
fn walk_sum(o: &CompactOptions, name: &str) -> (u64, usize) {
    let (n, size) = (8usize, 64usize);
    let l = land(n, size);
    let pack = write_world2(name, &l.cells, size as f64, o);
    let ctl = CharacterController::new(CharacterParams::default());
    let p = StreamParams { load_radius: 80.0, unload_radius: 140.0, requests_per_update: 4, shows_per_update: 4, show_triangles: u64::MAX };
    let mut s = Streamer::new(&pack, &format!("{DIR}{name}"), p, Loading::Frames { budget_us: u64::MAX });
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

fn walk(c: &mut Ctx) {
    let t0 = plat::time_us();
    let v1 = crate::cells_t::checksum();
    let t1 = plat::time_us();
    let v2 = walk_sum(&CompactOptions::default(), "walk");
    let t2 = plat::time_us();
    c.check(v1 == v2, || format!("the streamed walk over version 2: {:016x}, over version 1 {:016x}", v2.0, v1.0));
    if !c.quick {
        let v3 = walk_sum(&options()[2], "walk_nt");
        c.check(v1 == v3, || format!("the streamed walk over version 2 without trees: {:016x}", v3.0));
    }
    out(&format!("  cells2: the streamed walk over version 2: sum {:016x} as over version 1 ({} values; {} ms and {} ms)\n", v2.0, v2.1, (t1 - t0) / 1000, (t2 - t1) / 1000));
}

// ---------------------------------------------------------------- fuzz

/// a version-2 file's header and its sections decompressed: (tag, codec, raw bytes)
fn sections(b: &[u8]) -> Option<(Vec<u8>, Vec<([u8; 4], u8, Vec<u8>)>)> {
    let mut out = Vec::new();
    let mut at = CELL_HEADER;
    while at < b.len() {
        let tag: [u8; 4] = b.get(at..at + 4)?.try_into().ok()?;
        let len = u64::from_le_bytes(b.get(at + 4..at + 12)?.try_into().ok()?) as usize;
        let s = b.get(at + 12..at + 12 + len)?;
        let n = u64::from_le_bytes(s.get(4..12)?.try_into().ok()?) as usize;
        let raw = compress::Codec::from_id(s[0])?.unpack(&s[12..], n)?;
        out.push((tag, s[0], raw));
        at += 12 + len;
        at += (4 - at % 4) % 4;
    }
    Some((b[..CELL_HEADER].to_vec(), out))
}

/// a version-2 file from a header and raw sections: compressed again, the lengths and the hash right
fn assemble(head: &[u8], secs: &[([u8; 4], u8, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut raw_total = 0u64;
    for (tag, codec, raw) in secs {
        let cd = compress::Codec::from_id(*codec).unwrap_or(compress::Codec::Zstd);
        let packed = cd.pack(raw, 3);
        let mut s = Vec::new();
        s.push(*codec);
        s.extend_from_slice(&[0, 0, 0]);
        s.extend_from_slice(&(raw.len() as u64).to_le_bytes());
        s.extend_from_slice(&packed);
        body.extend_from_slice(tag);
        body.extend_from_slice(&(s.len() as u64).to_le_bytes());
        body.extend_from_slice(&s);
        while body.len() % 4 != 0 {
            body.push(0);
        }
        raw_total += raw.len() as u64;
    }
    let mut f = head.to_vec();
    f[32..40].copy_from_slice(&(body.len() as u64).to_le_bytes());
    f[120..128].copy_from_slice(&raw_total.to_le_bytes());
    f.extend_from_slice(&body);
    let h = file_hash(&f, CELL_HASH_AT);
    f[CELL_HASH_AT..CELL_HASH_AT + 8].copy_from_slice(&h.to_le_bytes());
    f
}

fn fuzz(c: &mut Ctx) {
    let mut rng = Rng::new(43);
    let mut small = random_cell(&mut Rng::new(7), CellId::new(3, -2), 64.0, false);
    small.meshes.truncate(1);
    small.meshes[0].indices.truncate(6);
    small.instances.truncate(2);
    small.colliders.push(CellCollider { pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: signed_floor(2, &mut rng) });
    for (j, o) in options().iter().enumerate() {
        let b = small.encode_compact(o);
        let mut taken = 0;
        for n in 0..b.len() {
            if CellData::decode_with_trees(&b[..n]).is_ok() || CellData::decode(&b[..n]).is_ok() {
                taken += 1;
            }
        }
        c.check(taken == 0, || format!("options {j}: {taken} truncations of a {} byte file taken", b.len()));
        let mut taken = 0;
        for bit in 0..b.len() * 8 {
            let mut f = b.clone();
            f[bit / 8] ^= 1 << (bit % 8);
            if CellData::decode_with_trees(&f).is_ok() {
                taken += 1;
            }
        }
        c.check(taken == 0, || format!("options {j}: {taken} of {} flipped bits taken", b.len() * 8));
        // the sections decompressed, a word forged, compressed again: refused or a whole other cell, never a panic
        let Some((head, secs)) = sections(&b) else {
            c.check(false, || format!("options {j}: the test cannot read its own sections"));
            continue;
        };
        c.check(assemble(&head, &secs) == b || o.codec == CellCodec::Zstd(9), || format!("options {j}: assembled again, other bytes"));
        let (mut tried, mut refused) = (0usize, 0usize);
        for _ in 0..c.n(4000) {
            let mut s2 = secs.clone();
            let k = rng.below(s2.len());
            let raw = &mut s2[k].2;
            if raw.is_empty() {
                continue;
            }
            let at = rng.below(raw.len());
            match rng.below(5) {
                0 => raw[at] = raw[at].wrapping_add(1),
                1 => raw[at] ^= 0x80,
                2 => {
                    let w = (at & !3).min(raw.len().saturating_sub(4));
                    let v = [u32::MAX, 1 << 27, rng.next_u64() as u32, 0][rng.below(4)];
                    if w + 4 <= raw.len() {
                        raw[w..w + 4].copy_from_slice(&v.to_le_bytes());
                    }
                }
                3 => raw.truncate(at),
                _ => raw.insert(at, rng.next_u64() as u8),
            }
            let f = assemble(&head, &s2);
            tried += 1;
            match CellData::decode_with_trees(&f) {
                Err(_) => refused += 1,
                Ok(_) => {
                    // (a changed number inside a stream may still be a cell: then both ways read it)
                    c.check(CellData::decode(&f).is_ok(), || String::from("a forged file read with its trees, refused without"));
                }
            }
        }
        c.check(refused * 3 > tried, || format!("options {j}: forged sections: only {refused} of {tried} refused"));
        // random sections behind a valid header
        for _ in 0..c.n(1500) {
            let mut s2 = secs.clone();
            let k = rng.below(s2.len());
            let n = rng.below(300);
            s2[k].2 = (0..n).map(|_| rng.next_u64() as u8).collect();
            let _ = CellData::decode_with_trees(&assemble(&head, &s2));
        }
    }
    // forged trees: two entries of the order swapped, a node's count changed: refused by TriMesh::with_tree
    let mut cell = CellData::new(CellId::new(0, 0), 64.0);
    cell.colliders.push(CellCollider { pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: signed_floor(6, &mut rng) });
    let b = cell.encode_compact(&CompactOptions::default());
    if let Some((head, secs)) = sections(&b) {
        let k = secs.iter().position(|s| &s.0 == b"QCOL").unwrap_or(0);
        let raw = &secs[k].2;
        let (mut refused, mut tried) = (0usize, 0usize);
        // (the tree's bytes are the section's last ones: forge each of the last 300 bytes)
        for back in 1..raw.len().min(300) {
            let mut s2 = secs.clone();
            let at = raw.len() - back;
            s2[k].2[at] = s2[k].2[at].wrapping_add(1 + rng.below(3) as u8);
            tried += 1;
            if CellData::decode_with_trees(&assemble(&head, &s2)).is_err() {
                refused += 1;
            }
        }
        c.check(refused * 10 >= tried * 9, || format!("forged trees: {refused} of {tried} refused"));
    }
    // the versions: zeros where version 2 has its sections' length is version 1's header with another number
    let mut v = b.clone();
    v[120..128].copy_from_slice(&[0; 8]);
    let h = file_hash(&v, CELL_HASH_AT);
    v[CELL_HASH_AT..CELL_HASH_AT + 8].copy_from_slice(&h.to_le_bytes());
    c.check(matches!(CellData::decode(&v), Err(FormatError::Version(2))), || format!("version 2 without its length: {:?}", CellData::decode(&v).err()));
    // ((L2) version 3 is known now: a version-2 file that says 3 is refused as one; a version after it as unknown)
    let mut v = b.clone();
    v[8] = 3;
    let h = file_hash(&v, CELL_HASH_AT);
    v[CELL_HASH_AT..CELL_HASH_AT + 8].copy_from_slice(&h.to_le_bytes());
    c.check(CellData::decode(&v).is_err(), || String::from("version 2 that says 3"));
    v[8] = 4;
    let h = file_hash(&v, CELL_HASH_AT);
    v[CELL_HASH_AT..CELL_HASH_AT + 8].copy_from_slice(&h.to_le_bytes());
    c.check(matches!(CellData::decode(&v), Err(FormatError::Version(4))), || String::from("version 4"));
}

/// (gametest --cells2sum) version 2's bytes as one number: FNV-1a over the files of the landscape's cells (the default
/// options) and of random cells (each option), and the bits of the random cells read back; the same on every target
pub fn checksum() -> (u64, usize) {
    let (mut h, mut values) = (0xcbf2_9ce4_8422_2325u64, 0usize);
    let mut put = |v: u64| {
        h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3);
        values += 1;
    };
    let l = land(4, 64);
    for cd in &l.cells {
        for x in cd.encode_compact(&CompactOptions::default()) {
            put(x as u64);
        }
    }
    let mut rng = Rng::new(44);
    for k in 0..20 {
        let cell = random_cell(&mut rng, CellId::new(k, -k), 128.0, k == 0);
        for o in options() {
            let b = cell.encode_compact(&o);
            for &x in &b {
                put(x as u64);
            }
            if let Ok(back) = CellData::decode(&b) {
                for m in &back.meshes {
                    for p in m.positions.iter().chain(m.normals.iter()) {
                        for v in p {
                            put(v.to_bits() as u64);
                        }
                    }
                    for t in &m.uvs {
                        put(t[0].to_bits() as u64 | (t[1].to_bits() as u64) << 32);
                    }
                }
            }
        }
    }
    (h, values)
}

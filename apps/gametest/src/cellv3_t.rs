// cellv3_t -- (engine wave L2, P2) the group "cellv3": version 3 of the cell file (lib/game cellfile/levels.rs), a cell with
// each mesh's levels of detail over its own vertices and a model's groups
//
//   round      random cells with random levels (each a set of the mesh's triangles: shared vertices, levels that do and do not
//              nest, a level that uses no vertex of the next) and groups, written exactly and read back: the cell in the file's
//              order of vertices (LeveledCell::ordered) bit for bit, the same bytes twice; each level's vertices a beginning of
//              the mesh's, each level as a mesh of its own (MeshLevel::mesh) the same triangles as before; CellData::decode
//              reads the full levels; written quantized: the meshes exactly what version 2 makes of the same cell
//   refuse     what encode refuses: levels for other meshes, an index beyond, too many levels, a group's mesh beyond
//   fuzz       every truncation and every flipped bit of a small file refused; sections decompressed, a byte or word forged,
//              compressed again behind a correct hash and lengths: refused or read whole, never a panic; random sections; a
//              band too many or too few; the versions
//
// The files lie in memory.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::{CellCodec, CellData, CellHeader, CellMesh, CompactOptions, FormatError, GroupPart, LevelOptions, LeveledCell, MeshLevel, ModelGroup, file_hash, CELL_HASH_AT,
                     CELL_HEADER, MAX_LEVELS};
use game::cells::CellId;

use crate::cells_t::random_cell;
use crate::{Ctx, Rng};

pub fn run(c: &mut Ctx) {
    round(c);
    refuse(c);
    fuzz(c);
}

/// levels for a mesh: up to three, each a share of its triangles (a coarser one a share of the finer one's or picked anew)
fn random_levels(rng: &mut Rng, m: &CellMesh) -> Vec<MeshLevel> {
    let tris: Vec<[u32; 3]> = m.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    let mut out: Vec<MeshLevel> = Vec::new();
    let mut from = tris.clone();
    for k in 0..rng.below(4) {
        let nested = rng.below(3) != 0;
        let src = if nested { from.clone() } else { tris.clone() };
        let mut pick: Vec<[u32; 3]> = src.iter().copied().filter(|_| rng.below(3) != 0).collect();
        if pick.is_empty() && !src.is_empty() {
            pick.push(src[0]);
        }
        // (now and then a level of a triangle no other level has)
        if k == 1 && rng.below(4) == 0 && !m.positions.is_empty() {
            let n = m.positions.len() as u32;
            pick.push([n - 1, (n - 1) / 2, 0]);
        }
        out.push(MeshLevel { below: [0.28, 0.085, 0.02][k.min(2)] * (1.0 + rng.below(3) as f32), indices: pick.iter().flatten().copied().collect() });
        from = pick;
    }
    out
}

fn random_leveled(rng: &mut Rng, id: CellId, large: bool) -> LeveledCell {
    let cell = random_cell(rng, id, 64.0, large);
    let levels = cell.meshes.iter().map(|m| random_levels(rng, m)).collect();
    let mut groups = Vec::new();
    for g in 0..rng.below(4) {
        let parts = (0..rng.below(4)).map(|_| GroupPart { mesh: rng.below(cell.meshes.len()) as u32, material: rng.below(9) as u32 }).collect();
        groups.push(ModelGroup { name: format!("gruppe {g} ä"), parts });
    }
    LeveledCell { cell, levels, groups }
}

/// the options the group writes with: exact with Zstandard 3 (the default), exact with LZ4, quantized with 8-bit normals
fn options() -> [LevelOptions; 3] {
    let d = LevelOptions::default();
    [d, LevelOptions { compact: CompactOptions { codec: CellCodec::Lz4, ..CompactOptions::default() }, exact: true }, LevelOptions { compact: CompactOptions { normal_bits: 8, codec: CellCodec::Zstd(9), ..CompactOptions::default() }, exact: false }]
}

/// a mesh's values as bits (f32 compared bit for bit)
fn bits(m: &CellMesh) -> (Vec<u32>, Vec<u32>) {
    let v = m.positions.iter().chain(&m.normals).flatten().chain(m.uvs.iter().flatten()).map(|x| x.to_bits()).collect();
    (v, m.indices.clone())
}

/// a level's triangles as their vertices' bits, in their order
fn tri_bits(m: &CellMesh) -> Vec<[u32; 8]> {
    m.indices.iter().map(|&i| {
        let (p, n, t) = (m.positions[i as usize], m.normals[i as usize], m.uvs[i as usize]);
        [p[0], p[1], p[2], n[0], n[1], n[2], t[0], t[1]].map(f32::to_bits)
    }).collect()
}

fn round(c: &mut Ctx) {
    let mut rng = Rng::new(301);
    for k in 0..c.n(60) {
        let x = random_leveled(&mut rng, CellId::new(k as i32 - 30, 7), k == 0);
        let want = x.ordered();
        for (j, o) in options().iter().enumerate() {
            let b = match x.encode(o) {
                Ok(b) => b,
                Err(e) => {
                    c.check(false, || format!("cell {k} options {j}: not written: {e}"));
                    continue;
                }
            };
            c.check(x.encode(o).as_ref() == Ok(&b), || format!("cell {k} options {j}: not the same bytes twice"));
            c.check(game::cellfile::cell_version(&b) == Ok(3), || format!("cell {k} options {j}: not version 3"));
            let head = CellHeader::read(&b);
            c.check(head.as_ref().is_ok_and(|h| h.counts == x.cell.counts()), || format!("cell {k} options {j}: header {head:?}"));
            let back = match LeveledCell::decode(&b) {
                Ok(v) => v,
                Err(e) => {
                    c.check(false, || format!("cell {k} options {j}: refused its own file: {e}"));
                    continue;
                }
            };
            let plain = CellData::decode(&b);
            c.check(plain.as_ref() == Ok(&back.cell), || format!("cell {k} options {j}: CellData::decode reads another cell"));
            let with = LeveledCell::decode_with_trees(&b);
            c.check(with.as_ref().is_ok_and(|w| w.0 == back && w.1.len() == back.cell.colliders.len()), || format!("cell {k} options {j}: decode_with_trees"));
            c.check(back.groups == x.groups && back.cell.instances == x.cell.instances && back.cell.colliders == x.cell.colliders, || format!("cell {k} options {j}: groups, instances or colliders"));
            c.check(back.levels.iter().map(|l| l.iter().map(|v| (v.below, v.indices.len())).collect::<Vec<_>>()).collect::<Vec<_>>() == want.levels.iter().map(|l| l.iter().map(|v| (v.below, v.indices.len())).collect::<Vec<_>>()).collect::<Vec<_>>(), || format!("cell {k} options {j}: the levels' shares or sizes"));
            if o.exact {
                let same = back.cell.meshes.iter().zip(&want.cell.meshes).all(|(a, b)| bits(a) == bits(b)) && back.cell.meshes.len() == want.cell.meshes.len();
                c.check(same && back.levels == want.levels, || format!("cell {k} options {j}: not the ordered cell bit for bit"));
            } else {
                // (quantized: what version 2 makes of the same values, the same grid)
                let v2 = CellData::decode(&want.cell.encode_compact(&o.compact));
                let same = v2.as_ref().is_ok_and(|v| v.meshes.iter().zip(&back.cell.meshes).all(|(a, b)| bits(a) == bits(b)));
                c.check(same && back.levels == want.levels, || format!("cell {k} options {j}: not version 2's values"));
            }
            // the levels from the coarsest on use a beginning of the vertices together; each level as a mesh of its own is the same
            // triangles as the level given
            for (mi, (m, lv)) in back.cell.meshes.iter().zip(&back.levels).enumerate() {
                let mut seen = vec![false; m.positions.len()];
                let mut reach = 0usize;
                for (li, l) in lv.iter().enumerate().rev() {
                    for &i in &l.indices {
                        seen[i as usize] = true;
                        reach = reach.max(i as usize + 1);
                    }
                    c.check(seen[..reach].iter().all(|&x| x), || format!("cell {k} mesh {mi}: the levels up to {li} do not use a beginning of the vertices"));
                    let (Some(a), Some(b)) = (l.mesh(m), x.levels[mi][li].mesh(&x.cell.meshes[mi])) else {
                        c.check(false, || format!("cell {k} mesh {mi} level {li}: MeshLevel::mesh"));
                        continue;
                    };
                    if o.exact {
                        c.check(tri_bits(&a) == tri_bits(&b) && a.positions.len() == b.positions.len(), || format!("cell {k} mesh {mi} level {li}: other triangles"));
                    }
                }
            }
        }
    }
}

fn refuse(c: &mut Ctx) {
    let mut rng = Rng::new(302);
    let x = random_leveled(&mut rng, CellId::new(1, 1), false);
    let mut y = x.clone();
    y.levels.push(Vec::new());
    c.check(y.encode(&LevelOptions::default()).is_err(), || String::from("levels for a mesh the cell does not have"));
    let mut y = x.clone();
    y.levels[0] = vec![MeshLevel { below: 0.1, indices: vec![0, 1, y.cell.meshes[0].positions.len() as u32] }];
    c.check(y.encode(&LevelOptions::default()).is_err(), || String::from("a level's index beyond the vertices"));
    let mut y = x.clone();
    y.levels[0] = vec![MeshLevel { below: 0.1, indices: vec![0, 1, 2] }; MAX_LEVELS];
    c.check(y.encode(&LevelOptions::default()).is_err(), || String::from("too many levels"));
    let mut y = x.clone();
    y.levels[0] = vec![MeshLevel { below: f32::NAN, indices: vec![0, 1, 2] }];
    c.check(y.encode(&LevelOptions::default()).is_err(), || String::from("a share that is not finite"));
    let mut y = x.clone();
    y.groups.push(ModelGroup { name: String::from("x"), parts: vec![GroupPart { mesh: 99, material: 0 }] });
    c.check(y.encode(&LevelOptions::default()).is_err(), || String::from("a group's mesh beyond the cell's"));
    // ((L2) a version-2 file is read as before, and a level of a file without levels is none)
    let v2 = x.cell.encode_compact(&CompactOptions::default());
    c.check(CellData::decode(&v2).is_ok() && LeveledCell::decode(&v2).is_err(), || String::from("version 2 read as before, not as version 3"));
}

/// a version-3 file's header and its sections decompressed: (tag, codec, raw bytes)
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

/// a file from a header and raw sections: compressed again, the lengths and the hash right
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
    let mut rng = Rng::new(303);
    let mut small = random_cell(&mut Rng::new(9), CellId::new(2, 5), 64.0, false);
    small.meshes.truncate(2);
    for m in small.meshes.iter_mut() {
        m.indices.truncate(9);
    }
    small.instances.retain(|i| (i.mesh as usize) < 2);
    small.instances.truncate(2);
    small.colliders.truncate(1);
    let levels = small.meshes.iter().map(|m| vec![MeshLevel { below: 0.3, indices: m.indices[..6].to_vec() }, MeshLevel { below: 0.1, indices: m.indices[..3].to_vec() }]).collect();
    let x = LeveledCell { cell: small, levels, groups: vec![ModelGroup { name: String::from("wanne"), parts: vec![GroupPart { mesh: 0, material: 3 }, GroupPart { mesh: 1, material: 0 }] }] };
    for (j, o) in options().iter().enumerate() {
        let Ok(b) = x.encode(o) else {
            c.check(false, || format!("options {j}: not written"));
            continue;
        };
        let mut taken = 0;
        for n in 0..b.len() {
            if LeveledCell::decode_with_trees(&b[..n]).is_ok() || CellData::decode(&b[..n]).is_ok() {
                taken += 1;
            }
        }
        c.check(taken == 0, || format!("options {j}: {taken} truncations of a {} byte file taken", b.len()));
        let mut taken = 0;
        for bit in 0..b.len() * 8 {
            let mut f = b.clone();
            f[bit / 8] ^= 1 << (bit % 8);
            if LeveledCell::decode(&f).is_ok() {
                taken += 1;
            }
        }
        c.check(taken == 0, || format!("options {j}: {taken} of {} flipped bits taken", b.len() * 8));
        let Some((head, secs)) = sections(&b) else {
            c.check(false, || format!("options {j}: the test cannot read its own sections"));
            continue;
        };
        c.check(secs.iter().map(|s| s.0).collect::<Vec<_>>() == [*b"QMS3", *b"QLV0", *b"QLV1", *b"QLV2", *b"GRUP", *b"INST", *b"QCOL"], || format!("options {j}: the sections"));
        c.check(LeveledCell::decode(&assemble(&head, &secs)).as_ref() == LeveledCell::decode(&b).as_ref(), || format!("options {j}: assembled again, another cell"));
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
            match LeveledCell::decode_with_trees(&f) {
                Err(_) => refused += 1,
                Ok(_) => {
                    c.check(LeveledCell::decode(&f).is_ok() && CellData::decode(&f).is_ok(), || String::from("a forged file read with its trees, refused without"));
                }
            }
        }
        c.check(refused * 3 > tried, || format!("options {j}: forged sections: only {refused} of {tried} refused"));
        for _ in 0..c.n(1500) {
            let mut s2 = secs.clone();
            let k = rng.below(s2.len());
            let n = rng.below(300);
            s2[k].2 = (0..n).map(|_| rng.next_u64() as u8).collect();
            let _ = LeveledCell::decode_with_trees(&assemble(&head, &s2));
        }
        // a band too few, a band too many, the reserved section of clusters (skipped)
        let mut s2 = secs.clone();
        s2.remove(3);
        c.check(LeveledCell::decode(&assemble(&head, &s2)).is_err(), || format!("options {j}: a band missing"));
        let mut s2 = secs.clone();
        s2.insert(4, (*b"QLV3", s2[1].1, Vec::new()));
        c.check(LeveledCell::decode(&assemble(&head, &s2)).is_err(), || format!("options {j}: a band too many"));
        let mut s2 = secs.clone();
        s2.push((*b"QCLU", s2[1].1, vec![1, 2, 3]));
        let f = assemble(&head, &s2);
        c.check(LeveledCell::decode(&f).as_ref() == LeveledCell::decode(&b).as_ref(), || format!("options {j}: the reserved clusters' section not skipped"));
    }
    // the versions: zeros where version 3 has its sections' length; a version after 3
    let b = x.encode(&LevelOptions::default()).unwrap_or_default();
    let mut v = b.clone();
    v[120..128].copy_from_slice(&[0; 8]);
    let h = file_hash(&v, CELL_HASH_AT);
    v[CELL_HASH_AT..CELL_HASH_AT + 8].copy_from_slice(&h.to_le_bytes());
    c.check(matches!(CellData::decode(&v), Err(FormatError::Version(3))), || format!("version 3 without its length: {:?}", CellData::decode(&v).err()));
    let mut v = b.clone();
    v[8] = 4;
    let h = file_hash(&v, CELL_HASH_AT);
    v[CELL_HASH_AT..CELL_HASH_AT + 8].copy_from_slice(&h.to_le_bytes());
    c.check(matches!(LeveledCell::decode(&v), Err(FormatError::Version(4))), || String::from("version 4"));
}

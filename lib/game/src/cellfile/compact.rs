// compact -- (GAME2 round after wave 4, decision S15) version 2 of the cell file: the same cell as version 1, its meshes
// quantized and every section compressed (docs/GAMECORE.md "Kompakte Zellen")
//
// The header is version 1's (128 bytes, the same fields, the version 2) with the sections' decompressed length in bytes
// 120..128 (never 0: a header that says 2 with zeros there is a version-1 header with another number, an unknown
// version).  The body: sections as in version 1 (a tag, a length, the bytes, padded to 4), each section's bytes a codec
// (1 LZ4, 2 Zstandard: lib/compress's ids), three zero bytes, its decompressed length and the compressed bytes.
//
//   QMSH   the meshes.  Per mesh its counts, a mode (positions in 16 or 24 bits, normals in 16 or 8 bits, uv quantized
//          or as f32), the grid of its positions and of its uv, then the streams: positions as steps of 2^k from the grid's
//          origin (position_grid: 16 bits with k the smallest that holds the mesh's extent in 65534 steps and its largest
//          coordinate in 2^24 - 2^16; where that step would be coarser than 2^-12 m, 24 bits with the step 2^-12 or the
//          smallest that holds the mesh in 2^24 - 2 steps: the decoded value (q + o) * 2^k is exact in f32, the error at most
//          half a step on each axis: 0.12 mm up to 2 km from the cell's corner, a surface 1 mm over another stays over it),
//          normals in the octahedral map (the
//          nearest of four cells), uv as 16-bit steps like the positions or as f32 where a step would be coarser than
//          2^-11, indices as the zigzag difference to the one before in LEB128.  Each 16-bit stream as differences to the
//          vertex before, its low bytes then its high bytes (the compressor sees runs of small numbers).
//   INST   the instances as version 1 writes them.
//   QCOL   the colliders: placements as in version 1; a mesh's positions lossless (f32: the physics' bits do not change;
//          each axis as differences of the bits, in byte planes), its indices like the meshes', its flags; and its tree
//          (physics::TriMesh::nodes and tree_order of the mesh built at bake time: each node's first and count, the
//          order, the zeros of the boxes that are -0) so loading checks it in linear time instead of building it
//          (TriMesh::with_tree).  The boxes are not stored: they are the boxes of the triangles in each node.
//
// decode never panics and refuses what is wrong (every count against what is left, every decompressed length exact, every
// index in range, the tree by TriMesh::with_tree); gametest's group cells2 cuts, flips and forges it.

use alloc::vec;
use alloc::vec::Vec;

use physics::{BvhNode, MeshOptions, TriMesh};

use super::{CELL_HASH_AT, CELL_HEADER, CellCollider, CellData, CellHeader, CellInstance, CellMesh, ColliderShape, FormatError, MAX_COUNT, Reader, Writer, bad, body_checked,
            finite3, finite64, seal, sections, section};

/// the compact format's version
pub const VERSION: u32 = 2;
/// the most a cell's sections may hold decompressed (1 GiB)
pub const MAX_RAW: u64 = 1 << 30;

/// how sections are compressed
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellCodec {
    /// LZ4 blocks: the fastest decoding, larger files
    Lz4,
    /// Zstandard at this level (1 ..= 19)
    Zstd(i32),
}

/// how a cell is written in version 2 (CellData::encode_compact)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompactOptions {
    /// the normals' bits per value in the octahedral map: 16 or 8
    pub normal_bits: u8,
    /// uv in 16-bit steps when a step is at most 2^uv_step_log2 (else f32, lossless)
    pub uv_step_log2: i32,
    pub codec: CellCodec,
    /// the colliders' trees stored, so loading checks them instead of building them
    pub trees: bool,
}

impl Default for CompactOptions {
    /// normals in 16 bits, uv steps of at most 2^-11, Zstandard at level 3, the trees stored
    fn default() -> CompactOptions {
        CompactOptions { normal_bits: 16, uv_step_log2: -11, codec: CellCodec::Zstd(3), trees: true }
    }
}

// ---------------------------------------------------------------- small numbers

pub(super) fn zigzag(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

pub(super) fn unzigzag(u: u64) -> i64 {
    (u >> 1) as i64 ^ -((u & 1) as i64)
}

pub(super) fn put_var(w: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        w.push(v as u8 | 0x80);
        v >>= 7;
    }
    w.push(v as u8);
}

/// a LEB128 number of at most 10 bytes
pub(super) fn get_var(r: &mut Reader) -> Result<u64, FormatError> {
    let mut v = 0u64;
    for k in 0..10 {
        let b = r.take(1)?[0];
        if k == 9 && b > 1 {
            return Err(bad("a number too long"));
        }
        v |= ((b & 0x7f) as u64) << (7 * k);
        if b & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err(bad("a number too long"))
}

/// indices as zigzag differences to the one before
pub(super) fn put_indices(w: &mut Vec<u8>, idx: &[u32]) {
    let mut prev = 0i64;
    for &i in idx {
        put_var(w, zigzag(i as i64 - prev));
        prev = i as i64;
    }
}

pub(super) fn get_indices(r: &mut Reader, n: usize, below: usize, what: &str) -> Result<Vec<u32>, FormatError> {
    let mut out = Vec::with_capacity(n);
    let mut prev = 0i64;
    for _ in 0..n {
        let v = prev.checked_add(unzigzag(get_var(r)?)).ok_or_else(|| bad(what))?;
        if v < 0 || v as u64 >= below as u64 {
            return Err(bad(what));
        }
        out.push(v as u32);
        prev = v;
    }
    Ok(out)
}

/// 16-bit values as differences to the one before, low bytes then high bytes
pub(super) fn put_u16s(w: &mut Vec<u8>, v: &[u16]) {
    let mut prev = 0u16;
    let d: Vec<u16> = v.iter().map(|&x| {
        let r = x.wrapping_sub(prev);
        prev = x;
        r
    }).collect();
    w.extend(d.iter().map(|x| *x as u8));
    w.extend(d.iter().map(|x| (*x >> 8) as u8));
}

pub(super) fn get_u16s(r: &mut Reader, n: usize) -> Result<Vec<u16>, FormatError> {
    let b = r.take(n.checked_mul(2).ok_or(FormatError::Truncated)?)?;
    let (lo, hi) = b.split_at(n);
    let mut out = Vec::with_capacity(n);
    let mut prev = 0u16;
    for k in 0..n {
        prev = prev.wrapping_add(lo[k] as u16 | (hi[k] as u16) << 8);
        out.push(prev);
    }
    Ok(out)
}

/// 8-bit values as differences to the one before
pub(super) fn put_u8s(w: &mut Vec<u8>, v: &[u8]) {
    let mut prev = 0u8;
    for &x in v {
        w.push(x.wrapping_sub(prev));
        prev = x;
    }
}

pub(super) fn get_u8s(r: &mut Reader, n: usize) -> Result<Vec<u8>, FormatError> {
    let b = r.take(n)?;
    let mut prev = 0u8;
    Ok(b.iter().map(|&d| {
        prev = prev.wrapping_add(d);
        prev
    }).collect())
}

/// 32-bit values (f32 bits) as differences to the one before, in four byte planes
pub(super) fn put_u32s(w: &mut Vec<u8>, v: &[u32]) {
    let mut prev = 0u32;
    let d: Vec<u32> = v.iter().map(|&x| {
        let r = x.wrapping_sub(prev);
        prev = x;
        r
    }).collect();
    for s in [0, 8, 16, 24] {
        w.extend(d.iter().map(|x| (*x >> s) as u8));
    }
}

pub(super) fn get_u32s(r: &mut Reader, n: usize) -> Result<Vec<u32>, FormatError> {
    let b = r.take(n.checked_mul(4).ok_or(FormatError::Truncated)?)?;
    let mut out = Vec::with_capacity(n);
    let mut prev = 0u32;
    for k in 0..n {
        let d = b[k] as u32 | (b[n + k] as u32) << 8 | (b[2 * n + k] as u32) << 16 | (b[3 * n + k] as u32) << 24;
        prev = prev.wrapping_add(d);
        out.push(prev);
    }
    Ok(out)
}

// ---------------------------------------------------------------- the grid of quantized values

/// the smallest k with 2^k >= x (x > 0, finite); far below for 0
fn ceil_log2(x: f64) -> i32 {
    if !(x > 0.0) {
        return -10_000;
    }
    let bits = x.to_bits();
    let e = ((bits >> 52) & 0x7ff) as i32;
    if e == 0 {
        return -1022; // subnormal: below every step used
    }
    let exp = e - 1023;
    if bits & ((1u64 << 52) - 1) == 0 { exp } else { exp + 1 }
}

/// 2^k as f64 (k within -1000 ..= 1000)
fn pow2(k: i32) -> f64 {
    f64::from_bits(((k + 1023) as u64) << 52)
}

/// 2^k as f32 (k within -126 ..= 127)
pub(super) fn pow2f(k: i32) -> f32 {
    f32::from_bits(((k + 127) as u32) << 23)
}

/// the steps of a grid: k within these, the values' range in steps within 2^24 (exact in f32)
pub(super) const K_MIN: i32 = -100;
pub(super) const K_MAX: i32 = 100;
const SPAN: f64 = 65534.0;
pub(super) const EXACT: i64 = 1 << 24;

/// the grid's exponent for values lo ..= hi: the smallest k with (hi - lo) / 2^k <= 65534 and max(|lo|, |hi|) / 2^k <=
/// 2^24 - 2^16 (an origin and its 16-bit steps within 2^24: every value exact in f32)
pub fn grid_exponent(lo: f64, hi: f64) -> i32 {
    let maxabs = if lo.abs() > hi.abs() { lo.abs() } else { hi.abs() };
    let a = ceil_log2((hi - lo) / SPAN);
    let b = ceil_log2(maxabs / (EXACT - 65536) as f64);
    (if a > b { a } else { b }).clamp(K_MIN, K_MAX)
}

/// the nearest whole number to x (|x| < 2^52), halves up
fn round_f64(x: f64) -> i64 {
    let y = x + 0.5;
    let t = y as i64;
    if (t as f64) > y { t - 1 } else { t }
}

fn floor_f64(x: f64) -> i64 {
    let t = x as i64;
    if (t as f64) > x { t - 1 } else { t }
}

/// values on the grid of exponent k: the origin (in steps) and each value's steps from it
pub(super) fn quantize(v: &[f32], k: i32) -> (i32, Vec<u16>) {
    let step = pow2(k);
    let lo = v.iter().fold(f64::INFINITY, |a, &x| if (x as f64) < a { x as f64 } else { a });
    if v.is_empty() {
        return (0, Vec::new());
    }
    let o = floor_f64(lo / step);
    let q = v.iter().map(|&x| (round_f64(x as f64 / step) - o).clamp(0, 65535) as u16).collect();
    (o as i32, q)
}

/// whether a grid's origin keeps every value exact in f32
pub(super) fn origin_ok(o: i32, k: i32) -> bool {
    (K_MIN..=K_MAX).contains(&k) && (o as i64).abs() <= EXACT && o as i64 + 65535 <= EXACT
}

/// the coarsest step of positions in 16 bits (2^-12 m: a quarter of a millimetre); a mesh that would need a coarser one is
/// written in 24 bits
pub const POSITION_STEP_LOG2: i32 = -12;

/// the grid of a mesh's positions, from the box of its positions (min, max per axis) -> (k, bits): the step 2^k and 16 or 24
/// bits per value (see the module header); the error of every decoded coordinate is at most 2^(k - 1)
pub fn position_grid(lo: [f64; 3], hi: [f64; 3]) -> (i32, u8) {
    let k16 = (0..3).map(|c| grid_exponent(lo[c], hi[c])).max().unwrap_or(0);
    if k16 <= POSITION_STEP_LOG2 {
        return (k16, 16);
    }
    let mut k = POSITION_STEP_LOG2;
    for c in 0..3 {
        let maxabs = if lo[c].abs() > hi[c].abs() { lo[c].abs() } else { hi[c].abs() };
        k = k.max(ceil_log2(maxabs / (EXACT - 2) as f64)).max(ceil_log2((hi[c] - lo[c]) / (EXACT - 2) as f64));
    }
    (k.clamp(K_MIN, K_MAX), 24)
}

/// values on the grid of exponent k in 24 bits: the origin (in steps) and each value's steps from it
pub(super) fn quantize24(v: &[f32], k: i32) -> (i32, Vec<u32>) {
    let step = pow2(k);
    let lo = v.iter().fold(f64::INFINITY, |a, &x| if (x as f64) < a { x as f64 } else { a });
    if v.is_empty() {
        return (0, Vec::new());
    }
    let o = floor_f64(lo / step);
    let q = v.iter().map(|&x| (round_f64(x as f64 / step) - o).clamp(0, (1 << 24) - 1) as u32).collect();
    (o as i32, q)
}

/// 24-bit values as differences to the one before (modulo 2^24), in three byte planes
pub(super) fn put_u24s(w: &mut Vec<u8>, v: &[u32]) {
    let mut prev = 0u32;
    let d: Vec<u32> = v.iter().map(|&x| {
        let r = x.wrapping_sub(prev) & 0xff_ffff;
        prev = x;
        r
    }).collect();
    for s in [0, 8, 16] {
        w.extend(d.iter().map(|x| (*x >> s) as u8));
    }
}

pub(super) fn get_u24s(r: &mut Reader, n: usize) -> Result<Vec<u32>, FormatError> {
    let b = r.take(n.checked_mul(3).ok_or(FormatError::Truncated)?)?;
    let mut out = Vec::with_capacity(n);
    let mut prev = 0u32;
    for k in 0..n {
        let d = b[k] as u32 | (b[n + k] as u32) << 8 | (b[2 * n + k] as u32) << 16;
        prev = prev.wrapping_add(d) & 0xff_ffff;
        out.push(prev);
    }
    Ok(out)
}

// ---------------------------------------------------------------- normals in the octahedral map

fn oct_unfold(u: f64, v: f64) -> [f64; 3] {
    let z = 1.0 - u.abs() - v.abs();
    if z < 0.0 {
        let su = if u >= 0.0 { 1.0 } else { -1.0 };
        let sv = if v >= 0.0 { 1.0 } else { -1.0 };
        [(1.0 - v.abs()) * su, (1.0 - u.abs()) * sv, z]
    } else {
        [u, v, z]
    }
}

fn normalized(p: [f64; 3]) -> [f64; 3] {
    let l = physics::math::sqrt(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
    if l > 0.0 { [p[0] / l, p[1] / l, p[2] / l] } else { [0.0, 0.0, 1.0] }
}

/// a normal's cell of the octahedral map at `bits` per value: the nearest of the four cells around it (a normal of length
/// 0 or not finite: +z)
pub(super) fn oct_encode(n: [f32; 3], bits: u8) -> (u16, u16) {
    let max = ((1u32 << bits) - 1) as f64;
    let (x, y, z) = (n[0] as f64, n[1] as f64, n[2] as f64);
    let l1 = x.abs() + y.abs() + z.abs();
    if !(l1 > 0.0 && l1.is_finite()) {
        let c = round_f64(0.5 * max) as u16;
        return (c, c);
    }
    let (mut u, mut v) = (x / l1, y / l1);
    if z < 0.0 {
        let su = if u >= 0.0 { 1.0 } else { -1.0 };
        let sv = if v >= 0.0 { 1.0 } else { -1.0 };
        (u, v) = ((1.0 - v.abs()) * su, (1.0 - u.abs()) * sv);
    }
    let want = normalized([x, y, z]);
    let fu = floor_f64((u * 0.5 + 0.5) * max).clamp(0, max as i64);
    let fv = floor_f64((v * 0.5 + 0.5) * max).clamp(0, max as i64);
    let mut best = (fu, fv, f64::NEG_INFINITY);
    for (du, dv) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (qu, qv) = ((fu + du).min(max as i64), (fv + dv).min(max as i64));
        let d = oct_decode64(qu as u16, qv as u16, max);
        let dot = d[0] * want[0] + d[1] * want[1] + d[2] * want[2];
        if dot > best.2 {
            best = (qu, qv, dot);
        }
    }
    (best.0 as u16, best.1 as u16)
}

fn oct_decode64(qu: u16, qv: u16, max: f64) -> [f64; 3] {
    normalized(oct_unfold(qu as f64 / max * 2.0 - 1.0, qv as f64 / max * 2.0 - 1.0))
}

pub(super) fn oct_decode(qu: u16, qv: u16, max: f64) -> [f32; 3] {
    let d = oct_decode64(qu, qv, max);
    [d[0] as f32, d[1] as f32, d[2] as f32]
}

// ---------------------------------------------------------------- sections

fn codec_pack(o: &CompactOptions, raw: &[u8]) -> Vec<u8> {
    pack(o.codec, raw)
}

/// a section's raw bytes as the file holds them
pub(super) fn pack(codec: CellCodec, raw: &[u8]) -> Vec<u8> {
    let (id, packed) = match codec {
        CellCodec::Lz4 => (compress::Codec::Lz4, compress::lz4::compress(raw)),
        CellCodec::Zstd(l) => (compress::Codec::Zstd, compress::zstd::compress(raw, l.clamp(1, 19))),
    };
    let mut w = Vec::with_capacity(packed.len() + 12);
    w.push(id.id());
    w.extend_from_slice(&[0, 0, 0]);
    w.extend_from_slice(&(raw.len() as u64).to_le_bytes());
    w.extend_from_slice(&packed);
    w
}

/// a section's raw bytes (at most `most`)
pub(super) fn unpack(s: &[u8], most: u64) -> Result<Vec<u8>, FormatError> {
    codec_unpack(s, &mut { most.min(MAX_RAW) })
}

/// a section's bytes decompressed (at most `left` of the header's decompressed length) -> its raw bytes
pub(super) fn codec_unpack(s: &[u8], left: &mut u64) -> Result<Vec<u8>, FormatError> {
    let mut r = Reader::new(s);
    let head = r.arr::<4>()?;
    if head[1..] != [0, 0, 0] {
        return Err(bad("a section's codec"));
    }
    let n = r.u64()?;
    if n > *left {
        return Err(bad("a section longer than the header says"));
    }
    let data = &s[12..];
    let out = match compress::Codec::from_id(head[0]) {
        Some(compress::Codec::Lz4) => compress::lz4::decompress(data, n as usize),
        Some(compress::Codec::Zstd) => compress::zstd::decompress(data, n as usize),
        _ => return Err(bad("a section's codec")),
    }
    .ok_or_else(|| bad("a section that does not decompress"))?;
    if out.len() as u64 != n {
        return Err(bad("a section's length"));
    }
    *left -= n;
    Ok(out)
}

// ---------------------------------------------------------------- writing

fn mesh_bytes(w: &mut Vec<u8>, m: &CellMesh, o: &CompactOptions) {
    let nv = m.positions.len();
    let nb = if o.normal_bits == 8 { 8 } else { 16 };
    // the uv: quantized where both axes' steps are fine enough
    let axis = |c: usize| -> Vec<f32> { m.uvs.iter().map(|t| t[c]).collect() };
    let (u, v) = (axis(0), axis(1));
    let range = |x: &[f32]| x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &y| ((y as f64).min(a), (y as f64).max(b)));
    let (ru, rv) = (range(&u), range(&v));
    let (ku, kv) = if nv > 0 { (grid_exponent(ru.0, ru.1), grid_exponent(rv.0, rv.1)) } else { (0, 0) };
    let uv_raw = nv > 0 && (ku > o.uv_step_log2 || kv > o.uv_step_log2);
    // positions: one grid for the three axes, an origin each
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in &m.positions {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k] as f64);
            hi[k] = hi[k].max(p[k] as f64);
        }
    }
    let (k, pbits) = if nv > 0 { position_grid(lo, hi) } else { (0, 16) };
    let mode = (nb == 16) as u8 | (uv_raw as u8) << 1 | ((pbits == 24) as u8) << 2;
    w.extend_from_slice(&(nv as u32).to_le_bytes());
    w.extend_from_slice(&(m.indices.len() as u32).to_le_bytes());
    w.push(mode);
    w.push(k as i8 as u8);
    w.push(ku as i8 as u8);
    w.push(kv as i8 as u8);
    let mut planes = Vec::new();
    let mut planes24 = Vec::new();
    for c in 0..3 {
        let comp: Vec<f32> = m.positions.iter().map(|p| p[c]).collect();
        if pbits == 24 {
            let (origin, q) = quantize24(&comp, k);
            w.extend_from_slice(&origin.to_le_bytes());
            planes24.push(q);
        } else {
            let (origin, q) = quantize(&comp, k);
            w.extend_from_slice(&origin.to_le_bytes());
            planes.push(q);
        }
    }
    let uvq = if uv_raw {
        None
    } else {
        let (ou, qu) = quantize(&u, ku);
        let (ov, qv) = quantize(&v, kv);
        w.extend_from_slice(&ou.to_le_bytes());
        w.extend_from_slice(&ov.to_le_bytes());
        Some((qu, qv))
    };
    for q in &planes {
        put_u16s(w, q);
    }
    for q in &planes24 {
        put_u24s(w, q);
    }
    // normals
    let enc: Vec<(u16, u16)> = m.normals.iter().map(|n| oct_encode(*n, nb)).collect();
    if nb == 16 {
        put_u16s(w, &enc.iter().map(|e| e.0).collect::<Vec<_>>());
        put_u16s(w, &enc.iter().map(|e| e.1).collect::<Vec<_>>());
    } else {
        put_u8s(w, &enc.iter().map(|e| e.0 as u8).collect::<Vec<_>>());
        put_u8s(w, &enc.iter().map(|e| e.1 as u8).collect::<Vec<_>>());
    }
    match uvq {
        Some((qu, qv)) => {
            put_u16s(w, &qu);
            put_u16s(w, &qv);
        }
        None => {
            put_u32s(w, &u.iter().map(|x| x.to_bits()).collect::<Vec<_>>());
            put_u32s(w, &v.iter().map(|x| x.to_bits()).collect::<Vec<_>>());
        }
    }
    put_indices(w, &m.indices);
}

/// the boxes of a tree's nodes as the triangles in them make them (leaves grown in their order, inner nodes from their
/// children; children lie after their parent): what TriMesh::with_tree checks, zeros as they come
fn tree_boxes(positions: &[[f32; 3]], tris: &[[u32; 3]], links: &[(u32, u32)]) -> Option<Vec<([f32; 3], [f32; 3])>> {
    let n = links.len();
    let mut boxes = vec![([0.0f32; 3], [0.0f32; 3]); n];
    for i in (0..n).rev() {
        let (first, count) = (links[i].0 as usize, links[i].1 as usize);
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let mut grow = |a: &[f32; 3], b: &[f32; 3]| {
            for k in 0..3 {
                if a[k] < lo[k] {
                    lo[k] = a[k];
                }
                if b[k] > hi[k] {
                    hi[k] = b[k];
                }
            }
        };
        if count == 0 {
            if first <= i || first + 1 >= n {
                return None;
            }
            let (a, b) = (boxes[first], boxes[first + 1]);
            grow(&a.0, &a.1);
            grow(&b.0, &b.1);
        } else {
            for v in tris.get(first..first.checked_add(count)?)? {
                let mut a = *positions.get(v[0] as usize)?;
                let mut b = a;
                for &j in &v[1..] {
                    let p = positions.get(j as usize)?;
                    for k in 0..3 {
                        if p[k] < a[k] {
                            a[k] = p[k];
                        }
                        if p[k] > b[k] {
                            b[k] = p[k];
                        }
                    }
                }
                grow(&a, &b);
            }
        }
        boxes[i] = (lo, hi);
    }
    Some(boxes)
}

/// a mesh collider's tree as the bake builds it -> its bytes (None: no tree)
fn tree_bytes(positions: &[[f32; 3]], indices: &[u32], flags: &[u8]) -> Option<Vec<u8>> {
    let opt = MeshOptions::default();
    let m = if flags.is_empty() { TriMesh::with_options(positions, indices, &opt) } else { TriMesh::with_edge_flags(positions, indices, flags, &opt) }.ok()?;
    let order = m.tree_order();
    let nodes = m.nodes();
    let links: Vec<(u32, u32)> = nodes.iter().map(|n| (n.first, n.count)).collect();
    let tris: Vec<[u32; 3]> = order.iter().map(|&o| [indices[3 * o as usize], indices[3 * o as usize + 1], indices[3 * o as usize + 2]]).collect();
    let boxes = tree_boxes(positions, &tris, &links)?;
    // the zeros of the build's boxes that are -0 where these are +0, or the other way round (the build grows them in
    // another order): six bits a node
    let mut fix: Vec<(u32, u8)> = Vec::new();
    for (i, (n, b)) in nodes.iter().zip(&boxes).enumerate() {
        let mut mask = 0u8;
        for k in 0..3 {
            for (bit, (x, y)) in [(k, (n.min[k], b.0[k])), (3 + k, (n.max[k], b.1[k]))] {
                if x.to_bits() != y.to_bits() {
                    if x != y {
                        return None; // (not the same numbers: the tree is not the one this code makes again)
                    }
                    mask |= 1 << bit;
                }
            }
        }
        if mask != 0 {
            fix.push((i as u32, mask));
        }
    }
    let mut w = Vec::new();
    w.extend_from_slice(&(nodes.len() as u32).to_le_bytes());
    w.extend_from_slice(&(order.len() as u32).to_le_bytes());
    w.extend_from_slice(&(fix.len() as u32).to_le_bytes());
    for (i, l) in links.iter().enumerate() {
        put_var(&mut w, l.1 as u64);
        // an inner node's children lie after it: the distance; a leaf's triangles: their first
        put_var(&mut w, if l.1 == 0 { (l.0 as u64).wrapping_sub(i as u64) } else { l.0 as u64 });
    }
    let mut prev = 0i64;
    for &o in order {
        put_var(&mut w, zigzag(o as i64 - prev));
        prev = o as i64;
    }
    let mut prev = 0u32;
    for (i, mask) in fix {
        put_var(&mut w, (i - prev) as u64);
        w.push(mask);
        prev = i;
    }
    Some(w)
}

fn collider_bytes(w: &mut Writer, c: &CellCollider, o: &CompactOptions) {
    match &c.shape {
        ColliderShape::Mesh { positions, indices, flags } => {
            w.u32(1);
            w.u32(c.layers);
            w.f64s(&c.pos);
            w.f64s(&c.rot);
            w.u32(positions.len() as u32);
            w.u32(indices.len() as u32);
            let tree = if o.trees { tree_bytes(positions, indices, flags) } else { None };
            w.u8(!flags.is_empty() as u8);
            w.u8(tree.is_some() as u8);
            for k in 0..3 {
                put_u32s(&mut w.b, &positions.iter().map(|p| p[k].to_bits()).collect::<Vec<_>>());
            }
            put_indices(&mut w.b, indices);
            w.b.extend_from_slice(flags);
            if let Some(t) = tree {
                w.b.extend_from_slice(&t);
            }
        }
        ColliderShape::Box { half } => {
            w.u32(2);
            w.u32(c.layers);
            w.f64s(&c.pos);
            w.f64s(&c.rot);
            w.f64s(half);
        }
    }
}

/// a cell in version 2 (see the module header)
pub(super) fn encode(cell: &CellData, o: &CompactOptions) -> Vec<u8> {
    let mut raw_total = 0u64;
    let mut body = Writer::default();
    let mut put = |body: &mut Writer, tag: &[u8; 4], raw: &[u8]| {
        raw_total += raw.len() as u64;
        body.section(tag, &codec_pack(o, raw));
    };
    let mut w = Vec::new();
    w.extend_from_slice(&(cell.meshes.len() as u32).to_le_bytes());
    for m in &cell.meshes {
        mesh_bytes(&mut w, m, o);
    }
    put(&mut body, b"QMSH", &w);
    put(&mut body, b"INST", &instances_raw(cell));
    put(&mut body, b"QCOL", &colliders_raw(cell, o));
    with_header(cell, VERSION, body.b, raw_total)
}

/// the instances' section before it is compressed (versions 2 and 3)
pub(super) fn instances_raw(cell: &CellData) -> Vec<u8> {
    let mut w = Writer::default();
    w.u32(cell.instances.len() as u32);
    for i in &cell.instances {
        w.u32(i.mesh);
        w.u32(i.material);
        w.f64s(&i.pos);
        w.f32s(&i.rot);
        w.f32s(&i.scale);
    }
    w.b
}

/// the colliders' section before it is compressed (versions 2 and 3)
pub(super) fn colliders_raw(cell: &CellData, o: &CompactOptions) -> Vec<u8> {
    let mut w = Writer::default();
    w.u32(cell.colliders.len() as u32);
    for c in &cell.colliders {
        collider_bytes(&mut w, c, o);
    }
    w.b
}

/// the header of a compressed version (2, 3) before the body, sealed
pub(super) fn with_header(cell: &CellData, version: u32, body: Vec<u8>, raw_total: u64) -> Vec<u8> {
    let counts = cell.counts();
    let (lo, hi) = cell.bounds();
    let mut h = Writer::default();
    h.b.extend_from_slice(&super::CELL_MAGIC);
    h.u32(version);
    h.u32(CELL_HEADER as u32);
    h.i32(cell.id.x);
    h.i32(cell.id.z);
    h.f64(cell.size);
    h.u64(body.len() as u64);
    h.u64(0);
    h.f32s(&lo);
    h.f32s(&hi);
    h.u32(counts.meshes);
    h.u32(counts.instances);
    h.u32(counts.colliders);
    h.u32(counts.materials);
    h.u64(counts.triangles);
    h.u64(counts.instance_triangles);
    h.u64(counts.collision_triangles);
    h.u64(counts.vertices);
    h.u64(raw_total);
    debug_assert_eq!(h.b.len(), CELL_HEADER);
    h.b.extend_from_slice(&body);
    seal(&mut h.b, CELL_HASH_AT);
    h.b
}

// ---------------------------------------------------------------- reading

fn read_mesh(r: &mut Reader) -> Result<CellMesh, FormatError> {
    let nv = r.u32()? as usize;
    let ni = r.u32()? as usize;
    let mode = r.arr::<1>()?[0];
    if mode & !7 != 0 {
        return Err(bad("a mesh's mode"));
    }
    let (n16, uv_raw, p24) = (mode & 1 != 0, mode & 2 != 0, mode & 4 != 0);
    if nv as u64 > MAX_COUNT as u64 || ni as u64 > MAX_COUNT as u64 || ni % 3 != 0 {
        return Err(bad("a mesh's counts"));
    }
    // the least the streams take: positions 6 or 9, normals 2 or 4, uv 4 or 8 bytes a vertex, an index a byte
    let need = nv as u64 * (if p24 { 9 } else { 6 } + if n16 { 4 } else { 2 } + if uv_raw { 8 } else { 4 }) + ni as u64;
    let ks = r.arr::<3>()?;
    let (k, ku, kv) = (ks[0] as i8 as i32, ks[1] as i8 as i32, ks[2] as i8 as i32);
    let origin = [r.i32()?, r.i32()?, r.i32()?];
    let uvo = if uv_raw { [0, 0] } else { [r.i32()?, r.i32()?] };
    if need > r.left() as u64 {
        return Err(FormatError::Truncated);
    }
    let pos_ok = |o: i32| if p24 { (K_MIN..=K_MAX).contains(&k) && (o as i64).abs() <= EXACT } else { origin_ok(o, k) };
    if nv > 0 && (!origin.iter().all(|&o| pos_ok(o)) || (!uv_raw && !(origin_ok(uvo[0], ku) && origin_ok(uvo[1], kv)))) {
        return Err(bad("a mesh's grid"));
    }
    let mut m = CellMesh { positions: vec![[0.0; 3]; nv], normals: Vec::with_capacity(nv), uvs: vec![[0.0; 2]; nv], indices: Vec::new() };
    let step = pow2f(k.clamp(-126, 127));
    for c in 0..3 {
        if p24 {
            // (24 bits: each value checked to stay within 2^24 steps, exact in f32)
            for (p, x) in m.positions.iter_mut().zip(get_u24s(r, nv)?) {
                let v = x as i64 + origin[c] as i64;
                if v.abs() > EXACT {
                    return Err(bad("a mesh's grid"));
                }
                p[c] = v as f32 * step;
            }
        } else {
            let q = get_u16s(r, nv)?;
            for (p, &x) in m.positions.iter_mut().zip(&q) {
                p[c] = (x as i32 + origin[c]) as f32 * step;
            }
        }
    }
    if n16 {
        let (a, b) = (get_u16s(r, nv)?, get_u16s(r, nv)?);
        for (x, y) in a.into_iter().zip(b) {
            m.normals.push(oct_decode(x, y, 65535.0));
        }
    } else {
        let (a, b) = (get_u8s(r, nv)?, get_u8s(r, nv)?);
        for (x, y) in a.into_iter().zip(b) {
            m.normals.push(oct_decode(x as u16, y as u16, 255.0));
        }
    }
    if uv_raw {
        let (a, b) = (get_u32s(r, nv)?, get_u32s(r, nv)?);
        for (t, (x, y)) in m.uvs.iter_mut().zip(a.into_iter().zip(b)) {
            *t = [f32::from_bits(x), f32::from_bits(y)];
            if !(t[0].is_finite() && t[1].is_finite()) {
                return Err(bad("a uv that is not finite"));
            }
        }
    } else {
        let (su, sv) = (pow2f(ku.clamp(-126, 127)), pow2f(kv.clamp(-126, 127)));
        let (a, b) = (get_u16s(r, nv)?, get_u16s(r, nv)?);
        for (t, (x, y)) in m.uvs.iter_mut().zip(a.into_iter().zip(b)) {
            *t = [(x as i32 + uvo[0]) as f32 * su, (y as i32 + uvo[1]) as f32 * sv];
        }
    }
    m.indices = get_indices(r, ni, nv, "an index beyond the vertices")?;
    Ok(m)
}

/// a mesh collider's tree from its bytes -> the mesh with it when `build` (TriMesh::with_tree checks it; without, the bytes
/// are read as far as their numbers go)
fn read_tree(r: &mut Reader, positions: &[[f32; 3]], indices: &[u32], flags: &[u8], build: bool) -> Result<Option<TriMesh>, FormatError> {
    let n = r.u32()? as usize;
    let no = r.u32()? as usize;
    let nf = r.u32()? as usize;
    // a node takes at least 2 bytes, an order's entry 1, a fix 2
    if (n as u64) * 2 + no as u64 + (nf as u64) * 2 > r.left() as u64 || no > indices.len() / 3 || n > 2 * no.max(1) {
        return Err(bad("a tree's counts"));
    }
    let mut links = Vec::with_capacity(n);
    for i in 0..n {
        let count = get_var(r)?;
        let f = get_var(r)?;
        let first = if count == 0 { f.checked_add(i as u64).ok_or_else(|| bad("a tree's node"))? } else { f };
        if count > u32::MAX as u64 || first > u32::MAX as u64 {
            return Err(bad("a tree's node"));
        }
        links.push((first as u32, count as u32));
    }
    let tri_count = indices.len() / 3;
    let order = get_indices(r, no, tri_count, "a tree's order")?;
    if !build {
        for _ in 0..nf {
            get_var(r)?;
            r.take(1)?;
        }
        return Ok(None);
    }
    let tris: Vec<[u32; 3]> = order.iter().map(|&o| [indices[3 * o as usize], indices[3 * o as usize + 1], indices[3 * o as usize + 2]]).collect();
    // (a leaf's range and an inner node's children are checked here as far as the boxes need, all of it by with_tree)
    for l in &links {
        if l.1 > 0 && (l.0 as u64 + l.1 as u64) > tris.len() as u64 {
            return Err(bad("a tree's leaf"));
        }
    }
    let mut boxes = tree_boxes(positions, &tris, &links).ok_or_else(|| bad("a tree's node"))?;
    let mut at = 0u64;
    for _ in 0..nf {
        at += get_var(r)?;
        let mask = r.arr::<1>()?[0];
        let Some(b) = boxes.get_mut(at as usize) else { return Err(bad("a tree's zeros")) };
        if mask == 0 || mask & 0xc0 != 0 {
            return Err(bad("a tree's zeros"));
        }
        for bit in 0..6 {
            if mask >> bit & 1 == 1 {
                let v = if bit < 3 { &mut b.0[bit] } else { &mut b.1[bit - 3] };
                if *v != 0.0 {
                    return Err(bad("a tree's zeros"));
                }
                *v = -*v;
            }
        }
    }
    let nodes: Vec<BvhNode> = links.iter().zip(&boxes).map(|(l, b)| BvhNode { min: b.0, max: b.1, first: l.0, count: l.1 }).collect();
    TriMesh::with_tree(positions, indices, flags, &MeshOptions::default(), &order, &nodes)
        .map(Some)
        .map_err(|e| FormatError::Invalid(alloc::format!("a collision mesh's tree: {e:?}")))
}

/// a version-2 cell file -> the cell and, per collider, its mesh built from its tree when `trees` and the file has one
pub(super) fn decode(b: &[u8], trees: bool) -> Result<(CellData, Vec<Option<TriMesh>>), FormatError> {
    let head = CellHeader::read(b)?;
    let mut left = super::header_raw_len(b)?;
    if left > MAX_RAW {
        return Err(bad("the sections' length"));
    }
    let body = body_checked(b, &b[CELL_HEADER..], head.body_len, head.hash, CELL_HASH_AT)?;
    let list = sections(body)?;
    let mut cell = CellData::new(head.id, head.size);
    // meshes
    let Some(s) = section(&list, b"QMSH")? else { return Err(bad("no meshes section")) };
    let raw = codec_unpack(s, &mut left)?;
    let mut r = Reader::new(&raw);
    let n = r.count(19, "meshes")?;
    cell.meshes.reserve(n);
    for _ in 0..n {
        cell.meshes.push(read_mesh(&mut r)?);
    }
    if r.left() != 0 {
        return Err(bad("bytes after the meshes"));
    }
    // instances
    let Some(s) = section(&list, b"INST")? else { return Err(bad("no instances section")) };
    let raw = codec_unpack(s, &mut left)?;
    read_instances(&raw, &mut cell)?;
    // colliders
    let Some(s) = section(&list, b"QCOL")? else { return Err(bad("no colliders section")) };
    let raw = codec_unpack(s, &mut left)?;
    if left != 0 {
        return Err(bad("the sections are shorter than the header says"));
    }
    let built = read_colliders(&raw, &mut cell, trees)?;
    if cell.counts() != head.counts {
        return Err(bad("the header's counts are not the cell's"));
    }
    Ok((cell, built))
}

/// the instances' section decompressed, into the cell (its meshes there already) (versions 2 and 3)
pub(super) fn read_instances(raw: &[u8], cell: &mut CellData) -> Result<(), FormatError> {
    let mut r = Reader::new(raw);
    let n = r.count(60, "instances")?;
    cell.instances.reserve(n);
    for _ in 0..n {
        let mesh = r.u32()?;
        let material = r.u32()?;
        let pos = r.f64x3()?;
        let rot = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
        let scale = r.f32x3()?;
        if mesh as usize >= cell.meshes.len() {
            return Err(bad("an instance of a mesh the cell does not have"));
        }
        if !finite64(&pos) || !rot.iter().all(|v| v.is_finite()) || !finite3(&scale) {
            return Err(bad("an instance's placement is not finite"));
        }
        cell.instances.push(CellInstance { mesh, material, pos, rot, scale });
    }
    if r.left() != 0 {
        return Err(bad("bytes after the instances"));
    }
    Ok(())
}

/// the colliders' section decompressed, into the cell -> per collider its mesh from its tree when `trees` (versions 2 and 3)
pub(super) fn read_colliders(raw: &[u8], cell: &mut CellData, trees: bool) -> Result<Vec<Option<TriMesh>>, FormatError> {
    let mut r = Reader::new(raw);
    let n = r.count(64, "colliders")?;
    cell.colliders.reserve(n);
    let mut built = Vec::with_capacity(n);
    for _ in 0..n {
        let kind = r.u32()?;
        let layers = r.u32()?;
        let pos = r.f64x3()?;
        let rot = [r.f64()?, r.f64()?, r.f64()?, r.f64()?];
        if !finite64(&pos) || !finite64(&rot) {
            return Err(bad("a collider's placement is not finite"));
        }
        let (shape, tree) = match kind {
            1 => {
                let nv = r.u32()? as usize;
                let ni = r.u32()? as usize;
                let fl = r.arr::<2>()?;
                if fl[0] > 1 || fl[1] > 1 {
                    return Err(bad("a collider's flags"));
                }
                let (has_flags, has_tree) = (fl[0] == 1, fl[1] == 1);
                if nv as u64 > MAX_COUNT as u64 || ni as u64 > MAX_COUNT as u64 || ni % 3 != 0 {
                    return Err(bad("a collider's counts"));
                }
                if nv as u64 * 12 + ni as u64 + if has_flags { ni as u64 / 3 } else { 0 } > r.left() as u64 {
                    return Err(FormatError::Truncated);
                }
                let mut positions = vec![[0.0f32; 3]; nv];
                for k in 0..3 {
                    for (p, x) in positions.iter_mut().zip(get_u32s(&mut r, nv)?) {
                        p[k] = f32::from_bits(x);
                    }
                }
                if !positions.iter().all(finite3) {
                    return Err(bad("a collider's position that is not finite"));
                }
                let indices = get_indices(&mut r, ni, nv, "a collider's index beyond its vertices")?;
                let flags = if has_flags {
                    let f = r.take(ni / 3)?;
                    if f.iter().any(|&x| x & 0xc0 != 0) {
                        return Err(bad("a collider's edge flags"));
                    }
                    f.to_vec()
                } else {
                    Vec::new()
                };
                // (a cell read for its data alone reads the tree's bytes as far as their numbers go and makes no mesh)
                let tree = if has_tree { read_tree(&mut r, &positions, &indices, &flags, trees)? } else { None };
                (ColliderShape::Mesh { positions, indices, flags }, tree)
            }
            2 => {
                let half = r.f64x3()?;
                if !half.iter().all(|v| v.is_finite() && *v > 0.0) {
                    return Err(bad("a box's half sizes"));
                }
                (ColliderShape::Box { half }, None)
            }
            _ => return Err(bad("a collider of an unknown kind")),
        };
        cell.colliders.push(CellCollider { pos, rot, layers, shape });
        built.push(tree);
    }
    if r.left() != 0 {
        return Err(bad("bytes after the colliders"));
    }
    Ok(built)
}

// levels -- (engine wave L2, piece P2) version 3 of the cell file: version 2's cell with each mesh's levels of detail as
// triangles over its own vertices, a model's groups, and the meshes' values quantized as in version 2 or as their exact bits
// (docs/GAMECORE.md "Kompakte Zellen", docs/ENGINE_LEISTUNG.md "Umsetzung L2: Netze")
//
// The header is version 2's with the version 3 (the sections' decompressed length in bytes 120..128, never 0).  The
// sections, each compressed as in version 2 (a codec, three zero bytes, the decompressed length, the bytes):
//
//   QMS3     per mesh its counts and how its values are written, no streams: the vertices, the full level's indices, a mode,
//            the grids of its positions and uv (as version 2), its coarser levels finest first (the share of the view's height
//            below which each is drawn, the vertices it reaches, its indices)
//   QLV0 ..  the bands, one per rank of level: rank 0 is a mesh's coarsest level, its full level the last rank.  Band j holds,
//            for every mesh with more than j ranks, the streams of the vertices its rank j adds to the ranks before it and that
//            rank's indices.  A mesh's vertices are ordered for this: those its coarsest level uses first, then those the next
//            one adds, then the rest of the full level's, then any no level uses; so every level reads a beginning of them and
//            band 0 alone draws each mesh at its coarsest (a later reader may unpack no more than it needs)
//   GRUP     a model's groups: a name (UTF-8), its parts (a mesh of the file, a material of whoever reads it)
//   INST, QCOL   as version 2
//   QCLU     reserved for clusters of about 64 triangles over a mesh's vertices (engine piece Z6, a later wave): written by
//            none yet; this reader counts its decompressed length in the header's and skips it
//
// A mesh's mode: positions in 16 or 24 bits of the mesh's grid (version 2's position_grid) or as their f32 bits, normals in
// the octahedral map in 8 or 16 bits or as their f32 bits, uv in 16-bit steps (where a step is fine enough) or as their f32
// bits.  f32 bits go as differences of the bits to the vertex before in four byte planes (like QCOL's positions): a mesh
// written exactly (LevelOptions::exact, the default) comes back bit for bit, only its vertices in the order above.  Each
// band's streams start their differences anew.
//
// decode never panics and refuses what is wrong: every count against what the header's length allows before anything is
// allocated, every level's indices below the vertices it reaches, the ranks' vertices growing, every exact value finite, every
// decompressed length exact; gametest's group cellv3 cuts, flips and forges it.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use physics::TriMesh;

use super::compact::{self, get_indices, get_u16s, get_u24s, get_u32s, get_u8s, oct_decode, oct_encode, origin_ok, pow2f, put_indices, put_u16s, put_u24s, put_u32s, put_u8s,
                     quantize, quantize24, EXACT, K_MAX, K_MIN};
use super::{body_checked, sections, section, CellData, CellHeader, CellMesh, CompactOptions, FormatError, Reader, Writer, bad, grid_exponent, position_grid, MAX_COUNT, CELL_HEADER};

/// the version of the cell file with levels
pub const VERSION: u32 = 3;
/// the most levels a mesh has in version 3, its full one with them
pub const MAX_LEVELS: usize = 8;
/// the longest name of a group (bytes)
pub const MAX_GROUP_NAME: usize = 1024;

/// a coarser level of a mesh: its triangles over the mesh's vertices
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshLevel {
    /// drawn below this share of the view's height (render3d's Lod::below)
    pub below: f32,
    /// three per triangle, indices of the mesh's vertices
    pub indices: Vec<u32>,
}

impl MeshLevel {
    /// the level as a mesh of its own: the vertices it uses in their order in `full`, its triangles over them (None: an
    /// index beyond `full`'s vertices)
    pub fn mesh(&self, full: &CellMesh) -> Option<CellMesh> {
        let n = full.positions.len();
        if full.normals.len() != n || full.uvs.len() != n {
            return None;
        }
        let mut map = vec![u32::MAX; self.indices.iter().map(|&i| i as usize + 1).max().unwrap_or(0)];
        if map.len() > n {
            return None;
        }
        for &i in &self.indices {
            map[i as usize] = 0;
        }
        let mut m = CellMesh::default();
        for (k, slot) in map.iter_mut().enumerate() {
            if *slot == 0 {
                *slot = m.positions.len() as u32;
                m.positions.push(full.positions[k]);
                m.normals.push(full.normals[k]);
                m.uvs.push(full.uvs[k]);
            }
        }
        m.indices = self.indices.iter().map(|&i| map[i as usize]).collect();
        Some(m)
    }
}

/// a part of a group: a mesh of the file with a material of whoever reads it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroupPart {
    pub mesh: u32,
    pub material: u32,
}

/// what moves together in a model: its name, its meshes
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelGroup {
    pub name: String,
    pub parts: Vec<GroupPart>,
}

/// how a cell is written in version 3 (LeveledCell::encode)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelOptions {
    /// the codec of the sections and the colliders' trees; with `exact` false also how the meshes are quantized (as version 2)
    pub compact: CompactOptions,
    /// every position, normal and uv as its f32 bits: the file gives back what it was given
    pub exact: bool,
}

impl Default for LevelOptions {
    /// exact, Zstandard at level 3, the trees stored
    fn default() -> LevelOptions {
        LevelOptions { compact: CompactOptions::default(), exact: true }
    }
}

/// a cell of version 3: a cell with, per mesh, its coarser levels and a model's groups
#[derive(Clone, Debug, PartialEq)]
pub struct LeveledCell {
    pub cell: CellData,
    /// per mesh of the cell its coarser levels, finest first (at most MAX_LEVELS - 1)
    pub levels: Vec<Vec<MeshLevel>>,
    pub groups: Vec<ModelGroup>,
}

// ---------------------------------------------------------------- the mode of a mesh

const N16: u8 = 1;
const UV_F32: u8 = 2;
const P24: u8 = 4;
const P_F32: u8 = 8;
const N_F32: u8 = 16;

/// a mode that can be: no bit beyond these, positions in 24 bits or f32, normals in 16 bits or f32
fn mode_ok(mode: u8) -> bool {
    mode & !31 == 0 && mode & (P24 | P_F32) != (P24 | P_F32) && mode & (N16 | N_F32) != (N16 | N_F32)
}

/// the least bytes a vertex takes in the streams of a mode
fn vertex_bytes(mode: u8) -> u64 {
    let p = if mode & P_F32 != 0 { 12 } else if mode & P24 != 0 { 9 } else { 6 };
    let n = if mode & N_F32 != 0 { 12 } else if mode & N16 != 0 { 4 } else { 2 };
    let t = if mode & UV_F32 != 0 { 8 } else { 4 };
    p + n + t
}

// ---------------------------------------------------------------- the order of a mesh's vertices

/// a mesh's vertices in the file's order: (new -> old, old -> new, the vertices each rank reaches); None: an index beyond
/// the vertices
fn plan(m: &CellMesh, levels: &[MeshLevel]) -> Option<(Vec<u32>, Vec<u32>, Vec<u32>)> {
    let nv = m.positions.len();
    let mut inv = vec![u32::MAX; nv];
    let mut order: Vec<u32> = Vec::with_capacity(nv);
    let mut prefix = Vec::with_capacity(levels.len() + 1);
    let mut take = |ix: &[u32], order: &mut Vec<u32>| -> Option<()> {
        for &i in ix {
            let slot = inv.get_mut(i as usize)?;
            if *slot == u32::MAX {
                *slot = order.len() as u32;
                order.push(i);
            }
        }
        Some(())
    };
    for l in levels.iter().rev() {
        take(&l.indices, &mut order)?;
        prefix.push(order.len() as u32);
    }
    take(&m.indices, &mut order)?;
    for i in 0..nv as u32 {
        if inv[i as usize] == u32::MAX {
            inv[i as usize] = order.len() as u32;
            order.push(i);
        }
    }
    prefix.push(nv as u32);
    Some((order, inv, prefix))
}

impl LeveledCell {
    /// a cell without levels or groups
    pub fn new(cell: CellData) -> LeveledCell {
        let levels = vec![Vec::new(); cell.meshes.len()];
        LeveledCell { cell, levels, groups: Vec::new() }
    }

    /// the same cell with each mesh's vertices in the order the file keeps them (see the module header): what decode gives
    /// back of an exact file.  The cell as it is when a level's index is beyond its mesh's vertices
    pub fn ordered(&self) -> LeveledCell {
        let mut out = self.clone();
        for (k, m) in out.cell.meshes.iter_mut().enumerate() {
            let none = Vec::new();
            let lv = self.levels.get(k).unwrap_or(&none);
            let Some((order, inv, _)) = plan(m, lv) else { continue };
            let pick = |v: &[[f32; 3]]| order.iter().map(|&o| v[o as usize]).collect::<Vec<_>>();
            if m.normals.len() != m.positions.len() || m.uvs.len() != m.positions.len() {
                continue;
            }
            m.positions = pick(&m.positions);
            m.normals = pick(&m.normals);
            m.uvs = order.iter().map(|&o| m.uvs[o as usize]).collect();
            for i in m.indices.iter_mut() {
                *i = inv[*i as usize];
            }
            if let Some(ls) = out.levels.get_mut(k) {
                for l in ls.iter_mut() {
                    for i in l.indices.iter_mut() {
                        *i = inv[*i as usize];
                    }
                }
            }
        }
        out
    }

    /// the cell file's bytes in version 3 (see the module header).  Err: levels for other meshes than the cell has, more
    /// than MAX_LEVELS - 1 of a mesh, a level's index beyond its vertices or not in threes, a mesh's values not one per
    /// vertex, a level's share not finite or below 0, a group's mesh beyond the cell's or its name too long
    pub fn encode(&self, o: &LevelOptions) -> Result<Vec<u8>, FormatError> {
        let cell = &self.cell;
        if self.levels.len() != cell.meshes.len() {
            return Err(bad("levels for other meshes than the cell has"));
        }
        let mut heads = Writer::default();
        heads.u32(cell.meshes.len() as u32);
        let ranks = self.levels.iter().map(|l| l.len() + 1).max().unwrap_or(0);
        let mut bands: Vec<Vec<u8>> = vec![Vec::new(); ranks];
        for (m, lv) in cell.meshes.iter().zip(&self.levels) {
            mesh_bytes(&mut heads, &mut bands, m, lv, o)?;
        }
        let mut groups = Writer::default();
        groups.u32(self.groups.len() as u32);
        for g in &self.groups {
            if g.name.len() > MAX_GROUP_NAME {
                return Err(bad("a group's name too long"));
            }
            groups.u16(g.name.len() as u16);
            groups.b.extend_from_slice(g.name.as_bytes());
            groups.u32(g.parts.len() as u32);
            for p in &g.parts {
                if p.mesh as usize >= cell.meshes.len() {
                    return Err(bad("a group's mesh beyond the cell's"));
                }
                groups.u32(p.mesh);
                groups.u32(p.material);
            }
        }
        let codec = o.compact.codec;
        let mut raw_total = 0u64;
        let mut body = Writer::default();
        let mut put = |body: &mut Writer, tag: &[u8; 4], raw: &[u8]| {
            raw_total += raw.len() as u64;
            body.section(tag, &compact::pack(codec, raw));
        };
        put(&mut body, b"QMS3", &heads.b);
        for (j, b) in bands.iter().enumerate() {
            put(&mut body, &band_tag(j), b);
        }
        put(&mut body, b"GRUP", &groups.b);
        put(&mut body, b"INST", &compact::instances_raw(cell));
        put(&mut body, b"QCOL", &compact::colliders_raw(cell, &o.compact));
        Ok(compact::with_header(cell, VERSION, body.b, raw_total))
    }

    /// a cell file of version 3 -> the cell with its levels and groups (never panics; refuses what is wrong)
    pub fn decode(b: &[u8]) -> Result<LeveledCell, FormatError> {
        decode(b, false).map(|x| x.0)
    }

    /// the same, and per collider its mesh made from the tree the file stores (as CellData::decode_with_trees)
    pub fn decode_with_trees(b: &[u8]) -> Result<(LeveledCell, Vec<Option<TriMesh>>), FormatError> {
        decode(b, true)
    }
}

/// the tag of band j (j < MAX_LEVELS)
fn band_tag(j: usize) -> [u8; 4] {
    [b'Q', b'L', b'V', b'0' + j as u8]
}

// ---------------------------------------------------------------- writing

/// a mesh's header into `heads`, its bands' bytes into `bands`
fn mesh_bytes(heads: &mut Writer, bands: &mut [Vec<u8>], m: &CellMesh, levels: &[MeshLevel], o: &LevelOptions) -> Result<(), FormatError> {
    let nv = m.positions.len();
    if m.normals.len() != nv || m.uvs.len() != nv {
        return Err(bad("a mesh's values not one per vertex"));
    }
    if levels.len() + 1 > MAX_LEVELS {
        return Err(bad("more levels than a mesh may have"));
    }
    if m.indices.len() % 3 != 0 || levels.iter().any(|l| l.indices.len() % 3 != 0 || !(l.below.is_finite() && l.below >= 0.0)) {
        return Err(bad("a level's indices not in threes or its share not a share"));
    }
    let (order, inv, prefix) = plan(m, levels).ok_or_else(|| bad("an index beyond the vertices"))?;
    let pos: Vec<[f32; 3]> = order.iter().map(|&k| m.positions[k as usize]).collect();
    let nor: Vec<[f32; 3]> = order.iter().map(|&k| m.normals[k as usize]).collect();
    let uv: Vec<[f32; 2]> = order.iter().map(|&k| m.uvs[k as usize]).collect();
    let axis3 = |v: &[[f32; 3]], c: usize| -> Vec<f32> { v.iter().map(|p| p[c]).collect() };
    let (u, v) = (uv.iter().map(|t| t[0]).collect::<Vec<f32>>(), uv.iter().map(|t| t[1]).collect::<Vec<f32>>());
    // the mode and the grids (as version 2)
    let co = &o.compact;
    let mode;
    let (mut k, mut ku, mut kv) = (0i32, 0i32, 0i32);
    let mut origins: Vec<i32> = Vec::new();
    let mut p16: Vec<Vec<u16>> = Vec::new();
    let mut p24: Vec<Vec<u32>> = Vec::new();
    let mut uvq: Vec<Vec<u16>> = Vec::new();
    if o.exact {
        mode = P_F32 | N_F32 | UV_F32;
    } else {
        let range = |x: &[f32]| x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &y| ((y as f64).min(a), (y as f64).max(b)));
        let (ru, rv) = (range(&u), range(&v));
        (ku, kv) = if nv > 0 { (grid_exponent(ru.0, ru.1), grid_exponent(rv.0, rv.1)) } else { (0, 0) };
        let uv_raw = nv > 0 && (ku > co.uv_step_log2 || kv > co.uv_step_log2);
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &pos {
            for c in 0..3 {
                lo[c] = lo[c].min(p[c] as f64);
                hi[c] = hi[c].max(p[c] as f64);
            }
        }
        let (kk, bits) = if nv > 0 { position_grid(lo, hi) } else { (0, 16) };
        k = kk;
        mode = if co.normal_bits == 8 { 0 } else { N16 } | if uv_raw { UV_F32 } else { 0 } | if bits == 24 { P24 } else { 0 };
        for c in 0..3 {
            let comp = axis3(&pos, c);
            if bits == 24 {
                let (origin, q) = quantize24(&comp, k);
                origins.push(origin);
                p24.push(q);
            } else {
                let (origin, q) = quantize(&comp, k);
                origins.push(origin);
                p16.push(q);
            }
        }
        if !uv_raw {
            let (ou, qu) = quantize(&u, ku);
            let (ov, qv) = quantize(&v, kv);
            origins.extend_from_slice(&[ou, ov]);
            uvq = alloc::vec![qu, qv];
        }
    }
    heads.u32(nv as u32);
    heads.u32(m.indices.len() as u32);
    heads.u8(mode);
    heads.u8(k as i8 as u8);
    heads.u8(ku as i8 as u8);
    heads.u8(kv as i8 as u8);
    for x in &origins {
        heads.i32(*x);
    }
    heads.u8(levels.len() as u8);
    // (finest first, as given; prefix is coarsest first)
    for (i, l) in levels.iter().enumerate() {
        heads.f32(l.below);
        heads.u32(prefix[levels.len() - 1 - i]);
        heads.u32(l.indices.len() as u32);
    }
    // the streams in their values' form, once for the whole mesh
    let bits3 = |v: &[[f32; 3]], c: usize| -> Vec<u32> { v.iter().map(|p| p[c].to_bits()).collect() };
    let nbits: Vec<Vec<u32>> = if mode & N_F32 != 0 { (0..3).map(|c| bits3(&nor, c)).collect() } else { Vec::new() };
    let pbits: Vec<Vec<u32>> = if mode & P_F32 != 0 { (0..3).map(|c| bits3(&pos, c)).collect() } else { Vec::new() };
    let nq: Vec<(u16, u16)> = if mode & N_F32 == 0 { nor.iter().map(|n| oct_encode(*n, if mode & N16 != 0 { 16 } else { 8 })).collect() } else { Vec::new() };
    let (nqa, nqb): (Vec<u16>, Vec<u16>) = nq.iter().copied().unzip();
    let uvbits: Vec<Vec<u32>> = if mode & UV_F32 != 0 { alloc::vec![u.iter().map(|x| x.to_bits()).collect(), v.iter().map(|x| x.to_bits()).collect()] } else { Vec::new() };
    let ranks = levels.len() + 1;
    for (j, band) in bands.iter_mut().enumerate().take(ranks) {
        let (a, b) = (if j == 0 { 0 } else { prefix[j - 1] as usize }, prefix[j] as usize);
        if mode & P_F32 != 0 {
            for c in 0..3 {
                put_u32s(band, &pbits[c][a..b]);
            }
        } else if mode & P24 != 0 {
            for c in 0..3 {
                put_u24s(band, &p24[c][a..b]);
            }
        } else {
            for c in 0..3 {
                put_u16s(band, &p16[c][a..b]);
            }
        }
        if mode & N_F32 != 0 {
            for c in 0..3 {
                put_u32s(band, &nbits[c][a..b]);
            }
        } else if mode & N16 != 0 {
            put_u16s(band, &nqa[a..b]);
            put_u16s(band, &nqb[a..b]);
        } else {
            put_u8s(band, &nqa[a..b].iter().map(|&x| x as u8).collect::<Vec<_>>());
            put_u8s(band, &nqb[a..b].iter().map(|&x| x as u8).collect::<Vec<_>>());
        }
        if mode & UV_F32 != 0 {
            put_u32s(band, &uvbits[0][a..b]);
            put_u32s(band, &uvbits[1][a..b]);
        } else {
            put_u16s(band, &uvq[0][a..b]);
            put_u16s(band, &uvq[1][a..b]);
        }
        let ix: Vec<u32> = if j + 1 == ranks { m.indices.iter().map(|&i| inv[i as usize]).collect() } else { levels[levels.len() - 1 - j].indices.iter().map(|&i| inv[i as usize]).collect() };
        put_indices(band, &ix);
    }
    Ok(())
}

// ---------------------------------------------------------------- reading

/// a mesh's header in QMS3
struct Head {
    nv: usize,
    ni: usize,
    mode: u8,
    k: i32,
    ku: i32,
    kv: i32,
    origin: [i32; 3],
    uvo: [i32; 2],
    /// coarser levels, finest first: (below, the vertices it reaches, its indices)
    levels: Vec<(f32, u32, u32)>,
}

impl Head {
    fn ranks(&self) -> usize {
        self.levels.len() + 1
    }

    /// the vertices rank j reaches (the full level: all of them)
    fn reach(&self, j: usize) -> usize {
        if j + 1 >= self.ranks() { self.nv } else { self.levels[self.levels.len() - 1 - j].1 as usize }
    }

    /// the indices of rank j
    fn indices(&self, j: usize) -> usize {
        if j + 1 >= self.ranks() { self.ni } else { self.levels[self.levels.len() - 1 - j].2 as usize }
    }
}

fn read_head(r: &mut Reader) -> Result<Head, FormatError> {
    let nv = r.u32()? as usize;
    let ni = r.u32()? as usize;
    let b = r.arr::<4>()?;
    let mode = b[0];
    let (k, ku, kv) = (b[1] as i8 as i32, b[2] as i8 as i32, b[3] as i8 as i32);
    if !mode_ok(mode) {
        return Err(bad("a mesh's mode"));
    }
    if nv as u64 > MAX_COUNT as u64 || ni as u64 > MAX_COUNT as u64 || ni % 3 != 0 {
        return Err(bad("a mesh's counts"));
    }
    let mut origin = [0i32; 3];
    if mode & P_F32 == 0 {
        origin = [r.i32()?, r.i32()?, r.i32()?];
        let ok = |o: i32| if mode & P24 != 0 { (K_MIN..=K_MAX).contains(&k) && (o as i64).abs() <= EXACT } else { origin_ok(o, k) };
        if nv > 0 && !origin.iter().all(|&o| ok(o)) {
            return Err(bad("a mesh's grid"));
        }
    }
    let mut uvo = [0i32; 2];
    if mode & UV_F32 == 0 {
        uvo = [r.i32()?, r.i32()?];
        if nv > 0 && !(origin_ok(uvo[0], ku) && origin_ok(uvo[1], kv)) {
            return Err(bad("a mesh's grid"));
        }
    }
    let n = r.arr::<1>()?[0] as usize;
    if n + 1 > MAX_LEVELS {
        return Err(bad("more levels than a mesh may have"));
    }
    let mut levels = Vec::with_capacity(n);
    for _ in 0..n {
        let below = r.f32()?;
        let reach = r.u32()?;
        let count = r.u32()?;
        if !(below.is_finite() && below >= 0.0) || reach as usize > nv || count > MAX_COUNT || count % 3 != 0 {
            return Err(bad("a mesh's level"));
        }
        levels.push((below, reach, count));
    }
    // (the ranks reach more vertices the finer they are: finest first here, so they shrink)
    if levels.windows(2).any(|w| w[1].1 > w[0].1) {
        return Err(bad("a mesh's levels reach vertices out of order"));
    }
    Ok(Head { nv, ni, mode, k, ku, kv, origin, uvo, levels })
}

/// the streams of vertices a..b of a mesh
fn read_range(r: &mut Reader, h: &Head, m: &mut CellMesh, a: usize, b: usize) -> Result<(), FormatError> {
    let n = b - a;
    if (n as u64) * vertex_bytes(h.mode) > r.left() as u64 {
        return Err(FormatError::Truncated);
    }
    if h.mode & P_F32 != 0 {
        for c in 0..3 {
            for (p, x) in m.positions[a..b].iter_mut().zip(get_u32s(r, n)?) {
                p[c] = f32::from_bits(x);
                if !p[c].is_finite() {
                    return Err(bad("a position that is not finite"));
                }
            }
        }
    } else {
        let step = pow2f(h.k.clamp(-126, 127));
        for c in 0..3 {
            if h.mode & P24 != 0 {
                for (p, x) in m.positions[a..b].iter_mut().zip(get_u24s(r, n)?) {
                    let v = x as i64 + h.origin[c] as i64;
                    if v.abs() > EXACT {
                        return Err(bad("a mesh's grid"));
                    }
                    p[c] = v as f32 * step;
                }
            } else {
                for (p, x) in m.positions[a..b].iter_mut().zip(get_u16s(r, n)?) {
                    p[c] = (x as i32 + h.origin[c]) as f32 * step;
                }
            }
        }
    }
    if h.mode & N_F32 != 0 {
        for c in 0..3 {
            for (p, x) in m.normals[a..b].iter_mut().zip(get_u32s(r, n)?) {
                p[c] = f32::from_bits(x);
                if !p[c].is_finite() {
                    return Err(bad("a normal that is not finite"));
                }
            }
        }
    } else if h.mode & N16 != 0 {
        let (x, y) = (get_u16s(r, n)?, get_u16s(r, n)?);
        for (p, (x, y)) in m.normals[a..b].iter_mut().zip(x.into_iter().zip(y)) {
            *p = oct_decode(x, y, 65535.0);
        }
    } else {
        let (x, y) = (get_u8s(r, n)?, get_u8s(r, n)?);
        for (p, (x, y)) in m.normals[a..b].iter_mut().zip(x.into_iter().zip(y)) {
            *p = oct_decode(x as u16, y as u16, 255.0);
        }
    }
    if h.mode & UV_F32 != 0 {
        let (x, y) = (get_u32s(r, n)?, get_u32s(r, n)?);
        for (t, (x, y)) in m.uvs[a..b].iter_mut().zip(x.into_iter().zip(y)) {
            *t = [f32::from_bits(x), f32::from_bits(y)];
            if !(t[0].is_finite() && t[1].is_finite()) {
                return Err(bad("a uv that is not finite"));
            }
        }
    } else {
        let (su, sv) = (pow2f(h.ku.clamp(-126, 127)), pow2f(h.kv.clamp(-126, 127)));
        let (x, y) = (get_u16s(r, n)?, get_u16s(r, n)?);
        for (t, (x, y)) in m.uvs[a..b].iter_mut().zip(x.into_iter().zip(y)) {
            *t = [(x as i32 + h.uvo[0]) as f32 * su, (y as i32 + h.uvo[1]) as f32 * sv];
        }
    }
    Ok(())
}

/// a version-3 cell file -> the cell with its levels and groups and, per collider, its mesh from its tree when `trees`
pub(super) fn decode(b: &[u8], trees: bool) -> Result<(LeveledCell, Vec<Option<TriMesh>>), FormatError> {
    let head = CellHeader::read(b)?;
    if super::cell_version(b)? != VERSION {
        return Err(bad("not a cell file of version 3"));
    }
    let mut left = super::header_raw_len(b)?;
    if left > compact::MAX_RAW {
        return Err(bad("the sections' length"));
    }
    let body = body_checked(b, &b[CELL_HEADER..], head.body_len, head.hash, super::CELL_HASH_AT)?;
    let list = sections(body)?;
    // the meshes' headers
    let Some(s) = section(&list, b"QMS3")? else { return Err(bad("no meshes section")) };
    let raw = compact::codec_unpack(s, &mut left)?;
    let mut r = Reader::new(&raw);
    // (a mesh's header takes at least 13 bytes: counts, mode and grids' exponents, levels)
    let n = r.count(13, "meshes")?;
    let mut heads = Vec::with_capacity(n);
    for _ in 0..n {
        heads.push(read_head(&mut r)?);
    }
    if r.left() != 0 {
        return Err(bad("bytes after the meshes"));
    }
    // what the streams take at least, against what the header says the sections hold, before anything is allocated
    let need: u64 = heads.iter().map(|h| h.nv as u64 * vertex_bytes(h.mode) + h.ni as u64 + h.levels.iter().map(|l| l.2 as u64).sum::<u64>()).sum();
    if need > left {
        return Err(bad("meshes larger than the sections"));
    }
    let mut cell = CellData::new(head.id, head.size);
    cell.meshes = heads.iter().map(|h| CellMesh { positions: vec![[0.0; 3]; h.nv], normals: vec![[0.0; 3]; h.nv], uvs: vec![[0.0; 2]; h.nv], indices: Vec::new() }).collect();
    let mut levels: Vec<Vec<MeshLevel>> = heads.iter().map(|h| vec![MeshLevel::default(); h.levels.len()]).collect();
    // the bands
    let ranks = heads.iter().map(Head::ranks).max().unwrap_or(0);
    for j in 0..MAX_LEVELS {
        let s = section(&list, &band_tag(j))?;
        let s = match (s, j < ranks) {
            (Some(s), true) => s,
            (None, false) => continue,
            _ => return Err(bad("the bands are not the meshes' levels")),
        };
        let raw = compact::codec_unpack(s, &mut left)?;
        let mut r = Reader::new(&raw);
        for ((h, m), lv) in heads.iter().zip(cell.meshes.iter_mut()).zip(levels.iter_mut()) {
            if j >= h.ranks() {
                continue;
            }
            let (a, b) = (if j == 0 { 0 } else { h.reach(j - 1) }, h.reach(j));
            read_range(&mut r, h, m, a, b)?;
            let ix = get_indices(&mut r, h.indices(j), b, "an index beyond the vertices its level reaches")?;
            if j + 1 == h.ranks() {
                m.indices = ix;
            } else {
                let k = h.levels.len() - 1 - j;
                lv[k] = MeshLevel { below: h.levels[k].0, indices: ix };
            }
        }
        if r.left() != 0 {
            return Err(bad("bytes after a band"));
        }
    }
    // the groups
    let Some(s) = section(&list, b"GRUP")? else { return Err(bad("no groups section")) };
    let raw = compact::codec_unpack(s, &mut left)?;
    let mut r = Reader::new(&raw);
    let n = r.count(6, "groups")?;
    let mut groups = Vec::with_capacity(n);
    for _ in 0..n {
        let len = r.u16()? as usize;
        if len > MAX_GROUP_NAME {
            return Err(bad("a group's name too long"));
        }
        let name = core::str::from_utf8(r.take(len)?).map_err(|_| bad("a group's name that is not UTF-8"))?;
        let np = r.count(8, "a group's parts")?;
        let mut parts = Vec::with_capacity(np);
        for _ in 0..np {
            let (mesh, material) = (r.u32()?, r.u32()?);
            if mesh as usize >= cell.meshes.len() {
                return Err(bad("a group's mesh the cell does not have"));
            }
            parts.push(GroupPart { mesh, material });
        }
        groups.push(ModelGroup { name: String::from(name), parts });
    }
    if r.left() != 0 {
        return Err(bad("bytes after the groups"));
    }
    // (the clusters of a later wave: their decompressed length counted in the header's, not unpacked)
    if let Some(s) = section(&list, b"QCLU")? {
        let mut r = Reader::new(s);
        let c = r.arr::<4>()?;
        let n = r.u64()?;
        if c[1..] != [0, 0, 0] || compress::Codec::from_id(c[0]).is_none() || n > left {
            return Err(bad("the clusters' section"));
        }
        left -= n;
    }
    // instances and colliders as version 2
    let Some(s) = section(&list, b"INST")? else { return Err(bad("no instances section")) };
    let raw = compact::codec_unpack(s, &mut left)?;
    compact::read_instances(&raw, &mut cell)?;
    let Some(s) = section(&list, b"QCOL")? else { return Err(bad("no colliders section")) };
    let raw = compact::codec_unpack(s, &mut left)?;
    if left != 0 {
        return Err(bad("the sections are shorter than the header says"));
    }
    let built = compact::read_colliders(&raw, &mut cell, trees)?;
    if cell.counts() != head.counts {
        return Err(bad("the header's counts are not the cell's"));
    }
    Ok((LeveledCell { cell, levels, groups }, built))
}

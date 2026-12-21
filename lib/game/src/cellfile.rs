// cellfile -- (GAME2 wave 3a) the files of a streamed world (docs/GAMECORE.md "Zellen"): one file per cell, one pack
// per world
//
//   CellData       a cell: its meshes (positions, normals, uv, indices; f32 relative to the cell's origin), its
//                  instances (a mesh, a material of the pack, a placement relative to the origin: f64 position, f32
//                  rotation and scale), its static colliders (triangle meshes with their active edges, boxes), its
//                  bounds and counts for budgets.  encode() -> bytes, decode(bytes) -> CellData
//   Pack           the world: the cells' size and the list of cells there are (id, bytes, counts, bounds), the
//                  materials the cells name (factors, alpha mode, textures by index) and the textures (a name and a
//                  colour space; each lies beside the pack as tex/NAME.ktx2): what cells share lies outside them
//
// Both formats: little-endian, a fixed header (a magic, the version, the header's length, the body's length and a
// 64-bit hash of the whole file), then sections (a tag of four bytes and a length) that a reader of this version skips
// when it does not know them.  Every count and length is checked against what is left before anything is allocated,
// every index against what it indexes; decode never panics and refuses what is wrong with an error (gametest's fuzz
// cases: every truncation, bit flips, forged counts).  The hash catches a flipped bit anywhere before a number is used.
//
// The files hold no paths: a cell of id (x, z) is cells/X_Z.cell beside the pack, a texture tex/NAME.ktx2, NAME of
// a-z 0-9 _ - only (a pack cannot name a file outside its folder).
//
// (GAME2 round after wave 4, S15) Version 2 of the cell file (cellfile/compact.rs): the same cell with its meshes
// quantized (positions in 16- or 24-bit steps of the mesh's grid, normals octahedral, uv in 16-bit steps or f32, indices as
// differences), its colliders lossless with their trees, every section compressed (Zstandard or LZ4).
// CellData::encode_compact writes it, CellData::decode reads both versions, CellData::decode_with_trees also gives the
// colliders' meshes made from their stored trees (cells::Cell takes them: loading builds no tree).  The pack is the same
// for both.
//
// (engine wave L2, P2) Version 3 (cellfile/levels.rs): version 2's cell with each mesh's levels of detail as triangles over its
// own vertices (the vertices a coarse level uses first, every level in a band of its own), a model's groups, and the meshes'
// values quantized as in version 2 or as their exact bits.  LeveledCell::encode writes it and LeveledCell::decode reads it;
// CellData::decode reads it too (the full levels alone).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cellgrid::CellId;

mod compact;
pub use compact::{CellCodec, CompactOptions, MAX_RAW, POSITION_STEP_LOG2, VERSION as COMPACT_VERSION, grid_exponent, position_grid};
mod levels;
pub use levels::{GroupPart, LevelOptions, LeveledCell, MAX_GROUP_NAME, MAX_LEVELS, MeshLevel, ModelGroup, VERSION as LEVELS_VERSION};

/// the first 8 bytes of a cell file
pub const CELL_MAGIC: [u8; 8] = *b"JFCELL\r\n";
/// the first 8 bytes of a pack
pub const PACK_MAGIC: [u8; 8] = *b"JFPACK\r\n";
/// the format's version (both files)
pub const FORMAT_VERSION: u32 = 1;
/// the fixed header of a cell file, bytes
pub const CELL_HEADER: usize = 128;
/// the fixed header of a pack, bytes
pub const PACK_HEADER: usize = 64;
/// no texture (a material's slot), no material
pub const NONE: u32 = u32::MAX;
/// the most of anything a file may count (meshes, vertices, instances ...): 2^28
pub const MAX_COUNT: u32 = 1 << 28;
/// the longest texture name
pub const MAX_NAME: usize = 64;

/// why a file was refused
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// not this kind of file (the magic)
    Magic,
    /// a version this reader does not know
    Version(u32),
    /// shorter than its header or its lengths say
    Truncated,
    /// the body's hash does not match: the file changed after it was written
    Hash,
    /// a count, length, index or value that cannot be (what is wrong)
    Invalid(String),
}

impl core::fmt::Display for FormatError {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            FormatError::Magic => write!(f, "not a file of this kind"),
            FormatError::Version(v) => write!(f, "format version {v} (this reader knows {FORMAT_VERSION})"),
            FormatError::Truncated => write!(f, "cut short"),
            FormatError::Hash => write!(f, "the body's hash does not match"),
            FormatError::Invalid(s) => write!(f, "{s}"),
        }
    }
}

fn bad(s: &str) -> FormatError {
    FormatError::Invalid(String::from(s))
}

/// where the hash lies in a cell file's header and in a pack's
pub const CELL_HASH_AT: usize = 40;
pub const PACK_HASH_AT: usize = 32;

/// a file's hash: FNV-1a over its bytes in words of 8 (the last one padded with zeros), the hash's own 8 bytes at `at`
/// taken as zeros, then the length
pub fn file_hash(b: &[u8], at: usize) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut chunks = b.chunks_exact(8);
    let mut k = 0;
    for c in &mut chunks {
        let mut w = [0u8; 8];
        if k != at {
            w.copy_from_slice(c);
        }
        h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x0000_0100_0000_01b3);
        k += 8;
    }
    let rest = chunks.remainder();
    if !rest.is_empty() {
        let mut w = [0u8; 8];
        w[..rest.len()].copy_from_slice(rest);
        h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^ b.len() as u64
}

/// the hash written into its place
fn seal(b: &mut [u8], at: usize) {
    let h = file_hash(b, at);
    b[at..at + 8].copy_from_slice(&h.to_le_bytes());
}

// ---------------------------------------------------------------- reading and writing bytes

/// little-endian values out of a slice, every read checked
pub(crate) struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(b: &'a [u8]) -> Reader<'a> {
        Reader { b, at: 0 }
    }

    fn left(&self) -> usize {
        self.b.len() - self.at
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], FormatError> {
        if n > self.left() {
            return Err(FormatError::Truncated);
        }
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }

    fn arr<const N: usize>(&mut self) -> Result<[u8; N], FormatError> {
        let mut a = [0u8; N];
        a.copy_from_slice(self.take(N)?);
        Ok(a)
    }

    fn u16(&mut self) -> Result<u16, FormatError> {
        Ok(u16::from_le_bytes(self.arr()?))
    }

    fn u32(&mut self) -> Result<u32, FormatError> {
        Ok(u32::from_le_bytes(self.arr()?))
    }

    fn i32(&mut self) -> Result<i32, FormatError> {
        Ok(i32::from_le_bytes(self.arr()?))
    }

    fn u64(&mut self) -> Result<u64, FormatError> {
        Ok(u64::from_le_bytes(self.arr()?))
    }

    fn f32(&mut self) -> Result<f32, FormatError> {
        Ok(f32::from_le_bytes(self.arr()?))
    }

    fn f64(&mut self) -> Result<f64, FormatError> {
        Ok(f64::from_le_bytes(self.arr()?))
    }

    fn f32x3(&mut self) -> Result<[f32; 3], FormatError> {
        Ok([self.f32()?, self.f32()?, self.f32()?])
    }

    fn f64x3(&mut self) -> Result<[f64; 3], FormatError> {
        Ok([self.f64()?, self.f64()?, self.f64()?])
    }

    /// a count of things of at least `min_bytes` each: refused when more could not fit in what is left
    fn count(&mut self, min_bytes: usize, what: &str) -> Result<usize, FormatError> {
        let n = self.u32()?;
        if n > MAX_COUNT || (n as u64).saturating_mul(min_bytes as u64) > self.left() as u64 {
            return Err(FormatError::Invalid(format!("{what}: {n} cannot fit")));
        }
        Ok(n as usize)
    }

    /// n values of 4 bytes each (refused when they do not fit)
    fn words(&mut self, n: usize) -> Result<&'a [u8], FormatError> {
        let bytes = n.checked_mul(4).ok_or(FormatError::Truncated)?;
        self.take(bytes)
    }

    /// up to the next multiple of 4 from the start
    fn align4(&mut self) -> Result<(), FormatError> {
        let pad = (4 - self.at % 4) % 4;
        self.take(pad).map(|_| ())
    }
}

/// little-endian values into a vector
#[derive(Default)]
pub(crate) struct Writer {
    pub(crate) b: Vec<u8>,
}

impl Writer {
    fn u8(&mut self, v: u8) {
        self.b.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }
    fn f32s(&mut self, v: &[f32]) {
        for x in v {
            self.f32(*x);
        }
    }
    fn f64s(&mut self, v: &[f64]) {
        for x in v {
            self.f64(*x);
        }
    }
    fn align4(&mut self) {
        while self.b.len() % 4 != 0 {
            self.b.push(0);
        }
    }
    /// a section: its tag, its length, its bytes
    fn section(&mut self, tag: &[u8; 4], body: &[u8]) {
        self.b.extend_from_slice(tag);
        self.u64(body.len() as u64);
        self.b.extend_from_slice(body);
        self.align4();
    }
}

/// the sections of a body: (tag, bytes) in their order; unknown ones are the caller's to skip
fn sections(body: &[u8]) -> Result<Vec<([u8; 4], &[u8])>, FormatError> {
    let mut r = Reader::new(body);
    let mut out = Vec::new();
    while r.left() > 0 {
        let tag = r.arr::<4>()?;
        let len = r.u64()?;
        if len > r.left() as u64 {
            return Err(FormatError::Truncated);
        }
        out.push((tag, r.take(len as usize)?));
        r.align4()?;
    }
    Ok(out)
}

/// the one section of `tag` (None: there is none; two: refused)
fn section<'a>(list: &[([u8; 4], &'a [u8])], tag: &[u8; 4]) -> Result<Option<&'a [u8]>, FormatError> {
    let mut found = None;
    for (t, b) in list {
        if t == tag {
            if found.is_some() {
                return Err(FormatError::Invalid(format!("two sections {}", String::from_utf8_lossy(tag))));
            }
            found = Some(*b);
        }
    }
    Ok(found)
}

/// the header's common part: magic, version (1), header length -> the reader after it
fn open<'a>(b: &'a [u8], magic: &[u8; 8], header: usize) -> Result<(Reader<'a>, &'a [u8]), FormatError> {
    open_versions(b, magic, header, &[FORMAT_VERSION]).map(|(r, rest, _)| (r, rest))
}

/// the header's common part with the versions a reader knows -> the reader after it, the body, the version
fn open_versions<'a>(b: &'a [u8], magic: &[u8; 8], header: usize, known: &[u32]) -> Result<(Reader<'a>, &'a [u8], u32), FormatError> {
    if b.len() < 16 {
        return Err(if b.len() >= 8 && &b[..8] != magic { FormatError::Magic } else { FormatError::Truncated });
    }
    if &b[..8] != magic {
        return Err(FormatError::Magic);
    }
    let mut r = Reader::new(b);
    r.take(8)?;
    let version = r.u32()?;
    if !known.contains(&version) {
        return Err(FormatError::Version(version));
    }
    let hlen = r.u32()? as usize;
    if hlen != header {
        return Err(bad("header length"));
    }
    if b.len() < header {
        return Err(FormatError::Truncated);
    }
    Ok((r, &b[header..], version))
}

/// (version 2) the sections' decompressed length from a cell file's header (bytes 120..128; 0 in version 1)
fn header_raw_len(b: &[u8]) -> Result<u64, FormatError> {
    if b.len() < CELL_HEADER {
        return Err(FormatError::Truncated);
    }
    let mut r = Reader::new(&b[120..CELL_HEADER]);
    r.u64()
}

/// (GAME2 round after wave 4) the version of a cell file (1, 2 or (L2) 3), from its header (the body is not looked at)
pub fn cell_version(b: &[u8]) -> Result<u32, FormatError> {
    CellHeader::read(b)?;
    Ok(u32::from_le_bytes([b[8], b[9], b[10], b[11]]))
}

/// the body after a header that gives its length and the file's hash: exactly that long, the hash right
fn body_checked<'a>(file: &[u8], rest: &'a [u8], len: u64, hash: u64, at: usize) -> Result<&'a [u8], FormatError> {
    if len > rest.len() as u64 {
        return Err(FormatError::Truncated);
    }
    if len < rest.len() as u64 {
        return Err(bad("bytes after the body"));
    }
    if file_hash(file, at) != hash {
        return Err(FormatError::Hash);
    }
    Ok(rest)
}

fn finite3(v: &[f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

fn finite64(v: &[f64]) -> bool {
    v.iter().all(|x| x.is_finite())
}

// ---------------------------------------------------------------- a cell

/// a mesh of a cell: one normal and one uv per position, three indices per triangle (counter-clockwise from outside),
/// positions relative to the cell's origin
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

impl CellMesh {
    /// its triangles
    pub fn triangles(&self) -> u64 {
        (self.indices.len() / 3) as u64
    }

    /// the box around its positions (min, max); +inf / -inf when it has none
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }
}

/// an instance of a cell's mesh: a material of the pack, a placement relative to the cell's origin (rotate by rot, scale
/// along the rotated axes, move by pos)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellInstance {
    /// the cell's mesh
    pub mesh: u32,
    /// the pack's material
    pub material: u32,
    pub pos: [f64; 3],
    /// a unit quaternion (x, y, z, w)
    pub rot: [f32; 4],
    pub scale: [f32; 3],
}

/// what a static collider is
#[derive(Clone, Debug, PartialEq)]
pub enum ColliderShape {
    /// a triangle mesh in the collider's frame; `flags`: the active edges per triangle (physics::active_edge_flags over
    /// the whole surface the cell was cut from), empty: the mesh finds its own
    Mesh { positions: Vec<[f32; 3]>, indices: Vec<u32>, flags: Vec<u8> },
    /// a box with these half sizes around the collider's frame
    Box { half: [f64; 3] },
}

/// a static collider of a cell: a shape placed relative to the cell's origin, in physics layers
#[derive(Clone, Debug, PartialEq)]
pub struct CellCollider {
    pub pos: [f64; 3],
    /// a unit quaternion (x, y, z, w)
    pub rot: [f64; 4],
    /// physics::World's layers (1 unless set)
    pub layers: u32,
    pub shape: ColliderShape,
}

impl CellCollider {
    /// its triangles (a box: 0)
    pub fn triangles(&self) -> u64 {
        match &self.shape {
            ColliderShape::Mesh { indices, .. } => (indices.len() / 3) as u64,
            ColliderShape::Box { .. } => 0,
        }
    }
}

/// what a cell holds, for budgets: the cell file's header has them
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellCounts {
    pub meshes: u32,
    pub instances: u32,
    pub colliders: u32,
    /// the materials its instances name (each once)
    pub materials: u32,
    /// triangles of its meshes; of its instances (each instance its mesh's); of its colliders
    pub triangles: u64,
    pub instance_triangles: u64,
    pub collision_triangles: u64,
    /// vertices of its meshes
    pub vertices: u64,
}

/// a cell of a streamed world (see the module header)
#[derive(Clone, Debug, PartialEq)]
pub struct CellData {
    pub id: CellId,
    /// the cell's side (metres); its origin is (x * size, 0, z * size)
    pub size: f64,
    pub meshes: Vec<CellMesh>,
    pub instances: Vec<CellInstance>,
    pub colliders: Vec<CellCollider>,
}

impl CellData {
    /// an empty cell
    pub fn new(id: CellId, size: f64) -> CellData {
        CellData { id, size, meshes: Vec::new(), instances: Vec::new(), colliders: Vec::new() }
    }

    /// the origin its positions are relative to
    pub fn origin(&self) -> [f64; 3] {
        [self.id.x as f64 * self.size, 0.0, self.id.z as f64 * self.size]
    }

    /// the counts of its header
    pub fn counts(&self) -> CellCounts {
        let mut mats: Vec<u32> = self.instances.iter().map(|i| i.material).collect();
        mats.sort_unstable();
        mats.dedup();
        CellCounts {
            meshes: self.meshes.len() as u32,
            instances: self.instances.len() as u32,
            colliders: self.colliders.len() as u32,
            materials: mats.len() as u32,
            triangles: self.meshes.iter().map(|m| m.triangles()).sum(),
            instance_triangles: self.instances.iter().map(|i| self.meshes.get(i.mesh as usize).map_or(0, |m| m.triangles())).sum(),
            collision_triangles: self.colliders.iter().map(|c| c.triangles()).sum(),
            vertices: self.meshes.iter().map(|m| m.positions.len() as u64).sum(),
        }
    }

    /// the box around its instances and colliders relative to the origin (min, max: what a view culls; the instances'
    /// meshes through their placement's corners, a collider by its points or corners)
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut add = |p: [f64; 3]| {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        };
        for i in &self.instances {
            let Some(m) = self.meshes.get(i.mesh as usize) else { continue };
            let (a, b) = m.bounds();
            if a[0] > b[0] {
                continue;
            }
            let q = physics::Quat::from_f32(i.rot);
            for c in 0..8 {
                let v = physics::Vec3::new(
                    (if c & 1 == 0 { a[0] } else { b[0] }) as f64 * i.scale[0] as f64,
                    (if c & 2 == 0 { a[1] } else { b[1] }) as f64 * i.scale[1] as f64,
                    (if c & 4 == 0 { a[2] } else { b[2] }) as f64 * i.scale[2] as f64,
                );
                let w = q.rotate(v);
                add([w.x + i.pos[0], w.y + i.pos[1], w.z + i.pos[2]]);
            }
        }
        for c in &self.colliders {
            let q = physics::Quat::new(c.rot[0], c.rot[1], c.rot[2], c.rot[3]);
            let mut put = |v: physics::Vec3| {
                let w = q.rotate(v);
                add([w.x + c.pos[0], w.y + c.pos[1], w.z + c.pos[2]]);
            };
            match &c.shape {
                ColliderShape::Mesh { positions, .. } => {
                    for p in positions {
                        put(physics::Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64));
                    }
                }
                ColliderShape::Box { half } => {
                    for k in 0..8 {
                        put(physics::Vec3::new(
                            if k & 1 == 0 { -half[0] } else { half[0] },
                            if k & 2 == 0 { -half[1] } else { half[1] },
                            if k & 4 == 0 { -half[2] } else { half[2] },
                        ));
                    }
                }
            }
        }
        // outwards to f32
        let down = |v: f64| {
            let f = v as f32;
            if (f as f64) > v { f32_below(f) } else { f }
        };
        let up = |v: f64| {
            let f = v as f32;
            if (f as f64) < v { f32_above(f) } else { f }
        };
        if lo[0] > hi[0] {
            return ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        }
        ([down(lo[0]), down(lo[1]), down(lo[2])], [up(hi[0]), up(hi[1]), up(hi[2])])
    }

    /// the cell file's bytes
    pub fn encode(&self) -> Vec<u8> {
        let mut body = Writer::default();
        // meshes
        let mut w = Writer::default();
        w.u32(self.meshes.len() as u32);
        for m in &self.meshes {
            let small = m.positions.len() <= 1 << 16;
            w.u32(small as u32);
            w.u32(m.positions.len() as u32);
            w.u32(m.indices.len() as u32);
            for p in &m.positions {
                w.f32s(p);
            }
            for n in &m.normals {
                w.f32s(n);
            }
            for t in &m.uvs {
                w.f32s(t);
            }
            if small {
                for &i in &m.indices {
                    w.u16(i as u16);
                }
                w.align4();
            } else {
                for &i in &m.indices {
                    w.u32(i);
                }
            }
        }
        body.section(b"MESH", &w.b);
        // instances
        let mut w = Writer::default();
        w.u32(self.instances.len() as u32);
        for i in &self.instances {
            w.u32(i.mesh);
            w.u32(i.material);
            w.f64s(&i.pos);
            w.f32s(&i.rot);
            w.f32s(&i.scale);
        }
        body.section(b"INST", &w.b);
        // colliders
        let mut w = Writer::default();
        w.u32(self.colliders.len() as u32);
        for c in &self.colliders {
            match &c.shape {
                ColliderShape::Mesh { positions, indices, flags } => {
                    w.u32(1);
                    w.u32(c.layers);
                    w.f64s(&c.pos);
                    w.f64s(&c.rot);
                    w.u32(positions.len() as u32);
                    w.u32(indices.len() as u32);
                    w.u32(!flags.is_empty() as u32);
                    for p in positions {
                        w.f32s(p);
                    }
                    for &i in indices {
                        w.u32(i);
                    }
                    w.b.extend_from_slice(flags);
                    w.align4();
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
        body.section(b"COLL", &w.b);
        let counts = self.counts();
        let (lo, hi) = self.bounds();
        let mut h = Writer::default();
        h.b.extend_from_slice(&CELL_MAGIC);
        h.u32(FORMAT_VERSION);
        h.u32(CELL_HEADER as u32);
        h.i32(self.id.x);
        h.i32(self.id.z);
        h.f64(self.size);
        h.u64(body.b.len() as u64);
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
        while h.b.len() < CELL_HEADER {
            h.u8(0);
        }
        h.b.extend_from_slice(&body.b);
        seal(&mut h.b, CELL_HASH_AT);
        h.b
    }

    /// (GAME2 round after wave 4) the cell file's bytes in version 2 (cellfile/compact.rs): the meshes quantized, the
    /// colliders lossless with their trees, the sections compressed as `o` says.  decode() gives the cell back with every
    /// position within half a step of its mesh's grid (position_grid), unit normals within the octahedral map's cell, uv
    /// within half a step or exact, everything else exact
    pub fn encode_compact(&self, o: &CompactOptions) -> Vec<u8> {
        compact::encode(self, o)
    }

    /// (GAME2 round after wave 4) a cell file of either version -> the cell and, per collider, its mesh made from the tree
    /// the file stores (physics::TriMesh::with_tree: checked in linear time, the same mesh as Cell::build makes; None for
    /// a box, a version-1 file, a mesh stored without its tree)
    pub fn decode_with_trees(b: &[u8]) -> Result<(CellData, Vec<Option<physics::TriMesh>>), FormatError> {
        let head = CellHeader::read(b)?;
        if cell_version(b)? == COMPACT_VERSION {
            return compact::decode(b, true);
        }
        // ((L2) version 3: its full levels)
        if cell_version(b)? == LEVELS_VERSION {
            return levels::decode(b, true).map(|(c, t)| (c.cell, t));
        }
        let n = head.counts.colliders as usize;
        let cell = CellData::decode(b)?;
        Ok((cell, (0..n).map(|_| None).collect()))
    }

    /// a cell file's bytes -> the cell (never panics; refuses what is wrong); any version ((L2) of version 3 the full levels)
    pub fn decode(b: &[u8]) -> Result<CellData, FormatError> {
        let head = CellHeader::read(b)?;
        if cell_version(b)? == COMPACT_VERSION {
            return compact::decode(b, false).map(|x| x.0);
        }
        if cell_version(b)? == LEVELS_VERSION {
            return levels::decode(b, false).map(|x| x.0.cell);
        }
        let body = body_checked(b, &b[CELL_HEADER..], head.body_len, head.hash, CELL_HASH_AT)?;
        let list = sections(body)?;
        let mut cell = CellData::new(head.id, head.size);
        // meshes
        let Some(s) = section(&list, b"MESH")? else { return Err(bad("no meshes section")) };
        let mut r = Reader::new(s);
        let n = r.count(12, "meshes")?;
        cell.meshes.reserve(n);
        for _ in 0..n {
            let small = match r.u32()? {
                0 => false,
                1 => true,
                _ => return Err(bad("a mesh's flags")),
            };
            let nv = r.u32()? as usize;
            let ni = r.u32()? as usize;
            if nv as u64 > MAX_COUNT as u64 || ni as u64 > MAX_COUNT as u64 || ni % 3 != 0 || (small && nv > 1 << 16) {
                return Err(bad("a mesh's counts"));
            }
            // positions, normals, uvs: 32 bytes a vertex; the indices
            let need = nv as u64 * 32 + ni as u64 * if small { 2 } else { 4 };
            if need > r.left() as u64 {
                return Err(FormatError::Truncated);
            }
            let mut m = CellMesh { positions: Vec::with_capacity(nv), normals: Vec::with_capacity(nv), uvs: Vec::with_capacity(nv), indices: Vec::with_capacity(ni) };
            for _ in 0..nv {
                let p = r.f32x3()?;
                if !finite3(&p) {
                    return Err(bad("a position that is not finite"));
                }
                m.positions.push(p);
            }
            for _ in 0..nv {
                let v = r.f32x3()?;
                if !finite3(&v) {
                    return Err(bad("a normal that is not finite"));
                }
                m.normals.push(v);
            }
            for _ in 0..nv {
                let t = [r.f32()?, r.f32()?];
                if !(t[0].is_finite() && t[1].is_finite()) {
                    return Err(bad("a uv that is not finite"));
                }
                m.uvs.push(t);
            }
            for _ in 0..ni {
                let i = if small { r.u16()? as u32 } else { r.u32()? };
                if i as usize >= nv {
                    return Err(bad("an index beyond the vertices"));
                }
                m.indices.push(i);
            }
            if small {
                r.align4()?;
            }
            cell.meshes.push(m);
        }
        if r.left() != 0 {
            return Err(bad("bytes after the meshes"));
        }
        // instances
        let Some(s) = section(&list, b"INST")? else { return Err(bad("no instances section")) };
        let mut r = Reader::new(s);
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
        // colliders
        let Some(s) = section(&list, b"COLL")? else { return Err(bad("no colliders section")) };
        let mut r = Reader::new(s);
        let n = r.count(64, "colliders")?;
        cell.colliders.reserve(n);
        for _ in 0..n {
            let kind = r.u32()?;
            let layers = r.u32()?;
            let pos = r.f64x3()?;
            let rot = [r.f64()?, r.f64()?, r.f64()?, r.f64()?];
            if !finite64(&pos) || !finite64(&rot) {
                return Err(bad("a collider's placement is not finite"));
            }
            let shape = match kind {
                1 => {
                    let nv = r.u32()? as usize;
                    let ni = r.u32()? as usize;
                    let has_flags = match r.u32()? {
                        0 => false,
                        1 => true,
                        _ => return Err(bad("a collider's flags")),
                    };
                    if nv as u64 > MAX_COUNT as u64 || ni as u64 > MAX_COUNT as u64 || ni % 3 != 0 {
                        return Err(bad("a collider's counts"));
                    }
                    let need = nv as u64 * 12 + ni as u64 * 4 + if has_flags { ni as u64 / 3 } else { 0 };
                    if need > r.left() as u64 {
                        return Err(FormatError::Truncated);
                    }
                    let mut positions = Vec::with_capacity(nv);
                    for _ in 0..nv {
                        let p = r.f32x3()?;
                        if !finite3(&p) {
                            return Err(bad("a collider's position that is not finite"));
                        }
                        positions.push(p);
                    }
                    let mut indices = Vec::with_capacity(ni);
                    for i in r.words(ni)?.chunks_exact(4) {
                        let i = u32::from_le_bytes([i[0], i[1], i[2], i[3]]);
                        if i as usize >= nv {
                            return Err(bad("a collider's index beyond its vertices"));
                        }
                        indices.push(i);
                    }
                    let flags = if has_flags {
                        let f = r.take(ni / 3)?;
                        if f.iter().any(|&x| x & 0xc0 != 0) {
                            return Err(bad("a collider's edge flags"));
                        }
                        f.to_vec()
                    } else {
                        Vec::new()
                    };
                    r.align4()?;
                    ColliderShape::Mesh { positions, indices, flags }
                }
                2 => {
                    let half = r.f64x3()?;
                    if !half.iter().all(|v| v.is_finite() && *v > 0.0) {
                        return Err(bad("a box's half sizes"));
                    }
                    ColliderShape::Box { half }
                }
                _ => return Err(bad("a collider of an unknown kind")),
            };
            cell.colliders.push(CellCollider { pos, rot, layers, shape });
        }
        if r.left() != 0 {
            return Err(bad("bytes after the colliders"));
        }
        // the header's counts are the cell's
        if cell.counts() != head.counts {
            return Err(bad("the header's counts are not the cell's"));
        }
        Ok(cell)
    }
}

/// the next f32 towards -inf / +inf (finite values)
fn f32_below(f: f32) -> f32 {
    if f == 0.0 {
        -f32::from_bits(1)
    } else if f > 0.0 {
        f32::from_bits(f.to_bits() - 1)
    } else {
        f32::from_bits(f.to_bits() + 1)
    }
}

fn f32_above(f: f32) -> f32 {
    -f32_below(-f)
}

/// a cell file's header: what a streamer reads without the body
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellHeader {
    pub id: CellId,
    pub size: f64,
    pub body_len: u64,
    pub hash: u64,
    /// relative to the cell's origin
    pub bounds: ([f32; 3], [f32; 3]),
    pub counts: CellCounts,
}

impl CellHeader {
    /// the header of a cell file of any version (the body is not looked at)
    pub fn read(b: &[u8]) -> Result<CellHeader, FormatError> {
        let (mut r, _, version) = open_versions(b, &CELL_MAGIC, CELL_HEADER, &[FORMAT_VERSION, COMPACT_VERSION, LEVELS_VERSION])?;
        let id = CellId::new(r.i32()?, r.i32()?);
        let size = r.f64()?;
        if !(size.is_finite() && size > 0.0) {
            return Err(bad("the cell's size"));
        }
        let body_len = r.u64()?;
        let hash = r.u64()?;
        let lo = r.f32x3()?;
        let hi = r.f32x3()?;
        let counts = CellCounts {
            meshes: r.u32()?,
            instances: r.u32()?,
            colliders: r.u32()?,
            materials: r.u32()?,
            triangles: r.u64()?,
            instance_triangles: r.u64()?,
            collision_triangles: r.u64()?,
            vertices: r.u64()?,
        };
        let rest = r.take(CELL_HEADER - 120)?;
        if version == FORMAT_VERSION && rest.iter().any(|&x| x != 0) {
            return Err(bad("the header's reserved bytes"));
        }
        // (versions 2 and 3: the sections' decompressed length, never 0; a header that says 2 or 3 with zeros there is a
        // version-1 header with another number)
        if version != FORMAT_VERSION && rest.iter().all(|&x| x == 0) {
            return Err(FormatError::Version(version));
        }
        Ok(CellHeader { id, size, body_len, hash, bounds: (lo, hi), counts })
    }
}

// ---------------------------------------------------------------- the pack

/// how a material's alpha works (glTF's alphaMode)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlphaMode {
    Opaque,
    /// fragments below `alpha_cutoff` are not drawn
    Mask,
    /// blended over what is behind
    Blend,
}

/// a texture slot of a material: a texture of the pack (NONE: none) and how it is sampled (render3d's Sampling as a
/// byte: wrap u in bits 0-1, wrap v in 2-3 (0 repeat, 1 clamp, 2 mirror), magnification nearest (4), minification
/// nearest (5), mip levels in 6-7 (0 none, 1 nearest, 2 linear))
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TexSlot {
    pub texture: u32,
    pub sampling: u8,
}

impl TexSlot {
    /// no texture
    pub const EMPTY: TexSlot = TexSlot { texture: NONE, sampling: 0 };
    /// repeating, trilinear (render3d's Sampling::LINEAR)
    pub const LINEAR: u8 = 2 << 6;

    /// texture t, repeating and trilinear
    pub const fn linear(t: u32) -> TexSlot {
        TexSlot { texture: t, sampling: TexSlot::LINEAR }
    }
}

/// a material of the pack: glTF's metallic-roughness material as render3d draws it
#[derive(Clone, Debug, PartialEq)]
pub struct PackMaterial {
    pub name: String,
    /// linear rgb and alpha
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub normal_scale: f32,
    pub occlusion_strength: f32,
    pub alpha: AlphaMode,
    pub alpha_cutoff: f32,
    pub double_sided: bool,
    /// base colour (sRGB), metallic-roughness (linear: g roughness, b metallic), normal, occlusion (r), emissive (sRGB)
    pub base_color_texture: TexSlot,
    pub metallic_roughness_texture: TexSlot,
    pub normal_texture: TexSlot,
    pub occlusion_texture: TexSlot,
    pub emissive_texture: TexSlot,
}

impl PackMaterial {
    /// a dull material of one linear colour
    pub fn color(name: &str, c: [f32; 4]) -> PackMaterial {
        PackMaterial {
            name: String::from(name),
            base_color: c,
            metallic: 0.0,
            roughness: 1.0,
            emissive: [0.0; 3],
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            alpha: AlphaMode::Opaque,
            alpha_cutoff: 0.5,
            double_sided: false,
            base_color_texture: TexSlot::EMPTY,
            metallic_roughness_texture: TexSlot::EMPTY,
            normal_texture: TexSlot::EMPTY,
            occlusion_texture: TexSlot::EMPTY,
            emissive_texture: TexSlot::EMPTY,
        }
    }

    /// its five slots (base colour, metallic-roughness, normal, occlusion, emissive)
    pub fn slots(&self) -> [TexSlot; 5] {
        [self.base_color_texture, self.metallic_roughness_texture, self.normal_texture, self.occlusion_texture, self.emissive_texture]
    }
}

/// a texture of the pack: tex/NAME.ktx2 beside it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackTexture {
    /// a-z 0-9 _ - only, 1 ..= MAX_NAME bytes
    pub name: String,
    /// colour (sRGB) or data (linear)
    pub srgb: bool,
}

/// a cell the pack lists (the streamer reads no cell to learn which there are)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PackCell {
    pub id: CellId,
    /// the file's bytes
    pub bytes: u64,
    pub counts: CellCounts,
    /// relative to the cell's origin
    pub bounds: ([f32; 3], [f32; 3]),
}

/// the pack of a world (see the module header)
#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    /// the cells' side (metres)
    pub cell_size: f64,
    /// by id (x, then z: CellId's order), each once
    pub cells: Vec<PackCell>,
    pub materials: Vec<PackMaterial>,
    pub textures: Vec<PackTexture>,
}

/// (GAME2 before wave 5, S33) A cell file with the materials of its instances numbered anew: material m becomes map[m]; every
/// other byte of the cell stays (nothing is decoded and written again but the instances and the header's counts and hash), so
/// the result is the file CellData::encode or encode_compact gives for the same cell with those materials.  For a world put
/// together from cells baked apart, whose packs number their materials each for itself (modeltool --fuegen).  `codec`: what a
/// version-2 or -3 file's sections were compressed with (CompactOptions::codec; not looked at for version 1).  Err: not a cell
/// file, a material beyond the map, no codec for a version-2 or -3 file
pub fn renumber_materials(b: &[u8], map: &[u32], codec: Option<CellCodec>) -> Result<Vec<u8>, FormatError> {
    let head = CellHeader::read(b)?;
    // ((L2) version 3's instances are version 2's)
    let v2 = cell_version(b)? != FORMAT_VERSION;
    let list = sections(body_checked(b, &b[CELL_HEADER..], head.body_len, head.hash, CELL_HASH_AT)?)?;
    let mut mats: Vec<u32> = Vec::new();
    let mut body = Writer::default();
    for (tag, s) in &list {
        if tag != b"INST" {
            body.section(tag, s);
            continue;
        }
        let mut raw = if v2 { compact::unpack(s, header_raw_len(b)?)? } else { s.to_vec() };
        let n = Reader::new(&raw).count(INSTANCE_BYTES, "instances")?;
        for k in 0..n {
            let at = 4 + k * INSTANCE_BYTES + 4;
            let Some(m) = raw.get_mut(at..at + 4) else { return Err(FormatError::Truncated) };
            let new = *map.get(u32::from_le_bytes([m[0], m[1], m[2], m[3]]) as usize).ok_or_else(|| bad("a material beyond the map"))?;
            m.copy_from_slice(&new.to_le_bytes());
            mats.push(new);
        }
        if v2 {
            raw = compact::pack(codec.ok_or_else(|| bad("no codec for a version-2 cell"))?, &raw);
        }
        body.section(tag, &raw);
    }
    mats.sort_unstable();
    mats.dedup();
    let mut out = b[..CELL_HEADER].to_vec();
    out[32..40].copy_from_slice(&(body.b.len() as u64).to_le_bytes());
    out[84..88].copy_from_slice(&(mats.len() as u32).to_le_bytes());
    out.extend_from_slice(&body.b);
    seal(&mut out, CELL_HASH_AT);
    Ok(out)
}

/// an instance in a cell file: its mesh, its material, its placement (f64 position, f32 rotation and scale)
const INSTANCE_BYTES: usize = 60;

/// whether a texture's name is one a pack may hold
pub fn name_ok(n: &str) -> bool {
    !n.is_empty() && n.len() <= MAX_NAME && n.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// a cell's file beside the pack
pub fn cell_path(id: CellId) -> String {
    format!("cells/{}_{}.cell", id.x, id.z)
}

/// a texture's file beside the pack
pub fn texture_path(name: &str) -> String {
    format!("tex/{name}.ktx2")
}

fn write_slot(w: &mut Writer, s: &TexSlot) {
    w.u32(s.texture);
    w.u32(s.sampling as u32);
}

fn read_slot(r: &mut Reader, textures: usize) -> Result<TexSlot, FormatError> {
    let texture = r.u32()?;
    let sampling = r.u32()?;
    if texture != NONE && texture as usize >= textures {
        return Err(bad("a material's texture the pack does not have"));
    }
    if sampling > 0xff || sampling & 3 == 3 || (sampling >> 2) & 3 == 3 || sampling >> 6 == 3 {
        return Err(bad("a texture's sampling"));
    }
    Ok(TexSlot { texture, sampling: sampling as u8 })
}

fn write_name(w: &mut Writer, s: &str) {
    w.u16(s.len() as u16);
    w.b.extend_from_slice(s.as_bytes());
    w.align4();
}

fn read_name(r: &mut Reader, max: usize) -> Result<String, FormatError> {
    let n = r.u16()? as usize;
    if n > max {
        return Err(bad("a name too long"));
    }
    let s = String::from_utf8(r.take(n)?.to_vec()).map_err(|_| bad("a name that is not UTF-8"))?;
    // (the name and its length: 2 + n bytes, padded to 4)
    let pad = (4 - (2 + n) % 4) % 4;
    r.take(pad)?;
    Ok(s)
}

impl Pack {
    /// an empty pack of cells of `cell_size` metres
    pub fn new(cell_size: f64) -> Pack {
        Pack { cell_size, cells: Vec::new(), materials: Vec::new(), textures: Vec::new() }
    }

    /// the listed cell of `id`
    pub fn cell(&self, id: CellId) -> Option<&PackCell> {
        self.cells.binary_search_by(|c| c.id.cmp(&id)).ok().map(|i| &self.cells[i])
    }

    /// the pack's bytes
    pub fn encode(&self) -> Vec<u8> {
        let mut body = Writer::default();
        let mut w = Writer::default();
        w.u32(self.cells.len() as u32);
        for c in &self.cells {
            w.i32(c.id.x);
            w.i32(c.id.z);
            w.u64(c.bytes);
            let k = &c.counts;
            w.u32(k.meshes);
            w.u32(k.instances);
            w.u32(k.colliders);
            w.u32(k.materials);
            w.u64(k.triangles);
            w.u64(k.instance_triangles);
            w.u64(k.collision_triangles);
            w.u64(k.vertices);
            w.f32s(&c.bounds.0);
            w.f32s(&c.bounds.1);
        }
        body.section(b"CELL", &w.b);
        let mut w = Writer::default();
        w.u32(self.textures.len() as u32);
        for t in &self.textures {
            w.u32(t.srgb as u32);
            write_name(&mut w, &t.name);
        }
        body.section(b"TEXT", &w.b);
        let mut w = Writer::default();
        w.u32(self.materials.len() as u32);
        for m in &self.materials {
            w.f32s(&m.base_color);
            w.f32(m.metallic);
            w.f32(m.roughness);
            w.f32s(&m.emissive);
            w.f32(m.normal_scale);
            w.f32(m.occlusion_strength);
            w.u32(match m.alpha {
                AlphaMode::Opaque => 0,
                AlphaMode::Mask => 1,
                AlphaMode::Blend => 2,
            });
            w.f32(m.alpha_cutoff);
            w.u32(m.double_sided as u32);
            for s in m.slots() {
                write_slot(&mut w, &s);
            }
            write_name(&mut w, &m.name);
        }
        body.section(b"MATL", &w.b);
        let mut h = Writer::default();
        h.b.extend_from_slice(&PACK_MAGIC);
        h.u32(FORMAT_VERSION);
        h.u32(PACK_HEADER as u32);
        h.f64(self.cell_size);
        h.u64(body.b.len() as u64);
        h.u64(0);
        h.u32(self.cells.len() as u32);
        h.u32(self.materials.len() as u32);
        h.u32(self.textures.len() as u32);
        while h.b.len() < PACK_HEADER {
            h.u8(0);
        }
        h.b.extend_from_slice(&body.b);
        seal(&mut h.b, PACK_HASH_AT);
        h.b
    }

    /// a pack's bytes -> the pack (never panics; refuses what is wrong)
    pub fn decode(b: &[u8]) -> Result<Pack, FormatError> {
        let (mut r, rest) = open(b, &PACK_MAGIC, PACK_HEADER)?;
        let cell_size = r.f64()?;
        if !(cell_size.is_finite() && cell_size > 0.0) {
            return Err(bad("the cells' size"));
        }
        let len = r.u64()?;
        let hash = r.u64()?;
        let (nc, nm, nt) = (r.u32()?, r.u32()?, r.u32()?);
        if r.take(PACK_HEADER - 52)?.iter().any(|&x| x != 0) {
            return Err(bad("the header's reserved bytes"));
        }
        let body = body_checked(b, rest, len, hash, PACK_HASH_AT)?;
        let list = sections(body)?;
        let mut pack = Pack::new(cell_size);
        let Some(s) = section(&list, b"CELL")? else { return Err(bad("no cells section")) };
        let mut r = Reader::new(s);
        let n = r.count(80, "cells")?;
        for _ in 0..n {
            let id = CellId::new(r.i32()?, r.i32()?);
            let bytes = r.u64()?;
            let counts = CellCounts {
                meshes: r.u32()?,
                instances: r.u32()?,
                colliders: r.u32()?,
                materials: r.u32()?,
                triangles: r.u64()?,
                instance_triangles: r.u64()?,
                collision_triangles: r.u64()?,
                vertices: r.u64()?,
            };
            let bounds = (r.f32x3()?, r.f32x3()?);
            if pack.cells.last().is_some_and(|c: &PackCell| c.id >= id) {
                return Err(bad("the cells are not in order, or one is listed twice"));
            }
            pack.cells.push(PackCell { id, bytes, counts, bounds });
        }
        if r.left() != 0 {
            return Err(bad("bytes after the cells"));
        }
        let Some(s) = section(&list, b"TEXT")? else { return Err(bad("no textures section")) };
        let mut r = Reader::new(s);
        let n = r.count(8, "textures")?;
        for _ in 0..n {
            let srgb = match r.u32()? {
                0 => false,
                1 => true,
                _ => return Err(bad("a texture's colour space")),
            };
            let name = read_name(&mut r, MAX_NAME)?;
            if !name_ok(&name) {
                return Err(bad("a texture's name"));
            }
            if pack.textures.iter().any(|t| t.name == name) {
                return Err(bad("two textures of one name"));
            }
            pack.textures.push(PackTexture { name, srgb });
        }
        if r.left() != 0 {
            return Err(bad("bytes after the textures"));
        }
        let Some(s) = section(&list, b"MATL")? else { return Err(bad("no materials section")) };
        let mut r = Reader::new(s);
        let n = r.count(100, "materials")?;
        for _ in 0..n {
            let base_color = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
            let metallic = r.f32()?;
            let roughness = r.f32()?;
            let emissive = r.f32x3()?;
            let normal_scale = r.f32()?;
            let occlusion_strength = r.f32()?;
            let alpha = match r.u32()? {
                0 => AlphaMode::Opaque,
                1 => AlphaMode::Mask,
                2 => AlphaMode::Blend,
                _ => return Err(bad("a material's alpha mode")),
            };
            let alpha_cutoff = r.f32()?;
            let double_sided = match r.u32()? {
                0 => false,
                1 => true,
                _ => return Err(bad("a material's sides")),
            };
            let nt = pack.textures.len();
            let slots = [read_slot(&mut r, nt)?, read_slot(&mut r, nt)?, read_slot(&mut r, nt)?, read_slot(&mut r, nt)?, read_slot(&mut r, nt)?];
            let name = read_name(&mut r, 256)?;
            let fl = [metallic, roughness, normal_scale, occlusion_strength, alpha_cutoff];
            if !base_color.iter().chain(emissive.iter()).chain(fl.iter()).all(|v| v.is_finite()) {
                return Err(bad("a material's factor is not finite"));
            }
            pack.materials.push(PackMaterial {
                name,
                base_color,
                metallic,
                roughness,
                emissive,
                normal_scale,
                occlusion_strength,
                alpha,
                alpha_cutoff,
                double_sided,
                base_color_texture: slots[0],
                metallic_roughness_texture: slots[1],
                normal_texture: slots[2],
                occlusion_texture: slots[3],
                emissive_texture: slots[4],
            });
        }
        if r.left() != 0 {
            return Err(bad("bytes after the materials"));
        }
        if (nc as usize, nm as usize, nt as usize) != (pack.cells.len(), pack.materials.len(), pack.textures.len()) {
            return Err(bad("the header's counts are not the pack's"));
        }
        Ok(pack)
    }
}

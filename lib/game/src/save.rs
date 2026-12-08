// save -- a saved game as bytes: a versioned container with a header, sections and a checksum; the library makes
// and checks the bytes, the app writes and reads the file (plat::write_file, data://)
//
//   layout (little-endian)
//     0   4  magic "JFSV"
//     4   2  FORMAT (1): the container's layout
//     6   2  0 (reserved)
//     8   4  the app's tag (four bytes of its choice: a save of another game is refused)
//     12  4  the app's data version (migrate raises an older one step by step)
//     16  4  the number of sections
//     20  4  the length of the whole file, checksum included
//     24     sections: tag (4), version (2), 0 (2), length (4), the bytes
//     end-4  CRC-32 (IEEE, as zlib) of everything before it
//
//   SaveBuilder::new(app, version).section(tag, version, |w| ..).finish() -> bytes; the same state gives the same
//                  bytes (nothing of a clock or an address goes in)
//   SaveFile::parse(bytes, app) -> the version and the sections, or SaveError: refused when short, the magic, the
//                  layout, the app, the length (cut off or grown), the checksum or the section table does not fit;
//                  never a panic, whatever the bytes.  migrate(current, step) raises an older version, refuses a newer
//   Writer, Reader the primitives of a section (u8 .. u64, i64, f64 as its bits, bool, str); a Reader refuses what
//                  runs past its end, a count larger than the bytes left could hold, strings that are not UTF-8
//   SaveId         a component: an entity's name in saves, stable across runs (the content gives it).  write_ids /
//                  write_column::<T: Persist> save the World's entities with a SaveId and their components in the
//                  order of the ids; read_ids / read_column parse (nothing changes yet); apply_ids / apply_column put
//                  them into a world: an entity whose SaveId is not in the save goes, one that is missing is spawned,
//                  a component without a record is removed.  Pose is Persist (its now; prev = now after loading)
//
// The story's state is a section (story::STATE_TAG); the app adds its own sections and chooses the components.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::pose::{Pose, Transform};
use crate::world::{Entity, World};
use physics::{Quat, Vec3};

/// the magic of a save
pub const MAGIC: [u8; 4] = *b"JFSV";

/// the container's layout
pub const FORMAT: u16 = 1;

/// bytes of the header
pub const HEADER: usize = 24;

/// bytes of a section's head
pub const SECTION_HEAD: usize = 12;

/// why bytes were refused
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// shorter than a header and a checksum
    TooShort,
    /// not "JFSV"
    BadMagic,
    /// a container layout this library does not read
    Format(u16),
    /// a save of another app (its tag)
    OtherApp([u8; 4]),
    /// the length in the header is not the length of the bytes (cut off, or something grew)
    Length { header: u32, actual: usize },
    /// the checksum does not match: the bytes changed
    Checksum,
    /// the app's data is newer than this program reads
    TooNew { version: u32, current: u32 },
    /// a section (or the section table: tag 0000) does not read as it should
    Malformed { section: [u8; 4], at: usize, what: &'static str },
    /// a section the reader needs is not there
    Missing([u8; 4]),
    /// a migration step failed or did not raise the version
    Migration(String),
}

fn tag_text(t: &[u8; 4]) -> String {
    t.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '?' }).collect()
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::TooShort => write!(f, "too short for a save"),
            SaveError::BadMagic => write!(f, "not a save (magic)"),
            SaveError::Format(v) => write!(f, "a save layout {} this program does not read", v),
            SaveError::OtherApp(t) => write!(f, "a save of another program ({})", tag_text(t)),
            SaveError::Length { header, actual } => write!(f, "{} bytes, the header says {} (cut off?)", actual, header),
            SaveError::Checksum => write!(f, "the checksum does not match (the file is damaged)"),
            SaveError::TooNew { version, current } => write!(f, "saved by a newer version ({} > {})", version, current),
            SaveError::Malformed { section, at, what } => write!(f, "section {} at byte {}: {}", tag_text(section), at, what),
            SaveError::Missing(t) => write!(f, "the section {} is missing", tag_text(t)),
            SaveError::Migration(m) => write!(f, "migration: {}", m),
        }
    }
}

const CRC_TABLE: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

/// CRC-32 (IEEE 802.3, reflected, as zlib and PNG): "123456789" -> 0xcbf43926
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c = CRC_TABLE[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

/// the bytes of a section
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    /// no bytes yet
    pub fn new() -> Writer {
        Writer::default()
    }
    /// one byte
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    /// two bytes, little-endian
    pub fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// four bytes, little-endian
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// eight bytes, little-endian
    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// eight bytes, little-endian, two's complement
    pub fn i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// its bits: exact
    pub fn f64(&mut self, v: f64) {
        self.u64(v.to_bits());
    }
    /// 0 or 1
    pub fn bool(&mut self, v: bool) {
        self.u8(v as u8);
    }
    /// the length (u32) and the UTF-8 bytes
    pub fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.buf.extend_from_slice(s.as_bytes());
    }
    /// the length (u32) and the bytes
    pub fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.buf.extend_from_slice(b);
    }
    /// x, y, z as f64
    pub fn vec3(&mut self, v: Vec3) {
        self.f64(v.x);
        self.f64(v.y);
        self.f64(v.z);
    }
}

/// reads a section's bytes; refuses what does not fit, never panics
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    tag: [u8; 4],
}

impl<'a> Reader<'a> {
    /// the bytes of a section with this tag (for messages)
    pub fn new(data: &'a [u8], tag: [u8; 4]) -> Reader<'a> {
        Reader { data, pos: 0, tag }
    }

    /// where it reads
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// bytes left
    pub fn left(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    /// an error at the current place
    pub fn malformed(&self, what: &'static str) -> SaveError {
        SaveError::Malformed { section: self.tag, at: self.pos, what }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], SaveError> {
        if self.left() < n {
            return Err(self.malformed("runs past the end"));
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn arr<const N: usize>(&mut self) -> Result<[u8; N], SaveError> {
        let s = self.take(N)?;
        let mut a = [0u8; N];
        a.copy_from_slice(s);
        Ok(a)
    }

    /// one byte
    pub fn u8(&mut self) -> Result<u8, SaveError> {
        Ok(self.arr::<1>()?[0])
    }
    /// two bytes, little-endian
    pub fn u16(&mut self) -> Result<u16, SaveError> {
        Ok(u16::from_le_bytes(self.arr()?))
    }
    /// four bytes, little-endian
    pub fn u32(&mut self) -> Result<u32, SaveError> {
        Ok(u32::from_le_bytes(self.arr()?))
    }
    /// eight bytes, little-endian
    pub fn u64(&mut self) -> Result<u64, SaveError> {
        Ok(u64::from_le_bytes(self.arr()?))
    }
    /// eight bytes, little-endian, two's complement
    pub fn i64(&mut self) -> Result<i64, SaveError> {
        Ok(i64::from_le_bytes(self.arr()?))
    }
    /// an f64 from its bits (any, also NaN: see finite)
    pub fn f64(&mut self) -> Result<f64, SaveError> {
        Ok(f64::from_bits(self.u64()?))
    }
    /// a finite f64
    pub fn finite(&mut self) -> Result<f64, SaveError> {
        let v = self.f64()?;
        if !v.is_finite() {
            return Err(self.malformed("a number that is not finite"));
        }
        Ok(v)
    }
    /// 0 or 1, else refused
    pub fn bool(&mut self) -> Result<bool, SaveError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(self.malformed("a yes / no that is neither")),
        }
    }
    /// a string of str()
    pub fn string(&mut self) -> Result<String, SaveError> {
        let n = self.u32()? as usize;
        let b = self.take(n)?;
        match core::str::from_utf8(b) {
            Ok(s) => Ok(String::from(s)),
            Err(_) => Err(self.malformed("a string that is not UTF-8")),
        }
    }
    /// bytes of bytes()
    pub fn bytes(&mut self) -> Result<&'a [u8], SaveError> {
        let n = self.u32()? as usize;
        self.take(n)
    }
    /// three finite f64
    pub fn vec3(&mut self) -> Result<Vec3, SaveError> {
        Ok(Vec3::new(self.finite()?, self.finite()?, self.finite()?))
    }
    /// a count (u32) of things of at least `min_bytes` each: refused when the bytes left cannot hold them
    pub fn count(&mut self, min_bytes: usize) -> Result<usize, SaveError> {
        let n = self.u32()? as usize;
        if n.saturating_mul(min_bytes.max(1)) > self.left() {
            return Err(self.malformed("a count larger than the bytes left"));
        }
        Ok(n)
    }
    /// everything read
    pub fn end(&self) -> Result<(), SaveError> {
        if self.left() != 0 {
            return Err(self.malformed("bytes left over at the end"));
        }
        Ok(())
    }
}

/// a section of a save
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub tag: [u8; 4],
    /// the layout of its bytes (the writer's choice)
    pub version: u16,
    pub data: Vec<u8>,
}

impl Section {
    /// a Reader over its bytes
    pub fn reader(&self) -> Reader<'_> {
        Reader::new(&self.data, self.tag)
    }
}

/// makes the bytes of a save
#[derive(Clone, Debug)]
pub struct SaveBuilder {
    app: [u8; 4],
    version: u32,
    sections: Vec<Section>,
}

impl SaveBuilder {
    /// a save of the app with this tag, its data at this version
    pub fn new(app: [u8; 4], version: u32) -> SaveBuilder {
        SaveBuilder { app, version, sections: Vec::new() }
    }

    /// a section, its bytes from `write`.  Panics when the tag is there already (a mistake of the program)
    pub fn section(&mut self, tag: [u8; 4], version: u16, write: impl FnOnce(&mut Writer)) -> &mut SaveBuilder {
        let mut w = Writer::new();
        write(&mut w);
        self.put(Section { tag, version, data: w.buf })
    }

    /// a section made elsewhere.  Panics when the tag is there already
    pub fn put(&mut self, s: Section) -> &mut SaveBuilder {
        assert!(!self.sections.iter().any(|x| x.tag == s.tag), "SaveBuilder: the section {} twice", tag_text(&s.tag));
        self.sections.push(s);
        self
    }

    /// the bytes
    pub fn finish(&self) -> Vec<u8> {
        encode(self.app, self.version, &self.sections)
    }
}

fn encode(app: [u8; 4], version: u32, sections: &[Section]) -> Vec<u8> {
    let total = HEADER + sections.iter().map(|s| SECTION_HEAD + s.data.len()).sum::<usize>() + 4;
    let mut b = Vec::with_capacity(total);
    b.extend_from_slice(&MAGIC);
    b.extend_from_slice(&FORMAT.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&app);
    b.extend_from_slice(&version.to_le_bytes());
    b.extend_from_slice(&(sections.len() as u32).to_le_bytes());
    b.extend_from_slice(&(total as u32).to_le_bytes());
    for s in sections {
        b.extend_from_slice(&s.tag);
        b.extend_from_slice(&s.version.to_le_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        b.extend_from_slice(&(s.data.len() as u32).to_le_bytes());
        b.extend_from_slice(&s.data);
    }
    let c = crc32(&b);
    b.extend_from_slice(&c.to_le_bytes());
    b
}

/// a save read back: the app's data version and the sections in their order
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveFile {
    pub app: [u8; 4],
    pub version: u32,
    pub sections: Vec<Section>,
}

impl SaveFile {
    /// check and split the bytes of a save of the app `app`
    pub fn parse(bytes: &[u8], app: [u8; 4]) -> Result<SaveFile, SaveError> {
        if bytes.len() < HEADER + 4 {
            return Err(SaveError::TooShort);
        }
        if bytes[0..4] != MAGIC {
            return Err(SaveError::BadMagic);
        }
        let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let u32_at = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        let format = u16_at(4);
        if format != FORMAT {
            return Err(SaveError::Format(format));
        }
        let header = u32_at(20);
        if header as usize != bytes.len() {
            return Err(SaveError::Length { header, actual: bytes.len() });
        }
        let body = bytes.len() - 4;
        if crc32(&bytes[..body]) != u32_at(body) {
            return Err(SaveError::Checksum);
        }
        let table = |at: usize, what: &'static str| SaveError::Malformed { section: [0; 4], at, what };
        if u16_at(6) != 0 {
            return Err(table(6, "reserved bytes are not 0"));
        }
        let tag = [bytes[8], bytes[9], bytes[10], bytes[11]];
        if tag != app {
            return Err(SaveError::OtherApp(tag));
        }
        let version = u32_at(12);
        let n = u32_at(16) as usize;
        if n > (body - HEADER) / SECTION_HEAD {
            return Err(table(16, "more sections than bytes"));
        }
        let mut sections: Vec<Section> = Vec::with_capacity(n);
        let mut p = HEADER;
        for _ in 0..n {
            if body - p < SECTION_HEAD {
                return Err(table(p, "a section's head runs past the end"));
            }
            let tag = [bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]];
            let sv = u16_at(p + 4);
            if u16_at(p + 6) != 0 {
                return Err(table(p + 6, "reserved bytes are not 0"));
            }
            let len = u32_at(p + 8) as usize;
            p += SECTION_HEAD;
            if body - p < len {
                return Err(table(p, "a section runs past the end"));
            }
            if sections.iter().any(|s| s.tag == tag) {
                return Err(table(p - SECTION_HEAD, "a section's tag twice"));
            }
            sections.push(Section { tag, version: sv, data: bytes[p..p + len].to_vec() });
            p += len;
        }
        if p != body {
            return Err(table(p, "bytes after the last section"));
        }
        Ok(SaveFile { app, version, sections })
    }

    /// the section with this tag
    pub fn section(&self, tag: [u8; 4]) -> Option<&Section> {
        self.sections.iter().find(|s| s.tag == tag)
    }

    /// the section with this tag, or SaveError::Missing
    pub fn need(&self, tag: [u8; 4]) -> Result<&Section, SaveError> {
        self.section(tag).ok_or(SaveError::Missing(tag))
    }

    /// the section with this tag to change (a migration)
    pub fn section_mut(&mut self, tag: [u8; 4]) -> Option<&mut Section> {
        self.sections.iter_mut().find(|s| s.tag == tag)
    }

    /// bring an older save to `current`: `step` is called while the version is older and must raise it (each call
    /// one version, say); a newer save is refused (TooNew)
    pub fn migrate(&mut self, current: u32, step: &mut dyn FnMut(&mut SaveFile) -> Result<(), SaveError>) -> Result<(), SaveError> {
        if self.version > current {
            return Err(SaveError::TooNew { version: self.version, current });
        }
        while self.version < current {
            let before = self.version;
            step(self)?;
            if self.version <= before || self.version > current {
                return Err(SaveError::Migration(alloc::format!("a step from version {} gave {}", before, self.version)));
            }
        }
        Ok(())
    }

    /// the bytes again (the same as the save's when nothing changed)
    pub fn to_bytes(&self) -> Vec<u8> {
        encode(self.app, self.version, &self.sections)
    }
}

/// an entity's name in saves: stable across runs (the content or the game gives it, not the World)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SaveId(pub u64);

/// a component a save can carry
pub trait Persist: Sized + 'static {
    /// the value as bytes
    fn write(&self, w: &mut Writer);
    /// the value from bytes of write (refuse what does not fit, never panic)
    fn read(r: &mut Reader<'_>) -> Result<Self, SaveError>;
}

impl Persist for Transform {
    fn write(&self, w: &mut Writer) {
        w.vec3(self.pos);
        w.f64(self.rot.x);
        w.f64(self.rot.y);
        w.f64(self.rot.z);
        w.f64(self.rot.w);
        for s in self.scale {
            w.u32(s.to_bits());
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Transform, SaveError> {
        let pos = r.vec3()?;
        let rot = Quat { x: r.finite()?, y: r.finite()?, z: r.finite()?, w: r.finite()? };
        let mut scale = [0f32; 3];
        for s in &mut scale {
            *s = f32::from_bits(r.u32()?);
            if !s.is_finite() {
                return Err(r.malformed("a scale that is not finite"));
            }
        }
        Ok(Transform { pos, rot, scale })
    }
}

impl Persist for Pose {
    /// its now (prev is the interpolation's, a loaded pose starts still)
    fn write(&self, w: &mut Writer) {
        self.now.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Pose, SaveError> {
        Ok(Pose::new(Transform::read(r)?))
    }
}

/// the entities with a SaveId, by id; an id held twice keeps its lowest entity
fn named(world: &World) -> Vec<(SaveId, Entity)> {
    let mut v: Vec<(SaveId, Entity)> = world.column::<SaveId>().map_or(Vec::new(), |c| c.iter().map(|(e, id)| (*id, e)).collect());
    v.sort_unstable_by_key(|&(id, e)| (id, e.index()));
    v.dedup_by_key(|x| x.0);
    v
}

/// the SaveIds of the world's entities, ascending
pub fn write_ids(world: &World, w: &mut Writer) {
    let v = named(world);
    w.u32(v.len() as u32);
    for (id, _) in v {
        w.u64(id.0);
    }
}

/// the component T of every entity with a SaveId, in the order of the ids
pub fn write_column<T: Persist>(world: &World, w: &mut Writer) {
    let v: Vec<(SaveId, &T)> = named(world).into_iter().filter_map(|(id, e)| world.get::<T>(e).map(|t| (id, t))).collect();
    w.u32(v.len() as u32);
    for (id, t) in v {
        w.u64(id.0);
        t.write(w);
    }
}

/// the ids of write_ids (strictly ascending, else refused)
pub fn read_ids(r: &mut Reader<'_>) -> Result<Vec<SaveId>, SaveError> {
    let n = r.count(8)?;
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let id = SaveId(r.u64()?);
        if v.last().is_some_and(|l: &SaveId| *l >= id) {
            return Err(r.malformed("ids out of order"));
        }
        v.push(id);
    }
    Ok(v)
}

/// the records of write_column::<T> (ids strictly ascending)
pub fn read_column<T: Persist>(r: &mut Reader<'_>) -> Result<Vec<(SaveId, T)>, SaveError> {
    let n = r.count(8)?;
    let mut v: Vec<(SaveId, T)> = Vec::with_capacity(n.min(1 << 16));
    for _ in 0..n {
        let id = SaveId(r.u64()?);
        if v.last().is_some_and(|l| l.0 >= id) {
            return Err(r.malformed("ids out of order"));
        }
        v.push((id, T::read(r)?));
    }
    Ok(v)
}

/// make the world's named entities those of the save: an entity whose SaveId is not in `ids` is despawned, an id
/// without an entity gets a new one (with its SaveId).  Returns the ids with their entities, ascending
pub fn apply_ids(world: &mut World, ids: &[SaveId]) -> Vec<(SaveId, Entity)> {
    let mut gone = Vec::new();
    let mut map = Vec::with_capacity(ids.len());
    if let Some(col) = world.column::<SaveId>() {
        for (e, id) in col.iter() {
            if ids.binary_search(id).is_err() {
                gone.push(e);
            }
        }
    }
    for e in gone {
        world.despawn(e);
    }
    let have = named(world);
    for &id in ids {
        match have.binary_search_by_key(&id, |x| x.0) {
            Ok(i) => map.push(have[i]),
            Err(_) => {
                let e = world.spawn_with((id,));
                map.push((id, e));
            }
        }
    }
    map
}

/// put the records of read_column::<T> on the entities of apply_ids; a mapped entity without a record loses its T
pub fn apply_column<T: 'static>(world: &mut World, map: &[(SaveId, Entity)], values: Vec<(SaveId, T)>) {
    let mut vals = values.into_iter().peekable();
    for &(id, e) in map {
        while vals.peek().is_some_and(|v| v.0 < id) {
            vals.next();
        }
        match vals.peek() {
            Some(v) if v.0 == id => {
                if let Some((_, t)) = vals.next() {
                    world.insert(e, t);
                }
            }
            _ => {
                world.remove::<T>(e);
            }
        }
    }
}

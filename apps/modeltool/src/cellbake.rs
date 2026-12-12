// cellbake -- (GAME2 wave 3a, docs/GAME2.md "Welle 3a") a built scene cut into the cells of a streamed world: the files
// lib/game's Streamer loads and game_render3d's CellScene draws (docs/GAMECORE.md "Zellen und Nachladen")
//
//   modeltool SCENE.jfs --zellen OUT [--param N=W ...] [--zelle M] [--tex N] [--bc7 schnell|normal|gruendlich|aus]
//        run the scene script, write its glTF in memory (export_rich.rs: the generated textures at N texels, 1024 unless
//        set), cut it into cells of M metres (128 unless set) and write OUT/world.pack, OUT/cells/X_Z.cell and
//        OUT/tex/NAME.ktx2; the textures BC7 (img_dds at the level given, normal unless set) or RGBA8 (aus)
//   modeltool --zellen OUT --gelaende [--region X0,Z0,X1,Z1] [--zelle M]
//        the test landscape of wave 1c (lib/geom, seed 3, 3 x 3 km at 1 m): the collision of each cell of the region (cell
//        ids, both ends included; 4 x 4 cells around the town unless set); its picture is render3d's clipmap, not cells
//   modeltool --zellen OUT --zeigen DIR [...]   a baked world streamed into render3d: pictures, measurements (cellshow.rs)
//   modeltool --zellen OUT --stufen-messen [...]   a baked world's levels of detail against their meshes (stufenmass.rs)
//   (GAME2 round after wave 4) the cells in version 2 of the format (cellfile's compact cells: quantized meshes, compressed
//   sections, the colliders' trees) unless --zellformat 1; --normalen 8 (16 unless set), --lz4 or --zstd N (Zstandard 3 unless
//   set).  --anhaengen: into the world already in OUT (its pack read, the new cells added or put in place of the same ids,
//   the materials and textures that are already there by their content taken, the others added; the files already there
//   stay): several runs of a scene in parts (the town, block by block) make one world.  --nur-zellen X0,Z0,X1,Z1: only these
//   cells are written (a block of the town also builds the ground of its neighbours' first metres, which those cells' own
//   runs build whole).  The script's printed lines go to the console (the "Anker ..." lines of the town).
//   (GAME2 before wave 5, S22: the whole town as one world) --eine-zelle X,Z: every primitive of the run goes into that cell,
//   wherever its centre lies (a cell's run builds what the cell owns: a house by the middle of its front, its courtyard up
//   to 25 m behind it reaches into the next cell; cut by centres, those parts were lost, as no other run builds them).
//   --umgebung DATEI.jfs: a second script with the same parameters whose triangles count for the collision's active edges
//   only and are not written (the neighbours' ground and rails: an edge on a cell's border stays flat, as in one mesh).
//   Appending, the world's textures are found by their source too (quellen.txt beside the pack: per texture the hash of its
//   levels and options and of its file): a texture whose source the world has is not encoded again.
//
// What goes where: every primitive of the scene's glTF except the skinned ones (figures are entities of the game, not
// the world's) is an instance in the cell of its bounding box's centre, never cut (a house stays whole in one cell).  A
// mesh only one instance uses is written in its cell's frame (positions relative to the cell's corner, f32: the same
// precision everywhere in the world), a mesh several use once per cell in its own frame with each instance's placement.
// The collision of a cell is one triangle mesh of its instances' triangles, welded, with the active edges computed over
// the whole scene at once (physics::active_edge_flags in the scene's frame: an edge two cells share stays flat, as in one
// mesh).  Materials are the glTF's as render3d::gltf::upload makes them; textures per image and colour space (base colour
// and emissive sRGB, the others linear), resampled and mip-mapped as render3d::mip_chain does (the levels add_texture
// would upload), then BC7 or RGBA8 in a KTX2 file.  Everything is in a fixed order: the same scene gives the same bytes.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::{AlphaMode, CellCodec, CellCollider, CellData, CellInstance, CellMesh, ColliderShape, CompactOptions, Pack, PackCell, PackMaterial, PackTexture, TexSlot,
                     cell_path, name_ok, texture_path};
use game::cells::{CellId, Grid};
use render3d::ktx2::Ktx2;
use render3d::{TexelFormat, TextureData};

use crate::out;

/// how a scene is baked
#[derive(Clone, Copy, Debug)]
pub struct BakeOptions {
    /// a cell's side (metres)
    pub cell: f64,
    /// (GAME2 wave 4b) levels of detail of every mesh (gruppen.rs), written as cells/X_Z.lod (game_render3d::cells::CellLods)
    pub lods: bool,
    /// BC7 at this level of img_dds (BCQ_FAST, BCQ_NORMAL, BCQ_SLOW); None: RGBA8
    pub bc7: Option<u32>,
    /// (GAME2 round after wave 4) the cells in version 2 (compact) with these options; None: version 1
    pub compact: Option<CompactOptions>,
    /// (GAME2 round after wave 4) only the cells x0, z0 ..= x1, z1 are written; None: all
    pub only: Option<[i32; 4]>,
    /// (GAME2 before wave 5) every primitive into this cell, wherever its centre lies; None: the cell of its centre
    pub one_cell: Option<CellId>,
    /// (GAME2 before wave 5, S31) the static parts merged by material and square (merge_cell); None: one instance per part
    pub merge: Option<Merge>,
    /// (S31) triangles that lie wholly in a vertical plane of the cells' grid (x or z a multiple of the cell's side) stay out
    /// of the collision and out of the active edges (the context's too): the side faces of the ground's plates where two
    /// cells meet, which made four triangles at every edge there and so nearly every edge on a border active
    pub open_borders: bool,
}

impl Default for BakeOptions {
    fn default() -> BakeOptions {
        BakeOptions { cell: 128.0, bc7: Some(img_dds::BCQ_NORMAL), lods: false, compact: Some(CompactOptions::default()), only: None, one_cell: None, merge: None, open_borders: false }
    }
}

/// (S31) the boxes a merge leaves alone, at most
pub const KEEP_MAX: usize = 8;

/// (GAME2 before wave 5, S31) how a bake merges a cell's static parts: the side of the squares (metres, in the world: the
/// same squares in every cell) and boxes [x0, y0, z0, x1, y1, z1] in the world whose parts keep an instance of their own (a
/// part whose every vertex lies in one: game 2's door leaves, which the game finds there and turns)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Merge {
    pub block: f64,
    pub keep: [[f64; 6]; KEEP_MAX],
    pub keep_n: usize,
}

impl Merge {
    /// squares of `block` metres, no box kept
    pub fn new(block: f64) -> Merge {
        Merge { block, keep: [[0.0; 6]; KEEP_MAX], keep_n: 0 }
    }

    /// a box kept -> false when there are KEEP_MAX already
    pub fn keep_box(&mut self, b: [f64; 6]) -> bool {
        if self.keep_n >= KEEP_MAX {
            return false;
        }
        self.keep[self.keep_n] = b;
        self.keep_n += 1;
        true
    }

    /// every point lies in one of the kept boxes
    fn kept(&self, pts: &[[f64; 3]]) -> bool {
        self.keep[..self.keep_n].iter().any(|b| pts.iter().all(|p| p[0] >= b[0] && p[1] >= b[1] && p[2] >= b[2] && p[0] <= b[3] && p[1] <= b[4] && p[2] <= b[5]))
    }
}

/// (S31) a merged mesh grows up to this many vertices (the GPU's 16-bit indices); a part that has more stays alone
pub const MERGE_VERTICES: usize = 1 << 16;

/// (S31) the vertical field of view's fy (1 / tan(fov / 2)) the levels of merged meshes are set for: game 2's 55 degrees
pub const LEVEL_FY: f64 = 1.921;

/// (GAME2 round after wave 4) a world a bake adds its cells to: its pack and its textures' bytes by name (tex/NAME.ktx2)
pub struct Base<'a> {
    pub pack: Pack,
    pub texture: &'a mut dyn FnMut(&str) -> Option<Vec<u8>>,
    /// (GAME2 before wave 5) what the world knows of its textures' sources (quellen.txt; empty: nothing)
    pub sources: Sources,
}

/// (GAME2 before wave 5) a world's textures by their source: per texture name the hash of its file and, when known, the key of
/// its source (its levels and the encoder's options, source_key).  A run's texture whose key the world has is that texture
/// (the encoder is deterministic): it is not encoded again; a texture's file hash spares reading the world's files to
/// compare
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sources {
    /// name -> (hash of the file, the source's key)
    pub by_name: BTreeMap<String, (u64, Option<u128>)>,
}

/// the file of a world's sources beside its pack
pub const SOURCES_FILE: &str = "quellen.txt";

impl Sources {
    /// the lines of quellen.txt: "NAME FILEHASH KEY" (hex; KEY "-" when unknown)
    pub fn encode(&self) -> Vec<u8> {
        let mut t = String::from("# modeltool --zellen: die Texturen der Welt nach ihrer Quelle (Name, Hash der Datei, Schlüssel der Stufen)\n");
        for (n, (h, k)) in &self.by_name {
            match k {
                Some(k) => t.push_str(&format!("{n} {h:016x} {k:032x}\n")),
                None => t.push_str(&format!("{n} {h:016x} -\n")),
            }
        }
        t.into_bytes()
    }

    /// quellen.txt read (lines it does not understand are left out: the world's files are compared as before)
    pub fn decode(b: &[u8]) -> Sources {
        let mut s = Sources::default();
        for l in String::from_utf8_lossy(b).lines() {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() != 3 || l.starts_with('#') || !name_ok(w[0]) {
                continue;
            }
            let Ok(h) = u64::from_str_radix(w[1], 16) else { continue };
            let k = u128::from_str_radix(w[2], 16).ok();
            s.by_name.insert(String::from(w[0]), (h, k));
        }
        s
    }

    /// the world's texture of this source
    fn name_of(&self, key: u128) -> Option<&str> {
        self.by_name.iter().find(|(_, v)| v.1 == Some(key)).map(|(n, _)| n.as_str())
    }
}

/// (GAME2 before wave 5) the key of a texture's source: its levels as add_texture would upload them, its colour space, its
/// filter, the encoder's level (two FNV-1a hashes of 64 bits)
fn source_key(levels: &[Vec<u8>], srgb: bool, nearest: bool, bc7: Option<u32>) -> u128 {
    let mut a: u64 = 0xcbf2_9ce4_8422_2325;
    let mut b: u64 = 0x6c62_272e_07bb_0142;
    let mut eat = |x: u8| {
        a = (a ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
        b = (b ^ x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    };
    eat(srgb as u8);
    eat(nearest as u8);
    for x in bc7.map_or(u32::MAX, |q| q).to_le_bytes() {
        eat(x);
    }
    for l in levels {
        for x in (l.len() as u64).to_le_bytes() {
            eat(x);
        }
        for &x in l {
            eat(x);
        }
    }
    ((a as u128) << 64) | b as u128
}

/// what an appending bake did with the world it added to
#[derive(Clone, Debug, Default)]
pub struct Appended {
    /// cells new to the world, cells put in place of the same ids
    pub new_cells: usize,
    pub replaced: usize,
    /// textures and materials of the run already in the world (by their content), added
    pub textures_same: usize,
    pub textures_new: usize,
    pub materials_same: usize,
    pub materials_new: usize,
}

/// what a bake made and how long it took
#[derive(Clone, Debug, Default)]
pub struct BakeReport {
    pub instances: usize,
    /// primitives left out for their skin
    pub skinned: usize,
    pub triangles: u64,
    pub collision_triangles: u64,
    /// textures, their KTX2 bytes, the time to make their levels and to encode them (microseconds)
    pub textures: usize,
    pub texture_bytes: u64,
    pub mip_us: u64,
    pub encode_us: u64,
    pub total_us: u64,
    /// (GAME2 round after wave 4) cells left out by BakeOptions::only
    pub dropped: usize,
    /// (GAME2 before wave 5) textures the world had by their source (not encoded again); the context's triangles (--umgebung:
    /// for the active edges only)
    pub textures_known: usize,
    pub context_triangles: u64,
    /// (GAME2 before wave 5) the collision's edges on the written cells' borders (both ends on a side of the square) and how
    /// many of them are active (a figure can catch on them; with the neighbours' ground as context only real edges stay)
    pub border_edges: u64,
    pub border_active: u64,
    /// ((S31) of them, the edges of ground (their triangle's normal more up than 45 degrees: what a figure walks over) and
    /// the active ones among those)
    pub border_floor: u64,
    pub border_floor_active: u64,
    /// ((S31) the triangles left out of the collision in the grid's planes: BakeOptions::open_borders)
    pub border_faces_dropped: u64,
    /// (S31) --grenzen-offen: edges of the floor on a border line that the floor beyond the border covers in the same plane, but
    /// with other corners (a T-junction: one side's edge from 0 to 33.7 m, the other's split at 0.66 and 2.86 m), made flat
    pub border_t_flat: u64,
    /// (GAME2 before wave 5, S32) with levels: surfaces of two materials in one plane, a step apart (umgebung.rs)
    pub ebenen: crate::umgebung::Getrennt,
    /// (GAME2 before wave 5, S31) with BakeOptions::merge: the parts merged, the instances the written cells have then
    pub merged_parts: usize,
    pub instances_written: usize,
    /// ((S31) the active edges on the borders, up to 4000: their ends in the world (the cell's origin added) and their triangle's
    /// normal (modeltool --grenzkanten prints them: what keeps an edge active))
    pub border_samples: Vec<([f32; 3], [f32; 3], [f32; 3])>,
}

/// a baked world: its pack, its cells' files and its textures' files (names without the folder)
pub struct Baked {
    pub pack: Pack,
    pub cells: Vec<(CellId, Vec<u8>)>,
    /// (GAME2 wave 4b) the cells' levels (with BakeOptions::lods; empty without): the file, the triangles per level of the cell
    pub lods: Vec<(CellId, Vec<u8>, Vec<u64>)>,
    pub textures: Vec<(String, Vec<u8>)>,
    pub report: BakeReport,
    /// (GAME2 round after wave 4) an appending bake: what it did with the world (the pack is the whole world's, the cells
    /// and textures the run's new files)
    pub appended: Option<Appended>,
    /// (GAME2 before wave 5) the world's textures by their source after the bake (written as quellen.txt beside the pack, not
    /// one of files(): the checksum is the world's files' alone)
    pub sources: Sources,
}

impl Baked {
    /// every file with its path beside the pack, in a fixed order: world.pack, the cells by id, the textures by index
    pub fn files(&self) -> Vec<(String, Vec<u8>)> {
        let mut v = vec![(String::from("world.pack"), self.pack.encode())];
        for (id, b) in &self.cells {
            v.push((cell_path(*id), b.clone()));
        }
        for (id, b, _) in &self.lods {
            v.push((game_render3d::cells::CellLods::path(*id), b.clone()));
        }
        for (n, b) in &self.textures {
            v.push((texture_path(n), b.clone()));
        }
        v
    }

    /// FNV-1a over every file's path and bytes in that order
    pub fn checksum(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (p, b) in self.files() {
            for &x in p.as_bytes().iter().chain(b.iter()) {
                h = (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        h
    }

    /// the files into `dir` (its folders made) -> the first that could not be written
    pub fn write(&self, dir: &str) -> Result<(), String> {
        let dir = dir.trim_end_matches(['/', '\\']);
        for sub in ["", "/cells", "/tex"] {
            if !plat::mkdir(&format!("{dir}{sub}")) {
                return Err(format!("kann den Ordner {dir}{sub} nicht anlegen"));
            }
        }
        for (p, b) in self.files() {
            if !plat::write_file(&format!("{dir}/{p}"), &b) {
                return Err(format!("kann {dir}/{p} nicht schreiben"));
            }
        }
        // ((GAME2 before wave 5) the textures' sources, for the next run appended to this world)
        if !self.sources.by_name.is_empty() && !plat::write_file(&format!("{dir}/{SOURCES_FILE}"), &self.sources.encode()) {
            return Err(format!("kann {dir}/{SOURCES_FILE} nicht schreiben"));
        }
        Ok(())
    }
}

/// a name of a pack's texture from a material's name and the map: a-z 0-9 _ only, umlauts spelt out
fn tex_name(material: &str, kind: &str, taken: &[PackTexture]) -> String {
    let mut s = String::new();
    for ch in material.chars().flat_map(|c| c.to_lowercase()) {
        match ch {
            'ä' => s.push_str("ae"),
            'ö' => s.push_str("oe"),
            'ü' => s.push_str("ue"),
            'ß' => s.push_str("ss"),
            c if c.is_ascii_lowercase() || c.is_ascii_digit() => s.push(c),
            _ => {
                if !s.ends_with('_') {
                    s.push('_');
                }
            }
        }
    }
    let mut base = String::from(s.trim_matches('_'));
    if base.is_empty() {
        base.push_str("textur");
    }
    base.truncate(40);
    let mut name = format!("{base}_{kind}");
    let mut k = 2;
    while taken.iter().any(|t| t.name == name) {
        name = format!("{base}_{kind}{k}");
        k += 1;
    }
    debug_assert!(name_ok(&name));
    name
}

/// render3d's Sampling of a glTF sampler as the pack's byte (cellfile::TexSlot)
fn sampling_bits(s: &gltf::Sampler) -> u8 {
    let wrap = |w: gltf::Wrap| match w {
        gltf::Wrap::Repeat => 0u8,
        gltf::Wrap::ClampToEdge => 1,
        gltf::Wrap::MirroredRepeat => 2,
    };
    let mip = match s.mip {
        None => 0u8,
        Some(gltf::Filter::Nearest) => 1,
        Some(gltf::Filter::Linear) => 2,
    };
    wrap(s.wrap_s) | wrap(s.wrap_t) << 2 | ((s.mag == gltf::Filter::Nearest) as u8) << 4 | ((s.min == gltf::Filter::Nearest) as u8) << 5 | mip << 6
}

/// a point through a column-major 4 x 4 matrix
fn apply(m: &[f64; 16], p: [f64; 3]) -> [f64; 3] {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
    ]
}

/// a normal through the matrix's cofactors (the inverse transpose up to a factor), normalised
fn apply_normal(m: &[f64; 16], n: [f32; 3]) -> [f32; 3] {
    let a = |r: usize, c: usize| m[c * 4 + r];
    let cof = |r: usize, c: usize| {
        let (r1, r2, c1, c2) = ((r + 1) % 3, (r + 2) % 3, (c + 1) % 3, (c + 2) % 3);
        a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)
    };
    let v = [n[0] as f64, n[1] as f64, n[2] as f64];
    let mut q = [0.0f64; 3];
    for (r, x) in q.iter_mut().enumerate() {
        *x = cof(r, 0) * v[0] + cof(r, 1) * v[1] + cof(r, 2) * v[2];
    }
    let l = geom::math::sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2]);
    if l > 0.0 { [(q[0] / l) as f32, (q[1] / l) as f32, (q[2] / l) as f32] } else { n }
}

/// one cell while it is baked: its data, its shared meshes' places, its collision triangles (local positions, indices) and
/// where they are in the scene's list (for their flags)
struct Building {
    data: CellData,
    shared: BTreeMap<(usize, usize), u32>,
    coll_pos: Vec<[f32; 3]>,
    coll_idx: Vec<u32>,
    /// the scene's triangle of each of its collision triangles
    coll_tri: Vec<u32>,
    /// ((GAME2 before wave 5, S31) per instance: whether a merge may take it (its own mesh in the cell's frame, in no kept
    /// box), the centre of its box in the world (x, z)
    parts: Vec<(bool, f64, f64)>,
}

/// a glTF document's scene as a baked world (see the module header)
pub fn bake_doc(doc: &gltf::Document, o: &BakeOptions) -> Result<Baked, String> {
    bake_doc_into(doc, o, None)
}

/// a cell's file in the bake's version
fn encode_cell(d: &CellData, o: &BakeOptions) -> Vec<u8> {
    match &o.compact {
        Some(c) => d.encode_compact(c),
        None => d.encode(),
    }
}

/// FNV-1a over bytes
fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h = (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// (GAME2 round after wave 4) the run's textures and materials onto a world's: a texture with the same colour space and
/// bytes as one of the world's is that one, else it is added (under a name of its own if the world has the name); a
/// material equal to one of the world's after its textures are mapped is that one, else it is added -> the world's pack
/// (without the run's cells yet), the map of the run's materials, the run's texture files that are new, the counts, the map
/// of the run's textures.
/// ((GAME2 before wave 5) hint[k]: the world's texture the run's texture k is by its source (Base::sources; its bytes need
/// not be there); a world texture whose file hash the sources name is read only when the hash is the run texture's)
fn merge_into(base: &mut Base, pack: &Pack, textures: &[(String, Vec<u8>)], hint: &[Option<u32>]) -> Result<(Pack, Vec<u32>, Vec<(String, Vec<u8>)>, Appended, Vec<u32>), String> {
    let mut world = base.pack.clone();
    if world.cell_size != pack.cell_size {
        return Err(format!("die Welt hat Zellen zu {} m, dieser Lauf zu {} m", world.cell_size, pack.cell_size));
    }
    let mut ap = Appended::default();
    // the world's textures: their bytes' hash (read once)
    let mut known: Vec<Option<(u64, Vec<u8>)>> = vec![None; world.textures.len()];
    let mut tex_map = Vec::with_capacity(pack.textures.len());
    let mut files = Vec::new();
    for (k, t) in pack.textures.iter().enumerate() {
        if let Some(j) = hint.get(k).copied().flatten().filter(|&j| world.textures.get(j as usize).is_some_and(|w| w.srgb == t.srgb)) {
            tex_map.push(j);
            ap.textures_same += 1;
            continue;
        }
        let bytes = &textures[k].1;
        let h = fnv(bytes);
        let mut found = None;
        for (j, wt) in world.textures.iter().enumerate() {
            if wt.srgb != t.srgb {
                continue;
            }
            if j < known.len() && known[j].is_none() {
                // ((GAME2 before wave 5) another file hash: another texture, not read)
                if base.sources.by_name.get(&wt.name).is_some_and(|&(wh, _)| wh != h) {
                    continue;
                }
                let b = (base.texture)(&wt.name).ok_or_else(|| format!("die Textur {} der Welt fehlt", wt.name))?;
                known[j] = Some((fnv(&b), b));
            }
            let same = match known.get(j) {
                Some(Some((wh, wb))) => *wh == h && wb == bytes,
                // (a texture this run added: its bytes are in files)
                _ => files.iter().any(|(n, b): &(String, Vec<u8>)| *n == wt.name && b == bytes),
            };
            if same {
                found = Some(j);
                break;
            }
        }
        match found {
            Some(j) => {
                tex_map.push(j as u32);
                ap.textures_same += 1;
            }
            None => {
                let mut name = t.name.clone();
                let mut n = 2;
                while world.textures.iter().any(|w| w.name == name) {
                    name = format!("{}{n}", t.name.trim_end_matches(|c: char| c.is_ascii_digit()));
                    n += 1;
                }
                if !name_ok(&name) {
                    return Err(format!("kein Name für die Textur {}", t.name));
                }
                tex_map.push(world.textures.len() as u32);
                world.textures.push(PackTexture { name: name.clone(), srgb: t.srgb });
                files.push((name, bytes.clone()));
                ap.textures_new += 1;
            }
        }
    }
    let mut mat_map = Vec::with_capacity(pack.materials.len());
    for m in &pack.materials {
        let mut m = m.clone();
        for s in [&mut m.base_color_texture, &mut m.metallic_roughness_texture, &mut m.normal_texture, &mut m.occlusion_texture, &mut m.emissive_texture] {
            if s.texture != game::cellfile::NONE {
                s.texture = tex_map[s.texture as usize];
            }
        }
        match world.materials.iter().position(|w| *w == m) {
            Some(j) => {
                mat_map.push(j as u32);
                ap.materials_same += 1;
            }
            None => {
                mat_map.push(world.materials.len() as u32);
                world.materials.push(m);
                ap.materials_new += 1;
            }
        }
    }
    Ok((world, mat_map, files, ap, tex_map))
}

/// a glTF document's scene as a baked world, or (GAME2 round after wave 4) its cells added to the world `base`
pub fn bake_doc_into(doc: &gltf::Document, o: &BakeOptions, base: Option<Base>) -> Result<Baked, String> {
    bake_doc_with(doc, &[], o, base)
}

/// (GAME2 before wave 5) bake_doc_into with a context: triangles (positions in the scene's frame, indices) that count for the
/// collision's active edges and are not written (the neighbours' ground of a cell baked on its own: modeltool --umgebung)
pub fn bake_doc_with(doc: &gltf::Document, context: &[(Vec<[f32; 3]>, Vec<u32>)], o: &BakeOptions, mut base: Option<Base>) -> Result<Baked, String> {
    let t0 = plat::time_us();
    let grid = Grid::new(o.cell).ok_or("die Größe der Zellen")?;
    let mut report = BakeReport::default();
    let mut pack = Pack::new(o.cell);
    // ---- materials and the textures they name: (image, sRGB, nearest) -> the pack's texture
    let mut keys: Vec<(usize, bool, bool)> = Vec::new();
    for m in &doc.materials {
        let mut pm = PackMaterial::color(&m.name, m.base_color_factor);
        pm.metallic = m.metallic_factor;
        pm.roughness = m.roughness_factor;
        pm.emissive = m.emissive_factor;
        pm.normal_scale = m.normal_scale;
        pm.occlusion_strength = m.occlusion_strength;
        pm.alpha = match m.alpha_mode {
            gltf::AlphaMode::Opaque => AlphaMode::Opaque,
            gltf::AlphaMode::Mask => AlphaMode::Mask,
            gltf::AlphaMode::Blend => AlphaMode::Blend,
        };
        pm.alpha_cutoff = m.alpha_cutoff;
        pm.double_sided = m.double_sided;
        let mut slot = |t: &Option<gltf::TextureRef>, srgb: bool, kind: &str| -> TexSlot {
            let Some(t) = t else { return TexSlot::EMPTY };
            let Some(texture) = doc.textures.get(t.texture) else { return TexSlot::EMPTY };
            let Some(image) = texture.image.filter(|&i| doc.images.get(i).is_some_and(|im| im.width > 0)) else { return TexSlot::EMPTY };
            // (an image with the same texels as an earlier one is that one: one texture)
            let im = &doc.images[image];
            let image = keys.iter().map(|k| k.0).find(|&j| j == image || (doc.images[j].width, doc.images[j].height) == (im.width, im.height) && doc.images[j].rgba == im.rgba).unwrap_or(image);
            let key = (image, srgb, texture.sampler.mag == gltf::Filter::Nearest);
            let index = match keys.iter().position(|k| *k == key) {
                Some(i) => i,
                None => {
                    let name = tex_name(&m.name, kind, &pack.textures);
                    pack.textures.push(PackTexture { name, srgb });
                    keys.push(key);
                    keys.len() - 1
                }
            };
            TexSlot { texture: index as u32, sampling: sampling_bits(&texture.sampler) }
        };
        pm.base_color_texture = slot(&m.base_color_texture, true, "farbe");
        pm.metallic_roughness_texture = slot(&m.metallic_roughness_texture, false, "orm");
        pm.normal_texture = slot(&m.normal_texture, false, "normale");
        pm.occlusion_texture = slot(&m.occlusion_texture, false, "orm");
        pm.emissive_texture = slot(&m.emissive_texture, true, "leuchten");
        pack.materials.push(pm);
    }
    // glTF's default material for primitives without one (render3d::gltf::upload's: white, metallic)
    let default_material = pack.materials.len() as u32;
    let mut need_default = false;
    // ---- the textures: render3d's levels, then BC7 or RGBA8 in KTX2 ((GAME2 before wave 5) appending: one the world has by
    // its source is that one, not encoded again: hint)
    let mut textures = Vec::with_capacity(keys.len());
    let mut source_keys = Vec::with_capacity(keys.len());
    let mut hint: Vec<Option<u32>> = Vec::with_capacity(keys.len());
    for (k, &(image, srgb, nearest)) in keys.iter().enumerate() {
        let im = &doc.images[image];
        let tm = plat::time_us();
        let levels = render3d::mip_chain(&TextureData { width: im.width, height: im.height, rgba: &im.rgba, srgb, nearest });
        if levels.is_empty() {
            return Err(format!("Textur {}: kein Bild", pack.textures[k].name));
        }
        let size = (levels.len() as u32 - 1).min(31);
        let size = 1u32 << size;
        let te = plat::time_us();
        report.mip_us += te - tm;
        let key = source_key(&levels, srgb, nearest, o.bc7);
        source_keys.push(key);
        let known = base.as_ref().and_then(|b| b.sources.name_of(key).and_then(|n| b.pack.textures.iter().position(|t| t.name == n && t.srgb == srgb)));
        hint.push(known.map(|j| j as u32));
        if known.is_some() {
            report.textures_known += 1;
            textures.push((pack.textures[k].name.clone(), Vec::new()));
            continue;
        }
        let ktx = match o.bc7 {
            Some(q) => {
                let mut blocks = Vec::with_capacity(levels.len());
                for (i, l) in levels.iter().enumerate() {
                    blocks.push(render3d::rgba_to_bc7(l, (size >> i).max(1), q).ok_or("BC7")?);
                }
                Ktx2 { format: TexelFormat::Bc7, srgb, size, levels: blocks }
            }
            None => Ktx2 { format: TexelFormat::Rgba8, srgb, size, levels },
        };
        report.encode_us += plat::time_us() - te;
        let bytes = ktx.write().ok_or_else(|| format!("Textur {}: nicht im KTX2 der Untermenge", pack.textures[k].name))?;
        report.texture_bytes += bytes.len() as u64;
        textures.push((pack.textures[k].name.clone(), bytes));
    }
    report.textures = textures.len();
    // ---- instances into cells
    let insts = doc.instances(None);
    let mut uses: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    for i in &insts {
        if doc.skin_of(i.node).is_none() {
            *uses.entry((i.mesh, i.primitive)).or_insert(0) += 1;
        }
    }
    let mut cells: BTreeMap<CellId, Building> = BTreeMap::new();
    // the collision triangles of the whole scene in its frame (f32), for their active edges
    let (mut world_pos, mut world_idx): (Vec<[f32; 3]>, Vec<u32>) = (Vec::new(), Vec::new());
    for i in &insts {
        if doc.skin_of(i.node).is_some() {
            report.skinned += 1;
            continue;
        }
        let Some(prim) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else { continue };
        if prim.positions.is_empty() || prim.indices.is_empty() {
            continue;
        }
        let identity = i.world == gltf::IDENTITY;
        let wp: Vec<[f64; 3]> = prim.positions.iter().map(|p| {
            let q = [p[0] as f64, p[1] as f64, p[2] as f64];
            if identity { q } else { apply(&i.world, q) }
        }).collect();
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in &wp {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let centre = game::Vec3::new(0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), 0.5 * (lo[2] + hi[2]));
        // ((GAME2 before wave 5) --eine-zelle: what the run builds belongs to its cell)
        let id = o.one_cell.unwrap_or_else(|| grid.cell_of(centre));
        let o3 = grid.origin(id).to_array();
        let b = cells.entry(id).or_insert_with(|| Building { data: CellData::new(id, o.cell), shared: BTreeMap::new(), coll_pos: Vec::new(), coll_idx: Vec::new(), coll_tri: Vec::new(), parts: Vec::new() });
        let material = match prim.material {
            Some(m) if m < doc.materials.len() => m as u32,
            _ => {
                need_default = true;
                default_material
            }
        };
        let local: Vec<[f32; 3]> = wp.iter().map(|p| [(p[0] - o3[0]) as f32, (p[1] - o3[1]) as f32, (p[2] - o3[2]) as f32]).collect();
        if uses[&(i.mesh, i.primitive)] == 1 {
            // in the cell's frame
            let normals = if identity { prim.normals.clone() } else { prim.normals.iter().map(|n| apply_normal(&i.world, *n)).collect() };
            let mesh = b.data.meshes.len() as u32;
            b.data.meshes.push(CellMesh { positions: local.clone(), normals, uvs: prim.uvs.clone(), indices: prim.indices.clone() });
            b.data.instances.push(CellInstance { mesh, material, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
            // ((S31) a merge may take it unless it lies in a kept box)
            b.parts.push((o.merge.is_some_and(|m| !m.kept(&wp)), centre.x, centre.z));
        } else {
            // shared: in its own frame, once per cell, placed
            let mesh = match b.shared.get(&(i.mesh, i.primitive)) {
                Some(&m) => m,
                None => {
                    let m = b.data.meshes.len() as u32;
                    b.data.meshes.push(CellMesh { positions: prim.positions.clone(), normals: prim.normals.clone(), uvs: prim.uvs.clone(), indices: prim.indices.clone() });
                    b.shared.insert((i.mesh, i.primitive), m);
                    m
                }
            };
            let t = gltf::decompose(&i.world);
            let r = t.rotation;
            b.data.instances.push(CellInstance { mesh, material, pos: [t.translation[0] - o3[0], t.translation[1] - o3[1], t.translation[2] - o3[2]],
                                                 rot: [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32], scale: [t.scale[0] as f32, t.scale[1] as f32, t.scale[2] as f32] });
            // ((S31) a shared mesh keeps its instances: it is drawn once per place)
            b.parts.push((false, centre.x, centre.z));
        }
        report.instances += 1;
        report.triangles += (prim.indices.len() / 3) as u64;
        // its triangles into the cell's collision and the scene's list
        let base = b.coll_pos.len() as u32;
        let wbase = world_pos.len() as u32;
        b.coll_pos.extend_from_slice(&local);
        world_pos.extend(wp.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]));
        for t in prim.indices.chunks_exact(3) {
            // ((S31) --grenzen-offen: a triangle in a plane of the grid stays out of the collision)
            if o.open_borders && in_grid_plane([wp[t[0] as usize], wp[t[1] as usize], wp[t[2] as usize]], o.cell) {
                report.border_faces_dropped += 1;
                continue;
            }
            b.coll_tri.push((world_idx.len() / 3) as u32);
            for &v in t {
                b.coll_idx.push(base + v);
                world_idx.push(wbase + v);
            }
        }
    }
    if need_default {
        let mut d = PackMaterial::color("glTF default", [1.0, 1.0, 1.0, 1.0]);
        d.metallic = 1.0;
        pack.materials.push(d);
    }
    // ((GAME2 before wave 5) the run's textures' file hashes, before an appending bake keeps only the new files)
    let file_hashes: Vec<Option<u64>> = textures.iter().zip(&hint).map(|((_, b), h)| h.is_none().then(|| fnv(b))).collect();
    // (GAME2 round after wave 4) into a world: its materials and textures, the run's mapped onto them
    let mut appended = None;
    let mut mat_map: Option<Vec<u32>> = None;
    let mut tex_map: Vec<u32> = (0..textures.len() as u32).collect();
    if let Some(b) = base.as_mut() {
        let (world, map, files, ap, tmap) = merge_into(b, &pack, &textures, &hint)?;
        pack = world;
        textures = files;
        mat_map = Some(map);
        appended = Some(ap);
        tex_map = tmap;
    }
    // ((GAME2 before wave 5) the world's textures by their source: the world's, and each of the run's under its name there)
    let mut sources = base.as_ref().map(|b| b.sources.clone()).unwrap_or_default();
    for (k, &j) in tex_map.iter().enumerate() {
        if let (Some(h), Some(t)) = (file_hashes[k], pack.textures.get(j as usize)) {
            sources.by_name.insert(t.name.clone(), (h, Some(source_keys[k])));
        }
    }
    // ((GAME2 before wave 5) the context's triangles after the scene's: they count for the edges, nothing of them is written)
    for (p, ix) in context {
        let wb = world_pos.len() as u32;
        world_pos.extend_from_slice(p);
        for t in ix.chunks_exact(3) {
            let f = |k: u32| { let q = p[k as usize]; [q[0] as f64, q[1] as f64, q[2] as f64] };
            if o.open_borders && in_grid_plane([f(t[0]), f(t[1]), f(t[2])], o.cell) {
                continue;
            }
            world_idx.extend(t.iter().map(|&v| wb + v));
            report.context_triangles += 1;
        }
    }
    // ---- the active edges over the whole scene, then each cell's collision mesh welded
    let mut flags = physics::active_edge_flags(&world_pos, &world_idx, physics::ACTIVE_EDGE_COS).map_err(|e| format!("die Kollision: {e:?}"))?;
    // ((S31) with open borders the T-junctions of the floor on the borders flat as well)
    if o.open_borders {
        report.border_t_flat += flatten_t_junctions(&world_pos, &world_idx, &mut flags, o.cell);
    }
    let mut out_cells = Vec::with_capacity(cells.len());
    let mut out_lods = Vec::new();
    for (id, mut b) in cells {
        if o.only.is_some_and(|r| id.x < r[0] || id.z < r[1] || id.x > r[2] || id.z > r[3]) {
            report.dropped += 1;
            continue;
        }
        // ((GAME2 before wave 5, S31) the static parts by material and square)
        if let Some(m) = &o.merge {
            report.merged_parts += merge_cell(&mut b.data, &b.parts, m.block);
        }
        report.instances_written += b.data.instances.len();
        // (GAME2 wave 4b) every mesh's levels as more meshes of the cell, their links in the cell's .lod
        if o.lods {
            let (file, per, getrennt) = cell_lods(&mut b.data);
            out_lods.push((id, file, per));
            report.ebenen.paare += getrennt.paare;
            report.ebenen.flaeche += getrennt.flaeche;
            report.ebenen.gehoben += getrennt.gehoben;
        }
        if !b.coll_idx.is_empty() {
            let (positions, indices) = weld(&b.coll_pos, &b.coll_idx);
            let f: Vec<u8> = b.coll_tri.iter().map(|&t| flags[t as usize]).collect();
            report.collision_triangles += (indices.len() / 3) as u64;
            // ((GAME2 before wave 5) the edges on the square's border, and the active ones among them)
            let side = o.cell as f32;
            let on = |a: [f32; 3], b: [f32; 3]| {
                let at = |v: f32, w: f32| (v - w).abs() < 1e-3;
                (at(a[0], 0.0) && at(b[0], 0.0)) || (at(a[0], side) && at(b[0], side)) || (at(a[2], 0.0) && at(b[2], 0.0)) || (at(a[2], side) && at(b[2], side))
            };
            for (t, tri) in indices.chunks_exact(3).enumerate() {
                for e in 0..3 {
                    if on(positions[tri[e] as usize], positions[tri[(e + 1) % 3] as usize]) {
                        // ((S31) the triangle's normal: an edge of ground one stands on (normal up) is what a figure walks over)
                        let (p, q, r) = (positions[tri[0] as usize], positions[tri[1] as usize], positions[tri[2] as usize]);
                        let (u, v) = ([q[0] - p[0], q[1] - p[1], q[2] - p[2]], [r[0] - p[0], r[1] - p[1], r[2] - p[2]]);
                        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                        let l = geom::math::sqrt((n[0] * n[0] + n[1] * n[1] + n[2] * n[2]) as f64) as f32;
                        let n = if l > 0.0 { [n[0] / l, n[1] / l, n[2] / l] } else { n };
                        let floor = n[1] > 0.7;
                        report.border_edges += 1;
                        report.border_floor += floor as u64;
                        if f[t] & ((1u8 << e) | (8u8 << e)) != 0 {
                            report.border_active += 1;
                            report.border_floor_active += floor as u64;
                            if report.border_samples.len() < 4000 {
                                let og = b.data.origin();
                                let w = |p: [f32; 3]| [(p[0] as f64 + og[0]) as f32, (p[1] as f64 + og[1]) as f32, (p[2] as f64 + og[2]) as f32];
                                report.border_samples.push((w(positions[tri[e] as usize]), w(positions[tri[(e + 1) % 3] as usize]), n));
                            }
                        }
                    }
                }
            }
            b.data.colliders.push(CellCollider { pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: ColliderShape::Mesh { positions, indices, flags: f } });
        }
        if let Some(map) = &mat_map {
            for i in &mut b.data.instances {
                i.material = map.get(i.material as usize).copied().unwrap_or(i.material);
            }
        }
        let bytes = encode_cell(&b.data, o);
        let pc = PackCell { id, bytes: bytes.len() as u64, counts: b.data.counts(), bounds: b.data.bounds() };
        match pack.cells.binary_search_by(|c| c.id.cmp(&id)) {
            Ok(k) => {
                pack.cells[k] = pc;
                if let Some(a) = appended.as_mut() {
                    a.replaced += 1;
                }
            }
            Err(k) => {
                pack.cells.insert(k, pc);
                if let Some(a) = appended.as_mut() {
                    a.new_cells += 1;
                }
            }
        }
        out_cells.push((id, bytes));
    }
    report.total_us = plat::time_us() - t0;
    Ok(Baked { pack, cells: out_cells, lods: out_lods, textures, report, appended, sources })
}

/// (GAME2 before wave 5, S31) a triangle lies wholly in a vertical plane of the grid of cells of `cell` metres: its three corners
/// have the same x (or the same z), a whole multiple of the side (BakeOptions::open_borders)
/// (GAME2 before wave 5, S31) the T-junctions of the floor on the cells' borders made flat: an active edge of a triangle facing
/// up (its normal's y at least 0.99999 of its length: within a quarter of a degree) whose ends lie on one border line (x or z a multiple of
/// `cell`) at one height is flat when the triangles facing up on the other side of the line, at the same height, cover it with
/// their edges on the line (each the length of the line they hold, joined).  Two cells' floors whose corners on the border
/// differ (an area that ends at the border on one side only, a point one side has and the other not) leave such edges with one
/// triangle each, so physics::active_edge_flags calls them active; a body sliding over the border caught on them.  A real step
/// (another height, a kerb) or a gap is not covered and stays active -> the edges made flat
fn flatten_t_junctions(pos: &[[f32; 3]], idx: &[u32], flags: &mut [u8], cell: f64) -> u64 {
    // (the line (axis, its coordinate's bits), the height's bits) -> per side the edges on it: (from, to, triangle, edge)
    let on_line = |v: f32| v.is_finite() && geom::math::floor(v as f64 / cell) * cell == v as f64;
    let mut lines: BTreeMap<(u8, u32, u32), [Vec<(f32, f32, usize, usize)>; 2]> = BTreeMap::new();
    for (t, tri) in idx.chunks_exact(3).enumerate() {
        let (a, b, c) = (pos[tri[0] as usize], pos[tri[1] as usize], pos[tri[2] as usize]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = geom::math::sqrt((n[0] as f64) * (n[0] as f64) + (n[1] as f64) * (n[1] as f64) + (n[2] as f64) * (n[2] as f64));
        if !(l > 0.0) || (n[1] as f64) / l < 0.99999 {
            continue;
        }
        let p = [a, b, c];
        for e in 0..3 {
            let (q, r, w) = (p[e], p[(e + 1) % 3], p[(e + 2) % 3]);
            if q[1] != r[1] {
                continue;
            }
            for axis in [0usize, 2] {
                if q[axis] == r[axis] && on_line(q[axis]) && w[axis] != q[axis] {
                    let along = 2 - axis;
                    let (lo, hi) = if q[along] < r[along] { (q[along], r[along]) } else { (r[along], q[along]) };
                    let side = (w[axis] > q[axis]) as usize;
                    lines.entry((axis as u8, (q[axis] + 0.0).to_bits(), (q[1] + 0.0).to_bits())).or_insert_with(|| [Vec::new(), Vec::new()])[side].push((lo, hi, t, e));
                }
            }
        }
    }
    let mut n = 0u64;
    for sides in lines.values() {
        for s in 0..2 {
            // the other side's intervals joined
            let mut other: Vec<(f32, f32)> = sides[1 - s].iter().map(|x| (x.0, x.1)).collect();
            if other.is_empty() {
                continue;
            }
            other.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let mut joined: Vec<(f32, f32)> = Vec::new();
            for (lo, hi) in other {
                match joined.last_mut() {
                    Some(j) if lo <= j.1 => j.1 = j.1.max(hi),
                    _ => joined.push((lo, hi)),
                }
            }
            for &(lo, hi, t, e) in &sides[s] {
                let bits = (1u8 << e) | (8u8 << e);
                if flags[t] & bits == 0 {
                    continue;
                }
                if joined.iter().any(|j| j.0 <= lo && hi <= j.1) {
                    flags[t] &= !bits;
                    n += 1;
                }
            }
        }
    }
    n
}

fn in_grid_plane(t: [[f64; 3]; 3], cell: f64) -> bool {
    [0usize, 2].iter().any(|&a| {
        let v = t[0][a];
        t[1][a] == v && t[2][a] == v && geom::math::floor(v / cell) * cell == v
    })
}

/// (GAME2 before wave 5, S31) a level's threshold (render3d::Lod::below: the size, radius times fy over the distance of the
/// sphere's centre) moved so that its error is a pixel at the mesh's nearest point, not at its centre: gruppen's threshold
/// 2 p r / (e H) puts the switch at the distance e H fy / (2 p) from the centre, where the near side of a mesh of radius r is
/// r closer; at r + e H fy / (2 p) the threshold is fy b / (b + fy).  For a part of a house (r under a metre) it changes
/// little; a merged square of 16 m (r about 13 m) would otherwise show its level of 1 cm from 10 m on, with its near side at
/// arm's length.  `fy` of the camera the game uses (LEVEL_FY); a camera with a wider view takes a level a little earlier
pub fn near_threshold(below: f64, fy: f64) -> f64 {
    fy * below / (below + fy)
}

/// (S31) a chain of gruppen's levels with near_threshold: each level's threshold moved, a level that comes within STEP of the
/// one before replaces it when it has fewer triangles (gruppen::push_level), the last (none) as it was
fn levels_near(levels: Vec<crate::gruppen::Level>, fy: f64) -> Vec<crate::gruppen::Level> {
    let mut out: Vec<crate::gruppen::Level> = Vec::with_capacity(levels.len());
    for l in levels {
        let below = if l.mesh.triangle_count() == 0 { l.below } else { near_threshold(l.below, fy) };
        crate::gruppen::push_level(&mut out, crate::gruppen::Level { below, ..l });
    }
    // (the level of nothing may lie above a moved one: it ends the chain only below the last)
    while out.len() >= 2 && out[out.len() - 1].below as f32 >= out[out.len() - 2].below as f32 {
        let last = out.len() - 1;
        if out[last].mesh.triangle_count() == 0 {
            out.remove(last);
        } else {
            out.remove(last - 1);
        }
    }
    out
}

/// (GAME2 before wave 5, S31) a cell's parts merged (BakeOptions::merge): every instance a merge may take (parts[k].0: its own
/// mesh in the cell's frame, in no kept box, with a normal and a uv per vertex) goes by its material and the square of
/// `block` metres its box's centre lies in (world x, z) into one mesh per material and square, split at MERGE_VERTICES; the
/// others keep their meshes and instances, first and in their order, then the merged ones by (material, square) -> the parts
/// merged.  The collision is not touched (it is built from the parts before)
fn merge_cell(data: &mut CellData, parts: &[(bool, f64, f64)], block: f64) -> usize {
    let old_meshes = core::mem::take(&mut data.meshes);
    let old = core::mem::take(&mut data.instances);
    let mut map: BTreeMap<u32, u32> = BTreeMap::new();
    let mut groups: BTreeMap<(u32, i64, i64), Vec<usize>> = BTreeMap::new();
    for (k, inst) in old.iter().enumerate() {
        let m = &old_meshes[inst.mesh as usize];
        let full = m.normals.len() == m.positions.len() && m.uvs.len() == m.positions.len();
        match parts.get(k) {
            Some(&(true, cx, cz)) if full => {
                let key = (inst.material, geom::math::floor(cx / block) as i64, geom::math::floor(cz / block) as i64);
                groups.entry(key).or_default().push(k);
            }
            _ => {
                let nm = match map.get(&inst.mesh) {
                    Some(&n) => n,
                    None => {
                        data.meshes.push(m.clone());
                        let n = (data.meshes.len() - 1) as u32;
                        map.insert(inst.mesh, n);
                        n
                    }
                };
                data.instances.push(CellInstance { mesh: nm, ..*inst });
            }
        }
    }
    let mut merged = 0;
    for ((material, _, _), ks) in groups {
        let mut cur = CellMesh::default();
        let flush = |cur: &mut CellMesh, data: &mut CellData| {
            if cur.positions.is_empty() {
                return;
            }
            data.meshes.push(core::mem::take(cur));
            data.instances.push(CellInstance { mesh: (data.meshes.len() - 1) as u32, material, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
        };
        for k in ks {
            let m = &old_meshes[old[k].mesh as usize];
            if !cur.positions.is_empty() && cur.positions.len() + m.positions.len() > MERGE_VERTICES {
                flush(&mut cur, data);
            }
            let base = cur.positions.len() as u32;
            cur.positions.extend_from_slice(&m.positions);
            cur.normals.extend_from_slice(&m.normals);
            cur.uvs.extend_from_slice(&m.uvs);
            cur.indices.extend(m.indices.iter().map(|&i| base + i));
            merged += 1;
        }
        flush(&mut cur, data);
    }
    merged
}

/// a mesh's triangles and its levels: each a mesh (None: nothing) and the size below which it shows
type Gemacht = (u64, Vec<(Option<CellMesh>, f32)>);

/// (GAME2 before wave 5, S32) the levels of mesh k of a cell among what stands around it
fn mesh_lods(m: &CellMesh, k: u32, instances: &[CellInstance], umgebung: &crate::umgebung::Umgebung) -> Option<Gemacht> {
    let g = crate::stufenmass::cell_mesh(m)?;
    let c = g.bounds()?.center();
    let radius = g.positions.iter().map(|p| (*p - c).length()).fold(0.0, f64::max);
    let nachbarn = instances.iter().find(|i| i.mesh == k).map(|i| crate::umgebung::Nachbarn { u: umgebung, material: i.material, platz: crate::umgebung::Platz::von(i) });
    let o = crate::gruppen::Opts::default();
    let levels = levels_near(crate::gruppen::levels_of(&g, radius, &o, 1.5, nachbarn.as_ref()), LEVEL_FY);
    // ((S31) a chain render3d's set_lods would refuse leaves the mesh without levels: a refused chain would keep the whole
    // cell out of the scene)
    let levels = if crate::gruppen::chain_ok(&levels).is_ok() { levels } else { Vec::new() };
    let mesh = |m: &geom::Mesh| (m.triangle_count() > 0).then(|| CellMesh { positions: m.positions_f32(), normals: m.normals_f32(), uvs: m.uvs_f32(), indices: m.indices.clone() });
    Some((g.triangle_count() as u64, levels.iter().map(|l| (mesh(&l.mesh), l.below as f32)).collect()))
}

/// (GAME2 wave 4b) a cell's meshes with levels of detail (gruppen::levels_of: geom::simplify to errors of 1 to 40 cm, measured,
/// thresholds for a pixel of 1080 rows, none below 1.5 pixels): the levels appended to the cell's meshes, the links as a
/// CellLods file; the triangles of the cell's instances at full detail and at each level (where a mesh has fewer levels, its
/// last).  ((GAME2 before wave 5, S31) the thresholds for the mesh's nearest point: near_threshold)
pub fn cell_lods(data: &mut CellData) -> (Vec<u8>, Vec<u64>, crate::umgebung::Getrennt) {
    // ((GAME2 before wave 5, S32) two materials' surfaces in one plane apart first: which one shows must not depend on how a
    // level's mesh rounds; then the levels among what stands around them)
    let mut umgebung = Arc::new(crate::umgebung::Umgebung::new(data));
    let getrennt = crate::umgebung::trennen(data, &umgebung);
    if let Some(u) = Arc::get_mut(&mut umgebung) {
        u.nachziehen(data);
    }
    let mut links = game_render3d::cells::CellLods::default();
    let n = data.meshes.len();
    let mut chains: Vec<Vec<u64>> = vec![Vec::new(); n];
    // (the meshes on every core, the largest first; the levels are put together in the meshes' order: the same bytes)
    let meshes = Arc::new(core::mem::take(&mut data.meshes));
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_by_key(|&k| (core::cmp::Reverse(meshes[k as usize].indices.len()), k));
    let mut made: BTreeMap<u32, Gemacht> = {
        let (meshes, instances) = (meshes.clone(), data.instances.clone());
        crate::umgebung::auf_allen_kernen(n, move |i| mesh_lods(&meshes[order[i] as usize], order[i], &instances, &umgebung).map(|g| (order[i], g))).into_iter().flatten().collect()
    };
    data.meshes = Arc::try_unwrap(meshes).unwrap_or_else(|m| m.to_vec());
    for (k, chain) in chains.iter_mut().enumerate() {
        let Some((triangles, levels)) = made.remove(&(k as u32)) else { continue };
        let mut list = Vec::with_capacity(levels.len());
        chain.push(triangles);
        for (mesh, below) in levels {
            match mesh {
                None => {
                    list.push((None, below));
                    chain.push(0);
                }
                Some(m) => {
                    list.push((Some(data.meshes.len() as u32), below));
                    chain.push((m.indices.len() / 3) as u64);
                    data.meshes.push(m);
                }
            }
        }
        if !list.is_empty() {
            links.meshes.push((k as u32, list));
        }
    }
    // the cell's triangles per level: each instance's mesh at that level (or its last)
    let deepest = chains.iter().map(|c| c.len()).max().unwrap_or(1);
    let mut per = vec![0u64; deepest];
    for i in &data.instances {
        let Some(c) = chains.get(i.mesh as usize) else { continue };
        for (lvl, t) in per.iter_mut().enumerate() {
            *t += c.get(lvl).or(c.last()).copied().unwrap_or(0);
        }
    }
    (links.encode(), per, getrennt)
}

/// positions welded by their bits (-0 = +0), the triangles on the welded ones; the first of equal positions stays
fn weld(pos: &[[f32; 3]], idx: &[u32]) -> (Vec<[f32; 3]>, Vec<u32>) {
    let key = |p: &[f32; 3]| [(p[0] + 0.0).to_bits(), (p[1] + 0.0).to_bits(), (p[2] + 0.0).to_bits()];
    let mut order: Vec<u32> = (0..pos.len() as u32).collect();
    order.sort_by(|&a, &b| key(&pos[a as usize]).cmp(&key(&pos[b as usize])).then(a.cmp(&b)));
    let mut first = vec![0u32; pos.len()];
    let mut k = 0;
    while k < order.len() {
        let mut j = k;
        while j < order.len() && key(&pos[order[j] as usize]) == key(&pos[order[k] as usize]) {
            first[order[j] as usize] = order[k];
            j += 1;
        }
        k = j;
    }
    // new numbers in the order of first appearance
    let mut new = vec![u32::MAX; pos.len()];
    let mut out = Vec::new();
    for (i, p) in pos.iter().enumerate() {
        let f = first[i] as usize;
        if new[f] == u32::MAX {
            new[f] = out.len() as u32;
            out.push(*p);
        }
        new[i] = new[f];
    }
    (out, idx.iter().map(|&i| new[i as usize]).collect())
}

/// the test landscape of wave 1c (seed 3, 3 x 3 km at 1 m)
pub fn test_landscape() -> Result<geom::height::Heightfield, String> {
    geom::height::Landscape::new(3).generate().map_err(|e| format!("die Landschaft: {}", e.message()))
}

/// a heightfield's collision in cells (see the module header): region = cell ids x0, z0, x1, z1 (both included)
pub fn bake_terrain(hf: &geom::height::Heightfield, region: [i32; 4], cell: f64) -> Result<Baked, String> {
    bake_terrain_as(hf, region, cell, None)
}

/// (GAME2 round after wave 4) bake_terrain in a version: None 1, else 2 with these options
pub fn bake_terrain_as(hf: &geom::height::Heightfield, region: [i32; 4], cell: f64, compact: Option<CompactOptions>) -> Result<Baked, String> {
    let t0 = plat::time_us();
    let grid = Grid::new(cell).ok_or("die Größe der Zellen")?;
    let sp = hf.spacing();
    let per = (cell / sp) as usize;
    if per == 0 || (per as f64) * sp != cell {
        return Err(String::from("die Größe der Zellen ist kein Vielfaches des Abstands der Höhen"));
    }
    // the region's samples in one surface (its flags), then each cell's rows and columns of it
    let [x0, z0, x1, z1] = region;
    let (ox, oz) = (hf.origin()[0], hf.origin()[1]);
    let to_i = |c: i32, o: f64| -> Option<usize> {
        let v = (c as f64 * cell - o) / sp;
        (v >= 0.0 && v == (v as usize) as f64).then_some(v as usize)
    };
    let (Some(i0), Some(j0)) = (to_i(x0, ox), to_i(z0, oz)) else { return Err(String::from("die Region liegt nicht in der Landschaft")) };
    let (w, h) = (((x1 - x0 + 1) as usize) * per, ((z1 - z0 + 1) as usize) * per);
    let whole = hf.mesh(i0, j0, i0 + w, j0 + h).map_err(|e| format!("die Region: {}", e.message()))?;
    let wp: Vec<[f32; 3]> = whole.positions.iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect();
    let flags = physics::active_edge_flags(&wp, &whole.indices, physics::ACTIVE_EDGE_COS).map_err(|e| format!("{e:?}"))?;
    let mut pack = Pack::new(cell);
    let mut cells = Vec::new();
    let mut report = BakeReport::default();
    for cx in x0..=x1 {
        for cz in z0..=z1 {
            let id = CellId::new(cx, cz);
            let o3 = grid.origin(id).to_array();
            let (ci, cj) = (((cx - x0) as usize) * per, ((cz - z0) as usize) * per);
            let m = hf.mesh(i0 + ci, j0 + cj, i0 + ci + per, j0 + cj + per).map_err(|e| String::from(e.message()))?;
            let positions: Vec<[f32; 3]> = m.positions.iter().map(|p| [(p.x - o3[0]) as f32, p.y as f32, (p.z - o3[2]) as f32]).collect();
            let mut f = Vec::with_capacity(per * per * 2);
            for j in 0..per {
                for i in 0..per {
                    let t = 2 * ((cj + j) * w + ci + i);
                    f.push(flags[t]);
                    f.push(flags[t + 1]);
                }
            }
            let mut data = CellData::new(id, cell);
            report.collision_triangles += (m.indices.len() / 3) as u64;
            data.colliders.push(CellCollider { pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: ColliderShape::Mesh { positions, indices: m.indices, flags: f } });
            let bytes = match &compact {
                Some(c) => data.encode_compact(c),
                None => data.encode(),
            };
            pack.cells.push(PackCell { id, bytes: bytes.len() as u64, counts: data.counts(), bounds: data.bounds() });
            cells.push((id, bytes));
        }
    }
    pack.cells.sort_by_key(|c| c.id);
    cells.sort_by_key(|c| c.0);
    report.total_us = plat::time_us() - t0;
    Ok(Baked { pack, cells, lods: Vec::new(), textures: Vec::new(), report, appended: None, sources: Sources::default() })
}

/// the style sample's scene (built in) as a glTF document, with textures of `tex` texels
pub fn stilprobe_doc(tex: usize) -> Result<gltf::Document, String> {
    let Some(&(name, src)) = crate::stilprobe::ASSETS.iter().find(|a| a.0 == "strassenecke.jfs") else { return Err(String::from("keine Stilprobe")) };
    let mut loader = crate::stilprobe::loader;
    script_doc(name, src, &[], &mut loader, tex)
}

/// a scene script run and written as a glTF document (export_rich: its textures at `tex` texels)
pub fn script_doc(file: &str, src: &str, params: &[(String, String)], loader: &mut dyn FnMut(&str) -> Result<String, String>, tex: usize) -> Result<gltf::Document, String> {
    script_doc_out(file, src, params, loader, tex).map(|x| x.0)
}

/// (GAME2 round after wave 4) script_doc and what the script printed
pub fn script_doc_out(file: &str, src: &str, params: &[(String, String)], loader: &mut dyn FnMut(&str) -> Result<String, String>, tex: usize) -> Result<(gltf::Document, String), String> {
    let run = crate::run::run_script(file, src, params, loader);
    if !run.ok() {
        let p = run.problems.first().map(|p| format!("{}:{}: {}", p.file, p.line, p.message)).unwrap_or_default();
        return Err(format!("das Skript: {p}"));
    }
    let mut cache = crate::texgen::TexCache::new();
    let glb = if crate::export_rich::needed(&run.model) { crate::export_rich::glb(&run.model, &mut cache, tex)? } else { crate::export::glb(&run.model)? };
    let doc = gltf::load(&glb, &mut |_| None, &gltf::Limits::DEFAULT).map_err(|e| format!("das glTF: {e:?}"))?;
    Ok((doc, run.output))
}

/// (--bc7-messen) the three levels of img_dds's BC7 encoder on every `step`-th texture of the scene: the time to encode its
/// levels and the error of level 0 against its RGBA8 texels (root mean square and the largest, in code values)
fn measure_bc7(doc: &gltf::Document, step: usize) -> String {
    let mut images: Vec<(usize, bool)> = Vec::new();
    for m in &doc.materials {
        for (t, srgb) in [(&m.base_color_texture, true), (&m.metallic_roughness_texture, false), (&m.normal_texture, false)] {
            if let Some(i) = t.as_ref().and_then(|t| doc.textures.get(t.texture)).and_then(|t| t.image) {
                if doc.images.get(i).is_some_and(|im| im.width > 0) && !images.contains(&(i, srgb)) {
                    images.push((i, srgb));
                }
            }
        }
    }
    let picked: Vec<(usize, bool)> = images.iter().copied().step_by(step.max(1)).collect();
    let mut t = format!("BC7 auf {} von {} Texturen (jede {}.):\n", picked.len(), images.len(), step.max(1));
    for (name, q) in [("schnell", img_dds::BCQ_FAST), ("normal", img_dds::BCQ_NORMAL), ("gruendlich", img_dds::BCQ_SLOW)] {
        let (mut us, mut rms_sum, mut rms_worst, mut most) = (0u64, 0.0f64, 0.0f64, 0u8);
        for &(i, srgb) in &picked {
            let im = &doc.images[i];
            let levels = render3d::mip_chain(&TextureData { width: im.width, height: im.height, rgba: &im.rgba, srgb, nearest: false });
            let size = 1u32 << (levels.len() as u32 - 1);
            let t0 = plat::time_us();
            let blocks: Vec<Vec<u8>> = levels.iter().enumerate().filter_map(|(k, l)| render3d::rgba_to_bc7(l, (size >> k).max(1), q)).collect();
            us += plat::time_us() - t0;
            let dec = blocks.first().and_then(|b| render3d::bc7_to_rgba(b, size)).unwrap_or_default();
            let (mut se, mut n) = (0.0f64, 0.0f64);
            for (a, b) in dec.iter().zip(&levels[0]) {
                let d = a.abs_diff(*b);
                most = most.max(d);
                se += (d as f64) * (d as f64);
                n += 1.0;
            }
            let rms = if n > 0.0 { geom::math::sqrt(se / n) } else { 0.0 };
            rms_sum += rms;
            rms_worst = rms_worst.max(rms);
        }
        let k = picked.len().max(1) as f64;
        t.push_str(&format!(
            "  {name:<10} {:>7.3} s je Textur mit Stufen, für alle {} {:>6.1} s; Fehler (RMS) im Mittel {:.2}, die schlechteste {:.2}, größter {most}\n",
            us as f64 / 1e6 / k,
            images.len(),
            us as f64 / 1e6 / k * images.len() as f64,
            rms_sum / k,
            rms_worst
        ));
    }
    t
}

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

/// what a bake wrote, for the console
fn summary(b: &Baked, dir: &str) -> String {
    let r = &b.report;
    let mut t = format!(
        "Zellen: {} Zellen zu {} m in {dir}: {} Instanzen, {} Dreiecke, Kollision {} Dreiecke; {} Texturen ({:.1} MB; Stufen {:.2} s, Kodieren {:.2} s); {} gehäutete ausgelassen; {:.2} s\n",
        b.cells.len(),
        b.pack.cell_size,
        r.instances,
        r.triangles,
        r.collision_triangles,
        r.textures,
        r.texture_bytes as f64 / 1e6,
        r.mip_us as f64 / 1e6,
        r.encode_us as f64 / 1e6,
        r.skinned,
        r.total_us as f64 / 1e6
    );
    // (the run's cells: in an appending bake the pack lists the whole world's)
    for (id, bytes) in &b.cells {
        let Some(c) = b.pack.cell(*id) else { continue };
        let k = &c.counts;
        t.push_str(&format!(
            "  Zelle {:>3} {:>3}: {:>5} Instanzen, {:>7} Dreiecke, Kollision {:>7}, {:>6.2} MB\n",
            c.id.x,
            c.id.z,
            k.instances,
            k.instance_triangles,
            k.collision_triangles,
            bytes.len() as f64 / 1e6
        ));
    }
    // (GAME2 wave 4b) the budgets: each cell's triangles at full detail and at its levels
    for (id, file, per) in &b.lods {
        t.push_str(&format!("  Stufen der Zelle {:>3} {:>3}: {} Dreiecke je Stufe ({} Bytes)\n", id.x, id.z, per.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join(", "), file.len()));
    }
    // ((GAME2 before wave 5, S32) surfaces of two materials in one plane, a step apart for the levels)
    if r.ebenen.paare > 0 {
        t.push_str(&format!("  Flächen zweier Materialien in einer Ebene: {} Paare, {:.1} m²; {} Flächen {:.0} mm davor gesetzt\n", r.ebenen.paare, r.ebenen.flaeche, r.ebenen.gehoben, crate::umgebung::HUB * 1000.0));
    }
    if r.dropped > 0 {
        t.push_str(&format!("  {} Zellen außerhalb von --nur-zellen nicht geschrieben\n", r.dropped));
    }
    // ((GAME2 before wave 5) the context and the textures the world had by their source)
    if r.context_triangles > 0 {
        t.push_str(&format!("  Umgebung: {} Dreiecke nur für die Kanten der Kollision\n", r.context_triangles));
    }
    if r.textures_known > 0 {
        t.push_str(&format!("  {} Texturen hatte die Welt schon nach ihrer Quelle (nicht kodiert)\n", r.textures_known));
    }
    if r.border_edges > 0 {
        t.push_str(&format!("  Kanten der Kollision auf den Grenzen der Zellen: {} aktiv von {}; Kanten des Bodens darunter: {} aktiv von {}\n", r.border_active, r.border_edges, r.border_floor_active, r.border_floor));
    }
    if r.border_faces_dropped > 0 {
        t.push_str(&format!("  Seitenflächen in den Ebenen des Rasters aus der Kollision genommen: {} Dreiecke; T-Stöße des Bodens an den Grenzen flach: {} Kanten\n", r.border_faces_dropped, r.border_t_flat));
    }
    // ((GAME2 before wave 5, S31) the parts merged by material and square)
    if r.merged_parts > 0 {
        t.push_str(&format!("  zusammengefasst: {} Teile, die geschriebenen Zellen haben jetzt {} Instanzen (die Szene {} Teile)\n", r.merged_parts, r.instances_written, r.instances));
    }
    if let Some(a) = &b.appended {
        t.push_str(&format!(
            "  angehängt: {} Zellen neu, {} ersetzt; die Welt hat jetzt {} Zellen, {} Materialien ({} gleich, {} neu), {} Texturen ({} gleich, {} neu)\n",
            a.new_cells, a.replaced, b.pack.cells.len(), b.pack.materials.len(), a.materials_same, a.materials_new, b.pack.textures.len(), a.textures_same, a.textures_new
        ));
    }
    t.push_str(&format!("  zellen checksum={:016x}\n", b.checksum()));
    t
}

/// modeltool ... --zellen OUT ...: 0 written, 1 the script failed, 2 usage or a file not written
pub fn run(dir: &str, args: &[String]) -> i32 {
    if let Some(show) = arg(args, "--zeigen") {
        return crate::cellshow::run(dir, show, args);
    }
    // ((GAME2 before wave 5, S32) a baked world's levels measured against their meshes)
    if args.iter().any(|a| a == "--stufen-messen") {
        return crate::stufenmass::run(dir, args);
    }
    if let Some(ziel) = arg(args, "--stufen-neu") {
        return crate::stufenmass::neu(dir, ziel, args);
    }
    let cell = arg(args, "--zelle").and_then(|v| v.parse::<f64>().ok()).unwrap_or(128.0);
    if !(cell.is_finite() && cell >= 1.0) {
        out("modeltool: --zelle braucht eine Größe in Metern\n");
        return 2;
    }
    // (GAME2 round after wave 4) the cells' version and its options
    let compact = match arg(args, "--zellformat").unwrap_or("2") {
        "1" => None,
        "2" => {
            let mut c = CompactOptions::default();
            if arg(args, "--normalen") == Some("8") {
                c.normal_bits = 8;
            }
            if args.iter().any(|a| a == "--lz4") {
                c.codec = CellCodec::Lz4;
            }
            if let Some(l) = arg(args, "--zstd").and_then(|v| v.parse::<i32>().ok()) {
                c.codec = CellCodec::Zstd(l.clamp(1, 19));
            }
            Some(c)
        }
        x => {
            out(&format!("modeltool: --zellformat {x}: 1 oder 2\n"));
            return 2;
        }
    };
    let append = args.iter().any(|a| a == "--anhaengen");
    let only = match arg(args, "--nur-zellen") {
        Some(r) => {
            let v: Vec<i32> = r.split(',').filter_map(|x| x.trim().parse::<i32>().ok()).collect();
            if v.len() != 4 || v[0] > v[2] || v[1] > v[3] {
                out("modeltool: --nur-zellen X0,Z0,X1,Z1 (Zellen, beide Enden eingeschlossen)\n");
                return 2;
            }
            Some([v[0], v[1], v[2], v[3]])
        }
        None => None,
    };
    // ((GAME2 before wave 5) --eine-zelle X,Z: every primitive into that cell)
    let one_cell = match arg(args, "--eine-zelle") {
        Some(r) => {
            let v: Vec<i32> = r.split(',').filter_map(|x| x.trim().parse::<i32>().ok()).collect();
            if v.len() != 2 {
                out("modeltool: --eine-zelle X,Z (die Zelle, in die alles des Laufs kommt)\n");
                return 2;
            }
            Some(CellId::new(v[0], v[1]))
        }
        None => None,
    };
    // ((GAME2 before wave 5, S31) --zusammen B: the static parts merged by material and square of B metres; --einzeln
    // X0,Y0,Z0,X1,Y1,Z1 (again for more): the parts wholly in that box of the world keep their instances)
    let merge = match arg(args, "--zusammen") {
        Some(v) => {
            let Some(b) = v.parse::<f64>().ok().filter(|b| b.is_finite() && *b >= 1.0) else {
                out("modeltool: --zusammen B: die Seite der Quadrate in Metern (mindestens 1)\n");
                return 2;
            };
            let mut m = Merge::new(b);
            for (k, a) in args.iter().enumerate() {
                if a != "--einzeln" {
                    continue;
                }
                let v: Vec<f64> = args.get(k + 1).map(|s| s.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect()).unwrap_or_default();
                if v.len() != 6 || v[0] > v[3] || v[1] > v[4] || v[2] > v[5] || !m.keep_box([v[0], v[1], v[2], v[3], v[4], v[5]]) {
                    out(&format!("modeltool: --einzeln X0,Y0,Z0,X1,Y1,Z1 (eine Box der Welt, höchstens {KEEP_MAX})\n"));
                    return 2;
                }
            }
            Some(m)
        }
        None => None,
    };
    let dir_t = String::from(dir.trim_end_matches(['/', '\\']));
    let mut read_tex = |n: &str| plat::read_file(&format!("{dir_t}/{}", texture_path(n)));
    let sources = plat::read_file(&format!("{dir_t}/{SOURCES_FILE}")).map(|b| Sources::decode(&b)).unwrap_or_default();
    let base = if append {
        match plat::read_file(&format!("{dir_t}/world.pack")).map(|b| Pack::decode(&b)) {
            Some(Ok(p)) => Some(Base { pack: p, texture: &mut read_tex, sources }),
            Some(Err(e)) => {
                out(&format!("modeltool: {dir_t}/world.pack: {e}\n"));
                return 2;
            }
            None => None,
        }
    } else {
        None
    };
    let baked = if args.iter().any(|a| a == "--gelaende") {
        let region = match arg(args, "--region") {
            Some(r) => {
                let v: Vec<i32> = r.split(',').filter_map(|x| x.trim().parse::<i32>().ok()).collect();
                if v.len() != 4 || v[0] > v[2] || v[1] > v[3] {
                    out("modeltool: --region X0,Z0,X1,Z1 (Zellen, beide Enden eingeschlossen)\n");
                    return 2;
                }
                [v[0], v[1], v[2], v[3]]
            }
            None => {
                // 4 x 4 cells around the town of the test landscape (seed 3)
                let (t, _) = geom::height::Landscape::new(3).town();
                let (cx, cz) = ((t[0] / cell) as i32, (t[1] / cell) as i32);
                [cx - 2, cz - 2, cx + 1, cz + 1]
            }
        };
        let t0 = plat::time_us();
        match test_landscape() {
            Ok(hf) => {
                out(&format!("die Testlandschaft in {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
                bake_terrain_as(&hf, region, cell, compact)
            }
            Err(e) => Err(e),
        }
    } else {
        // the scene script: the first argument that is not an option or an option's value
        let mut file = None;
        let mut params: Vec<(String, String)> = Vec::new();
        let mut i = 0;
        while i < args.len() {
            let a = &args[i];
            if a == "--param" || a == "-p" {
                if let Some((k, v)) = args.get(i + 1).and_then(|kv| kv.split_once('=')) {
                    params.retain(|(n, _)| n != k);
                    params.push((String::from(k), String::from(v)));
                }
                i += 2;
                continue;
            }
            if matches!(a.as_str(), "--zellen" | "--zelle" | "--tex" | "--bc7" | "--region" | "--bc7-messen" | "--zellformat" | "--normalen" | "--zstd" | "--nur-zellen" | "--eine-zelle" | "--umgebung" | "--zusammen" | "--einzeln") {
                i += 2;
                continue;
            }
            if !a.starts_with("--") && file.is_none() {
                file = Some(a.replace('\\', "/"));
            }
            i += 1;
        }
        let Some(file) = file else {
            out("Aufruf: modeltool SZENE.jfs --zellen ORDNER [--zelle M] [--tex N] [--bc7 schnell|normal|gruendlich|aus] | modeltool --zellen ORDNER --gelaende [--region X0,Z0,X1,Z1]\n");
            return 2;
        };
        let tex = arg(args, "--tex").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1024).clamp(16, 2048).next_power_of_two();
        let bc7 = match arg(args, "--bc7").unwrap_or("normal") {
            "schnell" => Some(img_dds::BCQ_FAST),
            "normal" => Some(img_dds::BCQ_NORMAL),
            "gruendlich" => Some(img_dds::BCQ_SLOW),
            "aus" => None,
            x => {
                out(&format!("modeltool: --bc7 {x}: schnell, normal, gruendlich oder aus\n"));
                return 2;
            }
        };
        let Some(bytes) = plat::read_file(&file) else {
            out(&format!("modeltool: kann {file} nicht lesen\n"));
            return 2;
        };
        let Ok(src) = String::from_utf8(bytes) else {
            out(&format!("modeltool: {file} ist kein UTF-8\n"));
            return 2;
        };
        let sdir = crate::run::script_dir(&file);
        let mut loader = |p: &str| crate::run::file_loader(&sdir, p);
        let t0 = plat::time_us();
        let doc = match script_doc_out(&file, &src, &params, &mut loader, tex) {
            Ok((d, printed)) => {
                // (the script's own lines: the town's "Anker ..." and what else it prints)
                out(&printed);
                if !printed.is_empty() && !printed.ends_with('\n') {
                    out("\n");
                }
                d
            }
            Err(e) => {
                out(&format!("modeltool: {file}: {e}\n"));
                return 1;
            }
        };
        out(&format!("{file}: gebaut und als glTF in {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
        if let Some(step) = arg(args, "--bc7-messen") {
            out(&measure_bc7(&doc, step.parse::<usize>().unwrap_or(1)));
            return 0;
        }
        // ((GAME2 before wave 5) --umgebung DATEI.jfs: its triangles with the same parameters, for the edges only)
        let mut context: Vec<(Vec<[f32; 3]>, Vec<u32>)> = Vec::new();
        if let Some(u) = arg(args, "--umgebung") {
            let u = u.replace('\\', "/");
            let Some(src) = plat::read_file(&u).and_then(|b| String::from_utf8(b).ok()) else {
                out(&format!("modeltool: kann {u} nicht lesen\n"));
                return 2;
            };
            let udir = crate::run::script_dir(&u);
            let mut uloader = |p: &str| crate::run::file_loader(&udir, p);
            let tu = plat::time_us();
            let run = crate::run::run_script(&u, &src, &params, &mut uloader);
            if !run.ok() {
                let p = run.problems.first().map(|p| format!("{}:{}: {}", p.file, p.line, p.message)).unwrap_or_default();
                out(&format!("modeltool: {u}: {p}\n"));
                return 1;
            }
            for p in &run.model.parts {
                context.push((p.mesh.positions_f32(), p.mesh.indices.clone()));
            }
            out(&format!("{u}: die Umgebung ({} Teile) in {:.1} s\n", context.len(), (plat::time_us() - tu) as f64 / 1e6));
        }
        let open_borders = args.iter().any(|a| a == "--grenzen-offen");
        bake_doc_with(&doc, &context, &BakeOptions { cell, bc7, lods: args.iter().any(|a| a == "--stufen"), compact, only, one_cell, merge, open_borders }, base)
    };
    let baked = match baked {
        Ok(b) => b,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            return 2;
        }
    };
    if let Err(e) = baked.write(dir) {
        out(&format!("modeltool: {e}\n"));
        return 2;
    }
    out(&summary(&baked, dir));
    // ((S31) --grenzkanten: the active edges on the borders, what keeps them active)
    if args.iter().any(|a| a == "--grenzkanten") {
        for (a, b, n) in &baked.report.border_samples {
            out(&format!("  Grenzkante {:.3} {:.3} {:.3} - {:.3} {:.3} {:.3}, Normale {:.2} {:.2} {:.2}\n", a[0], a[1], a[2], b[0], b[1], b[2], n[0], n[1], n[2]));
        }
    }
    0
}

/// (modeltool --test zellen) the baker: the style sample baked twice gives the same bytes; its cells read back hold every
/// instance and triangle of the scene but the figure's; the collision's edges are the scene's; RGBA8 textures are
/// render3d's levels exactly, BC7 ones decode close to them; the test landscape's cells meet at flat edges
pub fn tests(c: &mut crate::selftest::Ctx) {
    let tex = if c.quick { 16 } else { 128 };
    let doc = match stilprobe_doc(tex) {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || format!("die Stilprobe: {e}"));
            return;
        }
    };
    let o = BakeOptions { cell: 16.0, bc7: Some(img_dds::BCQ_NORMAL), lods: false, compact: None, only: None, one_cell: None, merge: None, open_borders: false };
    let (a, b) = match (bake_doc(&doc, &o), bake_doc(&doc, &o)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            c.check(false, || format!("bake: {e}"));
            return;
        }
    };
    let (fa, fb) = (a.files(), b.files());
    c.check(fa == fb, || format!("two bakes differ ({} and {} files)", fa.len(), fb.len()));
    c.check(a.checksum() == b.checksum(), || String::from("checksums of two bakes differ"));
    // the cells read back: every non-skinned primitive once, every triangle
    let insts = doc.instances(None);
    let skinned = insts.iter().filter(|i| doc.skin_of(i.node).is_some()).count();
    let want_tris: u64 = insts
        .iter()
        .filter(|i| doc.skin_of(i.node).is_none())
        .map(|i| (doc.meshes[i.mesh].primitives[i.primitive].indices.len() / 3) as u64)
        .sum();
    let mut got_inst = 0usize;
    let mut got_tris = 0u64;
    let mut coll_tris = 0u64;
    let grid = Grid::new(o.cell).unwrap();
    let pack = Pack::decode(&fa[0].1);
    c.check(pack.as_ref().is_ok_and(|p| *p == a.pack), || String::from("the pack does not read back"));
    for (id, bytes) in &a.cells {
        match CellData::decode(bytes) {
            Ok(cd) => {
                got_inst += cd.instances.len();
                got_tris += cd.counts().instance_triangles;
                coll_tris += cd.counts().collision_triangles;
                // every instance's mesh lies in its cell (its centre: within the cell, give or take the f32 of the corner)
                for i in &cd.instances {
                    let m = &cd.meshes[i.mesh as usize];
                    let (lo, hi) = m.bounds();
                    let cx = 0.5 * (lo[0] + hi[0]) as f64 + i.pos[0];
                    let cz = 0.5 * (lo[2] + hi[2]) as f64 + i.pos[2];
                    let ok = cx >= -1e-3 && cx <= o.cell + 1e-3 && cz >= -1e-3 && cz <= o.cell + 1e-3;
                    c.check(ok, || format!("cell {id:?}: an instance's centre at {cx}, {cz}"));
                    c.check((i.material as usize) < a.pack.materials.len(), || String::from("an instance's material beyond the pack"));
                }
                let built = game::cells::Cell::build(cd, bytes.len());
                c.check(built.is_ok(), || format!("cell {id:?}: its collision does not build"));
                let _ = grid;
            }
            Err(e) => {
                c.check(false, || format!("cell {id:?}: {e}"));
            }
        }
    }
    c.check(got_inst == insts.len() - skinned && skinned > 0, || format!("{got_inst} instances in the cells, the scene has {} ({skinned} skinned)", insts.len()));
    c.check(got_tris == want_tris && coll_tris == want_tris, || format!("triangles: cells {got_tris}, collision {coll_tris}, the scene {want_tris}"));
    c.check(a.cells.len() >= 4, || format!("only {} cells of 16 m", a.cells.len()));
    // textures: BC7 decodes close to render3d's levels; RGBA8 is them exactly
    let o8 = BakeOptions { bc7: None, ..o };
    match bake_doc(&doc, &o8) {
        Ok(r) => {
            c.check(r.cells.iter().map(|x| &x.1).eq(a.cells.iter().map(|x| &x.1)), || String::from("the cells depend on the textures' format"));
            let (mut worst, mut worst_name) = (0.0f64, String::new());
            for ((n8, b8), (nb, bb)) in r.textures.iter().zip(&a.textures) {
                let (Ok(k8), Ok(kb)) = (Ktx2::read(b8), Ktx2::read(bb)) else {
                    c.check(false, || format!("texture {n8}: KTX2 does not read back"));
                    continue;
                };
                c.check(n8 == nb && k8.format == TexelFormat::Rgba8 && kb.format == TexelFormat::Bc7 && k8.srgb == kb.srgb, || format!("texture {n8}: formats"));
                let dec = render3d::bc7_to_rgba(&kb.levels[0], kb.size).unwrap_or_default();
                let (mut se, mut n) = (0.0f64, 0.0f64);
                for (p, q) in dec.iter().zip(&k8.levels[0]) {
                    let d = *p as f64 - *q as f64;
                    se += d * d;
                    n += 1.0;
                }
                // the root mean square error in code values (30 dB of PSNR: 8.1)
                let rms = if n > 0.0 { geom::math::sqrt(se / n) } else { 0.0 };
                if rms > worst {
                    worst = rms;
                    worst_name = n8.clone();
                }
            }
            c.check(worst < 6.0, || format!("BC7 against RGBA8: the worst texture {worst_name} {worst:.2} code values (rms)"));
            // RGBA8: the levels render3d would upload (mip_chain)
            if let Some((name, b8)) = r.textures.first() {
                if let Ok(k) = Ktx2::read(b8) {
                    let image = doc.images.iter().find(|im| im.width > 0);
                    if let Some(im) = image {
                        let levels = render3d::mip_chain(&TextureData { width: im.width, height: im.height, rgba: &im.rgba, srgb: k.srgb, nearest: false });
                        c.check(levels == k.levels, || format!("texture {name}: the RGBA8 levels are not render3d's"));
                    }
                }
            }
        }
        Err(e) => {
            c.check(false, || format!("bake RGBA8: {e}"));
        }
    }
    // the landscape: two bakes alike; an edge is open (active from both sides) only on the region's outer border, never
    // between two of its cells (a cell meshed alone has all four sides open)
    let reg = [8, 11, 9, 12];
    let hf = match test_landscape() {
        Ok(h) => h,
        Err(e) => {
            c.check(false, || e.clone());
            return;
        }
    };
    match (bake_terrain(&hf, reg, 128.0), bake_terrain(&hf, reg, 128.0)) {
        (Ok(x), Ok(y)) => {
            c.check(x.checksum() == y.checksum() && x.cells.len() == 4, || String::from("the landscape's bake"));
            for (id, bytes) in &x.cells {
                let Ok(cd) = CellData::decode(bytes) else {
                    c.check(false, || format!("landscape cell {id:?} does not read back"));
                    continue;
                };
                let Some(ColliderShape::Mesh { flags, .. }) = cd.colliders.first().map(|c| &c.shape) else { continue };
                let open: usize = flags.iter().map(|&f| (0..3).filter(|e| f >> e & 1 == 1 && f >> (3 + e) & 1 == 1).count()).sum();
                // a 2 x 2 region: each cell has two outer sides of 128 edges
                c.check(open == 2 * 128, || format!("landscape cell {id:?}: {open} open edges, want 256"));
            }
        }
        (Err(e), _) | (_, Err(e)) => {
            c.check(false, || format!("landscape: {e}"));
        }
    }
    tests_v2(c, &doc, &a);
    tests_merge(c, &doc, &a);
}

/// (GAME2 before wave 5, S31) a cell's triangles as its instances draw them: (material, the three corners' bits relative to the
/// cell), sorted
fn drawn_triangles(d: &CellData) -> Vec<(u32, [[u32; 3]; 3])> {
    let mut v = Vec::new();
    for i in &d.instances {
        let Some(m) = d.meshes.get(i.mesh as usize) else { continue };
        let q = physics::Quat::from_f32(i.rot);
        let at = |k: u32| -> [u32; 3] {
            let p = m.positions[k as usize];
            if i.pos == [0.0; 3] && i.rot == [0.0, 0.0, 0.0, 1.0] && i.scale == [1.0; 3] {
                return [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()];
            }
            let w = q.rotate(physics::Vec3::new(p[0] as f64 * i.scale[0] as f64, p[1] as f64 * i.scale[1] as f64, p[2] as f64 * i.scale[2] as f64));
            [((w.x + i.pos[0]) as f32).to_bits(), ((w.y + i.pos[1]) as f32).to_bits(), ((w.z + i.pos[2]) as f32).to_bits()]
        };
        for t in m.indices.chunks_exact(3) {
            v.push((i.material, [at(t[0]), at(t[1]), at(t[2])]));
        }
    }
    v.sort_unstable();
    v
}

/// (GAME2 before wave 5, S31) the merge: the style sample in cells of 16 m, merged in squares of 8 m with a box around the shop
/// door's leaves kept, against the same bake unmerged (version 1, so the meshes are compared exactly): every triangle drawn
/// with the same material at the same place, the collision the same, fewer instances, the kept parts as they were, no merged
/// mesh over MERGE_VERTICES vertices but a part that has more alone, the same bytes twice; the levels' thresholds for the
/// nearest point
fn tests_merge(c: &mut crate::selftest::Ctx, doc: &gltf::Document, unmerged: &Baked) {
    // a door leaf of the style sample (a part named "tuerblatt"), its box grown by 1 mm
    let insts = doc.instances(None);
    let mut keep = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut named = 0;
    for i in &insts {
        if !doc.nodes[i.node].name.contains("tuerblatt") || doc.skin_of(i.node).is_some() {
            continue;
        }
        let Some(p) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else { continue };
        for v in &p.positions {
            let w = apply(&i.world, [v[0] as f64, v[1] as f64, v[2] as f64]);
            for k in 0..3 {
                keep[k] = keep[k].min(w[k] - 0.001);
                keep[k + 3] = keep[k + 3].max(w[k] + 0.001);
            }
        }
        named += 1;
        // (one door's leaves: the first leaf's box)
        break;
    }
    c.check(named > 0, || String::from("merge: no part named tuerblatt in the style sample"));
    let mut m = Merge::new(8.0);
    m.keep_box(keep);
    let o = BakeOptions { cell: 16.0, bc7: Some(img_dds::BCQ_NORMAL), lods: false, compact: None, only: None, one_cell: None, merge: Some(m), open_borders: false };
    let (a, b) = match (bake_doc(doc, &o), bake_doc(doc, &o)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            c.check(false, || format!("merge: {e}"));
            return;
        }
    };
    c.check(a.files() == b.files(), || String::from("merge: two bakes differ"));
    c.check(a.report.merged_parts > 0 && a.report.instances_written < unmerged.report.instances_written.max(unmerged.report.instances), || format!("merge: {} parts merged, {} instances (unmerged {})", a.report.merged_parts, a.report.instances_written, unmerged.report.instances));
    c.check(a.cells.len() == unmerged.cells.len(), || format!("merge: {} cells, unmerged {}", a.cells.len(), unmerged.cells.len()));
    let (mut kept_found, mut total_inst, mut total_unmerged) = (0usize, 0usize, 0usize);
    for ((id, x), (id2, y)) in a.cells.iter().zip(&unmerged.cells) {
        let (Ok(dm), Ok(du)) = (CellData::decode(x), CellData::decode(y)) else {
            c.check(false, || format!("merge: cell {id:?} does not read back"));
            continue;
        };
        c.check(id == id2, || format!("merge: cells {id:?} and {id2:?}"));
        total_inst += dm.instances.len();
        total_unmerged += du.instances.len();
        c.check(drawn_triangles(&dm) == drawn_triangles(&du), || format!("merge: cell {id:?} draws other triangles"));
        c.check(dm.colliders == du.colliders, || format!("merge: cell {id:?}: another collision"));
        c.check(dm.counts().instance_triangles == du.counts().instance_triangles, || format!("merge: cell {id:?}: triangles"));
        for i in &dm.instances {
            let mm = &dm.meshes[i.mesh as usize];
            c.check(mm.positions.len() <= MERGE_VERTICES || du.meshes.iter().any(|q| q == mm), || format!("merge: cell {id:?}: a merged mesh of {} vertices", mm.positions.len()));
        }
        // the kept parts: a mesh of the merged cell equal to an unmerged one whose every vertex lies in the box
        let o3 = Grid::new(16.0).unwrap().origin(*id).to_array();
        let inside = |q: &CellMesh| !q.positions.is_empty() && q.positions.iter().all(|p| {
            let w = [p[0] as f64 + o3[0], p[1] as f64 + o3[1], p[2] as f64 + o3[2]];
            w[0] >= keep[0] && w[1] >= keep[1] && w[2] >= keep[2] && w[0] <= keep[3] && w[1] <= keep[4] && w[2] <= keep[5]
        });
        for q in du.meshes.iter().filter(|q| inside(q)) {
            let same = dm.meshes.iter().any(|r| r == q);
            c.check(same, || format!("merge: cell {id:?}: a part in the kept box was merged"));
            kept_found += same as usize;
        }
    }
    c.check(kept_found > 0, || String::from("merge: no kept part found"));
    c.check(total_inst * 3 < total_unmerged, || format!("merge: {total_inst} instances against {total_unmerged}"));
    crate::out(&format!("  zellen: die Stilprobe in Zellen zu 16 m zusammengefasst in Quadraten von 8 m: {total_inst} statt {total_unmerged} Instanzen, {kept_found} Teile in der Box behalten\n"));
    // merged and with levels: every cell's levels read back (thresholds finite and falling, as set_lods takes them), each level
    // a mesh of the cell, fewer triangles at the coarsest level
    let ol = BakeOptions { lods: true, ..o };
    match bake_doc(doc, &ol) {
        Ok(r) => {
            let mut with = 0usize;
            for ((id, file, per), (_, bytes)) in r.lods.iter().zip(&r.cells) {
                let meshes = CellData::decode(bytes).map(|d| d.meshes.len()).unwrap_or(0);
                match game_render3d::cells::CellLods::decode(file) {
                    Ok(l) => {
                        with += l.meshes.len();
                        let ok = l.meshes.iter().all(|(m, lv)| (*m as usize) < meshes && lv.iter().all(|x| x.0.is_none_or(|k| (k as usize) < meshes)));
                        c.check(ok, || format!("merge with levels: cell {id:?}: a level names a mesh the cell does not have"));
                    }
                    Err(e) => {
                        c.check(false, || format!("merge with levels: cell {id:?}: {e}"));
                    }
                }
                c.check(per.len() < 2 || per.last() < per.first(), || format!("merge with levels: cell {id:?}: triangles per level {per:?}"));
            }
            c.check(with > 0, || String::from("merge with levels: no mesh has levels"));
        }
        Err(e) => {
            c.check(false, || format!("merge with levels: {e}"));
        }
    }
    // the levels' thresholds: a level of error e switches where e is a pixel at the nearest point, r + e H fy / 2 from the centre
    let (r, e, fy) = (13.0, 0.025, LEVEL_FY);
    let below = 2.0 * r / (e * 1080.0);
    let d = r * fy / near_threshold(below, fy);
    c.check((d - (r + e * 1080.0 * fy / 2.0)).abs() < 1e-9, || format!("near_threshold: the switch at {d} m"));
    // --grenzen-offen: a triangle wholly in a plane of the grid (a side face of the ground where cells meet), not one that only
    // touches it, not one in a plane between the grid's lines
    let cases = [([[128.0, 0.0, 3.0], [128.0, -0.15, 3.0], [128.0, 0.0, 9.0]], true), ([[1.0, 0.0, -256.0], [5.0, 0.0, -256.0], [3.0, -0.2, -256.0]], true),
                 ([[128.0, 0.0, 3.0], [128.0, 0.0, 9.0], [127.0, 0.0, 3.0]], false), ([[64.0, 0.0, 3.0], [64.0, -0.15, 3.0], [64.0, 0.0, 9.0]], false),
                 ([[128.0, 0.0, 0.0], [130.0, 0.0, 0.0], [129.0, 0.0, 1.0]], false)];
    for (t, want) in cases {
        c.check(in_grid_plane(t, 128.0) == want, || format!("in_grid_plane {t:?}: want {want}"));
    }
    // the T-junctions on a border: left of x = 128 a floor at y 0 whose edge on the line runs from z 0 to 10 in one; right of
    // it the same floor split at z 4 (a T-junction: four edges, each with one triangle, active), and further on (z 10 to 20)
    // the left floor at y 0 against a right one at y -0.15 (a step: stays active).  flatten_t_junctions makes the left
    // edge 0..10 and the right edges 0..4 and 4..10 flat, and leaves the step's edges and the edges off the line
    let pos: Vec<[f32; 3]> = alloc::vec![
        [120.0, 0.0, 0.0], [128.0, 0.0, 0.0], [128.0, 0.0, 10.0], [120.0, 0.0, 10.0],
        [128.0, 0.0, 0.0], [136.0, 0.0, 0.0], [128.0, 0.0, 4.0], [136.0, 0.0, 4.0], [128.0, 0.0, 10.0], [136.0, 0.0, 10.0],
        [120.0, 0.0, 10.0], [128.0, 0.0, 10.0], [128.0, 0.0, 20.0], [120.0, 0.0, 20.0],
        [128.0, -0.15, 10.0], [136.0, -0.15, 10.0], [128.0, -0.15, 20.0], [136.0, -0.15, 20.0],
    ];
    // (counter-clockwise from above: normals up)
    let idx: Vec<u32> = alloc::vec![0, 2, 1, 0, 3, 2, 4, 6, 5, 6, 7, 5, 6, 8, 7, 8, 9, 7, 10, 12, 11, 10, 13, 12, 14, 16, 15, 16, 17, 15];
    match physics::active_edge_flags(&pos, &idx, physics::ACTIVE_EDGE_COS) {
        Ok(mut flags) => {
            let active_on_line = |flags: &[u8], idx: &[u32]| -> (u32, u32) {
                let (mut flat_y0, mut step) = (0u32, 0u32);
                for (t, tri) in idx.chunks_exact(3).enumerate() {
                    for e in 0..3 {
                        let (a, b) = (pos[tri[e] as usize], pos[tri[(e + 1) % 3] as usize]);
                        if a[0] == 128.0 && b[0] == 128.0 && flags[t] & ((1u8 << e) | (8u8 << e)) != 0 {
                            if a[2].max(b[2]) <= 10.0 && a[1] == 0.0 { flat_y0 += 1 } else { step += 1 }
                        }
                    }
                }
                (flat_y0, step)
            };
            let before = active_on_line(&flags, &idx);
            let n = flatten_t_junctions(&pos, &idx, &mut flags, 128.0);
            let after = active_on_line(&flags, &idx);
            c.check(before.0 == 3 && n == 3 && after == (0, before.1) && before.1 == 2,
                    || format!("flatten_t_junctions: the T-junction's edges active {} -> {}, {n} made flat, the step's {} -> {}", before.0, after.0, before.1, after.1));
        }
        Err(e) => {
            c.check(false, || format!("active_edge_flags: {e:?}"));
        }
    }
}

/// (GAME2 round after wave 4) the bake in version 2: the same bytes twice; the cells read back as version 1's within the
/// grid, their colliders exact and their trees the built meshes; the same pack but for the cells' bytes.  Appending: the
/// same scene again into its world changes nothing but the cells' files (every texture and material found by its content);
/// the scene with textures of another size beside it adds every texture under a name of its own and every material
fn tests_v2(c: &mut crate::selftest::Ctx, doc: &gltf::Document, v1: &Baked) {
    let o = BakeOptions { cell: 16.0, bc7: Some(img_dds::BCQ_NORMAL), lods: false, compact: Some(CompactOptions::default()), only: None, one_cell: None, merge: None, open_borders: false };
    let (a, b) = match (bake_doc(doc, &o), bake_doc(doc, &o)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            c.check(false, || format!("bake v2: {e}"));
            return;
        }
    };
    c.check(a.files() == b.files(), || String::from("two bakes in version 2 differ"));
    c.check(a.pack.materials == v1.pack.materials && a.pack.textures == v1.pack.textures && a.textures == v1.textures, || String::from("v2: materials or textures differ from v1"));
    let (mut s1, mut s2) = (0usize, 0usize);
    for ((id, x1), (id2, x2)) in v1.cells.iter().zip(&a.cells) {
        s1 += x1.len();
        s2 += x2.len();
        c.check(id == id2, || format!("cells {id:?} and {id2:?}"));
        let (Ok(d1), Ok((d2, trees))) = (CellData::decode(x1), CellData::decode_with_trees(x2)) else {
            c.check(false, || format!("cell {id:?}: v1 or v2 does not read back"));
            continue;
        };
        c.check(d1.instances == d2.instances && d1.colliders == d2.colliders && d1.counts() == d2.counts(), || format!("cell {id:?}: v2 instances, colliders or counts"));
        // every position within half a step of its mesh's grid
        let mut worst = 0.0f64;
        for (m1, m2) in d1.meshes.iter().zip(&d2.meshes) {
            let lo = [0, 1, 2].map(|ax| m1.positions.iter().fold(f64::INFINITY, |x, p| x.min(p[ax] as f64)));
            let hi = [0, 1, 2].map(|ax| m1.positions.iter().fold(f64::NEG_INFINITY, |x, p| x.max(p[ax] as f64)));
            let k = game::cellfile::position_grid(lo, hi).0;
            let step = f64::from_bits(((k + 1023) as u64) << 52);
            for (p, q) in m1.positions.iter().zip(&m2.positions) {
                for ax in 0..3 {
                    worst = worst.max((p[ax] as f64 - q[ax] as f64).abs() / step);
                }
            }
        }
        c.check(worst <= 0.5, || format!("cell {id:?}: a position {worst} steps off"));
        let built = game::cells::Cell::build(d1, x1.len());
        let from_trees = game::cells::Cell::build_with_trees(d2, trees, x2.len());
        match (built, from_trees) {
            (Ok(p), Ok(q)) => {
                let same = p.bodies.len() == q.bodies.len()
                    && p.bodies.iter().zip(&q.bodies).all(|(x, y)| match (&x.shape, &y.shape) {
                        (physics::Shape::Mesh(m), physics::Shape::Mesh(n)) => m == n,
                        _ => true,
                    });
                c.check(same, || format!("cell {id:?}: the colliders from their trees are not the built ones"));
            }
            _ => {
                c.check(false, || format!("cell {id:?}: the colliders do not build"));
            }
        }
    }
    c.check(s2 * 2 < s1, || format!("version 2 {s2} bytes, version 1 {s1}"));
    crate::out(&format!("  zellen: die Stilprobe in Zellen zu 16 m: Version 1 {:.2} MB, Version 2 {:.2} MB\n", s1 as f64 / 1e6, s2 as f64 / 1e6));
    // appending: the same scene into its own world
    let texs: Vec<(String, Vec<u8>)> = a.textures.clone();
    let mut read = |n: &str| texs.iter().find(|t| t.0 == n).map(|t| t.1.clone());
    match bake_doc_into(doc, &o, Some(Base { pack: a.pack.clone(), texture: &mut read, sources: Sources::default() })) {
        Ok(r) => {
            let ap = r.appended.clone().unwrap_or_default();
            c.check(ap.new_cells == 0 && ap.replaced == a.cells.len() && ap.textures_new == 0 && ap.materials_new == 0 && r.textures.is_empty(),
                    || format!("the scene into its own world: {ap:?}"));
            c.check(r.pack == a.pack && r.cells == a.cells, || String::from("the scene into its own world: another pack or other cells"));
        }
        Err(e) => {
            c.check(false, || format!("append: {e}"));
        }
    }
    // (GAME2 before wave 5) the textures' sources: written and read back; the same scene into its world with them encodes
    // nothing and gives the same world
    c.check(Sources::decode(&a.sources.encode()) == a.sources && a.sources.by_name.len() == a.pack.textures.len() && a.sources.by_name.values().all(|v| v.1.is_some()),
            || format!("the sources of a bake: {} of {} textures", a.sources.by_name.len(), a.pack.textures.len()));
    let mut read = |n: &str| texs.iter().find(|t| t.0 == n).map(|t| t.1.clone());
    match bake_doc_into(doc, &o, Some(Base { pack: a.pack.clone(), texture: &mut read, sources: a.sources.clone() })) {
        Ok(r) => {
            c.check(r.report.textures_known == a.pack.textures.len() && r.pack == a.pack && r.cells == a.cells && r.textures.is_empty() && r.sources == a.sources,
                    || format!("the scene into its world by the textures' sources: {} known of {}", r.report.textures_known, a.pack.textures.len()));
        }
        Err(e) => {
            c.check(false, || format!("append with sources: {e}"));
        }
    }
    // (GAME2 before wave 5) --eine-zelle: every primitive in that cell; a context far away changes no edge
    let one = BakeOptions { one_cell: Some(CellId::new(0, 0)), ..o };
    let far = [(vec![[1.0e4f32, 0.0, 1.0e4], [1.0e4 + 1.0, 0.0, 1.0e4], [1.0e4, 0.0, 1.0e4 + 1.0]], vec![0u32, 2, 1])];
    match (bake_doc(doc, &one), bake_doc_with(doc, &far, &one, None)) {
        (Ok(r), Ok(rc)) => {
            let counts = r.pack.cells.first().map(|p| p.counts);
            c.check(r.cells.len() == 1 && r.cells[0].0 == CellId::new(0, 0) && r.report.instances == a.report.instances && r.report.triangles == a.report.triangles
                        && counts.is_some_and(|k| k.instances as usize == a.report.instances),
                    || format!("one cell: {} cells, {} of {} instances", r.cells.len(), r.report.instances, a.report.instances));
            c.check(rc.cells == r.cells && rc.report.context_triangles == 1, || String::from("a context far away changed the cell"));
        }
        (Err(e), _) | (_, Err(e)) => {
            c.check(false, || format!("one cell: {e}"));
        }
    }
    // the scene with textures of 32 texels beside it (another run, other texels under the same names)
    let doc32 = match stilprobe_doc(32) {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || format!("die Stilprobe zu 32: {e}"));
            return;
        }
    };
    let mut read = |n: &str| texs.iter().find(|t| t.0 == n).map(|t| t.1.clone());
    match bake_doc_into(&doc32, &o, Some(Base { pack: a.pack.clone(), texture: &mut read, sources: Sources::default() })) {
        Ok(r) => {
            let ap = r.appended.clone().unwrap_or_default();
            let nt = a.pack.textures.len();
            c.check(ap.textures_new == nt && r.pack.textures.len() == 2 * nt && ap.materials_new > 0 && ap.replaced == a.cells.len(),
                    || format!("another run beside it: {ap:?}, {} textures", r.pack.textures.len()));
            let mut names: Vec<&str> = r.pack.textures.iter().map(|t| t.name.as_str()).collect();
            names.sort_unstable();
            names.dedup();
            c.check(names.len() == r.pack.textures.len() && r.pack.textures.iter().all(|t| name_ok(&t.name)), || String::from("the merged textures' names"));
            // every instance of the new cells names a material whose textures are the new ones
            let mut ok = true;
            for (_, bytes) in &r.cells {
                if let Ok(d) = CellData::decode(bytes) {
                    for i in &d.instances {
                        let m = &r.pack.materials[i.material as usize];
                        ok &= m.slots().iter().all(|s| s.texture == game::cellfile::NONE || s.texture as usize >= nt);
                    }
                }
            }
            c.check(ok, || String::from("a new cell names an old texture"));
        }
        Err(e) => {
            c.check(false, || format!("append 32: {e}"));
        }
    }
}

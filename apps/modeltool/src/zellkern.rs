// zellkern -- (GAME2 before wave 5, S33) the bake of a document's scene into cells: what cellbake.rs describes, without the
// renderer, the scripts and the encoder of the textures, so that a cell's bake depends on few files (the bake's cache keys a
// cell by the sources it was made with: build.rs, README "Der Vorrat").  The textures come from a TexSource (texquelle.rs): the document's own
// images encoded (cellbake.rs), or ones made before (zellstufe.rs).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::{AlphaMode, CellCodec, CellCollider, CellData, CellInstance, CellMesh, ColliderShape, CompactOptions, Pack, PackCell, PackMaterial, PackTexture, TexSlot,
                     cell_path, name_ok, texture_path};
use game::cells::{CellId, Grid};

use crate::texquelle::{TexSource, fnv};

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
    /// (foundation round, S35) the run's cell in pieces of this side (metres; the cell's side a whole multiple): the world's
    /// cells are the pieces, each part whole in the piece its middle lies in, of those of the run's cell (stueck_von; without
    /// one_cell of the cell its middle lies in).  None: a cell is a cell
    pub piece: Option<f64>,
    /// (S35) no collision in the cells: it is a world of its own (kollision.rs)
    pub no_collision: bool,
}

/// (foundation round, S35) which piece of the cell `id` a part belongs to: the one its middle lies in, x + z * n; a part whose middle lies
/// outside the cell (a courtyard that reaches into the next one) is the nearest piece's
pub fn stueck_von(p: &[[f32; 3]], grid: &Grid, id: CellId, piece: f64) -> u8 {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for q in p {
        for a in 0..3 {
            lo[a] = lo[a].min(q[a] as f64);
            hi[a] = hi[a].max(q[a] as f64);
        }
    }
    stueck_bei([0.5 * (lo[0] + hi[0]), 0.5 * (lo[2] + hi[2])], grid, id, piece)
}

/// (S35) `--ausschnitt`: a script that built several cells (the market quarter) cut to the parts whose middle lies in `id` -> the others.
/// A paving goes with the plate it lies on (the last one before it), whatever of the plate it covers: near and far it must be the same
/// piece's
pub fn ausschnitt(geo: &mut crate::geodatei::Geo, grid: &Grid, id: CellId) -> crate::geodatei::Geo {
    let drin = |p: &crate::geodatei::GeoPart| {
        let (lo, hi) = p.positions.iter().fold(([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]), |(lo, hi), q| ([lo[0].min(q[0]), lo[1].min(q[2])], [hi[0].max(q[0]), hi[1].max(q[2])]));
        grid.cell_of(physics::Vec3::new(0.5 * (lo[0] as f64 + hi[0] as f64), 0.0, 0.5 * (lo[1] as f64 + hi[1] as f64))) == id
    };
    let mut rest = crate::geodatei::Geo { materials: geo.materials.clone(), ..Default::default() };
    let parts = core::mem::take(&mut geo.parts);
    let mut platte = None;
    for p in parts {
        let hier = match platte {
            Some(h) if only_picture(&p) => h,
            _ => drin(&p),
        };
        if only_collision(geo, &p) {
            platte = Some(hier);
        }
        if hier { geo.parts.push(p) } else { rest.parts.push(p) }
    }
    rest
}

fn stueck_bei(mitte: [f64; 2], grid: &Grid, id: CellId, piece: f64) -> u8 {
    let o = grid.origin(id);
    let n = (grid.size() / piece) as i64;
    let k = |v: f64| (geom::math::floor(v / piece) as i64).clamp(0, n - 1);
    (k(mitte[0] - o.x) + k(mitte[1] - o.z) * n) as u8
}

impl Default for BakeOptions {
    fn default() -> BakeOptions {
        BakeOptions { cell: 128.0, bc7: Some(BC7_NORMAL), lods: false, compact: Some(CompactOptions::default()), only: None, one_cell: None, merge: None, open_borders: false, piece: None, no_collision: false }
    }
}

/// (GAME2 wave 5, the paving) a part of this material is in the collision and not in the picture (the ground's plates under their
/// paving)
pub const ONLY_COLLISION: &str = "nur_stoss";
/// a part whose name begins so is in the picture and not in the collision (the paving: the plates under it are what one walks on, and
/// stay triangle for triangle what they were)
pub const ONLY_PICTURE: &str = "belag ";

/// (foundation round) the same of a part of a .geo file
pub fn only_collision(geo: &crate::geodatei::Geo, p: &crate::geodatei::GeoPart) -> bool {
    geo.materials.get(p.material as usize).is_some_and(|m| m.name == ONLY_COLLISION)
}

pub fn only_picture(p: &crate::geodatei::GeoPart) -> bool {
    p.name.starts_with(ONLY_PICTURE)
}

/// img_dds::BCQ_NORMAL (cellbake.rs holds the two together)
pub const BC7_NORMAL: u32 = 2;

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
    pub fn kept(&self, pts: &[[f64; 3]]) -> bool {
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
    pub fn name_of(&self, key: u128) -> Option<&str> {
        self.by_name.iter().find(|(_, v)| v.1 == Some(key)).map(|(n, _)| n.as_str())
    }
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
            v.push((lod_path(*id), b.clone()));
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
pub fn apply(m: &[f64; 16], p: [f64; 3]) -> [f64; 3] {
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

/// (S33) the file of a cell's levels beside the pack (game_render3d::cells::CellLods::path)
pub fn lod_path(id: CellId) -> String {
    format!("cells/{}_{}.lod", id.x, id.z)
}

/// (S33) the bytes of a cell's levels (game_render3d::cells::CellLods::encode; the checks hold the two together)
fn lod_bytes(meshes: &[(u32, Vec<(Option<u32>, f32)>)]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"JFCLOD01");
    b.extend_from_slice(&(meshes.len() as u32).to_le_bytes());
    for (m, levels) in meshes {
        b.extend_from_slice(&m.to_le_bytes());
        b.extend_from_slice(&(levels.len() as u32).to_le_bytes());
        for (mesh, below) in levels {
            b.extend_from_slice(&mesh.unwrap_or(u32::MAX).to_le_bytes());
            b.extend_from_slice(&below.to_bits().to_le_bytes());
        }
    }
    b
}

/// a cell's file in the bake's version
fn encode_cell(d: &CellData, o: &BakeOptions) -> Vec<u8> {
    match &o.compact {
        Some(c) => d.encode_compact(c),
        None => d.encode(),
    }
}

/// (GAME2 round after wave 4) the run's textures and materials onto a world's: a texture with the same colour space and
/// bytes as one of the world's is that one, else it is added (under a name of its own if the world has the name); a
/// material equal to one of the world's after its textures are mapped is that one, else it is added -> the world's pack
/// (without the run's cells yet), the map of the run's materials, the map of the run's textures, the new textures (the run's
/// number and the name in the world), the counts.  ((GAME2 before wave 5) hint[k]: the world's texture the run's texture k is by
/// its source (Base::sources); (S33) `same`(j, k, the run's number of j when this run added it): whether texture j of the world
/// and texture k of the run have the same file)
#[allow(clippy::type_complexity)]
pub fn merge_onto(base: &Pack, pack: &Pack, hint: &[Option<u32>], same: &mut dyn FnMut(usize, usize, Option<usize>) -> Result<bool, String>) -> Result<(Pack, Vec<u32>, Vec<u32>, Vec<(usize, String)>, Appended), String> {
    let mut world = base.clone();
    if world.cell_size != pack.cell_size {
        return Err(format!("die Welt hat Zellen zu {} m, dieser Lauf zu {} m", world.cell_size, pack.cell_size));
    }
    let mut ap = Appended::default();
    let mut tex_map = Vec::with_capacity(pack.textures.len());
    let mut added: Vec<(usize, String)> = Vec::new();
    for (k, t) in pack.textures.iter().enumerate() {
        if let Some(j) = hint.get(k).copied().flatten().filter(|&j| world.textures.get(j as usize).is_some_and(|w| w.srgb == t.srgb)) {
            tex_map.push(j);
            ap.textures_same += 1;
            continue;
        }
        let mut found = None;
        for j in 0..world.textures.len() {
            let run = j.checked_sub(base.textures.len()).map(|r| added[r].0);
            if world.textures[j].srgb == t.srgb && same(j, k, run)? {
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
                added.push((k, name));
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
    Ok((world, mat_map, tex_map, added, ap))
}

/// (GAME2 round after wave 4) merge_onto with the files' bytes: the run's `textures`, the world's read when their hash may be
/// the run's (a world texture whose file hash the sources name is read only when it is the run texture's) -> the world's pack,
/// the map of the run's materials, the run's texture files that are new, the counts, the map of the run's textures
fn merge_into(base: &mut Base, pack: &Pack, textures: &[(String, Vec<u8>)], hint: &[Option<u32>]) -> Result<(Pack, Vec<u32>, Vec<(String, Vec<u8>)>, Appended, Vec<u32>), String> {
    // the world's textures: their bytes' hash (read once)
    let mut known: Vec<Option<(u64, Vec<u8>)>> = vec![None; base.pack.textures.len()];
    let hashes: Vec<u64> = textures.iter().zip(hint).map(|(t, h)| if h.is_some() { 0 } else { fnv(&t.1) }).collect();
    let (world, mat_map, tex_map, added, ap) = merge_onto(&base.pack, pack, hint, &mut |j, k, run| {
        let (h, bytes) = (hashes[k], &textures[k].1);
        if let Some(r) = run {
            return Ok(textures[r].1 == *bytes);
        }
        if known[j].is_none() {
            let name = &base.pack.textures[j].name;
            // ((GAME2 before wave 5) another file hash: another texture, not read)
            if base.sources.by_name.get(name).is_some_and(|&(wh, _)| wh != h) {
                return Ok(false);
            }
            let b = (base.texture)(name).ok_or_else(|| format!("die Textur {name} der Welt fehlt"))?;
            known[j] = Some((fnv(&b), b));
        }
        Ok(known[j].as_ref().is_some_and(|(wh, wb)| *wh == h && wb == bytes))
    })?;
    let files = added.into_iter().map(|(k, name)| (name, textures[k].1.clone())).collect();
    Ok((world, mat_map, files, ap, tex_map))
}

/// (GAME2 before wave 5) bake_doc_into with a context: triangles (positions in the scene's frame, indices) that count for the
/// collision's active edges and are not written (the neighbours' ground of a cell baked on its own: modeltool --umgebung)
/// ((S33) `tex`: where the textures come from)
pub fn bake_doc_from(doc: &gltf::Document, context: &[(Vec<[f32; 3]>, Vec<u32>)], o: &BakeOptions, mut base: Option<Base>, tex: &mut dyn TexSource) -> Result<Baked, String> {
    let t0 = plat::time_us();
    let grid = Grid::new(o.cell).ok_or("die Größe der Zellen")?;
    let mut report = BakeReport::default();
    // ((S35) the world's cells: the pieces, where the bake has them)
    let piece = o.piece.unwrap_or(o.cell);
    let welt = Grid::new(piece).ok_or("die Größe der Stücke")?;
    let je = geom::math::floor(o.cell / piece);
    if o.piece.is_some() && (je * piece != o.cell || !(1.0..=15.0).contains(&je)) {
        return Err(String::from("--stueck S: die Zelle ist kein Vielfaches davon"));
    }
    let mut pack = Pack::new(piece);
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
            let image = keys.iter().map(|k| k.0).find(|&j| j == image || tex.same(doc, j, image)).unwrap_or(image);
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
    let mut file_hashes: Vec<Option<u64>> = Vec::with_capacity(keys.len());
    for (k, &(image, srgb, nearest)) in keys.iter().enumerate() {
        let named = |e: String| format!("Textur {}: {e}", pack.textures[k].name);
        let key = tex.key(doc, image, srgb, nearest).map_err(named)?;
        source_keys.push(key);
        let known = base.as_ref().and_then(|b| b.sources.name_of(key).and_then(|n| b.pack.textures.iter().position(|t| t.name == n && t.srgb == srgb)));
        hint.push(known.map(|j| j as u32));
        if known.is_some() {
            report.textures_known += 1;
            textures.push((pack.textures[k].name.clone(), Vec::new()));
            // ((GAME2 before wave 5) the run's textures' file hashes, before an appending bake keeps only the new files)
            file_hashes.push(None);
            continue;
        }
        let (hash, bytes) = tex.file().map_err(named)?;
        report.texture_bytes += bytes.len() as u64;
        textures.push((pack.textures[k].name.clone(), bytes));
        file_hashes.push(Some(hash));
    }
    (report.mip_us, report.encode_us) = tex.times();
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
    // (the middle of the last plate that is only walked on: the pavings after it lie on it)
    let mut platte: Option<physics::Vec3> = None;
    for i in &insts {
        if doc.skin_of(i.node).is_some() {
            report.skinned += 1;
            continue;
        }
        let Some(prim) = doc.meshes.get(i.mesh).and_then(|m| m.primitives.get(i.primitive)) else { continue };
        // ((GAME2 wave 5) the ground: its plates are what one walks on, the paving over them is what one sees.  A plate without
        // triangles only says where it lies: zellstufe.rs)
        let unseen = prim.material.and_then(|m| doc.materials.get(m)).is_some_and(|m| m.name == ONLY_COLLISION);
        let unfelt = doc.nodes.get(i.node).is_some_and(|n| n.name.starts_with(ONLY_PICTURE));
        if prim.positions.is_empty() || prim.indices.is_empty() && !unseen {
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
        let centre = physics::Vec3::new(0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), 0.5 * (lo[2] + hi[2]));
        // (foundation round: a paving belongs to its plate's piece, as the stand-in's ground does: ausschnitt)
        let centre = platte.filter(|_| unfelt).unwrap_or(centre);
        if unseen {
            platte = Some(centre);
            if prim.indices.is_empty() {
                continue;
            }
        }
        // ((GAME2 before wave 5) --eine-zelle: what the run builds belongs to its cell)
        let id = o.one_cell.unwrap_or_else(|| grid.cell_of(centre));
        // ((S35) the piece of it)
        let id = match o.piece {
            Some(s) => {
                let (k, n) = (stueck_bei([centre.x, centre.z], &grid, id, s) as i32, je as i32);
                CellId::new(id.x * n + k % n, id.z * n + k / n)
            }
            None => id,
        };
        let o3 = welt.origin(id).to_array();
        let b = cells.entry(id).or_insert_with(|| Building { data: CellData::new(id, piece), shared: BTreeMap::new(), coll_pos: Vec::new(), coll_idx: Vec::new(), coll_tri: Vec::new(), parts: Vec::new() });
        let material = match prim.material {
            Some(m) if m < doc.materials.len() => m as u32,
            _ => {
                need_default = true;
                default_material
            }
        };
        let local: Vec<[f32; 3]> = wp.iter().map(|p| [(p[0] - o3[0]) as f32, (p[1] - o3[1]) as f32, (p[2] - o3[2]) as f32]).collect();
        if unseen {
            // (no mesh, no instance)
        } else if uses[&(i.mesh, i.primitive)] == 1 {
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
        if o.no_collision || unfelt {
            continue;
        }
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
/// up (a floor: its normal within 45 degrees) whose ends lie on one border line (x or z a multiple of `cell`) is flat when the triangles
/// facing up on the other side of the line, at the same heights along it (the terrain wave: the ground slopes; until then at one height)
/// and turned against it by no more than the angle of a flat edge, cover it with their edges on the line (each the length of the line
/// they hold, joined).  Two cells' floors whose corners on the border
/// differ (an area that ends at the border on one side only, a point one side has and the other not) leave such edges with one
/// triangle each, so physics::active_edge_flags calls them active; a body sliding over the border caught on them.  A real step
/// (another height, a kerb) or a gap is not covered and stays active -> the edges made flat
pub fn flatten_t_junctions(pos: &[[f32; 3]], idx: &[u32], flags: &mut [u8], cell: f64) -> u64 {
    // (the line: axis, its coordinate's bits) -> per side the edges on it
    struct Kante {
        lo: f32,
        hi: f32,
        /// the heights there
        y: [f32; 2],
        n: [f64; 3],
        t: usize,
        e: usize,
    }
    let on_line = |v: f32| v.is_finite() && geom::math::floor(v as f64 / cell) * cell == v as f64;
    let mut lines: BTreeMap<(u8, u32), [Vec<Kante>; 2]> = BTreeMap::new();
    for (t, tri) in idx.chunks_exact(3).enumerate() {
        let (a, b, c) = (pos[tri[0] as usize], pos[tri[1] as usize], pos[tri[2] as usize]);
        if !(on_line(a[0]) || on_line(b[0]) || on_line(c[0]) || on_line(a[2]) || on_line(b[2]) || on_line(c[2])) {
            continue;
        }
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]].map(|x| x as f64);
        let l = geom::math::sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
        if !(l > 0.0) || n[1] / l < FLOOR {
            continue;
        }
        let p = [a, b, c];
        for e in 0..3 {
            let (q, r, w) = (p[e], p[(e + 1) % 3], p[(e + 2) % 3]);
            for axis in [0usize, 2] {
                if q[axis] == r[axis] && on_line(q[axis]) && w[axis] != q[axis] {
                    let along = 2 - axis;
                    let (q, r) = if q[along] < r[along] { (q, r) } else { (r, q) };
                    let side = (w[axis] > q[axis]) as usize;
                    lines.entry((axis as u8, (q[axis] + 0.0).to_bits())).or_default()[side].push(Kante { lo: q[along], hi: r[along], y: [q[1], r[1]], n: n.map(|x| x / l), t, e });
                }
            }
        }
    }
    let bei = |k: &Kante, v: f32| if k.hi > k.lo { k.y[0] + (k.y[1] - k.y[0]) * ((v - k.lo) / (k.hi - k.lo)) } else { k.y[0] };
    let mut n = 0u64;
    for sides in lines.values_mut() {
        for s in sides.iter_mut() {
            s.sort_by(|a, b| a.lo.total_cmp(&b.lo).then(a.hi.total_cmp(&b.hi)));
        }
        for s in 0..2 {
            for k in &sides[s] {
                let bits = (1u8 << k.e) | (8u8 << k.e);
                if flags[k.t] & bits == 0 {
                    continue;
                }
                // the other side's floors along it, as far as they reach in one
                let mut bis = k.lo;
                for o in &sides[1 - s] {
                    if o.lo > bis + JOINED || bis >= k.hi {
                        break;
                    }
                    let (a, b) = (o.lo.max(k.lo), o.hi.min(k.hi));
                    let flach = k.n[0] * o.n[0] + k.n[1] * o.n[1] + k.n[2] * o.n[2] >= physics::ACTIVE_EDGE_COS;
                    if b > a && flach && (bei(k, a) - bei(o, a)).abs() <= LEVEL && (bei(k, b) - bei(o, b)).abs() <= LEVEL {
                        bis = bis.max(b);
                    }
                }
                if bis >= k.hi - JOINED {
                    flags[k.t] &= !bits;
                    n += 1;
                }
            }
        }
    }
    n
}

/// flatten_t_junctions: a floor's normal is at least this far up; two floors meet when their heights on the line are this near; pieces of
/// the line this near are one (metres)
const FLOOR: f64 = 0.7;
const LEVEL: f32 = 0.002;
const JOINED: f32 = 0.0001;

pub fn in_grid_plane(t: [[f64; 3]; 3], cell: f64) -> bool {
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
/// one before replaces it when it has fewer triangles (stufenkern::push_level), the last (none) as it was
fn levels_near(levels: Vec<crate::stufenkern::Level>, fy: f64) -> Vec<crate::stufenkern::Level> {
    let mut out: Vec<crate::stufenkern::Level> = Vec::with_capacity(levels.len());
    for l in levels {
        let below = if l.mesh.triangle_count() == 0 { l.below } else { near_threshold(l.below, fy) };
        crate::stufenkern::push_level(&mut out, crate::stufenkern::Level { below, ..l });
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
    let g = crate::stufenkern::cell_mesh(m)?;
    let c = g.bounds()?.center();
    let radius = g.positions.iter().map(|p| (*p - c).length()).fold(0.0, f64::max);
    let nachbarn = instances.iter().find(|i| i.mesh == k).map(|i| crate::umgebung::Nachbarn { u: umgebung, material: i.material, platz: crate::umgebung::Platz::von(i) });
    let o = crate::stufenkern::Opts::default();
    let levels = levels_near(crate::stufenkern::levels_of(&g, radius, &o, 1.5, nachbarn.as_ref()), LEVEL_FY);
    // ((S31) a chain render3d's set_lods would refuse leaves the mesh without levels: a refused chain would keep the whole
    // cell out of the scene)
    let levels = if crate::stufenkern::chain_ok(&levels).is_ok() { levels } else { Vec::new() };
    let mesh = |m: &geom::Mesh| (m.triangle_count() > 0).then(|| CellMesh { positions: m.positions_f32(), normals: m.normals_f32(), uvs: m.uvs_f32(), indices: m.indices.clone() });
    Some((g.triangle_count() as u64, levels.iter().map(|l| (mesh(&l.mesh), l.below as f32)).collect()))
}

/// (GAME2 wave 4b) a cell's meshes with levels of detail (stufenkern::levels_of: geom::simplify to errors of 1 to 40 cm, measured,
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
    let mut links: Vec<(u32, Vec<(Option<u32>, f32)>)> = Vec::new();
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
            links.push((k as u32, list));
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
    (lod_bytes(&links), per, getrennt)
}

/// positions welded by their bits (-0 = +0), the triangles on the welded ones; the first of equal positions stays
pub fn weld(pos: &[[f32; 3]], idx: &[u32]) -> (Vec<[f32; 3]>, Vec<u32>) {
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

/// what a bake wrote, for the console
pub fn summary(b: &Baked, dir: &str) -> String {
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

/// (S33) the options of a bake from a command line: --zelle M, --stufen, --zellformat 1|2 with --normalen 8, --lz4, --zstd N,
/// --nur-zellen X0,Z0,X1,Z1, --eine-zelle X,Z, --zusammen B with --einzeln X0,Y0,Z0,X1,Y1,Z1, --grenzen-offen, --stueck S, --ohne-kollision (BakeOptions' fields;
/// bc7 is the textures' business)
pub fn options(args: &[String]) -> Result<BakeOptions, String> {
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).map(|s| s.as_str());
    let has = |n: &str| args.iter().any(|a| a == n);
    let cell = arg("--zelle").and_then(|v| v.parse::<f64>().ok()).unwrap_or(128.0);
    if !(cell.is_finite() && cell >= 1.0) {
        return Err(String::from("--zelle braucht eine Größe in Metern"));
    }
    // (GAME2 round after wave 4) the cells' version and its options
    let compact = match arg("--zellformat").unwrap_or("2") {
        "1" => None,
        "2" => {
            let mut c = CompactOptions::default();
            if arg("--normalen") == Some("8") {
                c.normal_bits = 8;
            }
            if has("--lz4") {
                c.codec = CellCodec::Lz4;
            }
            if let Some(l) = arg("--zstd").and_then(|v| v.parse::<i32>().ok()) {
                c.codec = CellCodec::Zstd(l.clamp(1, 19));
            }
            Some(c)
        }
        x => return Err(format!("--zellformat {x}: 1 oder 2")),
    };
    let whole = |r: &str| r.split(',').filter_map(|x| x.trim().parse::<i32>().ok()).collect::<Vec<i32>>();
    let only = match arg("--nur-zellen").map(whole) {
        Some(v) if v.len() != 4 || v[0] > v[2] || v[1] > v[3] => return Err(String::from("--nur-zellen X0,Z0,X1,Z1 (Zellen, beide Enden eingeschlossen)")),
        Some(v) => Some([v[0], v[1], v[2], v[3]]),
        None => None,
    };
    // ((GAME2 before wave 5) --eine-zelle X,Z: every primitive into that cell)
    let one_cell = match arg("--eine-zelle").map(whole) {
        Some(v) if v.len() != 2 => return Err(String::from("--eine-zelle X,Z (die Zelle, in die alles des Laufs kommt)")),
        Some(v) => Some(CellId::new(v[0], v[1])),
        None => None,
    };
    // ((GAME2 before wave 5, S31) --zusammen B: the static parts merged by material and square of B metres; --einzeln
    // X0,Y0,Z0,X1,Y1,Z1 (again for more): the parts wholly in that box of the world keep their instances)
    let merge = match arg("--zusammen") {
        Some(v) => {
            let Some(b) = v.parse::<f64>().ok().filter(|b| b.is_finite() && *b >= 1.0) else {
                return Err(String::from("--zusammen B: die Seite der Quadrate in Metern (mindestens 1)"));
            };
            let mut m = Merge::new(b);
            for (k, a) in args.iter().enumerate() {
                if a != "--einzeln" {
                    continue;
                }
                let v: Vec<f64> = args.get(k + 1).map(|s| s.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect()).unwrap_or_default();
                if v.len() != 6 || v[0] > v[3] || v[1] > v[4] || v[2] > v[5] || !m.keep_box([v[0], v[1], v[2], v[3], v[4], v[5]]) {
                    return Err(format!("--einzeln X0,Y0,Z0,X1,Y1,Z1 (eine Box der Welt, höchstens {KEEP_MAX})"));
                }
            }
            Some(m)
        }
        None => None,
    };
    // ((foundation round, S35) --stueck S: the cell's parts in pieces of S metres, the cells of the world)
    let piece = match arg("--stueck") {
        Some(v) => Some(v.parse::<f64>().ok().filter(|s| s.is_finite() && *s >= 1.0).ok_or("--stueck S: die Seite eines Stücks in Metern")?),
        None => None,
    };
    Ok(BakeOptions { cell, lods: has("--stufen"), bc7: Some(BC7_NORMAL), compact, only, one_cell, merge, open_borders: has("--grenzen-offen"), piece, no_collision: has("--ohne-kollision") })
}

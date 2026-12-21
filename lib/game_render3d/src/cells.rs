// cells -- (GAME2 wave 3a) the cells of a streamed world (lib/game's Streamer) in a render3d scene, and the scene's
// origin from lib/game's Origin (docs/GAMECORE.md "Zellen und Nachladen")
//
//   CellScene::new(&pack, base, loading, &renderer)   the pack's materials and textures, nothing loaded yet
//   cs.apply(&event, &streamer, &mut renderer, &mut scene)   Show: the cell's textures are asked for (tex/NAME.ktx2 beside
//                       the pack, on lib/game's Assets: read and decoded in the background, shared by every cell that
//                       names them); the cell waits until they are up.  Hide: its instances leave the scene, its meshes
//                       the renderer, its materials and textures once no other cell names them
//   cs.update(&streamer, &mut renderer, &mut scene)   once a frame: textures that finished go up (Renderer::add_texture_levels:
//                       BC7 as it is on a renderer with compressed textures, else RGBA8 decoded on the loader's thread);
//                       waiting cells whose textures are all up go into the scene: meshes (Renderer::add_mesh), the
//                       materials they need, one instance per instance of the cell at its cell's origin plus its place.
//                       (GAME2 before wave 5) With set_mesh_bytes_per_update the meshes go up over several updates, and
//                       the cell goes into the scene whole with the update of its last mesh
//   follow(&origin, &mut scene)   the scene's origin where lib/game's Origin is (Scene::set_origin uploads every instance
//                       once): the GPU's f32 positions relative to it, a cell's are exact (its origin and the drawing origin
//                       are whole multiples of the cell's size and the step)
//   (GAME2 before wave 5, S31) cs.set_free_uploaded(true): a texture's file goes once it is up; cs.release_meshes(&mut
//                       streamer) once a frame after update: the CPU copy of the meshes of the cells in the scene goes
//                       (Cell::release_meshes, the collision stays); a cell shown again whose meshes went reads its file anew
//
//   (GAME2 before wave 5, S33) a world baked anew while it is drawn (lib/game's worldstate): cs.set_state(&state) takes no
//                       file but the pack's; cs.replace_world(&change, ..) beside Streamer::replace_world: the new pack from now
//                       on, the textures and materials it still has stay on the renderer under their new numbers; cs.swap(id,
//                       &cell) for each of Streamer::take_swapped(): the old cell stays in the scene until the new one's
//                       textures, levels and meshes are up, then one takes the other's place in one update
//
//   (GAME2 foundation round, S35) near cells and far stand-ins (horizon.rs): cs.set_hold(true): a cell whose textures and meshes are up
//                       waits for let_in before it goes into the scene (complete() lists those); cs.set_out(id, k, true, ..): one
//                       instance of a shown cell out of the scene and back, its mesh stays up
//
// A cell's meshes and instances are its own (no sharing between cells: a shared mesh of a world would be a mesh of the
// pack, which this wave does not need).  What the renderer refuses ends the call with its error; the cell is left out.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::assets::{Asset, Assets, Change, Handle, Loading, State};
use game::cellfile::{AlphaMode, CellMesh, NONE, Pack, PackMaterial, TexSlot, cell_path, texture_path};
use game::cells::{Cell, CellEvent, CellId, Origin, Streamer};
use game::worldstate::{WorldChange, WorldState, renumbered};
use gpu::{GpuError, Result};
use render3d::ktx2::Ktx2;
use render3d::{Instance, InstanceId, Material, MaterialDesc, MaterialId, MeshData, MeshId, MeshViews, Mip, Renderer, Sampling, Scene, TexelFormat, TextureId, TextureRef,
               Transform, Wrap};

/// textures put up per update unless set (CellScene::set_textures_per_update): 33 textures and a cell of 86 000 triangles in
/// one frame took a second (the texture arrays grow by copying), 4 at a time kept the worst frame of the style sample's
/// streaming at 20 ms (docs/GAMECORE.md "Zellen und Nachladen")
pub const TEXTURES_PER_UPDATE: u32 = 4;

/// a texture of the pack as its KTX2 file has it (an Asset; BC7 or RGBA8)
pub struct KtxTexture(pub Ktx2);

impl Asset for KtxTexture {
    fn decode(bytes: &[u8], _files: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> core::result::Result<Self, String> {
        Ktx2::read(bytes).map(KtxTexture).map_err(|e| format!("{e}"))
    }
}

/// a texture of the pack in RGBA8 (an Asset): a BC7 file decoded on the loader's thread, for a renderer without compressed
/// textures
pub struct KtxTextureRgba(pub Ktx2);

impl Asset for KtxTextureRgba {
    fn decode(bytes: &[u8], _files: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> core::result::Result<Self, String> {
        let k = Ktx2::read(bytes).map_err(|e| format!("{e}"))?;
        if k.format == TexelFormat::Rgba8 {
            return Ok(KtxTextureRgba(k));
        }
        let mut levels = Vec::with_capacity(k.levels.len());
        for (i, l) in k.levels.iter().enumerate() {
            levels.push(render3d::bc7_to_rgba(l, (k.size >> i).max(1)).ok_or_else(|| String::from("BC7 blocks that do not decode"))?);
        }
        Ok(KtxTextureRgba(Ktx2 { format: TexelFormat::Rgba8, srgb: k.srgb, size: k.size, levels }))
    }
}

/// (GAME2 wave 4b) a cell's levels of detail (`cells/X_Z.lod` beside its cell file, CellLods::path): per mesh of the cell
/// that has levels, its index and its levels, each another mesh of the cell (or none) and the projected size below which it
/// shows (render3d::Lod).  A world baked with levels (modeltool --zellen --stufen) has one per cell; CellScene::set_lods makes
/// a scene read them.  The file: "JFCLOD01", the count of meshes, per mesh its index, its count of levels, per level the mesh
/// (u32::MAX: none) and the size (f32 bits), little-endian
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellLods {
    pub meshes: Vec<(u32, Vec<(Option<u32>, f32)>)>,
}

const LOD_MAGIC: &[u8; 8] = b"JFCLOD01";

impl CellLods {
    /// the file of a cell's levels beside the pack
    pub fn path(id: CellId) -> String {
        format!("cells/{}_{}.lod", id.x, id.z)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(LOD_MAGIC);
        b.extend_from_slice(&(self.meshes.len() as u32).to_le_bytes());
        for (m, levels) in &self.meshes {
            b.extend_from_slice(&m.to_le_bytes());
            b.extend_from_slice(&(levels.len() as u32).to_le_bytes());
            for (mesh, below) in levels {
                b.extend_from_slice(&mesh.unwrap_or(u32::MAX).to_le_bytes());
                b.extend_from_slice(&below.to_bits().to_le_bytes());
            }
        }
        b
    }

    /// the bytes of a file -> its levels (never panics: a wrong magic, a short file, more than render3d::LODS_MAX levels, a
    /// size not finite or not above 0, sizes that do not fall, or bytes left over: Err)
    pub fn decode(b: &[u8]) -> core::result::Result<CellLods, String> {
        if b.len() < 12 || &b[..8] != LOD_MAGIC {
            return Err(String::from("not a cell's levels (JFCLOD01)"));
        }
        let mut at = 8usize;
        let u32_at = |at: &mut usize| -> core::result::Result<u32, String> {
            let s = b.get(*at..*at + 4).ok_or_else(|| String::from("a cell's levels cut short"))?;
            *at += 4;
            Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        };
        let n = u32_at(&mut at)? as usize;
        if n > b.len() / 8 {
            return Err(String::from("a cell's levels: too many meshes for the file"));
        }
        let mut out = CellLods { meshes: Vec::with_capacity(n) };
        for _ in 0..n {
            let m = u32_at(&mut at)?;
            let k = u32_at(&mut at)? as usize;
            if k > render3d::LODS_MAX {
                return Err(String::from("a cell's levels: more than LODS_MAX levels"));
            }
            let mut levels = Vec::with_capacity(k);
            for _ in 0..k {
                let mesh = u32_at(&mut at)?;
                let below = f32::from_bits(u32_at(&mut at)?);
                if !(below.is_finite() && below > 0.0) {
                    return Err(String::from("a cell's levels: a size not above 0"));
                }
                if levels.last().is_some_and(|l: &(Option<u32>, f32)| below >= l.1) {
                    return Err(String::from("a cell's levels: sizes that do not fall"));
                }
                levels.push(((mesh != u32::MAX).then_some(mesh), below));
            }
            out.meshes.push((m, levels));
        }
        if at != b.len() {
            return Err(String::from("a cell's levels: bytes after them"));
        }
        Ok(out)
    }
}

/// (GAME2 wave 4b) a cell's levels as an Asset
pub struct CellLodsAsset(pub CellLods);

impl Asset for CellLodsAsset {
    fn decode(bytes: &[u8], _files: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> core::result::Result<Self, String> {
        CellLods::decode(bytes).map(CellLodsAsset)
    }
}

/// (GAME2 before wave 5, S31) the meshes of a cell's file, read again for a cell whose streamer copy freed them
/// (Cell::release_meshes) when a scene must put it up anew (a new device)
struct CellMeshCopy(Vec<CellMesh>);

impl Asset for CellMeshCopy {
    fn stamp(bytes: &[u8]) -> u64 {
        <Cell as Asset>::stamp(bytes)
    }

    fn decode(bytes: &[u8], _files: &mut dyn FnMut(&str) -> Option<Vec<u8>>) -> core::result::Result<Self, String> {
        game::cellfile::CellData::decode(bytes).map(|d| CellMeshCopy(d.meshes)).map_err(|e| format!("{e}"))
    }
}

/// the two ways the textures are read
enum Store {
    Raw(Assets<KtxTexture>, Vec<Option<Handle<KtxTexture>>>),
    Rgba(Assets<KtxTextureRgba>, Vec<Option<Handle<KtxTextureRgba>>>),
}

/// a render3d Sampling from the pack's byte (cellfile::TexSlot)
pub fn sampling(bits: u8) -> Sampling {
    let wrap = |w: u8| match w & 3 {
        1 => Wrap::Clamp,
        2 => Wrap::Mirror,
        _ => Wrap::Repeat,
    };
    Sampling {
        wrap_u: wrap(bits),
        wrap_v: wrap(bits >> 2),
        mag_nearest: bits & 16 != 0,
        min_nearest: bits & 32 != 0,
        mip: match bits >> 6 {
            1 => Mip::Nearest,
            2 => Mip::Linear,
            _ => Mip::None,
        },
    }
}

/// a pack's material as render3d's, with its textures' ids (None for a slot without one or a texture not up)
pub fn material_desc(m: &PackMaterial, tex: &dyn Fn(u32) -> Option<TextureId>) -> MaterialDesc {
    let slot = |s: &TexSlot| -> Option<TextureRef> {
        if s.texture == NONE {
            return None;
        }
        tex(s.texture).map(|t| TextureRef { texture: t, sampling: sampling(s.sampling) })
    };
    let mut mat = Material::color(1.0, 1.0, 1.0);
    mat.base_color = m.base_color;
    mat.metallic = m.metallic;
    mat.roughness = m.roughness;
    mat.emissive = m.emissive;
    mat.normal_scale = m.normal_scale;
    mat.occlusion_strength = m.occlusion_strength;
    mat.base_color_texture = slot(&m.base_color_texture);
    mat.metallic_roughness_texture = slot(&m.metallic_roughness_texture);
    mat.normal_texture = slot(&m.normal_texture);
    mat.occlusion_texture = slot(&m.occlusion_texture);
    mat.emissive_texture = slot(&m.emissive_texture);
    let mut d = MaterialDesc::new(mat);
    match m.alpha {
        AlphaMode::Opaque => {}
        AlphaMode::Mask => d.material.alpha_cutoff = Some(m.alpha_cutoff),
        AlphaMode::Blend => d.blend = true,
    }
    d.double_sided = m.double_sided;
    d
}

/// a texture of the scene.  (GAME2 before wave 5, S33) The scene numbers its textures and materials itself: a pack's number
/// leads to the scene's (tex_no, mat_no; the same until a new pack comes), so the cells in the scene keep theirs when a new
/// pack numbers anew
#[derive(Clone, Debug, Default)]
struct TexState {
    id: Option<TextureId>,
    /// cells that name it (waiting or shown)
    users: u32,
    failed: bool,
    /// its name and colour space in the pack; the pack has it (else it goes with its last user, and its number is used again)
    name: String,
    srgb: bool,
    listed: bool,
}

#[derive(Clone, Debug)]
struct MatState {
    id: Option<MaterialId>,
    /// shown cells whose instances use it
    users: u32,
    /// the pack's material, its textures by the scene's numbers
    mat: PackMaterial,
    listed: bool,
}

#[derive(Clone, Debug, Default)]
struct CellSlot {
    /// in the scene (else waiting for its textures, or (GAME2 before wave 5) its meshes still going up)
    shown: bool,
    /// its meshes on the renderer: all of them once shown; (GAME2 before wave 5) with a mesh budget the first ones while the
    /// rest waits for later updates
    meshes: Vec<MeshId>,
    instances: Vec<InstanceId>,
    /// the materials and textures it names, each once ((S33) by the scene's numbers)
    materials: Vec<u32>,
    textures: Vec<u32>,
    /// (GAME2 wave 4b) its levels' file, when the scene reads them
    lods: Option<Handle<CellLodsAsset>>,
    /// (GAME2 before wave 5, S31) its file read again for its meshes (the streamer's copy freed them: Cell::meshes_released);
    /// gone once the cell is in the scene
    copy: Option<Handle<CellMeshCopy>>,
    /// (S31) release_meshes freed the streamer's copy of its meshes
    released: bool,
    /// (GAME2 foundation round, S35) everything of it is up, it waits for let_in (set_hold)
    complete: bool,
    /// (S35) what each instance is, with set_out; those out of the scene
    placed: Vec<Instance>,
    out: BTreeSet<u32>,
    /// the number of its going into the scene (placing)
    placing: u64,
}

/// what a CellScene holds now and did in its last update
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellSceneStats {
    /// cells in the scene, cells waiting for textures
    pub shown: u32,
    pub waiting: u32,
    /// textures and materials up; textures loading
    pub textures: u32,
    pub materials: u32,
    pub loading: u32,
    /// the last update: textures put up, cells put into the scene, their triangles
    pub textures_up: u32,
    pub cells_up: u32,
    pub triangles_up: u64,
    /// textures that failed to load (their cells stay waiting)
    pub failed: u32,
    /// (GAME2 before wave 5) the last update: meshes put up and their bytes (vertices and indices as the renderer takes them);
    /// cells whose meshes are partly up (they count as waiting)
    pub meshes_up: u32,
    pub mesh_bytes_up: u64,
    pub uploading: u32,
}

/// (GAME2 before wave 5) the bytes a cell's mesh takes on the renderer: 32 per vertex (render3d's vertex), its indices in 16
/// bits up to 65 536 vertices (an odd count padded), else 32 (Renderer::add_mesh)
pub fn mesh_bytes(m: &game::cellfile::CellMesh) -> u64 {
    let (nv, ni) = (m.positions.len() as u64, m.indices.len() as u64);
    nv * 32 + if nv > 1 << 16 { ni * 4 } else { (ni + (ni & 1)) * 2 }
}

/// the cells of a streamed world in a render3d scene (see the module header)
pub struct CellScene {
    base: String,
    pack: Pack,
    store: Store,
    textures: Vec<TexState>,
    materials: Vec<MatState>,
    /// (GAME2 before wave 5, S33) per texture and material of the pack the scene's number
    tex_no: Vec<u32>,
    mat_no: Vec<u32>,
    cells: BTreeMap<CellId, CellSlot>,
    /// (S33) cells in the scene whose new data waits for its textures and meshes (swap): the old one stays in `cells` meanwhile
    next: BTreeMap<CellId, CellSlot>,
    /// (S33) cells that waited when a new pack came: asked for again with the next update, by its numbers
    again: Vec<CellId>,
    /// (S33) the files that belong to the pack (set_state)
    state: Option<WorldState>,
    /// textures put up per update at most (0: no limit)
    textures_per_update: u32,
    /// (GAME2 wave 4b) bytes of textures put up per update at most (0: no limit; one texture always goes)
    bytes_per_update: u64,
    /// (GAME2 before wave 5) bytes of meshes put up per update at most (0: no limit, a cell's meshes at once; one mesh always
    /// goes)
    mesh_bytes_per_update: u64,
    /// (GAME2 before wave 5) the stores drop what they let go on a worker thread
    drop_off_thread: bool,
    /// (GAME2 wave 4b) the cells' levels of detail, read when set_lods says so
    lods: Option<Assets<CellLodsAsset>>,
    /// (GAME2 before wave 5, S31) the files of cells whose meshes the streamer freed, read again (made at the first one)
    copies: Option<Assets<CellMeshCopy>>,
    /// (S31) a texture's file goes once it is up (set_free_uploaded)
    free_uploaded: bool,
    /// (engine wave 1) its meshes cast into the far shadows' maps (set_far_casters)
    far_casters: bool,
    /// (GAME2 foundation round, S35) cells wait for let_in once they are complete; those that may come
    hold: bool,
    allowed: BTreeSet<CellId>,
    /// (S35) cells that went into the scene so far
    placings: u64,
    loading: Loading,
    last: CellSceneStats,
}

impl CellScene {
    /// the pack's materials and textures for `renderer` (its textures read as `loading` says, beside the pack in `base`)
    pub fn new(pack: &Pack, base: &str, loading: Loading, renderer: &Renderer) -> CellScene {
        let mut base = String::from(base);
        if !base.is_empty() && !base.ends_with('/') && !base.ends_with('\\') {
            base.push('/');
        }
        let n = pack.textures.len();
        let store = if renderer.compressed_textures() {
            Store::Raw(Assets::new(loading), alloc::vec![None; n])
        } else {
            Store::Rgba(Assets::new(loading), alloc::vec![None; n])
        };
        CellScene {
            base,
            pack: pack.clone(),
            store,
            textures: pack.textures.iter().map(|t| TexState { name: t.name.clone(), srgb: t.srgb, listed: true, ..TexState::default() }).collect(),
            materials: pack.materials.iter().map(|m| MatState { id: None, users: 0, mat: m.clone(), listed: true }).collect(),
            tex_no: (0..n as u32).collect(),
            mat_no: (0..pack.materials.len() as u32).collect(),
            cells: BTreeMap::new(),
            next: BTreeMap::new(),
            again: Vec::new(),
            state: None,
            textures_per_update: TEXTURES_PER_UPDATE,
            bytes_per_update: 0,
            mesh_bytes_per_update: 0,
            drop_off_thread: false,
            lods: None,
            copies: None,
            free_uploaded: false,
            far_casters: false,
            hold: false,
            allowed: BTreeSet::new(),
            placings: 0,
            loading,
            last: CellSceneStats::default(),
        }
    }

    /// (GAME2 before wave 5, S31) the CPU's copies go once they are on the GPU: a texture's file (its KTX2 levels) right after
    /// it went up (should a cell need it again after it went from the renderer, it is read again), and with release_meshes
    /// the meshes of the cells in the scene.  false, the default: both stay in memory as long as a cell needs them (wave
    /// 3a's way: a new device puts everything up again from memory).  In game 2's whole town the files and meshes were about
    /// half of 4.3 GB
    pub fn set_free_uploaded(&mut self, on: bool) {
        self.free_uploaded = on;
    }

    /// (GAME2 foundation round, S35) true: a cell that is not in the scene yet waits, once its textures and meshes are up, until let_in
    /// names it (a game that shows something else in its place picks the moment: horizon.rs); false, the default: it goes into the
    /// scene with the update that has all of it up.  A cell that takes an old one's place (swap) never waits
    pub fn set_hold(&mut self, on: bool) {
        self.hold = on;
    }

    /// (S35) the cells that wait for let_in, everything of them up
    pub fn complete(&self) -> Vec<CellId> {
        self.cells.iter().filter(|(_, c)| c.complete && !c.shown).map(|(&id, _)| id).collect()
    }

    /// (S35) a cell may go into the scene: with the next update, or the one that has all of it up
    pub fn let_in(&mut self, id: CellId) {
        self.allowed.insert(id);
    }

    /// (S35) instance `k` (in the order of the cell's file) of a shown cell out of the scene (`out`) or back in; its mesh and
    /// material stay on the renderer.  instances() keeps the id of one that is out: it is not in the scene until it is back, and has
    /// another id then.  -> whether something changed
    pub fn set_out(&mut self, id: CellId, k: u32, out: bool, s: &mut Scene) -> Result<bool> {
        let Some(c) = self.cells.get_mut(&id).filter(|c| c.shown) else { return Ok(false) };
        let (Some(i), Some(what)) = (c.instances.get_mut(k as usize), c.placed.get(k as usize)) else { return Ok(false) };
        if out == c.out.contains(&k) {
            return Ok(false);
        }
        if out {
            s.remove(*i)?;
            c.out.insert(k);
        } else {
            *i = s.add(*what)?;
            c.out.remove(&k);
        }
        Ok(true)
    }

    /// (S35) instance `k` of a shown cell moved by `by` metres from its place (0: back to it), and in which views its mesh is drawn (the
    /// mesh's: every instance of it, Renderer::set_mesh_views): a stand-in that casts the shadow of what it stands for stands a little
    /// away from the sun and is in no camera's picture.  Nothing for one that is out (set_out)
    pub fn set_role(&mut self, id: CellId, k: u32, by: [f64; 3], views: MeshViews, r: &mut Renderer, s: &mut Scene) -> Result<()> {
        let Some(c) = self.cells.get(&id).filter(|c| c.shown && !c.out.contains(&k)) else { return Ok(()) };
        let (Some(i), Some(p)) = (c.instances.get(k as usize), c.placed.get(k as usize)) else { return Ok(()) };
        let t = p.transform;
        s.set_transform(*i, &Transform { pos: [t.pos[0] + by[0], t.pos[1] + by[1], t.pos[2] + by[2]], ..t })?;
        r.set_mesh_views(p.mesh, views)
    }

    /// (engine wave 1) the meshes of the cells that go up from now on cast into the maps of the sun's far shadows
    /// (render3d's Renderer::set_far_caster, Scene::set_far_shadows): for a world of stand-ins that is all in the scene at once
    /// (horizon.rs), not for cells that come and go
    pub fn set_far_casters(&mut self, on: bool) {
        self.far_casters = on;
    }

    pub fn far_casters(&self) -> bool {
        self.far_casters
    }

    /// (S35) in which views the meshes of a shown cell are drawn (Renderer::set_mesh_views)
    pub fn set_views(&self, id: CellId, views: MeshViews, r: &mut Renderer) -> Result<()> {
        for m in self.cell_meshes(id) {
            r.set_mesh_views(*m, views)?;
        }
        Ok(())
    }

    /// (S35) a number that is another one each time a cell goes into the scene, also when its new data takes the old one's place
    /// (swap): whoever keeps something about its instances knows when it is out of date.  None: not in the scene
    pub fn placing(&self, id: CellId) -> Option<u64> {
        self.cells.get(&id).filter(|c| c.shown).map(|c| c.placing)
    }

    /// (S31) with set_free_uploaded: the CPU copy of the meshes of every cell in the scene that still has it is freed in the
    /// streamer (Streamer::release_meshes: on its worker when it drops off its thread; the collision stays) -> the bytes
    /// freed.  Call it once a frame after update, when
    /// nothing else needs the meshes of the cells just put up (game 2 finds its door's leaves among them first).  A cell
    /// shown again after that (a new scene after a lost device, or this one after clear) reads its file again for its
    /// meshes (on the scene's loading, as its textures); without set_free_uploaded it frees nothing
    pub fn release_meshes(&mut self, streamer: &mut Streamer) -> u64 {
        if !self.free_uploaded {
            return 0;
        }
        let mut n = 0u64;
        for (id, c) in self.cells.iter_mut() {
            // ((S33) not while the streamer holds its new data, whose meshes are still to go up)
            if c.shown && !c.released && !self.next.contains_key(id) && !streamer.is_swapping(*id) {
                // ((S31) freed on the streamer's worker when it drops off its thread: in the frame it cost 50 to 100 ms)
                n += streamer.release_meshes(*id) as u64;
                c.released = true;
            }
        }
        n
    }

    /// at most this many textures go up per update (TEXTURES_PER_UPDATE unless set; 0: all that are ready)
    pub fn set_textures_per_update(&mut self, n: u32) {
        self.textures_per_update = n;
    }

    /// (GAME2 wave 4b) at most about this many bytes of textures go up per update (their levels as the files hold them; 0, the
    /// default: no limit but the count of set_textures_per_update).  A texture always goes when none has this update, so a
    /// large one is not held back: 4 textures of 1024 texels in one frame took 36 ms (docs/GAME2.md, wave 3a); a budget of
    /// one such texture spreads them over frames
    pub fn set_bytes_per_update(&mut self, bytes: u64) {
        self.bytes_per_update = bytes;
    }

    /// (GAME2 before wave 5) at most about this many bytes of meshes go up per update (mesh_bytes: vertices and indices as the
    /// renderer takes them; 0, the default: a cell's meshes all in the update its textures are up).  A dense cell of the town
    /// is 128 MB of vertices and indices, which took 107 ms in one frame (docs/GAMECORE.md "Kompakte Zellen"); with a budget
    /// its meshes go up over several updates (cells partly up first, then the others in their ids' order), and the cell goes
    /// into the scene whole (its materials, levels and instances) with the update that puts its last mesh up.  A mesh always
    /// goes when none has this update, so a large one is not held back
    pub fn set_mesh_bytes_per_update(&mut self, bytes: u64) {
        self.mesh_bytes_per_update = bytes;
    }

    /// (GAME2 before wave 5) room in the renderer's mesh pools now for the `cells` largest cells of the pack at once (their
    /// vertices; their indices in the 16-bit pool, where all but meshes over 65 536 vertices go: Renderer::reserve_meshes),
    /// the pools then grow no more while those cells stream in (a doubling copies everything: 0.7 s at 1 GB).  A world of the
    /// whole town of game 2 holds up to 28 cells around the figure, its 28 largest are 2.4 GB of vertices and indices
    pub fn reserve_meshes(&self, r: &mut Renderer, cells: usize) -> Result<()> {
        let mut by: Vec<(u64, u64)> = self.pack.cells.iter().map(|c| (c.counts.vertices, c.counts.triangles * 3)).collect();
        by.sort_by(|a, b| b.cmp(a));
        let (v, i) = by.iter().take(cells).fold((0u64, 0u64), |s, c| (s.0 + c.0, s.1 + c.1));
        let clamp = |x: u64| x.min(u32::MAX as u64) as u32;
        r.reserve_meshes(clamp(v), clamp(i), 0)
    }

    /// (GAME2 before wave 5) with Background loading, the files of textures (and levels) no cell needs any more are freed on a
    /// worker thread, not in the update that lets them go (lib/game's Assets::set_drop_off_thread; false, the default: in
    /// the update): when the last cells of a part of the town go, hundreds of textures of 1.4 MB go at once
    pub fn set_drop_off_thread(&mut self, on: bool) {
        self.drop_off_thread = on;
        match &mut self.store {
            Store::Raw(a, _) => a.set_drop_off_thread(on),
            Store::Rgba(a, _) => a.set_drop_off_thread(on),
        }
        if let Some(a) = &mut self.lods {
            a.set_drop_off_thread(on);
        }
        if let Some(a) = &mut self.copies {
            a.set_drop_off_thread(on);
        }
    }

    /// (GAME2 wave 4b) room for every texture of the pack in the renderer's arrays now, if they are all `size` texels square
    /// (the bake's --tex): the arrays grow once here instead of several times while cells stream in (Renderer::reserve_textures)
    pub fn reserve_textures(&self, r: &mut Renderer, size: u32) -> Result<()> {
        let srgb = self.pack.textures.iter().filter(|t| t.srgb).count() as u32;
        let linear = self.pack.textures.len() as u32 - srgb;
        if srgb > 0 {
            r.reserve_textures(size, true, srgb)?;
        }
        if linear > 0 {
            r.reserve_textures(size, false, linear)?;
        }
        Ok(())
    }

    /// (GAME2 wave 4b) the cells' levels of detail (a world baked with them: CellLods beside each cell): a cell shown after
    /// this waits for its file too and sets its meshes' levels (Renderer::set_lods) when it goes into the scene; a file that
    /// cannot be read leaves the cell without levels.  false (the default): no levels are read
    pub fn set_lods(&mut self, on: bool) {
        if on && self.lods.is_none() {
            let mut a = Assets::new(self.loading);
            a.set_drop_off_thread(self.drop_off_thread);
            self.lods = Some(a);
            self.expect();
        } else if !on {
            self.lods = None;
        }
    }

    /// the pack it draws
    pub fn pack(&self) -> &Pack {
        &self.pack
    }

    /// a cell is in the scene
    pub fn is_shown(&self, id: CellId) -> bool {
        self.cells.get(&id).is_some_and(|c| c.shown)
    }

    /// (GAME2 wave 4b) the meshes a shown cell put on the renderer, in the order of its file (its levels of detail among
    /// them); empty for a cell that is not shown
    pub fn cell_meshes(&self, id: CellId) -> &[MeshId] {
        self.cells.get(&id).filter(|c| c.shown).map_or(&[], |c| &c.meshes[..])
    }

    /// (GAME2 before wave 5) how many of a waiting cell's meshes are up (with a mesh budget; a shown cell: all of them)
    pub fn meshes_up(&self, id: CellId) -> usize {
        self.cells.get(&id).map_or(0, |c| c.meshes.len())
    }

    /// the instances of a shown cell
    pub fn instances(&self, id: CellId) -> &[InstanceId] {
        self.cells.get(&id).map_or(&[], |c| c.instances.as_slice())
    }

    /// a texture of the pack, once it is up
    pub fn texture(&self, t: u32) -> Option<TextureId> {
        self.tex_no.get(t as usize).and_then(|&t| self.textures.get(t as usize)).and_then(|s| s.id)
    }

    /// a material of the pack, once a shown cell uses it
    pub fn material(&self, m: u32) -> Option<MaterialId> {
        self.mat_no.get(m as usize).and_then(|&m| self.materials.get(m as usize)).and_then(|s| s.id)
    }

    /// (GAME2 before wave 5, S33) the files this pack has (the state its baker left beside it): textures, levels and cells read
    /// after this are taken only if they are these (Assets::expect), so a world that is being written anew gives no file of
    /// another bake
    pub fn set_state(&mut self, state: &WorldState) {
        self.state = Some(state.clone());
        self.expect();
    }

    /// the stores told which files to take (set_state)
    fn expect(&mut self) {
        let Some(st) = &self.state else { return };
        match &mut self.store {
            Store::Raw(a, _) => a.expect_any(),
            Store::Rgba(a, _) => a.expect_any(),
        }
        for (n, &h) in &st.textures {
            let p = format!("{}{}", self.base, texture_path(n));
            match &mut self.store {
                Store::Raw(a, _) => a.expect(&p, Some(h)),
                Store::Rgba(a, _) => a.expect(&p, Some(h)),
            }
        }
        if let Some(a) = &mut self.lods {
            a.expect_any();
        }
        if let Some(a) = &mut self.copies {
            a.expect_any();
        }
        for (id, c) in &st.cells {
            if let Some(a) = &mut self.lods {
                a.expect(&format!("{}{}", self.base, CellLods::path(*id)), Some(c.levels));
            }
            if let Some(a) = &mut self.copies {
                a.expect(&format!("{}{}", self.base, cell_path(*id)), Some(c.file));
            }
        }
    }

    /// (GAME2 before wave 5, S33) The world was baked anew: its new pack from now on (after Streamer::replace_world, with the same
    /// change).  What is in the scene stays there; the textures and materials the new pack still has stay on the renderer under
    /// their new numbers, the others go with the last cell that uses them.  Cells that waited for their textures are asked for
    /// again (by the next update)
    pub fn replace_world(&mut self, change: &WorldChange, r: &mut Renderer, s: &mut Scene) -> Result<()> {
        // ---- the textures: the old ones the new pack has under its numbers, the others new
        let mut tex_no = alloc::vec![u32::MAX; change.pack.textures.len()];
        for t in &mut self.textures {
            t.listed = false;
        }
        for (old, new) in change.textures.iter().enumerate() {
            if let (Some(n), Some(&own)) = (new, self.tex_no.get(old)) {
                let t = &mut self.textures[own as usize];
                tex_no[*n as usize] = own;
                t.name = change.pack.textures[*n as usize].name.clone();
                t.listed = true;
            }
        }
        for (n, t) in change.pack.textures.iter().enumerate() {
            if tex_no[n] != u32::MAX {
                continue;
            }
            let state = TexState { name: t.name.clone(), srgb: t.srgb, listed: true, ..TexState::default() };
            tex_no[n] = match self.textures.iter().position(|t| !t.listed && t.users == 0) {
                Some(k) => {
                    self.textures[k] = state;
                    self.drop_file(k);
                    k as u32
                }
                None => {
                    self.textures.push(state);
                    match &mut self.store {
                        Store::Raw(_, h) => h.push(None),
                        Store::Rgba(_, h) => h.push(None),
                    }
                    (self.textures.len() - 1) as u32
                }
            };
        }
        // ---- the materials the same way, their textures by the scene's numbers
        let mut mat_no = alloc::vec![u32::MAX; change.pack.materials.len()];
        for m in &mut self.materials {
            m.listed = false;
        }
        for (old, new) in change.materials.iter().enumerate() {
            if let (Some(n), Some(&own)) = (new, self.mat_no.get(old)) {
                mat_no[*n as usize] = own;
                self.materials[own as usize].listed = true;
            }
        }
        let own: Vec<Option<u32>> = tex_no.iter().map(|&t| Some(t)).collect();
        for (n, m) in change.pack.materials.iter().enumerate() {
            if mat_no[n] != u32::MAX {
                continue;
            }
            let mat = renumbered(m, &own).ok_or(GpuError::Invalid("CellScene: a material names a texture the pack does not have"))?;
            let state = MatState { id: None, users: 0, mat, listed: true };
            mat_no[n] = match self.materials.iter().position(|m| !m.listed && m.users == 0) {
                Some(k) => {
                    self.materials[k] = state;
                    k as u32
                }
                None => {
                    self.materials.push(state);
                    (self.materials.len() - 1) as u32
                }
            };
        }
        // ---- cells on their way: given up, asked for again by the new numbers
        let waiting: Vec<CellId> = self.cells.iter().filter(|(_, c)| !c.shown).map(|(&id, _)| id).collect();
        for id in waiting {
            if let Some(c) = self.cells.remove(&id) {
                self.let_go(c, r, s)?;
            }
            self.again.push(id);
        }
        for (id, c) in core::mem::take(&mut self.next) {
            self.let_go(c, r, s)?;
            self.again.push(id);
        }
        // (the files: the new pack's, read anew even where an old cell still holds the one of the same name)
        for t in &self.textures {
            let p = format!("{}{}", self.base, texture_path(&t.name));
            match &mut self.store {
                Store::Raw(a, _) => a.forget(&p),
                Store::Rgba(a, _) => a.forget(&p),
            }
        }
        // (the cells' levels and meshes read again too: the stores still hold what the cells given up waited with)
        for c in &self.pack.cells {
            if let Some(a) = &mut self.lods {
                a.forget(&format!("{}{}", self.base, CellLods::path(c.id)));
            }
            if let Some(a) = &mut self.copies {
                a.forget(&format!("{}{}", self.base, cell_path(c.id)));
            }
        }
        (self.tex_no, self.mat_no) = (tex_no, mat_no);
        self.pack = change.pack.clone();
        self.set_state(&change.state);
        Ok(())
    }

    /// a texture's file let go (its handle: the store unloads it at its next update)
    fn drop_file(&mut self, t: usize) {
        match &mut self.store {
            Store::Raw(_, h) => h[t] = None,
            Store::Rgba(_, h) => h[t] = None,
        }
    }

    /// (GAME2 before wave 5, S33) a cell whose data the streamer read anew (Streamer::take_swapped): asked for as show does, while
    /// the old one stays in the scene; with the update that has everything of it up the new one is in the scene and the old
    /// one out.  A cell that is not in the scene is shown
    pub fn swap(&mut self, id: CellId, cell: &Cell, r: &mut Renderer, s: &mut Scene) -> Result<()> {
        if let Some(c) = self.next.remove(&id) {
            self.let_go(c, r, s)?;
        }
        if !self.is_shown(id) {
            self.hide(id, r, s)?;
            return self.show(id, cell);
        }
        // (its levels' file is another one under the same path)
        if let Some(a) = &mut self.lods {
            a.forget(&format!("{}{}", self.base, CellLods::path(id)));
        }
        let slot = self.ask(id, cell)?;
        self.next.insert(id, slot);
        Ok(())
    }

    /// (S33) cells whose new data waits for its textures and meshes while the old one is in the scene
    pub fn swapping(&self) -> usize {
        self.next.len()
    }

    /// (S33) what is on the renderer for the cells: textures, materials, meshes (a test counts them over many swaps)
    pub fn held(&self) -> (usize, usize, usize) {
        (self.textures.iter().filter(|t| t.id.is_some()).count(), self.materials.iter().filter(|m| m.id.is_some()).count(), self.cells.values().chain(self.next.values()).map(|c| c.meshes.len()).sum())
    }

    /// a Show or Hide of the streamer (Failed: nothing)
    pub fn apply(&mut self, ev: &CellEvent, streamer: &Streamer, r: &mut Renderer, s: &mut Scene) -> Result<()> {
        match ev {
            CellEvent::Show(id) => match streamer.cell(*id) {
                Some(c) => self.show(*id, c),
                None => Ok(()),
            },
            CellEvent::Hide(id) => self.hide(*id, r, s),
            CellEvent::Failed(..) => Ok(()),
        }
    }

    /// a cell to show: its textures are asked for; it goes into the scene with the update after they are up
    pub fn show(&mut self, id: CellId, cell: &Cell) -> Result<()> {
        if self.cells.contains_key(&id) {
            return Ok(());
        }
        let slot = self.ask(id, cell)?;
        self.cells.insert(id, slot);
        Ok(())
    }

    /// a cell's textures and levels asked for -> its slot, waiting
    fn ask(&mut self, id: CellId, cell: &Cell) -> Result<CellSlot> {
        let mut materials: Vec<u32> = cell.data.instances.iter().map(|i| i.material).collect();
        materials.sort_unstable();
        materials.dedup();
        if materials.iter().any(|&m| m as usize >= self.mat_no.len()) {
            return Err(GpuError::Invalid("CellScene: a cell names a material the pack does not have"));
        }
        // ((S33) by the scene's numbers)
        for m in &mut materials {
            *m = self.mat_no[*m as usize];
        }
        materials.sort_unstable();
        let mut textures: Vec<u32> = Vec::new();
        for &m in &materials {
            for sl in self.materials[m as usize].mat.slots() {
                if sl.texture != NONE {
                    textures.push(sl.texture);
                }
            }
        }
        textures.sort_unstable();
        textures.dedup();
        for &t in &textures {
            self.textures[t as usize].users += 1;
            // ((GAME2 L2, R9) a texture another cell put up already needs no file: with set_free_uploaded its file was read for every
            // cell that came and named it, never went up (it was up) and so was never let go -- game 2's town held 380 MB of such
            // files after 90 s of walking and never gave them back)
            if self.free_uploaded && self.textures[t as usize].id.is_some() {
                continue;
            }
            let path = format!("{}{}", self.base, texture_path(&self.textures[t as usize].name));
            match &mut self.store {
                Store::Raw(a, h) => {
                    if h[t as usize].is_none() {
                        h[t as usize] = Some(a.load(&path));
                    }
                }
                Store::Rgba(a, h) => {
                    if h[t as usize].is_none() {
                        h[t as usize] = Some(a.load(&path));
                    }
                }
            }
        }
        let lods = self.lods.as_mut().map(|a| a.load(&format!("{}{}", self.base, CellLods::path(id))));
        // ((S31) the streamer freed its meshes: its file again)
        let copy = if cell.meshes_released() {
            let (loading, off) = (self.loading, self.drop_off_thread);
            if self.copies.is_none() {
                let mut a = Assets::new(loading);
                a.set_drop_off_thread(off);
                self.copies = Some(a);
                self.expect();
            }
            self.copies.as_mut().map(|a| a.load(&format!("{}{}", self.base, cell_path(id))))
        } else {
            None
        };
        Ok(CellSlot { shown: false, meshes: Vec::new(), instances: Vec::new(), materials, textures, lods, copy, released: false, complete: false, placed: Vec::new(), out: BTreeSet::new(), placing: 0 })
    }

    /// a cell goes: its instances, its meshes, and materials and textures no other cell names
    pub fn hide(&mut self, id: CellId, r: &mut Renderer, s: &mut Scene) -> Result<()> {
        self.again.retain(|x| *x != id);
        if let Some(c) = self.next.remove(&id) {
            self.let_go(c, r, s)?;
        }
        self.allowed.remove(&id);
        let Some(c) = self.cells.remove(&id) else { return Ok(()) };
        self.let_go(c, r, s)
    }

    /// a slot's instances out of the scene, its meshes off the renderer, its materials and textures with their last user
    fn let_go(&mut self, c: CellSlot, r: &mut Renderer, s: &mut Scene) -> Result<()> {
        for (k, i) in c.instances.iter().enumerate() {
            // ((S35) one that is out is out already)
            if !c.out.contains(&(k as u32)) {
                s.remove(*i)?;
            }
        }
        for m in &c.meshes {
            r.remove_mesh(*m)?;
        }
        if c.shown {
            for &m in &c.materials {
                let st = &mut self.materials[m as usize];
                st.users = st.users.saturating_sub(1);
                if st.users == 0 {
                    if let Some(mid) = st.id.take() {
                        r.remove_material(mid)?;
                    }
                }
            }
        }
        for &t in &c.textures {
            let st = &mut self.textures[t as usize];
            st.users = st.users.saturating_sub(1);
            if st.users == 0 {
                st.failed = false;
                if let Some(tid) = st.id.take() {
                    r.remove_texture(tid)?;
                }
                // (the handle goes: the store unloads the file's data at its next update)
                match &mut self.store {
                    Store::Raw(_, h) => h[t as usize] = None,
                    Store::Rgba(_, h) => h[t as usize] = None,
                }
            }
        }
        Ok(())
    }

    /// once a frame (before Scene::prepare): textures that finished go up, waiting cells whose textures are all up go into
    /// the scene -> what it holds and did
    pub fn update(&mut self, streamer: &Streamer, r: &mut Renderer, s: &mut Scene) -> Result<CellSceneStats> {
        let mut st = CellSceneStats::default();
        // ---- (S33) cells that waited when a new pack came (those the streamer reads anew come with their swap)
        for id in core::mem::take(&mut self.again) {
            match streamer.cell(id).filter(|_| !streamer.is_swapping(id) && streamer.state(id) == Some(game::cells::CellState::Live)) {
                Some(c) if self.is_shown(id) => self.swap(id, c, r, s)?,
                Some(c) => self.show(id, c)?,
                None => {}
            }
        }
        // ---- textures
        let mut up = 0u32;
        let mut bytes = 0u64;
        let limit = if self.textures_per_update == 0 { u32::MAX } else { self.textures_per_update };
        let changes = match &mut self.store {
            Store::Raw(a, _) => a.update(),
            Store::Rgba(a, _) => a.update(),
        };
        self.mark_failed(&changes);
        for t in 0..self.textures.len() {
            // ((L2, R9) a file that came for a texture that is up meanwhile goes as well)
            if self.free_uploaded && self.textures[t].id.is_some() {
                match &mut self.store {
                    Store::Raw(_, h) => h[t] = None,
                    Store::Rgba(_, h) => h[t] = None,
                }
            }
            if self.textures[t].id.is_some() || self.textures[t].users == 0 || up >= limit {
                continue;
            }
            // ((GAME2 wave 4b) the byte budget: once one has gone)
            if self.bytes_per_update > 0 && up > 0 && bytes >= self.bytes_per_update {
                break;
            }
            let k: Option<&Ktx2> = match &self.store {
                Store::Raw(a, h) => h[t].as_ref().and_then(|h| a.get(h)).map(|k| &k.0),
                Store::Rgba(a, h) => h[t].as_ref().and_then(|h| a.get(h)).map(|k| &k.0),
            };
            let Some(k) = k else { continue };
            if k.srgb != self.textures[t].srgb {
                return Err(GpuError::Invalid("CellScene: a texture's file and the pack disagree about its colour space"));
            }
            let size: u64 = k.levels.iter().map(|l| l.len() as u64).sum();
            if self.bytes_per_update > 0 && up > 0 && bytes + size > self.bytes_per_update {
                break;
            }
            let id = k.with_levels(|l| r.add_texture_levels(l))?;
            self.textures[t].id = Some(id);
            // ((S31) set_free_uploaded: its file goes; the store unloads it at its next update)
            if self.free_uploaded {
                match &mut self.store {
                    Store::Raw(_, h) => h[t] = None,
                    Store::Rgba(_, h) => h[t] = None,
                }
            }
            up += 1;
            bytes += size;
        }
        st.textures_up = up;
        // ---- cells whose textures are up (and, GAME2 wave 4b, whose levels are read or cannot be; (S31) whose file is read
        // again when the streamer freed its meshes)
        if let Some(a) = &mut self.lods {
            a.update();
        }
        if let Some(a) = &mut self.copies {
            a.update();
        }
        // ((GAME2 before wave 5) with a mesh budget the cells whose meshes are partly up first: they finish before others begin;
        // (S33) the swaps after the cells that are not in the scene at all)
        let mut waiting: Vec<(CellId, bool)> = self.cells.iter().filter(|(_, c)| !c.shown && !c.meshes.is_empty()).map(|(&id, _)| (id, false)).collect();
        waiting.extend(self.next.iter().filter(|(_, c)| !c.meshes.is_empty()).map(|(&id, _)| (id, true)));
        waiting.extend(self.cells.iter().filter(|(_, c)| !c.shown && c.meshes.is_empty()).map(|(&id, _)| (id, false)));
        waiting.extend(self.next.iter().filter(|(_, c)| c.meshes.is_empty()).map(|(&id, _)| (id, true)));
        let (mut left, mut first) = (self.mesh_bytes_per_update, true);
        for (id, next) in waiting {
            let Some(slot) = self.slot(id, next) else { continue };
            let lods_ready = match (&self.lods, &slot.lods) {
                (Some(a), Some(h)) => a.state(h) != State::Loading,
                _ => true,
            };
            let copy_ready = match (&self.copies, &slot.copy) {
                (Some(a), Some(h)) => a.state(h) == State::Ready,
                (None, Some(_)) => false,
                _ => true,
            };
            let ready = lods_ready && copy_ready && slot.textures.iter().all(|&t| self.textures[t as usize].id.is_some());
            if !ready {
                continue;
            }
            let Some(cell) = streamer.cell(id) else { continue };
            // ((GAME2 before wave 5) the budget: the cell's next meshes; it goes into the scene once the last is up)
            if self.mesh_bytes_per_update > 0 && !self.put_meshes((id, next), cell, r, &mut left, &mut first, &mut st)? {
                break;
            }
            // ((S35) everything of it is up: it may have to wait for its moment)
            if self.hold && !next && !self.allowed.contains(&id) {
                if self.mesh_bytes_per_update == 0 {
                    let (mut all, mut any) = (u64::MAX, true);
                    self.put_meshes((id, next), cell, r, &mut all, &mut any, &mut st)?;
                }
                self.slot_mut((id, next))?.complete = true;
                continue;
            }
            st.triangles_up += self.put((id, next), cell, r, s, &mut st)?;
            st.cells_up += 1;
            // ((S33) the new one is in: the old one out, in the same update)
            if next {
                if let Some(new) = self.next.remove(&id) {
                    if let Some(old) = self.cells.insert(id, new) {
                        self.let_go(old, r, s)?;
                    }
                }
            }
        }
        // ---- the state
        for c in self.cells.values() {
            if c.shown {
                st.shown += 1;
            } else {
                st.waiting += 1;
                if !c.meshes.is_empty() {
                    st.uploading += 1;
                }
            }
        }
        // ((S33) a swap on its way waits like a cell; the old one counts as shown)
        st.waiting += (self.next.len() + self.again.len()) as u32;
        st.uploading += self.next.values().filter(|c| !c.meshes.is_empty()).count() as u32;
        st.textures = self.textures.iter().filter(|t| t.id.is_some()).count() as u32;
        st.materials = self.materials.iter().filter(|m| m.id.is_some()).count() as u32;
        st.failed = self.textures.iter().filter(|t| t.failed).count() as u32;
        st.loading = match &self.store {
            Store::Raw(a, h) => h.iter().flatten().filter(|h| a.state(h) == State::Loading).count() as u32,
            Store::Rgba(a, h) => h.iter().flatten().filter(|h| a.state(h) == State::Loading).count() as u32,
        };
        self.last = st;
        Ok(st)
    }

    /// textures whose load failed (their cells stay waiting)
    fn mark_failed(&mut self, changes: &[Change]) {
        for c in changes {
            if let Change::Failed(aid) = c {
                let t = match &self.store {
                    Store::Raw(_, h) => h.iter().position(|x| x.as_ref().is_some_and(|x| x.id() == *aid)),
                    Store::Rgba(_, h) => h.iter().position(|x| x.as_ref().is_some_and(|x| x.id() == *aid)),
                };
                if let Some(t) = t {
                    self.textures[t].failed = true;
                }
            }
        }
    }

    /// what the last update did
    pub fn stats(&self) -> CellSceneStats {
        self.last
    }

    /// (GAME2 L2) the textures' files it holds: handles it keeps, what its store holds (loading, ready, decoded and unloaded
    /// so far), the bytes of the levels of those ready
    pub fn texture_files(&self) -> (u32, game::assets::AssetStats, u64) {
        fn of<T: Asset>(a: &Assets<T>, h: &[Option<Handle<T>>], bytes: &dyn Fn(&T) -> u64) -> (u32, game::assets::AssetStats, u64) {
            let b = a.ids().into_iter().filter_map(|id| a.get_id(id)).map(bytes).sum();
            (h.iter().flatten().count() as u32, a.stats(), b)
        }
        let lv = |k: &Ktx2| k.levels.iter().map(|l| l.len() as u64).sum::<u64>();
        match &self.store {
            Store::Raw(a, h) => of(a, h, &|t: &KtxTexture| lv(&t.0)),
            Store::Rgba(a, h) => of(a, h, &|t: &KtxTextureRgba| lv(&t.0)),
        }
    }

    /// (GAME2 before wave 5) a waiting cell's next meshes within the update's budget (`left` bytes; `first`: no mesh went up
    /// in this update yet, so the next goes whatever its size) -> all of its meshes are up
    fn put_meshes(&mut self, at: (CellId, bool), cell: &Cell, r: &mut Renderer, left: &mut u64, first: &mut bool, st: &mut CellSceneStats) -> Result<bool> {
        loop {
            let have = self.slot(at.0, at.1).map_or(0, |c| c.meshes.len());
            // ((S31) from the cell's file read again when the streamer freed its meshes)
            let src = mesh_source(&self.copies, self.slot(at.0, at.1), cell);
            let Some(m) = src.get(have) else { return Ok(true) };
            let b = mesh_bytes(m);
            if !*first && b > *left {
                return Ok(false);
            }
            let mid = r.add_mesh(&MeshData { positions: &m.positions, normals: &m.normals, uvs: &m.uvs, indices: &m.indices })?;
            r.set_far_caster(mid, self.far_casters)?;
            self.slot_mut(at)?.meshes.push(mid);
            *left = left.saturating_sub(b);
            *first = false;
            st.meshes_up += 1;
            st.mesh_bytes_up += b;
        }
    }

    /// (S33) a cell's slot: the one in the scene or on its way there, or (next) the new one of a swap
    fn slot(&self, id: CellId, next: bool) -> Option<&CellSlot> {
        if next { self.next.get(&id) } else { self.cells.get(&id) }
    }

    fn slot_mut(&mut self, at: (CellId, bool)) -> Result<&mut CellSlot> {
        let m = if at.1 { &mut self.next } else { &mut self.cells };
        m.get_mut(&at.0).ok_or(GpuError::Invalid("CellScene: no such cell"))
    }

    /// a cell into the scene (its textures are up; (GAME2 before wave 5) with a mesh budget its meshes too) -> the triangles
    /// of its instances
    fn put(&mut self, at: (CellId, bool), cell: &Cell, r: &mut Renderer, s: &mut Scene, st: &mut CellSceneStats) -> Result<u64> {
        // the materials it needs
        let mats = self.slot_mut(at)?.materials.clone();
        for &m in &mats {
            if self.materials[m as usize].id.is_none() {
                let textures = &self.textures;
                let d = material_desc(&self.materials[m as usize].mat, &|t| textures.get(t as usize).and_then(|x| x.id));
                self.materials[m as usize].id = Some(r.add_material_desc(&d)?);
            }
            self.materials[m as usize].users += 1;
        }
        // its meshes that are not up yet (without a mesh budget all of them), each in the cell as it goes up (a hide takes
        // them along should the renderer refuse one); ((S31) from its file read again when the streamer freed them)
        let have = self.slot(at.0, at.1).map_or(0, |c| c.meshes.len());
        let n = mesh_source(&self.copies, self.slot(at.0, at.1), cell).len();
        for k in have..n {
            let src = mesh_source(&self.copies, self.slot(at.0, at.1), cell);
            let m = &src[k];
            let mid = r.add_mesh(&MeshData { positions: &m.positions, normals: &m.normals, uvs: &m.uvs, indices: &m.indices })?;
            r.set_far_caster(mid, self.far_casters)?;
            st.mesh_bytes_up += mesh_bytes(m);
            self.slot_mut(at)?.meshes.push(mid);
            st.meshes_up += 1;
        }
        let meshes = self.slot(at.0, at.1).map_or_else(Vec::new, |c| c.meshes.clone());
        // (GAME2 wave 4b) its levels of detail, when read
        if let (Some(a), Some(h)) = (&self.lods, self.slot(at.0, at.1).and_then(|c| c.lods.as_ref())) {
            if let Some(l) = a.get(h) {
                for (m, levels) in &l.0.meshes {
                    // (a mesh or a level the cell does not have: that mesh without levels, as a file that cannot be read)
                    let Some(&base) = meshes.get(*m as usize) else { continue };
                    let lods: Option<Vec<render3d::Lod>> = levels
                        .iter()
                        .map(|(mesh, below)| match mesh {
                            Some(k) => meshes.get(*k as usize).map(|&x| render3d::Lod { mesh: Some(x), below: *below }),
                            None => Some(render3d::Lod { mesh: None, below: *below }),
                        })
                        .collect();
                    if let Some(lods) = lods {
                        r.set_lods(base, &lods)?;
                    }
                }
            }
        }
        let o = cell.data.origin();
        let mut instances = Vec::with_capacity(cell.data.instances.len());
        let mut placed = Vec::with_capacity(cell.data.instances.len());
        let mut tris = 0u64;
        let src = mesh_source(&self.copies, self.slot(at.0, at.1), cell);
        for i in &cell.data.instances {
            let (Some(&mesh), Some(material)) = (meshes.get(i.mesh as usize), self.material(i.material)) else {
                return Err(GpuError::Invalid("CellScene: an instance's mesh or material"));
            };
            let transform = Transform { pos: [o[0] + i.pos[0], o[1] + i.pos[1], o[2] + i.pos[2]], rot: i.rot, scale: i.scale };
            let what = Instance { mesh, material, transform };
            instances.push(s.add(what)?);
            placed.push(what);
            tris += src.get(i.mesh as usize).map_or(0, |m| m.triangles());
        }
        self.placings += 1;
        let placing = self.placings;
        let slot = self.slot_mut(at)?;
        slot.placing = placing;
        slot.instances = instances;
        slot.placed = placed;
        slot.shown = true;
        // ((S31) the file read again has done its work; a cell whose streamer copy is already freed needs no release)
        if slot.copy.take().is_some() {
            slot.released = true;
        }
        Ok(tris)
    }

    /// every cell out of the scene and the renderer (a new world, a lost device: then forget, and show the live cells
    /// again)
    pub fn clear(&mut self, r: &mut Renderer, s: &mut Scene) -> Result<()> {
        let ids: Vec<CellId> = self.cells.keys().copied().collect();
        for id in ids {
            self.hide(id, r, s)?;
        }
        Ok(())
    }

    /// Background: wait until no texture is loading (at most timeout_us; tests, a loading screen) -> none is.  The textures
    /// go up with the next update
    pub fn wait_loaded(&mut self, timeout_us: u64) -> bool {
        let mut changes = Vec::new();
        let ok = match &mut self.store {
            Store::Raw(a, _) => a.wait_idle(timeout_us, &mut changes),
            Store::Rgba(a, _) => a.wait_idle(timeout_us, &mut changes),
        };
        self.mark_failed(&changes);
        ok
    }
}

/// (S31) where a cell's meshes come from: its file read again when the streamer freed them (the slot names that copy), else
/// the streamer's cell; empty while the copy is not read
fn mesh_source<'a>(copies: &'a Option<Assets<CellMeshCopy>>, slot: Option<&CellSlot>, cell: &'a Cell) -> &'a [CellMesh] {
    match (copies, slot.and_then(|s| s.copy.as_ref())) {
        (Some(a), Some(h)) => a.get(h).map_or(&[][..], |c| &c.0[..]),
        _ => &cell.data.meshes[..],
    }
}

/// the scene's origin where lib/game's Origin is -> it moved (Scene::set_origin uploads every instance once)
pub fn follow(origin: &Origin, scene: &mut Scene) -> bool {
    let at = origin.at().to_array();
    if scene.origin() == at {
        return false;
    }
    scene.set_origin(at);
    true
}

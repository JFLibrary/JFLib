// render3d -- the core of the 3D engine on lib/gpu (G5a to G5d; docs/RENDER3D.md): meshes in shared buffers,
// a table of glTF's PBR materials with textures, scenes of instances, a camera, a sun, visibility on the GPU and one
// instance list per mesh, side (mirrored instances turn their faces round) and alpha class (opaque without a discard
// in its pipelines, MASK with one); (G5d) the camera's occlusion test against a depth pyramid in two phases.  No draw
// per object anywhere: a frame is a few compute dispatches and one indirect draw per list and phase (level Basis) or
// one multi-draw per side, alpha class and phase for all of them (level Voll).  The same WGSL on every path: compiled
// ahead (shaders_spv.rs) on Vulkan, handed to the browser as text on WebGPU.
//
//   Renderer::new(&device, &RendererDesc) -> Result<Renderer>   the pipelines and the pools of one colour format
//   renderer.add_mesh(&MeshData) -> Result<MeshId>              positions, normals, uv, indices into the pools
//   renderer.add_texture(&TextureData) -> Result<TextureId>     rgba into the array of its size class, mip levels
//   renderer.add_material(&Material) -> Result<MaterialId>, set_material(id, &Material)
//   renderer.set_size(w, h)                                     a depth buffer the renderer keeps (or bring your own)
//   Scene::new(&renderer) -> Result<Scene>
//   scene.add(Instance { mesh, material, transform }) -> Result<InstanceId>, remove(id), set_transform(id, t),
//        set_material(id, m), set_mesh(id, m); set_camera(&Camera), set_sun(&Sun), set_origin(pos)
//   a frame:
//        scene.prepare(&mut renderer)?;                 waits for this slot's last frame, uploads what changed
//        renderer.record(&mut encoder, &scene, color, depth)?;      depth None: the renderer's own
//        let id = queue.submit([encoder.finish()?])?;   (or swapchain.present)
//        scene.submitted(id);
//   gltf::upload(&mut renderer, &document) -> Result<Imported>  a jflib-gltf Document: meshes, textures,
//        materials, and its instances for a Scene (gltf.rs)
//   (G7f) renderer.remove_mesh(id), remove_material(id), remove_texture(id)   their places are used again, the ids stay
//        invalid (store.rs); refused while a scene's instances, a material or a detail level use them
//   (G7f) renderer.add_material_desc(&MaterialDesc)             glTF's BLEND (blended after the rest, sorted back to front
//        per instance on the GPU: sort.wgsl) and doubleSided (no culling of back faces, their normal turned round);
//        MaterialDesc::toon, the cartoon look (draw.wgsl)
//   (G7f) Camera::ortho, an orthographic camera; scene.set_viewmodel, add_viewmodel (a weapon before the camera, drawn
//        with its own lens in front of the world: the world's depth 0 ..= 0.5, its own 0.5 ..= 1); scene.set_outline (lines
//        from the depth buffer) and set_antialias (FXAA): post.rs, post.wgsl; scene.set_particles, add_emitter, emit,
//        set_time (billboards moved in a compute shader, sorted, one draw): particles.rs, particles.wgsl
//   (engine wave 1) Emitter::puff, scene.emit_as(id, &Emission), set_smoke: smoke, dust, steam and fire with pictures over their life that
//        the renderer makes itself, lit by the scene, in a layer of their own (smoke.rs, smoke.wgsl, smoke_sheet.rs, smoke_sheet.wgsl)
//   (G7h) Quality::of(&device): the GPU's class (GpuClass: Software, Low, Medium, High from the adapter's kind, vendor
//        and name) and the defaults that follow, shadows and the scene's size, for an app's automatic settings (quality.rs)
//   (GAME2 wave 1c, G7j) scene.set_terrain(Some(&TerrainDesc)), update_terrain(&source), invalidate_terrain(min, max): a
//        heightfield as geometry clipmaps around the camera, levels of doubling spacing, their samples pulled from a
//        TerrainSource as the camera moves, a morph towards each window's edge, four material layers blended by weights,
//        in the camera's first pass and the sun's cascades (terrain.rs, terrain.wgsl)
//   (GAME2 wave 2a, G7i) renderer.add_skinned_mesh(&MeshData, &SkinData), add_posed_mesh(skinned), scene.set_joints(id,
//        &palette): skinning on the GPU, a compute pass at the start of the frame writes each posed mesh's vertices from the
//        bind pose and its instance's joints (linear blend skinning, four joints per vertex); bounds from the posed joints
//        (skin.rs, skin.wgsl)
//   (GAME2 wave 2b) the picture of style 1, each part a scene's choice: scene.set_ao (GTAO on the ambient light),
//        set_soft_shadows (PCSS, cascades blended), set_bloom, set_auto_exposure, set_grading (a 3D table), set_sky_light;
//        MaterialDesc::detail, TerrainDesc::triplanar and normals (look.rs, look.wgsl, look_terrain.wgsl); a scene with AO,
//        bloom, an automatic exposure or grading is drawn in linear light and finished by the passes of hdr.rs, hdr.wgsl
//   (GAME2 wave 3a) RendererDesc::compressed_textures: on a device with BC textures every texture array is BC7 (a byte a
//        texel); renderer.add_texture_levels(&TextureLevels): a texture with its mip levels given, BC7 blocks or RGBA8, up as
//        it is or converted on the CPU into the arrays' format (BC7 decoded where the device has none); ktx2: the KTX2
//        container of such textures, a writer and a reader of the subset (ktx2.rs, texture.rs)
//   (GAME2 L3) CompactVertices::new(positions, normals, uvs, grid), renderer.add_compact_mesh(&vertices, indices): a mesh whose
//        vertices take 16 bytes on the GPU instead of 32, beside the others (compact.rs, vertex.wgsl)
//
// Conventions: reverse Z (depth 1 at the near plane, compare Greater, clear with DEPTH_CLEAR; a far plane
// of f64::INFINITY is the default), right-handed world, faces counter-clockwise from outside, light in the
// units of KHR_lights_punctual, times the scene's exposure, tone mapped in the fragment shader (Khronos PBR
// Neutral, or none), colours linear (an sRGB target encodes them; G5e2: for an 8-bit target without sRGB the fragment
// shaders do, RendererDesc::encode_srgb).  Positions are f64 on the CPU and f32 relative to the scene's
// origin on the GPU.
//
// Errors are gpu's: Invalid for ids and values this crate can judge, the rest from the backend.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::Cell;

use gpu::*;

mod air;
mod air_body;
mod compact;
/// (engine performance research L1) a frame's passes in finer parts (Scene::set_pass_detail)
mod detail;
mod dfg;
/// (engine wave 1) ready-made smoke, dust, fire and water
pub mod effects;
mod env;
pub mod gltf;
mod ground_map;
mod hdr;
mod hiz;
/// (GAME2 wave 4b) impostors: a mesh's pictures from a hemisphere of directions, baked on the CPU, drawn as one quad
pub mod impostor;
/// (GAME2 wave 3a) the KTX2 container of compressed and plain textures: the subset render3d draws
pub mod ktx2;
mod look;
pub mod math;
mod patience;
pub mod particles;
mod plants;
mod far_shadow;
mod post;
mod quality;
mod ring;
mod scene;
mod shadow;
pub mod smoke;
mod smoke_sheet;
mod store;
mod temporal;
mod terrain;
mod texture;
mod tracks;
pub mod water;

pub(crate) use store::{Counts, Ids, Kind, Pool, slot};

pub use air::{Air, AirLight, AirModel, Clouds, Fog, FogBand};
pub use air_body::CloudBody;
pub use compact::{CompactGrid, CompactVertices, center_uvs};
pub use detail::PassDetail;
pub use dfg::{DFG, DFG_N, dfg_table};
pub use env::{Environment, EnvironmentData, SKY_SIZE, Sky, env_dir, env_face, from_half, to_half};
pub use shadow::{CASCADES_MAX, Cascade, Shadows};
pub use far_shadow::{FarShadowStats, FarShadows};
pub use plants::{PLANT_KINDS_MAX, PLANT_LEVELS_MAX, PLANT_PARTS_MAX, PlantBed, PlantKind, PlantLanes, PlantLevel, PlantMask, PlantRows, PlantStats, PLANT_BED_CORNERS_MAX};
pub use particles::{Emitter, EmitterId, ParticleBlend, ParticleShape};
pub use look::{Ao, AutoExposure, Bloom, Detail, Grade, Lut, SkyLight, SoftShadows, Weather};
pub use post::{Antialias, Outline};
pub use patience::Patience;
pub use quality::{GpuClass, Quality};
pub use ground_map::{GROUND_HIGH, GROUND_KINDS, GROUND_LEVELS_MAX, GROUND_MATERIALS, GROUND_TILE, GROUND_TILES_A_FRAME, GROUND_TILES_MAX, GroundCrowns, GroundMap, GroundMaterial, GroundTexels, GroundTile, ground_blocks};
pub use smoke::{Emission, Gusts, Puff, SmokeDetail, Stir};
pub use smoke_sheet::Sheet;
pub use temporal::{Temporal, TemporalStats};
pub use tracks::{GroundTracks, TRACK_LEVELS_MAX, TRACK_SIZE, TRACK_TILES};
pub use terrain::{TERRAIN_BLOCK_MAX, TERRAIN_BLOCK_MIN, TERRAIN_HOLES_MAX, TERRAIN_LAYERS, TERRAIN_LEVELS_MAX, TerrainDesc, TerrainHole, TerrainInfo, TerrainLayer, TerrainSource, TerrainUpdate};
pub use scene::{Camera, FrameStats, Hands, Instance, InstanceId, Light, LightKind, ListInfo, ListKind, PassTimes, Scene, Sun, Tonemap, Transform, UploadInfo, Viewmodel};
pub use scene::skin::{SKIN_JOINTS_MAX, SkinData, SkinInfo, SkinStats};
pub use texture::{CLASSES, CLASS_MAX, CLASS_MIN, Mip, Sampling, TextureData, TextureId, TextureInfo, TextureRef, Wrap, class_of, mip_chain};
pub use water::{DryBox, Ripple, Water, WaterCell, WaterDetail, WaterKind, WaterLook, WaterSheet, WATER_KINDS, WATER_SHEETS};
pub use texture::{TexelFormat, TextureLevels, bc7_to_rgba, rgba_to_bc7};

/// what a depth attachment of this engine clears to (reverse Z: 0 is infinitely far)
pub const DEPTH_CLEAR: f32 = 0.0;
/// the most frames the CPU may record ahead of the GPU
pub const FRAMES_MAX: usize = 3;

/// a view's uniform block: cull.wgsl's View (draw.wgsl declares its first 224 bytes); (G7f) 240 with the orthographic
/// camera's forward and flags
pub(crate) const VIEW_BYTES: u64 = 240;
/// (GAME2 wave 4b) a cascade's block with the casters' planes (Scene::set_shadow_casters): the view's 240 bytes, then
/// shadow::CASTER_PLANES planes; every view's uniform buffer has this size (cull.wgsl declares it all), the camera's and
/// the viewmodel's views and cascades without the test upload their first VIEW_BYTES
pub(crate) const CASCADE_VIEW_BYTES: u64 = VIEW_BYTES + 16 * shadow::CASTER_PLANES as u64;
/// (G5d) the most detail levels of a mesh
pub const LODS_MAX: usize = 8;
/// draw.wgsl's Lights: sun, ambient, exposure, tone mapper, shadows, 4 cascades of 64 bytes, the environment
/// and its 9 harmonics
pub(crate) const LIGHTS_BYTES: u64 = 480;
/// where the lights lie in a frame's staging buffer (behind the view)
pub(crate) const LIGHTS_AT: u64 = 256;
/// (G5c) where the cascades' views lie in it, and how far apart
pub(crate) const CASCADE_AT: u64 = 736;
pub(crate) const CASCADE_STRIDE: u64 = 448;
/// (G7f) where the blended instances' list's head lies in it (a block's vertices, instances 0, 0, 0), behind it their
/// blocks' arguments (blocks.wgsl Args: the dispatch 0, 1, 1, then the draw: a block's vertices, blocks 0, 0, 0)
pub(crate) const BLEND_AT: u64 = CASCADE_AT + CASCADE_STRIDE * CASCADES_MAX as u64;
/// (G7f) where the viewmodel's view lies in it, the particles' frame (particles.wgsl Frame) and their list's head, the
/// outline's uniform block (post.wgsl Outline); the stage's size
pub(crate) const VM_AT: u64 = BLEND_AT + BLEND_HEAD + BLEND_ARGS;
pub(crate) const PFRAME_AT: u64 = VM_AT + 256;
pub(crate) const PFRAME_BYTES: u64 = 80;
pub(crate) const PHEAD_AT: u64 = PFRAME_AT + PFRAME_BYTES;
pub(crate) const POST_AT: u64 = PHEAD_AT + 16;
/// (GAME2 wave 2b) then look.rs's blocks (the Look of look.wgsl, the Hdr of hdr.wgsl)
pub(crate) const STAGE_BYTES: u64 = far_shadow::FAR_AT + far_shadow::FAR_STAGE;
/// (G7f) the blended instances' list: that head, then 16 bytes per instance (key, slot, draw record, flags)
pub(crate) const BLEND_HEAD: u64 = 16;
pub(crate) const BLEND_ITEM: u64 = 16;
/// (third review) their blocks' arguments (the dispatch and the draw), a block's bytes, the tile of blocks.wgsl's sums
pub(crate) const BLEND_ARGS: u64 = 32;
pub(crate) const BLOCK_BYTES: u64 = 16;
pub(crate) const BLOCK_TILE: u32 = 256;
/// (G7f) a tile of sort.wgsl's local sort: the list holds a multiple of it, a power of two
pub(crate) const SORT_TILE: u32 = 512;
/// timestamps per frame: start, uploads, the camera's culling (phase 1), 4 cascades' culling, 4 depth passes, the
/// main pass (phase 1), (G5d) the pyramid, phase 2's culling, phase 2's pass; (GAME2 engine wave 1) around the plants: before
/// them, after placing, after drawing them; before and after the far shadows' maps
pub(crate) const STAMPS: u32 = 20;
pub(crate) const STAMP_PLANTS: u32 = 15;
pub(crate) const STAMP_FAR: u32 = 18;
/// (GAME2 engine wave 1) Renderer::views: the mesh casts into the far shadows' maps (set_far_caster)
pub(crate) const VIEWS_FAR: u8 = 32;
/// (GAME2, the region's woods) in Renderer::mesh_log beside a mesh's slot: only the views it is drawn in changed
pub(crate) const VIEWS_ONLY: usize = 1 << 31;
pub(crate) const INSTANCE_WORDS: usize = 16;
pub(crate) const CHANGE_WORDS: usize = 24;
const MATERIAL_WORDS: usize = 20;
const MATERIAL_BYTES: u64 = MATERIAL_WORDS as u64 * 4;
pub(crate) const DRAW_BYTES: u64 = 20;
pub(crate) const WG_CULL: u32 = 256;
pub(crate) const WG_SCATTER: u32 = 64;

/// the shaders, compiled from the *.wgsl beside this file (render3dtest --test shaders compares them with
/// what wgsl::compile makes of them, --gen-shaders writes them again); the browser takes the WGSL itself
#[cfg(not(target_arch = "wasm32"))]
mod spv {
    include!("shaders_spv.rs");
}

/// the WGSL sources and their embedded words (render3dtest: the embedding check)
pub const CULL_WGSL: &str = include_str!("cull.wgsl");
pub const SCATTER_WGSL: &str = include_str!("scatter.wgsl");
/// (GAME2 L3, B8) vertex.wgsl, the pool's two forms of a vertex, before each module that reads it
pub const DRAW_WGSL: &str = concat!(include_str!("vertex.wgsl"), include_str!("draw.wgsl"));
/// (G5d) the depth pyramid of the occlusion test
pub const HIZ_WGSL: &str = include_str!("hiz.wgsl");
/// (G7f) the blended instances sorted back to front
pub const SORT_WGSL: &str = include_str!("sort.wgsl");
/// (third review) the sorted blended instances cut into blocks of one number of vertices
pub const BLOCKS_WGSL: &str = include_str!("blocks.wgsl");
/// (G7f) outlines and FXAA; the particles
pub const POST_WGSL: &str = include_str!("post.wgsl");
pub const PARTICLES_WGSL: &str = include_str!("particles.wgsl");
/// (GAME2 wave 1c) the terrain's shaders: draw.wgsl with terrain.wgsl appended (they shade as the instances do)
pub const TERRAIN_WGSL: &str = concat!(include_str!("vertex.wgsl"), include_str!("draw.wgsl"), include_str!("terrain.wgsl"));
/// (GAME2 wave 2b) the picture of style 1: draw.wgsl with look.wgsl appended (the main pass's look); the terrain's (draw.wgsl,
/// terrain.wgsl, look.wgsl, look_terrain.wgsl); the passes after a scene in linear light
/// ((engine wave 1) both with the air's block and the clouds' shadows: air_over.wgsl, air_cloud.wgsl)
pub const LOOK_WGSL: &str = concat!(include_str!("vertex.wgsl"), include_str!("draw.wgsl"), include_str!("look.wgsl"), include_str!("air_over.wgsl"), include_str!("air_cloud.wgsl"));
pub const TERRAIN_LOOK_WGSL: &str = concat!(include_str!("vertex.wgsl"), include_str!("draw.wgsl"), include_str!("terrain.wgsl"), include_str!("look.wgsl"), include_str!("look_terrain.wgsl"),
                                            include_str!("air_over.wgsl"), include_str!("air_cloud.wgsl"));
/// (GAME2, the region) a terrain with a map on it (ground_map.rs) or holes in it: the terrain's look with look_ground.wgsl
pub const GROUND_WGSL: &str = concat!(include_str!("vertex.wgsl"), include_str!("draw.wgsl"), include_str!("terrain.wgsl"), include_str!("look.wgsl"), include_str!("look_terrain.wgsl"), include_str!("look_ground.wgsl"),
                                      include_str!("air_over.wgsl"), include_str!("air_cloud.wgsl"));
pub const HDR_WGSL: &str = include_str!("hdr.wgsl");
/// (GAME2 engine wave 1) the maps of the sun's shadows beyond the cascades
pub const FAR_SHADOW_WGSL: &str = include_str!("far_shadow.wgsl");
/// (GAME2 engine wave 1) plants as fields: draw.wgsl, terrain.wgsl, look.wgsl, look_terrain.wgsl with the clouds' shadows and
/// plants.wgsl appended
pub const PLANTS_WGSL: &str = concat!(include_str!("vertex.wgsl"), include_str!("draw.wgsl"), include_str!("terrain.wgsl"), include_str!("look.wgsl"), include_str!("look_terrain.wgsl"),
                                     include_str!("air_over.wgsl"), include_str!("air_cloud.wgsl"), include_str!("plants.wgsl"));
/// (engine wave 1) the air: the sky's table, the pass over the scene's image, the last pass with a pattern against bands (air.rs); the
/// particles seen through it
pub const AIR_WGSL: &str = concat!(include_str!("hdr.wgsl"), include_str!("air_over.wgsl"), include_str!("air_cloud.wgsl"), include_str!("air.wgsl"),
                                   include_str!("air_body.wgsl"), include_str!("air_trace.wgsl"));
pub const PARTICLES_AIR_WGSL: &str = concat!(include_str!("particles.wgsl"), include_str!("air_over.wgsl"), include_str!("particles_air.wgsl"));
#[cfg(not(target_arch = "wasm32"))]
pub const FS_SKY_SPV: &[u32] = spv::FS_SKY;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_AIR_SPV: &[u32] = spv::FS_AIR;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_COMPOSE_AIR_SPV: &[u32] = spv::FS_COMPOSE_AIR;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_FINAL_AIR_SPV: &[u32] = spv::FS_FINAL_AIR;
/// (GAME2, the region) the clouds' image (air_body.rs)
#[cfg(not(target_arch = "wasm32"))]
pub const FS_BODY_TRACE_SPV: &[u32] = spv::FS_BODY_TRACE;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_BODY_RESOLVE_SPV: &[u32] = spv::FS_BODY_RESOLVE;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_BODY_MOVED_SPV: &[u32] = spv::FS_BODY_MOVED;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_PARTICLE_AIR_SPV: &[u32] = spv::FS_PARTICLE_AIR;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_BLEND_LOOK_AIR_SPV: &[u32] = spv::FS_BLEND_LOOK_AIR;
/// (GAME2 wave 5) the anti-aliasing over time: what moved, the history, the sharpening (temporal.rs)
pub const TEMPORAL_WGSL: &str = concat!(include_str!("vertex.wgsl"), include_str!("temporal.wgsl"));
/// far_shadow.wgsl's entry points, and draw.wgsl's impostors seen from above
#[cfg(not(target_arch = "wasm32"))]
pub const VS_FAR_SPV: &[u32] = spv::VS_FAR;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_FAR_FIRST_SPV: &[u32] = spv::FS_FAR_FIRST;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_FAR_STEP_SPV: &[u32] = spv::FS_FAR_STEP;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_IMPOSTOR_FAR_SPV: &[u32] = spv::VS_IMPOSTOR_FAR;
/// plants.wgsl's entry points
#[cfg(not(target_arch = "wasm32"))]
pub const CS_PLANTS_SPV: &[u32] = spv::CS_PLANTS;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_PLANTS_END_SPV: &[u32] = spv::CS_PLANTS_END;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_PLANT_SPV: &[u32] = spv::VS_PLANT;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_PLANT_SPV: &[u32] = spv::FS_PLANT;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_PLANT_MOVED_SPV: &[u32] = spv::FS_PLANT_MOVED;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_PLANT_SPLIT_SPV: &[u32] = spv::FS_PLANT_SPLIT;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_PLANT_SPLIT_MOVED_SPV: &[u32] = spv::FS_PLANT_SPLIT_MOVED;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_PLANT_SHADOW_SPV: &[u32] = spv::VS_PLANT_SHADOW;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_PLANT_SHADOW_SPV: &[u32] = spv::FS_PLANT_SHADOW;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_MOTION_SPV: &[u32] = spv::VS_MOTION;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_MOTION_SPV: &[u32] = spv::FS_MOTION;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_RESOLVE_SPV: &[u32] = spv::FS_RESOLVE;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_SHARPEN_SPV: &[u32] = spv::FS_SHARPEN;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_LOOK_SPV: &[u32] = spv::FS_LOOK;
/// (GAME2 wave 4b) impostors: draw.wgsl's vertex shaders and fragment shaders, look.wgsl's of the picture of style 1
#[cfg(not(target_arch = "wasm32"))]
pub const VS_IMPOSTOR_SPV: &[u32] = spv::VS_IMPOSTOR;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_IMPOSTOR_SPV: &[u32] = spv::FS_IMPOSTOR;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_IMPOSTOR_SHADOW_SPV: &[u32] = spv::VS_IMPOSTOR_SHADOW;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_IMPOSTOR_SHADOW_SPV: &[u32] = spv::FS_IMPOSTOR_SHADOW;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_LOOK_IMPOSTOR_SPV: &[u32] = spv::FS_LOOK_IMPOSTOR;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_LOOK_SPLIT_IMPOSTOR_SPV: &[u32] = spv::FS_LOOK_SPLIT_IMPOSTOR;
/// (L2) look.wgsl's coverage of the impostors alone (their pass before the lit one)
#[cfg(not(target_arch = "wasm32"))]
pub const FS_LOOK_IMPOSTOR_COVER_SPV: &[u32] = spv::FS_LOOK_IMPOSTOR_COVER;
/// (GAME2, the region's woods) look.wgsl's coverage of MASK cards alone
#[cfg(not(target_arch = "wasm32"))]
pub const FS_LOOK_MASK_COVER_SPV: &[u32] = spv::FS_LOOK_MASK_COVER;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_LOOK_MASK_SPV: &[u32] = spv::FS_LOOK_MASK;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_LOOK_SPLIT_SPV: &[u32] = spv::FS_LOOK_SPLIT;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_LOOK_SPLIT_MASK_SPV: &[u32] = spv::FS_LOOK_SPLIT_MASK;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_BLEND_LOOK_SPV: &[u32] = spv::FS_BLEND_LOOK;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_TERRAIN_LOOK_SPV: &[u32] = spv::FS_TERRAIN_LOOK;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_TERRAIN_LOOK_SPLIT_SPV: &[u32] = spv::FS_TERRAIN_LOOK_SPLIT;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_TERRAIN_GROUND_SPV: &[u32] = spv::FS_TERRAIN_GROUND;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_TERRAIN_GROUND_SPLIT_SPV: &[u32] = spv::FS_TERRAIN_GROUND_SPLIT;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_HDR_SPV: &[u32] = spv::VS_HDR;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_AO_SPV: &[u32] = spv::FS_AO;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_AO_BLUR_SPV: &[u32] = spv::FS_AO_BLUR;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_COMPOSE_SPV: &[u32] = spv::FS_COMPOSE;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_DOWN0_SPV: &[u32] = spv::FS_DOWN0;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_DOWN_SPV: &[u32] = spv::FS_DOWN;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_UP_SPV: &[u32] = spv::FS_UP;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_FINAL_SPV: &[u32] = spv::FS_FINAL;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_HISTOGRAM_SPV: &[u32] = spv::CS_HISTOGRAM;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_EXPOSURE_SPV: &[u32] = spv::CS_EXPOSURE;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_TERRAIN_SPV: &[u32] = spv::VS_TERRAIN;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_TERRAIN_SPV: &[u32] = spv::FS_TERRAIN;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_TERRAIN_DEPTH_SPV: &[u32] = spv::VS_TERRAIN_DEPTH;
/// (engine wave 1) smoke, dust and fire: the puffs (smoke.rs), the making of their pictures (smoke_sheet.rs)
pub const SMOKE_WGSL: &str = concat!(include_str!("smoke.wgsl"), include_str!("air_over.wgsl"));
pub const SMOKE_SHEET_WGSL: &str = include_str!("smoke_sheet.wgsl");
/// (GAME2, the river) water (water.rs): it lies in the same air
pub const WATER_WGSL: &str = concat!(include_str!("hdr.wgsl"), include_str!("air_over.wgsl"), include_str!("air_cloud.wgsl"), include_str!("air.wgsl"),
                                     include_str!("air_body.wgsl"), include_str!("water.wgsl"));
#[cfg(not(target_arch = "wasm32"))]
pub const VS_WATER_SPV: &[u32] = spv::VS_WATER;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_WATER_SPV: &[u32] = spv::FS_WATER;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_WATER_MOVED_SPV: &[u32] = spv::FS_WATER_MOVED;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_WATER_COPY_SPV: &[u32] = spv::FS_WATER_COPY;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_UNDER_SPV: &[u32] = spv::FS_UNDER;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_RIPPLE_PUSH_SPV: &[u32] = spv::VS_RIPPLE_PUSH;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_RIPPLE_PUSH_SPV: &[u32] = spv::FS_RIPPLE_PUSH;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_RIPPLE_STEP_SPV: &[u32] = spv::FS_RIPPLE_STEP;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_SMOKE_SPV: &[u32] = spv::CS_SMOKE;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_WHOLE_SPV: &[u32] = spv::VS_WHOLE;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_DISTANCE_SPV: &[u32] = spv::FS_DISTANCE;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_PUFF_SPV: &[u32] = spv::VS_PUFF;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_PUFF_SPV: &[u32] = spv::FS_PUFF;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_OVER_SPV: &[u32] = spv::FS_OVER;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_MOVED_SPV: &[u32] = spv::FS_MOVED;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_SPARK_SPV: &[u32] = spv::VS_SPARK;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_SPARK_SPV: &[u32] = spv::FS_SPARK;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_NOISE_SPV: &[u32] = spv::CS_NOISE;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_FLOW_SPV: &[u32] = spv::CS_FLOW;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_DENSITY_SPV: &[u32] = spv::CS_DENSITY;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_SUM_SPV: &[u32] = spv::CS_SUM;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_PROJECT_SPV: &[u32] = spv::CS_PROJECT;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_MIP_SPV: &[u32] = spv::CS_MIP;
/// (GAME2 wave 2a) the skinning pass (skin.wgsl): its WGSL, and its entry point compiled
pub const SKIN_WGSL: &str = include_str!("skin.wgsl");
#[cfg(not(target_arch = "wasm32"))]
pub const CS_SKIN_SPV: &[u32] = spv::CS_SKIN;
#[cfg(not(target_arch = "wasm32"))]
pub const CULL_VM_SPV: &[u32] = spv::CULL_VM;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_FULL_SPV: &[u32] = spv::VS_FULL;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_OUTLINE_SPV: &[u32] = spv::FS_OUTLINE;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_FXAA_SPV: &[u32] = spv::FS_FXAA;
#[cfg(not(target_arch = "wasm32"))]
pub const CS_PARTICLES_SPV: &[u32] = spv::CS_PARTICLES;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_PARTICLE_SPV: &[u32] = spv::VS_PARTICLE;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_PARTICLE_SPV: &[u32] = spv::FS_PARTICLE;
#[cfg(not(target_arch = "wasm32"))]
pub const SORT_LOCAL_SPV: &[u32] = spv::SORT_LOCAL;
#[cfg(not(target_arch = "wasm32"))]
pub const SORT_GLOBAL_SPV: &[u32] = spv::SORT_GLOBAL;
/// (third review) the entry points of blocks.wgsl
#[cfg(not(target_arch = "wasm32"))]
pub const BLOCKS_COUNT_SPV: &[u32] = spv::BLOCKS_COUNT;
#[cfg(not(target_arch = "wasm32"))]
pub const BLOCKS_UP_SPV: &[u32] = spv::BLOCKS_UP;
#[cfg(not(target_arch = "wasm32"))]
pub const BLOCKS_TOP_SPV: &[u32] = spv::BLOCKS_TOP;
#[cfg(not(target_arch = "wasm32"))]
pub const BLOCKS_DOWN_SPV: &[u32] = spv::BLOCKS_DOWN;
#[cfg(not(target_arch = "wasm32"))]
pub const BLOCKS_ONE_SPV: &[u32] = spv::BLOCKS_ONE;
#[cfg(not(target_arch = "wasm32"))]
pub const BLOCKS_EXPAND_SPV: &[u32] = spv::BLOCKS_EXPAND;
/// (G7f) the blended instances' vertex and fragment shaders
#[cfg(not(target_arch = "wasm32"))]
pub const VS_BLEND_SPV: &[u32] = spv::VS_BLEND;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_BLEND_SPV: &[u32] = spv::FS_BLEND;
#[cfg(not(target_arch = "wasm32"))]
pub const CULL_SPV: &[u32] = spv::CULL;
#[cfg(not(target_arch = "wasm32"))]
pub const CULL_EARLY_SPV: &[u32] = spv::CULL_EARLY;
/// (G7f) the camera's culling without the occlusion test when the scene has blended instances
#[cfg(not(target_arch = "wasm32"))]
pub const CULL_BLEND_SPV: &[u32] = spv::CULL_BLEND;
#[cfg(not(target_arch = "wasm32"))]
pub const CULL_LATE_SPV: &[u32] = spv::CULL_LATE;
#[cfg(not(target_arch = "wasm32"))]
pub const HIZ_DEPTH_SPV: &[u32] = spv::HIZ_DEPTH;
#[cfg(not(target_arch = "wasm32"))]
pub const HIZ_DOWN_SPV: &[u32] = spv::HIZ_DOWN;
#[cfg(not(target_arch = "wasm32"))]
pub const SCATTER_SPV: &[u32] = spv::SCATTER;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_SPV: &[u32] = spv::VS;
/// the main pass's fragment shader of opaque lists (no discard); FS_MASK_SPV: that of MASK lists
#[cfg(not(target_arch = "wasm32"))]
pub const FS_SPV: &[u32] = spv::FS;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_MASK_SPV: &[u32] = spv::FS_MASK;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_DEPTH_SPV: &[u32] = spv::VS_DEPTH;
#[cfg(not(target_arch = "wasm32"))]
pub const VS_SHADOW_SPV: &[u32] = spv::VS_SHADOW;
#[cfg(not(target_arch = "wasm32"))]
pub const FS_SHADOW_SPV: &[u32] = spv::FS_SHADOW;

/// Renderer::new.  Made with `new` and changed field by field (it may grow)
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct RendererDesc {
    /// the format of the colour targets
    pub color: Format,
    /// frames the CPU may record ahead of the GPU (1 ..= FRAMES_MAX); G1 measured 2 to be enough
    pub frames_in_flight: usize,
    /// (G5e2) an 8-bit colour format without sRGB (Rgba8Unorm, Bgra8Unorm, Rg8Unorm, R8Unorm): the fragment shaders
    /// encode the colours to sRGB, by the definition, as an sRGB target's hardware does (true, the default: what a
    /// window's swapchain or a view of lib/ui shows).  false: the linear light as it is (tests that compare light, an
    /// app that encodes later).  sRGB formats are encoded by the hardware and float formats stay linear either way
    pub encode_srgb: bool,
    /// (GAME2 wave 3a) keep textures in BC7 (a byte a texel instead of four) when the device has BC textures
    /// (Features::texture_bc; Renderer::compressed_textures says whether it is so).  add_texture_levels then puts BC7 blocks
    /// up as they are; add_texture's texels are encoded on the CPU (img_dds's fast mode: slow for many textures, meant for
    /// a few made at run time).  false (the default): RGBA8 arrays, BC7 levels decoded on the CPU
    pub compressed_textures: bool,
}

impl RendererDesc {
    pub const fn new(color: Format) -> RendererDesc {
        RendererDesc { color, frames_in_flight: 2, encode_srgb: true, compressed_textures: false }
    }

    /// the fragment shaders encode sRGB with this description: encode_srgb and an 8-bit format without sRGB
    pub const fn encodes_srgb(&self) -> bool {
        self.encode_srgb && matches!(self.color, Format::Rgba8Unorm | Format::Bgra8Unorm | Format::Rg8Unorm | Format::R8Unorm)
    }
}

/// (G5e2) a linear colour as sRGB's code values (0 ..= 1; alpha as it is), by the definition as draw.wgsl's srgb_encode
fn srgb_clear(c: [f32; 4]) -> [f32; 4] {
    let e = |v: f32| {
        let v = (v as f64).clamp(0.0, 1.0);
        (if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * math::pow(v, 1.0 / 2.4) - 0.055 }) as f32
    };
    [e(c[0]), e(c[1]), e(c[2]), c[3]]
}

/// a mesh's data: one normal and one uv per position, three indices per triangle, counter-clockwise from
/// outside.  Copied into the pools (a vertex is 32 bytes, or 16: CompactVertices; 16-bit indices up to 65536 vertices, of which
/// the GPU is fond); the renderer keeps no copy.
#[derive(Clone, Copy, Debug)]
pub struct MeshData<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub uvs: &'a [[f32; 2]],
    pub indices: &'a [u32],
}

/// a mesh of a Renderer.  (G7f) The low 24 bits are its place in the renderer's tables, the high 8 bits how often that
/// place was used before (Renderer::remove_mesh): the id of a removed mesh stays invalid.  A renderer that removes nothing
/// numbers its meshes 0, 1, 2, ...
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshId(pub u32);

/// (G5d) a detail level of a mesh (Renderer::set_lods): an instance whose bounding sphere's projected diameter is less
/// than `below` of the view's height is drawn with `mesh` instead; None: not drawn at all (contribution culling)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lod {
    pub mesh: Option<MeshId>,
    pub below: f32,
}

/// a material of a Renderer.  (G7f) As MeshId: a place and how often it was used before (Renderer::remove_material)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialId(pub u32);

/// (GAME2 foundation round, S35) in which views of a scene a mesh's instances are drawn (Renderer::set_mesh_views): the camera's, and
/// as a caster of the sun's shadow each cascade's, the nearest first
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshViews {
    pub camera: bool,
    pub cascades: [bool; CASCADES_MAX],
}

impl MeshViews {
    pub const ALL: MeshViews = MeshViews { camera: true, cascades: [true; CASCADES_MAX] };
}

/// how a material's alpha is drawn, and so the lists and pipelines its instances take (docs/RENDER3D.md "Listen je
/// Alpha-Modus"; Material::alpha_class, MaterialDesc::alpha_class)
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlphaClass {
    /// nothing is dropped: pipelines without a discard (the early depth test stays theirs)
    Opaque,
    /// glTF's MASK: fragments whose alpha is below the cutoff are dropped
    Mask,
    /// (G7f) glTF's BLEND (MaterialDesc::blend): drawn after the others, sorted back to front per instance, blended
    /// (premultiplied alpha), the depth tested and not written; no shadows, not in the occlusion test's pyramid
    Blend,
}

/// how many alpha classes there are (the lists of a mesh and side)
pub(crate) const ALPHA_CLASSES: usize = 3;

impl AlphaClass {
    /// the classes whose lists are drawn list by list, in the order of their pipelines and draw records (Blend's
    /// instances are drawn by one draw of their own, sorted)
    pub(crate) const LISTED: [AlphaClass; 2] = [AlphaClass::Opaque, AlphaClass::Mask];

    pub(crate) const fn index(self) -> usize {
        match self {
            AlphaClass::Opaque => 0,
            AlphaClass::Mask => 1,
            AlphaClass::Blend => 2,
        }
    }

    /// of a material row (its flags word, then its alpha_cutoff word: negative for opaque)
    fn of_words(w: &[u32; MATERIAL_WORDS]) -> AlphaClass {
        if w[FLAGS_WORD] & FLAG_BLEND != 0 {
            AlphaClass::Blend
        } else if f32::from_bits(w[11]) >= 0.0 {
            AlphaClass::Mask
        } else {
            AlphaClass::Opaque
        }
    }
}

/// (G7f) a row of the table's word of flags (draw.wgsl Material::flags): blended, double-sided, the cartoon look (its
/// word follows: Toon::word)
const FLAGS_WORD: usize = 17;
/// (GAME2 L2) the word of a material row where its five textures' words begin (MaterialDesc::words: base colour, metallic-
/// roughness, normal, occlusion, emissive, as the slots of its `textures`)
const TEXTURE_WORDS: usize = 12;
const FLAG_BLEND: u32 = 1;
const FLAG_DOUBLE: u32 = 2;
const FLAG_TOON: u32 = 4;
/// (GAME2, the region's woods) MaterialDesc::leaves (look.wgsl LEAVES), its values' word
const FLAG_LEAVES: u32 = 16;
/// (GAME2, the region's houses) MaterialDesc::rooms (look.wgsl ROOMS); the first row of a family (Renderer::add_material_family, look.wgsl FAMILY)
const FLAG_ROOMS: u32 = 32;
const FLAG_FAMILY: u32 = 64;
const FLAG_STOREYS: u32 = 128;
const LEAVES_WORD: usize = 19;
const TOON_WORD: usize = 18;

/// (G7f) the cartoon look of a material (MaterialDesc::toon; docs/RENDER3D.md "Cartoon-Material"): flat colours, the sun's
/// and the lights' n.l in bands, a flat ambient light, a light rim on the silhouette.  Metallic, roughness and the
/// metallic-roughness texture are not used; the base colour (with its texture), the normal map, occlusion (on the ambient
/// light), emission, MASK, BLEND and double-sided work as for PBR.  Made with `new` and changed field by field (it may
/// grow).  The values go to the GPU in bytes: softness, rim and rim_width in steps of 1/255
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Toon {
    /// 1 ..= 16 levels of light: 0, 1 / (bands - 1), ..., 1 of the light's colour (the first step at the terminator n.l =
    /// 0, the others evenly up to n.l = 1); 1: no shading at all, the base colour under the full light
    pub bands: u32,
    /// 0 ..= 1: how soft a step is (0 hard; 1 a whole band wide)
    pub softness: f32,
    /// 0 ..= 1: how bright the rim is (its colour is the light a white surface facing the sun gets)
    pub rim: f32,
    /// 0 ..= 1: where the rim begins, as 1 - n.v (0: no rim)
    pub rim_width: f32,
}

impl Toon {
    /// `bands` levels, hard steps, no rim
    pub const fn new(bands: u32) -> Toon {
        Toon { bands, softness: 0.0, rim: 0.0, rim_width: 0.0 }
    }

    /// the material row's word: bands, softness, rim, rim_width a byte each (Invalid out of range)
    fn word(&self) -> Result<u32> {
        let unit = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
        if !((1..=16).contains(&self.bands) && unit(self.softness) && unit(self.rim) && unit(self.rim_width)) {
            return Err(GpuError::Invalid("Toon: 1 ..= 16 bands, softness, rim and rim_width 0 ..= 1"));
        }
        let b = |v: f32| (v * 255.0 + 0.5) as u32;
        Ok(self.bands | b(self.softness) << 8 | b(self.rim) << 16 | b(self.rim_width) << 24)
    }
}

/// (GAME2, the region's woods) the look of leaves on cards (MaterialDesc::leaves; scenes with look.wgsl's pipelines, the others draw them as any
/// material): both sides of a face are lit with the normal the mesh gives (a crown's outside, not the card's), the sun behind it shines through,
/// nothing shines.  Whole numbers in u darken: a card whose u runs from k to k + 1 (the texture repeats) has k steps less light, deep in a crown.
/// An impostor drawn with such a material takes its base colour as a tint (tints_impostor; others: none).  Made with `new`, changed field by field (it may
/// grow); the values go to the GPU in steps of 1/255.
///
/// `cards`: the mesh is made of cards that thin out with the distance (draw.wgsl leaf_card).  Each card has four vertices of its own, one after the
/// other round it, corner 0 to 3; its u is depth (0 ..= 7, whole) + 8 * corner + the texture's u (0 .. 1, never 0 itself), its v turn (0 ..= 63, whole: which
/// goes when, the highest first) + the texture's v.  As long as a card's diagonal is larger than 1 / CARD_FULL of half the view's height all are there;
/// farther away the share of them falls with that size down to CARD_LEAST, each growing and shrinking about its own middle, and those that are left grow by
/// share ^ -CARD_GROW.  A level with fewer indices (Renderer::add_mesh_level) may leave out the turns above `card_share` of its threshold: nothing is seen of
/// the change
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Leaves {
    /// 0 ..= 1: the share of the sun's light that goes through
    pub through: f32,
    /// 0 ..= 1: how much darker each whole number in u is
    pub step: f32,
    /// an impostor its instance has become takes the base colour as a tint (false: its picture has that colour already)
    pub tints_impostor: bool,
    /// the mesh's cards thin out with the distance (above)
    pub cards: bool,
}

impl Leaves {
    /// (as draw.wgsl has them)
    pub const CARD_FULL: f32 = 16.0;
    pub const CARD_LEAST: f32 = 0.45;
    pub const CARD_GROW: f32 = 0.50;

    pub const fn new(through: f32, step: f32) -> Leaves {
        Leaves { through, step, tints_impostor: true, cards: false }
    }

    /// the share of a mesh's cards that are there where a card's diagonal is `size` of half the view's height
    pub fn card_share(size: f32) -> f32 {
        (size * Leaves::CARD_FULL).clamp(Leaves::CARD_LEAST, 1.0)
    }

    /// how large a card of this turn (0 ..= 63) is against itself where this share of them is there (0: gone)
    pub fn card_size(turn: u32, share: f32) -> f32 {
        let s = share * 1.12;
        let there = ((s - (turn as f32 + 0.5) / 64.0) / 0.12).clamp(0.0, 1.0);
        // (what all of them cover together, those that are just going included)
        let new = ((s - 1.0) / 0.12).clamp(0.0, 1.0);
        let all = s - 0.12 + 0.04 * (1.0 - new * new * new);
        there * math::exp(-Leaves::CARD_GROW as f64 * math::ln(all.max(1e-6) as f64)) as f32
    }

    fn word(&self) -> Result<u32> {
        let unit = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
        if !(unit(self.through) && unit(self.step)) {
            return Err(GpuError::Invalid("Leaves: through and step 0 ..= 1"));
        }
        let b = |v: f32| (v * 255.0 + 0.5) as u32;
        Ok(b(self.through) | b(self.step) << 8 | (self.tints_impostor as u32) << 16 | (self.cards as u32) << 17)
    }

    fn of_word(w: u32) -> Leaves {
        let unit = |s: u32| (w >> s & 255) as f32 / 255.0;
        Leaves { through: unit(0), step: unit(8), tints_impostor: w >> 16 & 1 == 1, cards: w >> 17 & 1 == 1 }
    }
}

/// the bounding sphere of points: around the middle of their box, as far as the farthest
fn sphere<'a>(points: impl Iterator<Item = &'a [f32; 3]> + Clone) -> ([f64; 3], f64) {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in points.clone() {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k] as f64);
            hi[k] = hi[k].max(p[k] as f64);
        }
    }
    let center = [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), 0.5 * (lo[2] + hi[2])];
    let mut r2 = 0.0f64;
    for p in points {
        let d = math::sub([p[0] as f64, p[1] as f64, p[2] as f64], center);
        r2 = r2.max(math::dot(d, d));
    }
    (center, math::sqrt(r2))
}

/// where a mesh lies in the pools, and its bounding sphere in its own coordinates
#[derive(Clone, Copy, Debug)]
pub struct MeshInfo {
    pub first_index: u32,
    pub indices: u32,
    /// what a draw adds to each index: the place in the vertices' pool in vertices of 32 bytes; of a mesh of 16 bytes a vertex
    /// (Renderer::add_compact_mesh, is_compact) in those, with the form's number in bits 28 to 30
    pub base_vertex: u32,
    pub vertices: u32,
    /// its indices are 32 bits wide: more than 65536 vertices (a level that shares them: an index beyond 65535)
    pub wide: bool,
    pub center: [f64; 3],
    pub radius: f64,
}

/// a row of the material table: glTF's metallic-roughness material, shaded as glTF 2.0 Appendix B says (G5c;
/// draw.wgsl).  Fragments whose alpha is below alpha_cutoff are dropped.  What reaches the target is opaque
/// (alpha 1)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    /// linear rgb and alpha (the texture's sRGB is decoded first)
    pub base_color: [f32; 4],
    /// 0 ..= 1 (clamped in the shader, after the texture)
    pub metallic: f32,
    pub roughness: f32,
    /// linear radiance (before the exposure)
    pub emissive: [f32; 3],
    pub base_color_texture: Option<TextureRef>,
    /// linear: roughness in g, metallic in b (times the factors)
    pub metallic_roughness_texture: Option<TextureRef>,
    /// linear, glTF's tangent space (+y up in the image); the tangent frame comes from the derivatives
    /// (docs/RENDER3D.md: how that differs from MikkTSpace); scale multiplies x and y
    pub normal_texture: Option<TextureRef>,
    pub normal_scale: f32,
    /// linear, r: how much of the ambient (indirect) light reaches the surface, 1 + strength (r - 1)
    pub occlusion_texture: Option<TextureRef>,
    pub occlusion_strength: f32,
    /// sRGB, times emissive
    pub emissive_texture: Option<TextureRef>,
    /// glTF's alpha mode MASK: fragments whose alpha is below it are not drawn (None: opaque).  It decides the
    /// alpha class: an instance of a MASK material is in a list of MASK instances, drawn by pipelines with a discard
    pub alpha_cutoff: Option<f32>,
}

impl Material {
    /// a dull material of one colour
    pub const fn color(r: f32, g: f32, b: f32) -> Material {
        Material { base_color: [r, g, b, 1.0], metallic: 0.0, roughness: 1.0, emissive: [0.0; 3], base_color_texture: None,
                   metallic_roughness_texture: None, normal_texture: None, normal_scale: 1.0, occlusion_texture: None,
                   occlusion_strength: 1.0, emissive_texture: None, alpha_cutoff: None }
    }

    /// a dull material of a texture (white times the texture)
    pub const fn textured(t: TextureRef) -> Material {
        let mut m = Material::color(1.0, 1.0, 1.0);
        m.base_color_texture = Some(t);
        m
    }

    /// the lists and pipelines its instances take: Mask with an alpha_cutoff, else Opaque (blended: MaterialDesc)
    pub const fn alpha_class(&self) -> AlphaClass {
        if self.alpha_cutoff.is_some() { AlphaClass::Mask } else { AlphaClass::Opaque }
    }
}

/// (G7f) a material with what a Material cannot hold (it is not #[non_exhaustive], a field more would break code that
/// writes all of them): glTF's alpha mode BLEND and doubleSided.  Made with `new` (or `from` a Material) and changed field
/// by field (it may grow); Renderer::add_material_desc, set_material_desc.  Renderer::add_material(m) is
/// add_material_desc(&MaterialDesc::new(m))
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct MaterialDesc {
    pub material: Material,
    /// glTF's BLEND: the instances are drawn after the opaque and MASK ones, sorted back to front per instance (by the
    /// distance of their bounding sphere's centre from the eye), over what is there: the shader multiplies its colour by
    /// the base colour's alpha (times the texture's), blended as premultiplied alpha (One, OneMinusSrcAlpha), in the
    /// target's code values; the depth is tested, not written.  They cast no shadows and hide nothing from the occlusion
    /// test.  Not together with an alpha_cutoff (Invalid)
    pub blend: bool,
    /// glTF's doubleSided: back faces are not culled; they are lit with their normal turned round (the whole shading
    /// normal, as the glTF sample viewer turns the tangent frame).  Both sides cast shadows (every material does)
    pub double_sided: bool,
    /// (G7f) the cartoon look in place of glTF's BRDF (None: PBR)
    pub toon: Option<Toon>,
    /// (GAME2 wave 2b) detail textures at a finer scale, fading with distance (look.rs Detail; drawn by scenes with look.wgsl's
    /// pipelines, which a renderer with such a material gives every scene)
    pub detail: Option<look::Detail>,
    /// (GAME2, the region's woods) leaves on cards (None: a surface like any other).  Not together with `toon` (Invalid)
    pub leaves: Option<Leaves>,
    /// (GAME2, the region's houses) windows with rooms behind their panes (None: a surface like any other).  Opaque alone, not together with `toon`,
    /// `leaves` or `detail` (Invalid)
    pub rooms: Option<Rooms>,
}

/// (GAME2, the region's houses) windows on upright faces, and the rooms one sees through them without a triangle of theirs (docs/RENDER3D.md "Fenster mit
/// Räumen"; look.wgsl `room_seen`, drawn by scenes with a sky light).  The material's base texture is a sheet of `cells` windows, each a cell: the frame
/// with its bars, premultiplied by its alpha, which says how solid it is (0: a pane); its normal map gives the frame its edges.  `inside` is a sheet of
/// 8 x 8 tiles, premultiplied: what hangs behind a pane (row 0), walls of dwellings (1) and of other rooms (2), what stands in dwellings (3) and in others
/// (6), walls of shops (4) and their windows' goods (5).
///
/// What a window is, its corners say: the whole parts of their uv plus 1 its breadth and height in sixteenths of a metre, the length of their normals less 1
/// its number (`Rooms::code`).  The emission is what a lamp in a room gives
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rooms {
    pub inside: TextureRef,
    /// 1 ..= 64 cells across and down
    pub cells: [u32; 2],
    /// no single windows but a picture of whole storeys for the distance: opaque, its panes (alpha 0) dark and with the sky in them, no rooms; its normals
    /// and uv say nothing.  Else the material is of the MASK class (nothing of it is dropped: its lists are apart from the walls', whose shader stays small)
    pub storeys: bool,
    /// what the years leave on the walls of a storey's picture (as Detail::weather)
    pub weather: Option<Weather>,
}

impl Rooms {
    /// the length of the normals of a window: its seed (what hangs and stands there, how large the room is), the kind of room (0 a dwelling; 1 ..= 5 others,
    /// their tiles are column `kind` of rows 2 and 6: a kitchen, stairs, an office, a classroom, 5 a large hall; 6 ..= 11 shops, columns 0 ..= 5 of rows 4 and
    /// 5; 14 a church, 15 an empty room: columns 6 and 7 of rows 2 and 6), whether a lamp is on, which tile of row 0 hangs behind the pane
    pub fn code(seed: u8, kind: u8, lamp: bool, cloth: Option<u8>) -> f32 {
        (seed as u32 | (kind as u32 & 15) << 8 | (lamp as u32) << 12 | 1 << 13 | cloth.map_or(1 << 17, |c| (c as u32 & 7) << 14)) as f32 + 1.0
    }

    /// the whole part of uv for a length in metres (up to 4)
    pub fn metres(m: f32) -> f32 {
        ((m * 16.0 + 0.5) as i32 - 1).clamp(0, 63) as f32
    }
}

/// (GAME2, the region's houses) how long the normals of a mesh are for the k-th material of a family (Renderer::add_material_family; k up to 30)
pub fn family_normal(k: u32) -> f32 {
    f32::from_bits((127 + 2 * k.min(30)) << 23)
}

impl MaterialDesc {
    pub const fn new(material: Material) -> MaterialDesc {
        MaterialDesc { material, blend: false, double_sided: false, toon: None, detail: None, leaves: None, rooms: None }
    }

    /// the lists and pipelines its instances take: Blend when blended, else the Material's
    pub const fn alpha_class(&self) -> AlphaClass {
        if self.blend {
            AlphaClass::Blend
        } else if matches!(self.rooms, Some(Rooms { storeys: false, .. })) {
            AlphaClass::Mask
        } else {
            self.material.alpha_class()
        }
    }

    /// the 80 bytes of draw.wgsl's Material
    fn words(&self, t: &texture::Textures) -> Result<[u32; MATERIAL_WORDS]> {
        let m = &self.material;
        let b = |v: f32| v.to_bits();
        let (c, e) = (m.base_color, m.emissive);
        let cutoff = match m.alpha_cutoff {
            Some(_) if self.blend => return Err(GpuError::Invalid("MaterialDesc: a blended material has no alpha_cutoff (glTF: alphaCutoff is MASK's)")),
            Some(v) if v.is_finite() && v >= 0.0 => v,
            Some(_) => return Err(GpuError::Invalid("Material: alpha_cutoff must be finite and not negative")),
            None if matches!(self.rooms, Some(Rooms { storeys: false, .. })) => 0.0,
            None => -1.0,
        };
        let toon = match &self.toon {
            Some(k) => k.word()?,
            None => 0,
        };
        let leaves = match &self.leaves {
            Some(_) if self.toon.is_some() => return Err(GpuError::Invalid("MaterialDesc: leaves and the cartoon look are two looks")),
            Some(l) => l.word()?,
            None => 0,
        };
        if let Some(k) = &self.rooms {
            if self.toon.is_some() || self.leaves.is_some() || self.detail.is_some() || self.blend || m.alpha_cutoff.is_some() || self.double_sided {
                return Err(GpuError::Invalid("MaterialDesc: rooms are opaque, single-sided and without another look or detail textures"));
            }
            if k.cells.iter().any(|c| !(1..=64).contains(c)) {
                return Err(GpuError::Invalid("Rooms: 1 ..= 64 cells across and down"));
            }
        }
        let flags = if self.blend { FLAG_BLEND } else { 0 } | if self.double_sided { FLAG_DOUBLE } else { 0 } | if self.toon.is_some() { FLAG_TOON } else { 0 }
            | if self.detail.is_some() { look::FLAG_DETAIL } else { 0 } | if self.leaves.is_some() { FLAG_LEAVES } else { 0 } | match &self.rooms { Some(k) => if k.storeys { FLAG_STOREYS } else { FLAG_ROOMS }, None => 0 };
        // (GAME2 wave 2b) the detail's values and textures (look.rs keeps its row)
        if let Some(d) = &self.detail {
            d.words(t)?;
        }
        Ok([b(c[0]), b(c[1]), b(c[2]), b(c[3]), b(e[0]), b(e[1]), b(e[2]), b(m.metallic), b(m.roughness), b(m.normal_scale),
            b(m.occlusion_strength), b(cutoff), t.word(&m.base_color_texture)?, t.word(&m.metallic_roughness_texture)?,
            t.word(&m.normal_texture)?, t.word(&m.occlusion_texture)?, t.word(&m.emissive_texture)?, flags, toon, leaves])
    }

    /// its row in the detail table (look.rs): of a material with rooms their sheet and its cells
    fn second_row(&self) -> Option<look::Detail> {
        self.rooms.map(|k| look::Detail { albedo: Some(k.inside), strength: k.cells[1] as f32 / 64.0, fade: [0.0, 0.001], weather: k.weather, ..look::Detail::new(k.cells[0] as f32) }).or(self.detail)
    }

    /// the textures it names (u32::MAX: none), for their counts of users
    fn textures(&self) -> [u32; 5] {
        let m = &self.material;
        let id = |t: &Option<TextureRef>| t.map_or(u32::MAX, |t| t.texture.0);
        [id(&m.base_color_texture), id(&m.metallic_roughness_texture), id(&m.normal_texture), id(&m.occlusion_texture), id(&m.emissive_texture)]
    }
}

impl From<Material> for MaterialDesc {
    fn from(m: Material) -> MaterialDesc {
        MaterialDesc::new(m)
    }
}

/// (G7f) what decides a material's lists: its alpha class and whether it is double-sided
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kindof {
    pub(crate) class: AlphaClass,
    pub(crate) double: bool,
}

impl Kindof {
    fn of_words(w: &[u32; MATERIAL_WORDS]) -> Kindof {
        Kindof { class: AlphaClass::of_words(w), double: w[FLAGS_WORD] & FLAG_DOUBLE != 0 }
    }
}

/// (G7f) a pool of the meshes: the vertices, 16-bit or 32-bit indices
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PoolOf {
    Vertices,
    Indices16,
    Indices32,
}

/// the pipelines of one colour format, the mesh pools and the material table of one device
pub struct Renderer {
    pub(crate) dev: Device,
    /// how long it waits for the GPU where it has to
    pub(crate) patience: Patience,
    pub(crate) desc: RendererDesc,
    /// level Voll: one multi-draw for all lists; else one indirect draw per list
    pub(crate) multi: bool,
    pub(crate) max_instances: u32,
    /// (third review) the most blocks of blended instances when more than one per instance (16 MiB, or what a binding and a
    /// dispatch reach)
    pub(crate) max_blocks: u64,
    cull: ComputePipeline,
    /// (G7f) the camera's without the occlusion test when there are blended instances (it collects them)
    cull_blend: ComputePipeline,
    /// (G5d) the occlusion test's two phases (cull.wgsl) and the pyramid between them (hiz.rs)
    cull_early: ComputePipeline,
    cull_late: ComputePipeline,
    /// (G7f) the viewmodel's view (main_vm)
    cull_vm: ComputePipeline,
    /// (L1, set_mesh_stress) meshes added from now on have every triangle cut into 4^stress
    stress: u32,
    /// (G7f) outlines, FXAA, particles (post.rs), and per depth attachment the outline's group and FXAA's image
    pub(crate) post: post::Post,
    post_nodes: core::cell::OnceCell<alloc::boxed::Box<post::Node>>,
    hiz_maker: hiz::Maker,
    /// a pyramid per depth attachment seen lately, and the records counted (when each was last used)
    hiz: core::cell::OnceCell<alloc::boxed::Box<hiz::Node>>,
    hiz_clock: Cell<u64>,
    scatter: ComputePipeline,
    /// per listed alpha class (fs without a discard, fs_mask with one): front faces counter-clockwise, and clockwise for
    /// the lists of mirrored instances
    draw: [[RenderPipeline; 2]; 2],
    /// (G7f) the same for double-sided materials (no culling, DOUBLE_SIDED), made with the first such material
    draw_double: Option<[[RenderPipeline; 2]; 2]>,
    /// (G7f) the blended instances: their draw (vs_blend, fs_blend; made with the first blended material), its layout
    /// and group 0's, the sort (sort.wgsl) and its group's layout
    blend: Option<RenderPipeline>,
    blend_pl: PipelineLayout,
    pub(crate) blend_layout: BindGroupLayout,
    sort_local: ComputePipeline,
    sort_global: ComputePipeline,
    pub(crate) sort_layout: BindGroupLayout,
    /// (third review) their blocks (blocks.wgsl: count, up, top, down, one; expand) and the layouts of their groups
    blocks: [ComputePipeline; 5],
    blocks_expand: ComputePipeline,
    pub(crate) blocks_layout: BindGroupLayout,
    pub(crate) expand_layout: BindGroupLayout,
    /// the shader modules, for the pipelines made later
    md: Modules,
    /// (G5c) the shadow passes: depth only (opaque casters; MASK casters without set_shadow_mask, full shadows), or with
    /// fs_shadow (MASK casters, their holes)
    shadow_depth: RenderPipeline,
    shadow_mask: RenderPipeline,
    mask_in_shadow: bool,
    /// (GAME2 wave 4b) impostors: the main pass's pipeline (draw.wgsl's fs_impostor; look.rs has those of its variants), the
    /// cascades'; per mesh slot whether it is an impostor, and its two textures
    imp_draw: RenderPipeline,
    imp_shadow: RenderPipeline,
    /// (GAME2 engine wave 1) the depth passes' layout, for the far shadows' pipeline of impostors
    shadow_pl: PipelineLayout,
    pub(crate) imp: Vec<bool>,
    imp_tex: Vec<Option<(TextureId, TextureId)>>,
    pub(crate) shadow: shadow::ShadowMap,
    /// (engine wave 1) smoke, dust and fire (smoke.rs), made with the first scene that has some
    pub(crate) smoke: smoke::RendererSmoke,
    /// (G5c) the environment as the GPU holds it, None before set_environment
    pub(crate) env: Option<Environment>,
    pub(crate) textures: texture::Textures,
    pub(crate) cull_layout: BindGroupLayout,
    pub(crate) scatter_layout: BindGroupLayout,
    pub(crate) draw_layout: BindGroupLayout,
    /// the main pass's pipeline layout (G7f: for the double-sided pipelines made later)
    draw_pl: PipelineLayout,
    pub(crate) vertices: Pool,
    /// 16-bit indices as long as a mesh's vertices allow it (they are relative to its base vertex): on the
    /// RTX 2070 SUPER a draw of 32-bit indices takes a third to a half longer (docs/RENDER3D.md).  (G7f) Storage too: the
    /// blended instances' vertex shader reads them
    pub(crate) indices16: Pool,
    pub(crate) indices32: Pool,
    /// per slot of a mesh (store.rs; a removed mesh's entries stay until the slot is used again)
    pub(crate) meshes: Vec<MeshInfo>,
    /// (G7f) the meshes' ids; per slot the indices it holds in its pool (16-bit ones padded to an even count)
    pub(crate) mesh_ids: Ids,
    index_room: Vec<u32>,
    /// (G7f) per slot: how many live meshes take it as a detail level
    lod_users: Vec<u32>,
    /// (game 2's model list) where levels share a mesh's vertices (add_mesh_level): by the first vertex, how many meshes
    /// beyond the first hold the range; it comes free with the last of them
    vertex_users: BTreeMap<u32, u32>,
    /// (G7f) the ranges of removed meshes (pool, first, count) with a submission after their removal: frames in flight
    /// may still read them, so they come free once it is done (Queue::write_buffer puts no barrier before its copies).
    /// The last such submission with the records and meshes counted then (no record and no new mesh since: no frame can
    /// have drawn a mesh since and no upload is pending, the same submission serves the next removal)
    fenced: Vec<(SubmitId, Vec<(PoolOf, u32, u32)>)>,
    stamp: Option<(SubmitId, u64, u64)>,
    records: Cell<u64>,
    uploads: u64,
    /// (game 2, the region) indices that become 0 with the next frame (blank_indices): 32 bits wide, the first one in its pool, how many
    blanks: Cell<Vec<(bool, u32, u32)>>,
    /// (G7f) counts removals of meshes, materials and textures (a scene prepared before one may not record)
    pub(crate) removals: u32,
    /// (G5d) per mesh: its detail levels, the sphere culling takes (its own, grown to hold its levels)
    pub(crate) lods: Vec<Vec<Lod>>,
    pub(crate) bounds: Vec<([f64; 3], f64)>,
    /// (GAME2 before wave 5, S32) the slots of meshes whose draw records or detail levels changed (a new mesh in an old slot,
    /// set_lods), in order; those before mesh_log_at are forgotten (a scene that has not seen them works out every list anew)
    pub(crate) mesh_log: Vec<u32>,
    pub(crate) mesh_log_at: u64,
    /// (GAME2 foundation round, S35) per slot of a mesh the views it is left out of (bits 0 to 3 the cascades, 4 the camera:
    /// set_mesh_views); counts the changes
    pub(crate) views: Vec<u8>,
    /// (GAME2, the region's trees) per slot the mesh's own band of the cross-fade in sixteenths (set_lod_band); whether any ever had one
    pub(crate) lod_bands: Vec<u8>,
    pub(crate) banded: bool,
    pub(crate) views_gen: u64,
    /// (GAME2 engine wave 1) counts the changes of VIEWS_FAR alone; the numbers given to scenes with far shadows
    pub(crate) far_gen: u64,
    /// (GAME2, the region's woods) the slots of the last of them (the last entry is far_gen's)
    pub(crate) far_log: Vec<u32>,
    pub(crate) far_ids: u64,
    /// per slot of a material: its row, (G7f) its id, the textures it names
    materials: Vec<[u32; MATERIAL_WORDS]>,
    material_ids: Ids,
    material_tex: Vec<[u32; 5]>,
    /// counts set_material calls that moved a material to another alpha class or side (scenes move its instances)
    pub(crate) class_gen: u32,
    pub(crate) counts: Arc<Counts>,
    pub(crate) material_buf: Buffer,
    /// counts the material and vertex buffers (a scene's bindings follow)
    pub(crate) bindings_gen: u32,
    material_cap: u32,
    material_dirty: Option<(u32, u32)>,
    /// the rows that changed (buffer, first byte, bytes), for the next frame's commands
    material_up: Option<(Buffer, u64, u64)>,
    material_up_done: Cell<bool>,
    depth: Option<Texture>,
    depth_used: Cell<bool>,
    /// (GAME2 wave 1c) the terrains' layout and pipelines, made with the first terrain
    pub(crate) terrain: Option<alloc::boxed::Box<terrain::Pipelines>>,
    /// (GAME2 wave 2a) skinned and posed meshes, the skinning pass (skin.rs)
    pub(crate) skins: scene::skin::Skins,
    /// (GAME2 wave 2b) the detail table, the pipelines of look.wgsl and hdr.wgsl, the images of scenes in linear light
    pub(crate) look: look::RendererLook,
    /// (GAME2 engine wave 1) the plants' pipelines, made with the first ones
    pub(crate) plants: Option<alloc::boxed::Box<plants::Pipelines>>,
}

struct Modules {
    cull: ShaderModule,
    cull_blend: ShaderModule,
    cull_early: ShaderModule,
    cull_late: ShaderModule,
    hiz_depth: ShaderModule,
    hiz_down: ShaderModule,
    scatter: ShaderModule,
    vs: ShaderModule,
    fs: ShaderModule,
    fs_mask: ShaderModule,
    vs_depth: ShaderModule,
    vs_shadow: ShaderModule,
    fs_shadow: ShaderModule,
    vs_blend: ShaderModule,
    fs_blend: ShaderModule,
    sort_local: ShaderModule,
    sort_global: ShaderModule,
    /// blocks.wgsl: count, up, top, down, one, expand
    blocks: [ShaderModule; 6],
    cull_vm: ShaderModule,
    post: post::PostModules,
    /// (GAME2 wave 4b) impostors: vs_impostor, fs_impostor, vs_impostor_shadow, fs_impostor_shadow
    imp: [ShaderModule; 4],
}

#[cfg(not(target_arch = "wasm32"))]
fn modules(dev: &Device) -> Result<Modules> {
    let m = |w: &[u32]| ShaderModule::from_spirv(dev, w);
    let post = post::PostModules { vs_full: m(VS_FULL_SPV)?, fs_outline: m(FS_OUTLINE_SPV)?, fs_fxaa: m(FS_FXAA_SPV)?, cs_particles: m(CS_PARTICLES_SPV)?,
                                   vs_particle: m(VS_PARTICLE_SPV)?, fs_particle: m(FS_PARTICLE_SPV)? };
    Ok(Modules { cull: m(CULL_SPV)?, cull_blend: m(CULL_BLEND_SPV)?, cull_early: m(CULL_EARLY_SPV)?, cull_late: m(CULL_LATE_SPV)?, hiz_depth: m(HIZ_DEPTH_SPV)?, hiz_down: m(HIZ_DOWN_SPV)?,
                 scatter: m(SCATTER_SPV)?, vs: m(VS_SPV)?, fs: m(FS_SPV)?, fs_mask: m(FS_MASK_SPV)?, vs_depth: m(VS_DEPTH_SPV)?, vs_shadow: m(VS_SHADOW_SPV)?,
                 fs_shadow: m(FS_SHADOW_SPV)?, vs_blend: m(VS_BLEND_SPV)?, fs_blend: m(FS_BLEND_SPV)?, sort_local: m(SORT_LOCAL_SPV)?, sort_global: m(SORT_GLOBAL_SPV)?,
                 blocks: [m(BLOCKS_COUNT_SPV)?, m(BLOCKS_UP_SPV)?, m(BLOCKS_TOP_SPV)?, m(BLOCKS_DOWN_SPV)?, m(BLOCKS_ONE_SPV)?, m(BLOCKS_EXPAND_SPV)?], cull_vm: m(CULL_VM_SPV)?, post,
                 imp: [m(VS_IMPOSTOR_SPV)?, m(FS_IMPOSTOR_SPV)?, m(VS_IMPOSTOR_SHADOW_SPV)?, m(FS_IMPOSTOR_SHADOW_SPV)?] })
}

#[cfg(target_arch = "wasm32")]
fn modules(dev: &Device) -> Result<Modules> {
    let d = ShaderModule::from_wgsl(dev, DRAW_WGSL)?;
    let c = ShaderModule::from_wgsl(dev, CULL_WGSL)?;
    let h = ShaderModule::from_wgsl(dev, HIZ_WGSL)?;
    let s = ShaderModule::from_wgsl(dev, SORT_WGSL)?;
    let b = ShaderModule::from_wgsl(dev, BLOCKS_WGSL)?;
    let p = ShaderModule::from_wgsl(dev, POST_WGSL)?;
    let q = ShaderModule::from_wgsl(dev, PARTICLES_WGSL)?;
    let post = post::PostModules { vs_full: p.clone(), fs_outline: p.clone(), fs_fxaa: p, cs_particles: q.clone(), vs_particle: q.clone(), fs_particle: q };
    Ok(Modules { cull: c.clone(), cull_blend: c.clone(), cull_early: c.clone(), cull_late: c.clone(), cull_vm: c, hiz_depth: h.clone(), hiz_down: h, scatter: ShaderModule::from_wgsl(dev, SCATTER_WGSL)?,
                 vs: d.clone(), fs: d.clone(), fs_mask: d.clone(), vs_depth: d.clone(), vs_shadow: d.clone(), fs_shadow: d.clone(), vs_blend: d.clone(), fs_blend: d.clone(),
                 sort_local: s.clone(), sort_global: s, blocks: [b.clone(), b.clone(), b.clone(), b.clone(), b.clone(), b], post,
                 imp: [d.clone(), d.clone(), d.clone(), d] })
}

/// (G7f) the main pass's pipelines of one side for a listed class: back faces culled, or (double) none, the shading
/// normal of back faces turned round (draw.wgsl's override DOUBLE_SIDED)
fn main_pipeline(dev: &Device, md: &Modules, layout: &PipelineLayout, color: Format, encode: bool, class: AlphaClass, front_cw: bool, double: bool) -> Result<RenderPipeline> {
    // (the order of AlphaClass::LISTED; G5e2: ENCODE_SRGB, draw.wgsl's override 0, for 8-bit targets without sRGB)
    let mut constants: Vec<Constant> = Vec::new();
    if encode {
        constants.push(Constant { id: 0, value: 1.0 });
    }
    if double {
        constants.push(Constant { id: 1, value: 1.0 });
    }
    let fragment = match class {
        AlphaClass::Mask => ShaderStage { module: &md.fs_mask, entry: "fs_mask", constants: &constants },
        _ => ShaderStage { module: &md.fs, entry: "fs", constants: &constants },
    };
    dev.create_render_pipeline(&RenderPipelineDesc {
        layout,
        // (cards of leaves that thin out, Leaves::cards: draw.wgsl's override 9)
        vertex: ShaderStage { module: &md.vs, entry: "vs", constants: if double && class == AlphaClass::Mask { &[Constant { id: 9, value: 1.0 }] } else { &[] } },
        fragment: Some(fragment),
        buffers: &[],
        topology: Topology::Triangles,
        cull: if double { Cull::None } else { Cull::Back },
        front_cw,
        targets: &[ColorTarget { format: color, blend: None, write_mask: 0xF }],
        depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
    })
}

impl Renderer {
    pub fn new(dev: &Device, desc: &RendererDesc) -> Result<Renderer> {
        if !(1..=FRAMES_MAX).contains(&desc.frames_in_flight) {
            return Err(GpuError::Invalid("frames_in_flight: 1 ..= 3"));
        }
        let md = modules(dev)?;
        let b = |binding, kind, stages| Binding { binding, kind, stages };
        let (cs, vf) = (Stages::COMPUTE, Stages::VERTEX);
        let cull_layout = dev.create_bind_group_layout(&[
            b(0, BindingKind::UniformBuffer, cs),
            b(1, BindingKind::StorageBufferRead, cs),
            b(2, BindingKind::StorageBufferRead, cs),
            b(3, BindingKind::StorageBufferRead, cs),
            b(4, BindingKind::StorageBuffer, cs),
            b(5, BindingKind::StorageBuffer, cs),
            // (G5d) the slots phase 2 found hidden
            b(6, BindingKind::StorageBuffer, cs),
            // (G7f) the blended instances in the view (the camera's main or late culling fills it)
            b(7, BindingKind::StorageBuffer, cs),
        ])?;
        let scatter_layout = dev.create_bind_group_layout(&[
            b(0, BindingKind::StorageBufferRead, cs),
            b(1, BindingKind::StorageBuffer, cs),
            b(2, BindingKind::StorageBuffer, cs),
            b(3, BindingKind::StorageBuffer, cs),
            b(4, BindingKind::StorageBuffer, cs),
        ])?;
        let draw_layout = dev.create_bind_group_layout(&[
            b(0, BindingKind::UniformBuffer, vf | Stages::FRAGMENT),
            b(1, BindingKind::StorageBufferRead, vf),
            b(2, BindingKind::UniformBuffer, Stages::FRAGMENT),
            // ((GAME2, the region's trees) the vertex stage looks whether it draws cards of leaves)
            b(3, BindingKind::StorageBufferRead, vf | Stages::FRAGMENT),
            b(4, BindingKind::StorageBufferRead, vf),
            b(5, BindingKind::StorageBufferRead, vf),
            // (G5c) the point and spot lights
            b(6, BindingKind::StorageBufferRead, Stages::FRAGMENT),
            // (GAME2 wave 2b) look.wgsl's Look (the scene's lights buffer further on; the old entry points do not read it)
            b(8, BindingKind::UniformBuffer, Stages::FRAGMENT),
        ])?;
        // (G7f) the blended instances' draw: the same without the visible list, with their blocks and both index pools (its
        // vertex shader pulls the indices itself)
        let blend_layout = dev.create_bind_group_layout(&[
            b(0, BindingKind::UniformBuffer, vf | Stages::FRAGMENT),
            b(1, BindingKind::StorageBufferRead, vf),
            b(2, BindingKind::UniformBuffer, Stages::FRAGMENT),
            b(3, BindingKind::StorageBufferRead, Stages::FRAGMENT),
            b(5, BindingKind::StorageBufferRead, vf),
            b(6, BindingKind::StorageBufferRead, Stages::FRAGMENT),
            b(7, BindingKind::StorageBufferRead, vf),
            b(9, BindingKind::StorageBufferRead, vf),
            b(10, BindingKind::StorageBufferRead, vf),
            // (GAME2 wave 2b) look.wgsl's Look
            b(8, BindingKind::UniformBuffer, Stages::FRAGMENT),
        ])?;
        let sort_layout = dev.create_bind_group_layout(&[b(0, BindingKind::StorageBuffer, cs)])?;
        // (third review) their blocks: the sorted list, the lists' draw records, the sums, the arguments; `expand` (its
        // dispatch reads the arguments: not bound) the blocks and the finished sums
        let blocks_layout = dev.create_bind_group_layout(&[b(0, BindingKind::StorageBufferRead, cs), b(1, BindingKind::StorageBufferRead, cs),
                                                           b(2, BindingKind::StorageBuffer, cs), b(3, BindingKind::StorageBuffer, cs)])?;
        let expand_layout = dev.create_bind_group_layout(&[b(0, BindingKind::StorageBufferRead, cs), b(1, BindingKind::StorageBufferRead, cs),
                                                           b(4, BindingKind::StorageBuffer, cs), b(5, BindingKind::StorageBufferRead, cs)])?;
        let hiz_maker = hiz::Maker::new(dev, &md.hiz_depth, &md.hiz_down)?;
        let cull_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&cull_layout], push_constants: 20 })?;
        let late_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&cull_layout, &hiz_maker.read], push_constants: 20 })?;
        let scatter_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&scatter_layout], push_constants: 4 })?;
        let textures = texture::Textures::new(dev, desc.compressed_textures && dev.features().texture_bc)?;
        let look = look::RendererLook::new(dev)?;
        let shadow = shadow::ShadowMap::new(dev, &look.buf)?;
        // group 2 (the shadow map) is the main pass's alone: the shadow passes write it
        let draw_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&draw_layout, &textures.layout, &shadow.layout], push_constants: 4 })?;
        let shadow_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&draw_layout, &textures.layout], push_constants: 4 })?;
        let cull = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &cull_pl, shader: ShaderStage::new(&md.cull, "main") })?;
        let cull_blend = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &cull_pl, shader: ShaderStage::new(&md.cull_blend, "main_blend") })?;
        let cull_early = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &cull_pl, shader: ShaderStage::new(&md.cull_early, "early") })?;
        let cull_late = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &late_pl, shader: ShaderStage::new(&md.cull_late, "late") })?;
        let cull_vm = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &cull_pl, shader: ShaderStage::new(&md.cull_vm, "main_vm") })?;
        let post = post::Post::new(dev, &md.post, desc.color, desc.encodes_srgb())?;
        let scatter = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &scatter_pl, shader: ShaderStage::new(&md.scatter, "main") })?;
        let enc = desc.encodes_srgb();
        let pipeline = |class, front_cw| main_pipeline(dev, &md, &draw_pl, desc.color, enc, class, front_cw, false);
        let draw = [[pipeline(AlphaClass::Opaque, false)?, pipeline(AlphaClass::Opaque, true)?], [pipeline(AlphaClass::Mask, false)?, pipeline(AlphaClass::Mask, true)?]];
        // (G7f) the blended instances: group 0 their own, then the textures and the shadow map like the main pass
        let blend_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&blend_layout, &textures.layout, &shadow.layout], push_constants: 0 })?;
        let sort_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&sort_layout], push_constants: 12 })?;
        let sort_local = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &sort_pl, shader: ShaderStage::new(&md.sort_local, "sort_local") })?;
        let sort_global = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &sort_pl, shader: ShaderStage::new(&md.sort_global, "sort_global") })?;
        let blocks_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&blocks_layout], push_constants: 20 })?;
        let expand_pl = dev.create_pipeline_layout(&PipelineLayoutDesc { groups: &[&expand_layout], push_constants: 20 })?;
        let blocks = |k: usize, entry| dev.create_compute_pipeline(&ComputePipelineDesc { layout: &blocks_pl, shader: ShaderStage::new(&md.blocks[k], entry) });
        let blocks = [blocks(0, "count")?, blocks(1, "up")?, blocks(2, "top")?, blocks(3, "down")?, blocks(4, "one")?];
        let blocks_expand = dev.create_compute_pipeline(&ComputePipelineDesc { layout: &expand_pl, shader: ShaderStage::new(&md.blocks[5], "expand") })?;
        // both sides of every triangle cast (glTF's single-sided plates too)
        let depth_only = |vertex: ShaderStage, fragment: Option<ShaderStage>| dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &shadow_pl,
            vertex,
            fragment,
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[],
            depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
        });
        let shadow_depth = depth_only(ShaderStage::new(&md.vs_depth, "vs_depth"), None)?;
        let shadow_mask = depth_only(ShaderStage::new(&md.vs_shadow, "vs_shadow"), Some(ShaderStage::new(&md.fs_shadow, "fs_shadow")))?;
        // (GAME2 wave 4b) impostors: a quad turned toward the eye (or the sun), both faces, the pixels their pictures leave out dropped
        let imp_shadow = depth_only(ShaderStage::new(&md.imp[2], "vs_impostor_shadow"), Some(ShaderStage::new(&md.imp[3], "fs_impostor_shadow")))?;
        let imp_constants: &[Constant] = if enc { &[Constant { id: 0, value: 1.0 }] } else { &[] };
        let imp_draw = dev.create_render_pipeline(&RenderPipelineDesc {
            layout: &draw_pl,
            vertex: ShaderStage::new(&md.imp[0], "vs_impostor"),
            fragment: Some(ShaderStage { module: &md.imp[1], entry: "fs_impostor", constants: imp_constants }),
            buffers: &[],
            topology: Topology::Triangles,
            cull: Cull::None,
            front_cw: false,
            targets: &[ColorTarget { format: desc.color, blend: None, write_mask: 0xF }],
            depth: Some(DepthState { format: Format::Depth32Float, write: true, compare: Compare::Greater }),
        })?;
        let (f, l) = (dev.features(), dev.limits());
        let multi = dev.level() == Level::Voll && f.multi_draw_indirect && f.draw_indirect_first_instance;
        // what the bindings and one dispatch can reach
        let by_binding = (l.max_storage_binding / INSTANCE_WORDS as u32 / 4) as u64;
        let by_dispatch = l.max_compute_workgroups[0] as u64 * WG_CULL as u64;
        let max_instances = by_binding.min(by_dispatch).min(u32::MAX as u64) as u32;
        let max_blocks = (l.max_storage_binding as u64 / BLOCK_BYTES).min(l.max_compute_workgroups[0] as u64 * BLOCK_TILE as u64).min(1 << 20);
        let vertex = BufferUsage::STORAGE;
        // (G7f) the indices are read as storage too (vs_blend)
        let index = BufferUsage::INDEX | BufferUsage::STORAGE;
        Ok(Renderer {
            stress: 0,
            vertices: Pool::new(dev, vertex, 32, 1 << 12)?,
            indices16: Pool::new(dev, index, 2, 1 << 14)?,
            indices32: Pool::new(dev, index, 4, 1 << 8)?,
            meshes: Vec::new(),
            mesh_ids: Ids::new(),
            index_room: Vec::new(),
            lod_users: Vec::new(),
            blanks: Cell::new(Vec::new()),
            vertex_users: BTreeMap::new(),
            plants: None,
            fenced: Vec::new(),
            stamp: None,
            patience: Patience::default(),
            records: Cell::new(0),
            uploads: 0,
            removals: 0,
            lods: Vec::new(),
            bounds: Vec::new(),
            mesh_log: Vec::new(),
            mesh_log_at: 0,
            views: Vec::new(),
            lod_bands: Vec::new(),
            banded: false,
            views_gen: 0,
            far_gen: 0,
            far_log: Vec::new(),
            far_ids: 0,
            materials: Vec::new(),
            material_ids: Ids::new(),
            material_tex: Vec::new(),
            class_gen: 0,
            counts: Arc::new(Counts::new()),
            material_buf: dev.create_buffer(&BufferDesc { size: MATERIAL_BYTES * 64, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?,
            bindings_gen: 0,
            material_cap: 64,
            material_dirty: None,
            material_up: None,
            material_up_done: Cell::new(true),
            depth: None,
            depth_used: Cell::new(false),
            terrain: None,
            skins: scene::skin::Skins::default(),
            look,
            dev: dev.clone(),
            desc: *desc,
            multi,
            max_instances,
            max_blocks,
            cull,
            cull_blend,
            cull_early,
            cull_late,
            cull_vm,
            post,
            post_nodes: core::cell::OnceCell::new(),
            hiz_maker,
            hiz: core::cell::OnceCell::new(),
            hiz_clock: Cell::new(0),
            scatter,
            draw,
            draw_double: None,
            blend: None,
            blend_pl,
            blend_layout,
            sort_local,
            sort_global,
            sort_layout,
            blocks,
            blocks_expand,
            blocks_layout,
            expand_layout,
            md,
            shadow_depth,
            shadow_mask,
            mask_in_shadow: true,
            smoke: smoke::RendererSmoke::default(),
            imp_draw,
            imp_shadow,
            shadow_pl,
            imp: Vec::new(),
            imp_tex: Vec::new(),
            shadow,
            env: None,
            textures,
            cull_layout,
            scatter_layout,
            draw_layout,
            draw_pl,
        })
    }

    /// (G7f) the pipelines a material of this kind needs, made with the first such material: the main pass's for
    /// double-sided materials, the blended instances' draw
    fn pipelines_for(&mut self, d: &MaterialDesc) -> Result<()> {
        if d.blend && self.blend.is_none() {
            let encode: &[Constant] = if self.desc.encodes_srgb() { &[Constant { id: 0, value: 1.0 }] } else { &[] };
            // no culling: one draw holds both sides and mirrored instances, fs_blend drops the back faces of single-sided
            // materials; the depth tested, not written; premultiplied alpha
            self.blend = Some(self.dev.create_render_pipeline(&RenderPipelineDesc {
                layout: &self.blend_pl,
                vertex: ShaderStage::new(&self.md.vs_blend, "vs_blend"),
                fragment: Some(ShaderStage { module: &self.md.fs_blend, entry: "fs_blend", constants: encode }),
                buffers: &[],
                topology: Topology::Triangles,
                cull: Cull::None,
                front_cw: false,
                targets: &[ColorTarget { format: self.desc.color, blend: Some(Blend::PREMULTIPLIED), write_mask: 0xF }],
                depth: Some(DepthState { format: Format::Depth32Float, write: false, compare: Compare::Greater }),
            })?);
        } else if d.double_sided && !d.blend && self.draw_double.is_none() {
            let (dev, md, pl, color, enc) = (&self.dev, &self.md, &self.draw_pl, self.desc.color, self.desc.encodes_srgb());
            let p = |class, front_cw| main_pipeline(dev, md, pl, color, enc, class, front_cw, true);
            self.draw_double = Some([[p(AlphaClass::Opaque, false)?, p(AlphaClass::Opaque, true)?], [p(AlphaClass::Mask, false)?, p(AlphaClass::Mask, true)?]]);
        }
        Ok(())
    }

    pub fn device(&self) -> &Device {
        &self.dev
    }

    /// (GAME2 wave 1c) the terrains' pipelines, made with the first terrain a scene prepares
    pub(crate) fn terrain_pipelines(&mut self) -> Result<()> {
        if self.terrain.is_none() {
            self.terrain = Some(terrain::Pipelines::new(self)?);
        }
        Ok(())
    }

    /// what it was made with (G5e2: desc().encodes_srgb(), whether its fragment shaders encode sRGB)
    pub fn desc(&self) -> &RendererDesc {
        &self.desc
    }

    /// this device draws its lists with one multi-draw (level Voll)
    pub fn multi_draw(&self) -> bool {
        self.multi
    }

    /// the most instances a scene can hold on this device
    pub fn max_instances(&self) -> u32 {
        self.max_instances
    }

    /// (G5c) false: the shadow passes of MASK lists run without a fragment shader too and MASK materials cast full
    /// shadows (what that saves: docs/RENDER3D.md); true at first: their holes let the sun through.  Opaque lists cast
    /// without a fragment shader either way
    pub fn set_shadow_mask(&mut self, on: bool) {
        self.mask_in_shadow = on;
    }

    /// (G5c) the environment's light: a procedural sky or six faces, prefiltered on the CPU (the levels of a
    /// cube texture per roughness, 9 harmonics for the diffuse part); scenes take it with
    /// Scene::set_environment.  The upload goes with the next submission
    pub fn set_environment(&mut self, d: &EnvironmentData) -> Result<()> {
        let (size, levels, sh) = env::build(d)?;
        let (tex, held) = env::upload(&self.dev, size, &levels)?;
        self.shadow.set_env(&self.dev, tex)?;
        let sh = sh.map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]);
        self.env = Some(Environment { size, levels: held, sh });
        Ok(())
    }

    /// (G5c; tests, tools) the environment as the GPU holds it
    pub fn environment(&self) -> Option<&Environment> {
        self.env.as_ref()
    }

    /// (G5c; tests) the sun's shadow map: CASCADES_MAX layers of Depth32Float, in Layout::Sampled between frames
    pub fn shadow_map(&self) -> &Texture {
        &self.shadow.tex
    }

    /// (engine performance research L1: a stress test) the meshes added from now on have each triangle cut into four at its
    /// edges' midpoints, `times` times over (4^times as many triangles, the same shape, normals and uvs between): what the
    /// passes cost with denser meshes.  0 (the default): meshes as given
    pub fn set_mesh_stress(&mut self, times: u32) {
        self.stress = times.min(4);
    }

    /// a mesh into the pools (they grow; nothing waits).  The vertices must be there in equal numbers, the
    /// indices in threes and in range, positions finite.
    pub fn add_mesh(&mut self, m: &MeshData) -> Result<MeshId> {
        // (L1) the stress test's denser mesh in its place
        if self.stress > 0 && m.positions.len() == m.normals.len() && m.positions.len() == m.uvs.len() && m.indices.iter().all(|&i| (i as usize) < m.positions.len()) {
            let (p, nn, uv, ix) = detail::split_mesh(m.positions, m.normals, m.uvs, m.indices, self.stress);
            let times = core::mem::replace(&mut self.stress, 0);
            let r = self.add_mesh(&MeshData { positions: &p, normals: &nn, uvs: &uv, indices: &ix });
            self.stress = times;
            return r;
        }
        let n = m.positions.len();
        if n == 0 || m.normals.len() != n || m.uvs.len() != n {
            return Err(GpuError::Invalid("add_mesh: as many normals and uvs as positions, at least one"));
        }
        if m.indices.is_empty() || m.indices.len() % 3 != 0 || m.indices.iter().any(|&i| i as usize >= n) {
            return Err(GpuError::Invalid("add_mesh: indices in threes and in range"));
        }
        if m.positions.iter().any(|p| !(p[0].is_finite() && p[1].is_finite() && p[2].is_finite())) {
            return Err(GpuError::Invalid("add_mesh: positions must be finite"));
        }
        self.put_mesh(n as u32, m.indices, sphere(m.positions.iter()), n as u32, |at| at, |r, at| {
            let vertices: Vec<[f32; 8]> = (0..n).map(|i| {
                let (p, a, t) = (m.positions[i], m.normals[i], m.uvs[i]);
                [p[0], p[1], p[2], t[0], a[0], a[1], a[2], t[1]]
            }).collect();
            r.dev.queue().write_buffer(&r.vertices.buf, at as u64 * 32, &vertices)
        })
    }

    /// a mesh of nv vertices in `elements` of the vertices' pool, its indices and its place in the tables: `base` makes its base vertex
    /// of the first element (compact.rs: with the form's number in bits 28 to 30, so the pool ends at 8 GiB, for compact meshes at 4),
    /// `upload` writes its vertices there
    fn put_mesh(&mut self, nv: u32, indices: &[u32], (center, radius): ([f64; 3], f64), elements: u32, base: impl Fn(u32) -> u32,
                upload: impl FnOnce(&Renderer, u32) -> Result<()>) -> Result<MeshId> {
        let dev = self.dev.clone();
        let ni = indices.len() as u32;
        let wide = nv > 1 << 16;
        // (uploads go in multiples of 4 bytes in WebGPU: an odd count of 16-bit indices is padded)
        let room = if wide { ni } else { ni + (ni & 1) };
        let index_pool = if wide { PoolOf::Indices32 } else { PoolOf::Indices16 };
        // (G7f) ranges of removed meshes first; wait for frames that may read them rather than grow a pool
        self.reclaim(false)?;
        if !(self.vertices.fits(elements) && self.pool(index_pool).fits(room)) && !self.fenced.is_empty() {
            self.reclaim(true)?;
        }
        let caps = (self.vertices.cap, self.indices16.cap, self.indices32.cap);
        let at = self.vertices.alloc(&dev, elements)?;
        // (at once: whatever fails below, the pool's buffer is another one now)
        if caps.0 != self.vertices.cap {
            self.bindings_gen += 1;
        }
        if at as u64 + elements as u64 > if base(0) == 0 { compact::FULL_MAX } else { compact::FULL_MAX / 2 } {
            self.vertices.release(at, elements);
            return Err(GpuError::Unsupported("add_mesh: more vertices in one renderer than an index can name"));
        }
        let first = match self.pool_mut(index_pool).alloc(&dev, room) {
            Ok(first) => first,
            Err(e) => {
                self.vertices.release(at, elements);
                return Err(e);
            }
        };
        let Some((slot, id)) = self.mesh_ids.make() else {
            self.vertices.release(at, elements);
            self.pool_mut(index_pool).release(first, room);
            return Err(GpuError::Unsupported("add_mesh: no place left for a mesh (2^24)"));
        };
        // (S35) a new mesh is in every view, whatever the last one in its slot was
        if let Some(v) = self.views.get_mut(slot).filter(|v| **v != 0) {
            *v = 0;
            self.views_gen += 1;
            self.log_far(slot);
        }
        // (G7f) the vertex and index pools are bound (scenes make their groups again when one grew)
        if (caps.1, caps.2) != (self.indices16.cap, self.indices32.cap) {
            self.bindings_gen += 1;
        }
        // (G7f) a pending upload: the next removal needs a submission after it
        self.uploads += 1;
        upload(self, at)?;
        self.write_indices(wide, first, room, indices)?;
        let info = MeshInfo { first_index: first, indices: ni, base_vertex: base(at), vertices: nv, wide, center, radius };
        self.set_mesh_slot(slot, id, info, room);
        Ok(MeshId(id))
    }

    fn write_indices(&self, wide: bool, first: u32, room: u32, indices: &[u32]) -> Result<()> {
        let q = self.dev.queue();
        if wide {
            return q.write_buffer(&self.indices32.buf, first as u64 * 4, indices);
        }
        let mut short: Vec<u16> = indices.iter().map(|&v| v as u16).collect();
        short.resize(room as usize, 0);
        q.write_buffer(&self.indices16.buf, first as u64 * 2, &short)
    }

    /// (game 2's model list) a coarser mesh over the vertices of one that is there: only its indices take room in the pools.
    /// `level` has `of`'s positions, normals and uvs as add_mesh got them (the bounding sphere is worked out from those its
    /// triangles use; nothing of them is copied) and its own indices.  Else a mesh like any other: for set_lods, for
    /// instances, for remove_mesh, in any order (the vertices come free with the last mesh that uses them).  Its indices are
    /// 16 bits wide when the highest is below 65536, whatever `of`'s are: vertices in an order that begins with the coarsest
    /// level's make them so and lie together when it is drawn.  Invalid for a mesh the renderer does not have, a posed mesh
    /// (its vertices are its instance's), another number of vertices, indices not in threes or out of range
    pub fn add_mesh_level(&mut self, of: MeshId, level: &MeshData) -> Result<MeshId> {
        // (L1: the stress test's denser meshes have vertices of their own)
        if self.stress > 0 {
            return self.add_mesh(level);
        }
        let Some(o) = self.mesh_ids.get(of.0) else { return Err(GpuError::Invalid("add_mesh_level: a mesh the renderer does not have")) };
        if self.skins.posed_source(o).is_some() {
            return Err(GpuError::Invalid("add_mesh_level: a posed mesh's vertices are its instance's"));
        }
        let (full, n) = (self.meshes[o], level.positions.len());
        if n != full.vertices as usize || level.normals.len() != n || level.uvs.len() != n {
            return Err(GpuError::Invalid("add_mesh_level: not the vertices of the mesh it is a level of"));
        }
        if level.indices.is_empty() || level.indices.len() % 3 != 0 || level.indices.iter().any(|&i| i as usize >= n) {
            return Err(GpuError::Invalid("add_mesh_level: indices in threes and in range"));
        }
        let (center, radius) = sphere(level.indices.iter().map(|&i| &level.positions[i as usize]));
        let dev = self.dev.clone();
        let ni = level.indices.len() as u32;
        let wide = level.indices.iter().any(|&i| i >= 1 << 16);
        let room = if wide { ni } else { ni + (ni & 1) };
        let index_pool = if wide { PoolOf::Indices32 } else { PoolOf::Indices16 };
        self.reclaim(false)?;
        if !self.pool(index_pool).fits(room) && !self.fenced.is_empty() {
            self.reclaim(true)?;
        }
        let cap = self.pool(index_pool).cap;
        let first = self.pool_mut(index_pool).alloc(&dev, room)?;
        let Some((slot, id)) = self.mesh_ids.make() else {
            self.pool_mut(index_pool).release(first, room);
            return Err(GpuError::Unsupported("add_mesh_level: no place left for a mesh (2^24)"));
        };
        if let Some(v) = self.views.get_mut(slot).filter(|v| **v != 0) {
            *v = 0;
            self.views_gen += 1;
            self.log_far(slot);
        }
        if cap != self.pool(index_pool).cap {
            self.bindings_gen += 1;
        }
        self.uploads += 1;
        self.write_indices(wide, first, room, level.indices)?;
        *self.vertex_users.entry(full.base_vertex).or_insert(0) += 1;
        self.set_mesh_slot(slot, id, MeshInfo { first_index: first, indices: ni, base_vertex: full.base_vertex, vertices: full.vertices, wide, center, radius }, room);
        Ok(MeshId(id))
    }

    /// (GAME2 wave 4b) an impostor (impostor::bake) as a mesh: its two atlases as textures (albedo sRGB, normals linear, trilinear),
    /// a quad of four vertices that carry the impostor (draw.wgsl: the sphere's centre and radius, the corner, the frames a
    /// side, the texture words); its sphere the baked one.  An instance of it, or a mesh's detail level that names it, is drawn
    /// facing the camera with the pictures of the four directions around the view, lit like a mesh (its instance's material
    /// gives the lights' response, matte); its lists are MASK lists (the pictures' coverage).  remove_mesh takes the textures
    /// with it.  Invalid for a bake whose atlases do not hold frames * size squared texels or whose sphere is not finite
    pub fn add_impostor(&mut self, b: &impostor::ImpostorBake) -> Result<MeshId> {
        self.impostor(b, None, false)
    }

    /// (GAME2, the terrain wave) the same, its colours multiplied by the base colour of its instance's material (add_impostor's are as
    /// they were baked, whatever the material): one tree in many greens, near by and far away alike
    pub fn add_impostor_tinted(&mut self, b: &impostor::ImpostorBake) -> Result<MeshId> {
        self.impostor(b, None, true)
    }

    /// (GAME2, the terrain wave) add_impostor, `tinted` add_impostor_tinted, with the atlases' levels worked out before
    /// (ImpostorBake::levels, on another thread): the same impostor, without the time that takes.  Of `b` the sphere and the frames
    /// count, its own atlases may be empty
    pub fn add_impostor_ready(&mut self, b: &impostor::ImpostorBake, l: &impostor::ImpostorLevels, tinted: bool) -> Result<MeshId> {
        self.impostor(b, Some(l), tinted)
    }

    fn impostor(&mut self, b: &impostor::ImpostorBake, l: Option<&impostor::ImpostorLevels>, tinted: bool) -> Result<MeshId> {
        let n = b.atlas();
        let bytes = (n as usize) * (n as usize) * 4;
        if !(2..=32).contains(&b.frames) || b.size < 8 || n > impostor::IMPOSTOR_ATLAS_MAX || l.is_none() && (b.albedo.len() != bytes || b.normal.len() != bytes) {
            return Err(GpuError::Invalid("add_impostor: frames 2 ..= 32, size >= 8, frames * size <= 2048, atlases of that many texels"));
        }
        self.check_impostor(b)?;
        let (ta, tn) = self.atlases(b, l)?;
        self.impostor_of(b, ta, tn, l.map_or_else(|| b.broad(), |l| l.broad), false, tinted)
    }

    /// both atlases of an impostor as textures, their levels worked out before (l) or here
    fn atlases(&mut self, b: &impostor::ImpostorBake, l: Option<&impostor::ImpostorLevels>) -> Result<(TextureId, TextureId)> {
        let n = b.atlas();
        let mut atlas = |rgba: &[u8], srgb: bool| match l {
            Some(l) => l.with(srgb, |d| self.add_texture_levels(d)),
            None => self.add_texture(&TextureData { width: n, height: n, rgba, srgb, nearest: false }),
        };
        let ta = atlas(&b.albedo, true)?;
        match atlas(&b.normal, false) {
            Ok(tn) => Ok((ta, tn)),
            Err(e) => {
                let _ = self.remove_texture(ta);
                Err(e)
            }
        }
    }

    /// (GAME2, the region's woods) add_impostor with the levels of both atlases given (b's own texels are not looked at): made elsewhere, with as
    /// much of a crown covered in each level as in the first, as blocks; `broad`: ImpostorBake::broad of the bake with its texels.  Both b.frames * b.size texels a side, a class's size; the albedo sRGB, the
    /// normals linear (else Invalid, as for what add_impostor and add_texture_levels do not take)
    pub fn add_impostor_levels(&mut self, b: &impostor::ImpostorBake, broad: f32, albedo: &TextureLevels, normal: &TextureLevels) -> Result<MeshId> {
        let n = b.atlas();
        if !(2..=32).contains(&b.frames) || b.size < 8 || albedo.size != n || normal.size != n || !albedo.srgb || normal.srgb {
            return Err(GpuError::Invalid("add_impostor_levels: frames 2 ..= 32, size >= 8, levels of frames * size texels, the albedo sRGB, the normals linear"));
        }
        self.check_impostor(b)?;
        let ta = self.add_texture_levels(albedo)?;
        let tn = match self.add_texture_levels(normal) {
            Ok(t) => t,
            Err(e) => {
                let _ = self.remove_texture(ta);
                return Err(e);
            }
        };
        self.impostor_of(b, ta, tn, broad, false, false)
    }

    /// (GAME2, the region's trees) add_impostor_levels for a deep impostor: its pictures' depths (the normals' alpha; impostor::bake_fine fills them in
    /// where nothing is shown) are looked at as well, so that the four pictures round a view meet in the same place, seen as from the eye's distance, and
    /// what is lit is where the crown's surface is.  An instance's material of leaves (Leaves) lets the sun through what is green in the picture alone
    pub fn add_impostor_deep(&mut self, b: &impostor::ImpostorBake, broad: f32, albedo: &TextureLevels, normal: &TextureLevels) -> Result<MeshId> {
        let n = b.atlas();
        if !(2..=32).contains(&b.frames) || b.size < 8 || albedo.size != n || normal.size != n || !albedo.srgb || normal.srgb {
            return Err(GpuError::Invalid("add_impostor_deep: frames 2 ..= 32, size >= 8, levels of frames * size texels, the albedo sRGB, the normals linear"));
        }
        self.check_impostor(b)?;
        let ta = self.add_texture_levels(albedo)?;
        let tn = match self.add_texture_levels(normal) {
            Ok(t) => t,
            Err(e) => {
                let _ = self.remove_texture(ta);
                return Err(e);
            }
        };
        self.impostor_of(b, ta, tn, broad, true, false)
    }

    fn check_impostor(&self, b: &impostor::ImpostorBake) -> Result<()> {
        if !(b.radius.is_finite() && b.radius > 0.0 && b.center.iter().all(|c| c.is_finite())) {
            return Err(GpuError::Invalid("add_impostor: a sphere of finite centre and radius"));
        }
        Ok(())
    }

    /// the quad over two atlases that are there
    fn impostor_of(&mut self, b: &impostor::ImpostorBake, ta: TextureId, tn: TextureId, broad: f32, deep: bool, tinted: bool) -> Result<MeshId> {
        let wa = self.textures.word(&Some(TextureRef { texture: ta, sampling: Sampling::LINEAR }))?;
        let wn = self.textures.word(&Some(TextureRef { texture: tn, sampling: Sampling::LINEAR }))?;
        let positions = [b.center; 4];
        let frames = b.frames as f32 + if deep { 64.0 } else { 0.0 } + if broad < 0.98 { 0.5 * broad.max(0.02) } else { 0.0 };
        let normals: [[f32; 3]; 4] = core::array::from_fn(|k| [k as f32, if tinted { -frames } else { frames }, f32::from_bits(wa)]);
        let uvs = [[b.radius, f32::from_bits(wn)]; 4];
        let mesh = match self.add_mesh(&MeshData { positions: &positions, normals: &normals, uvs: &uvs, indices: &[0, 1, 3, 0, 3, 2] }) {
            Ok(m) => m,
            Err(e) => {
                let _ = self.remove_texture(ta);
                let _ = self.remove_texture(tn);
                return Err(e);
            }
        };
        let m = slot(mesh.0);
        let center = [b.center[0] as f64, b.center[1] as f64, b.center[2] as f64];
        self.meshes[m].center = center;
        self.meshes[m].radius = b.radius as f64;
        self.bounds[m] = (center, b.radius as f64);
        self.imp[m] = true;
        self.imp_tex[m] = Some((ta, tn));
        Ok(mesh)
    }

    /// (GAME2 wave 4b) whether a mesh is an impostor (add_impostor)
    pub fn is_impostor(&self, mesh: MeshId) -> bool {
        self.mesh_ids.get(mesh.0).is_some_and(|m| self.imp[m])
    }

    /// a new mesh in its slot's tables (add_mesh; (GAME2 wave 2a) posed meshes, room 0: they hold no indices); its sphere
    /// the info's
    pub(crate) fn set_mesh_slot(&mut self, slot: usize, id: u32, info: MeshInfo, room: u32) {
        let sphere = (info.center, info.radius);
        if slot == self.meshes.len() {
            self.meshes.push(info);
            self.lods.push(Vec::new());
            self.bounds.push(sphere);
            self.index_room.push(room);
            self.lod_users.push(0);
            self.imp.push(false);
            self.imp_tex.push(None);
        } else {
            // (G7f) a place a removed mesh left: the scenes' lists of it take the new mesh's draw records
            self.meshes[slot] = info;
            self.lods[slot].clear();
            self.bounds[slot] = sphere;
            self.index_room[slot] = room;
            self.imp[slot] = false;
            self.imp_tex[slot] = None;
            self.log_mesh(slot);
        }
        self.counts.reg.lock().set(Kind::Mesh, slot, id);
    }

    /// a mesh casts into the far maps from now on, or no longer: the scenes' next prepare looks at its instances (Scene::far_changes)
    pub(crate) fn log_far(&mut self, slot: usize) {
        const MOST: usize = 1 << 12;
        if self.far_log.len() >= MOST {
            self.far_log.drain(..MOST / 2);
        }
        self.far_log.push(slot as u32);
        self.far_gen += 1;
    }

    /// (GAME2 before wave 5, S32) a mesh's draw records or detail levels changed: the scenes' next prepare looks at its lists
    fn log_mesh(&mut self, slot: usize) {
        const MOST: usize = 1 << 16;
        if self.mesh_log.len() >= MOST {
            self.mesh_log.drain(..MOST / 2);
            self.mesh_log_at += MOST as u64 / 2;
        }
        self.mesh_log.push(slot as u32);
    }

    fn pool(&self, p: PoolOf) -> &Pool {
        match p {
            PoolOf::Vertices => &self.vertices,
            PoolOf::Indices16 => &self.indices16,
            PoolOf::Indices32 => &self.indices32,
        }
    }

    fn pool_mut(&mut self, p: PoolOf) -> &mut Pool {
        match p {
            PoolOf::Vertices => &mut self.vertices,
            PoolOf::Indices16 => &mut self.indices16,
            PoolOf::Indices32 => &mut self.indices32,
        }
    }

    /// (G7f) the ranges of removed meshes the GPU is done with go back to their pools; wait: until all of them are
    /// (rather than grow a pool)
    fn reclaim(&mut self, wait: bool) -> Result<()> {
        if wait {
            if let Some(&(id, _)) = self.fenced.last() {
                if !self.patience.wait(&self.dev, id)? {
                    return Err(GpuError::Timeout);
                }
            }
        }
        while let Some((id, _)) = self.fenced.first() {
            if !self.dev.is_done(*id) {
                break;
            }
            let (_, ranges) = self.fenced.remove(0);
            for (p, first, n) in ranges {
                self.pool_mut(p).release(first, n);
            }
        }
        Ok(())
    }

    /// (G7f) a submission after every frame recorded so far and every mesh's upload (Queue::write_buffer stages its copy
    /// into the next submission: a removed mesh's own upload may still be pending): the one of the last removal when
    /// neither came since, else a new one (Queue::flush).  In the browser none is needed (writeBuffer runs in the queue's
    /// order, after every frame submitted before)
    fn stamp(&mut self) -> Result<Option<SubmitId>> {
        if cfg!(target_arch = "wasm32") {
            return Ok(None);
        }
        let (n, u) = (self.records.get(), self.uploads);
        if let Some((id, at, up)) = self.stamp {
            if (at, up) == (n, u) {
                return Ok(Some(id));
            }
        }
        let id = self.dev.queue().flush()?;
        self.stamp = Some((id, n, u));
        Ok(Some(id))
    }

    /// (G7f) a mesh goes: its id is invalid from now on, its vertices and indices are used again (once the frames that may
    /// still draw it are done, store.rs), its place gets the next mesh with a new id.  Invalid for a mesh the renderer does
    /// not have, one that instances of a scene use (Scene::remove them first; a dropped scene uses nothing) and one that
    /// another mesh takes as a detail level (set_lods of that one first).  Its own detail levels go with it.  A scene
    /// prepared before the removal does not record (Invalid): it prepares again
    pub fn remove_mesh(&mut self, id: MeshId) -> Result<()> {
        let Some(m) = self.mesh_ids.get(id.0) else { return Err(GpuError::Invalid("remove_mesh: no such mesh")) };
        // (its own levels do not count: they go with it)
        let own = self.lods[m].iter().filter(|l| l.mesh == Some(id)).count() as u32;
        if self.lod_users[m] > own {
            return Err(GpuError::Invalid("remove_mesh: another mesh takes it as a detail level"));
        }
        // (GAME2 wave 2a) a skinned mesh stays while posed meshes take their vertices from it
        self.skins.check_remove(m)?;
        // (before the shared table says it is gone: a failed submission changes nothing)
        let fence = self.stamp()?;
        {
            let mut reg = self.counts.reg.lock();
            let e = &mut reg.meshes[m];
            if e.scenes > 0 {
                return Err(GpuError::Invalid("remove_mesh: instances of a scene use it"));
            }
            e.id = store::DEAD;
        }
        self.set_lod_users(m, false);
        self.lods[m].clear();
        let info = self.meshes[m];
        // (vertices that levels share go with the last mesh that uses them)
        let shared = self.vertex_users.get(&info.base_vertex).copied();
        match shared {
            Some(1) => {
                self.vertex_users.remove(&info.base_vertex);
            }
            Some(k) => {
                self.vertex_users.insert(info.base_vertex, k - 1);
            }
            None => {}
        }
        // (its place may be another mesh's before the next frame)
        self.blanks.get_mut().retain(|b| b.0 != info.wide || b.1 < info.first_index || b.1 >= info.first_index + self.index_room[m]);
        let (at, elements) = compact::pool_range(&info);
        let ranges = [(PoolOf::Vertices, at, if shared.is_some() { 0 } else { elements }), (if info.wide { PoolOf::Indices32 } else { PoolOf::Indices16 }, info.first_index, self.index_room[m])];
        match fence {
            None => {
                for (p, first, n) in ranges {
                    self.pool_mut(p).release(first, n);
                }
            }
            Some(id) => match self.fenced.last_mut() {
                Some((f, v)) if *f == id => v.extend_from_slice(&ranges),
                _ => self.fenced.push((id, ranges.to_vec())),
            },
        }
        self.mesh_ids.kill(m);
        // (GAME2 wave 2a) a skinned mesh's joints and weights come free after the same submission (a posed mesh's indices are
        // its skinned mesh's: its room of them is 0)
        self.skins.removed(m, fence);
        // (GAME2 wave 4b) an impostor's pictures go with it
        if let Some((a, b)) = self.imp_tex[m].take() {
            self.imp[m] = false;
            self.remove_texture(a)?;
            self.remove_texture(b)?;
        }
        self.removals = self.removals.wrapping_add(1);
        Ok(())
    }

    /// (game 2, the region: a building that was hit leaves the mesh of its hundred metres) `count` of a mesh's indices from its `first` one on
    /// name its first vertex from the next frame recorded on: their triangles are gone from every view, colour, depth and shadows, the others
    /// and the mesh's bounds stay as they are.  Frames recorded before still draw them.  Nothing brings them back but a new mesh.  A mesh's
    /// detail levels (add_mesh_level, set_lods) and whatever stands for it in the distance have indices of their own: each its own call.
    /// Whole triangles; of a mesh with 16-bit indices (MeshInfo::wide false) an even place and an even count, but for the last ones of it: a
    /// part that is to go one day begins at a multiple of 6.  Invalid for a mesh the renderer does not have, for what lies outside of it
    pub fn blank_indices(&mut self, mesh: MeshId, first: u32, count: u32) -> Result<()> {
        let Some(m) = self.mesh_ids.get(mesh.0) else { return Err(GpuError::Invalid("blank_indices: a mesh the renderer does not have")) };
        let info = self.meshes[m];
        let Some(end) = first.checked_add(count).filter(|e| *e <= info.indices) else {
            return Err(GpuError::Invalid("blank_indices: outside of the mesh"));
        };
        if first % 3 != 0 || count % 3 != 0 {
            return Err(GpuError::Invalid("blank_indices: whole triangles"));
        }
        // (fills go in multiples of 4 bytes; an odd count of 16-bit indices has one more behind it that nothing reads: put_mesh)
        let more = (!info.wide && end == info.indices) as u32 * (end & 1);
        if !info.wide && (first % 2 != 0 || (count + more) % 2 != 0) {
            return Err(GpuError::Invalid("blank_indices: 16-bit indices in even places and counts"));
        }
        if count > 0 {
            self.blanks.get_mut().push((info.wide, info.first_index + first, count + more));
            // (what casts into the far maps: they are kept from frame to frame, so they are made anew.  Whoever keeps other shadows of what
            // stands still has to do the same here)
            if self.is_far_caster(mesh) {
                self.log_far(m);
            }
        }
        Ok(())
    }

    /// what blank_indices was asked for, inside a frame's commands behind the barrier against the frames before
    fn blank_now<'a>(&'a self, e: &mut CommandEncoder<'a>) {
        let blanks = self.blanks.take();
        if blanks.is_empty() {
            return;
        }
        for (wide, first, n) in blanks {
            let (buf, size) = if wide { (&self.indices32.buf, 4) } else { (&self.indices16.buf, 2) };
            e.fill_buffer(buf, first as u64 * size, n as u64 * size, 0);
        }
        e.barrier(Access::COPY_WRITE, Access::INDEX_VERTEX | Access::GRAPHICS_READ | Access::COMPUTE_READ);
    }

    /// (G7f) live meshes
    pub fn mesh_count(&self) -> u32 {
        self.mesh_ids.count()
    }

    /// (GAME2 before wave 5) room for this many vertices, 16-bit and 32-bit indices in all in the meshes' pools, made now: a
    /// pool grows by doubling and copying everything it holds, and when a streamed world holds 2 GB of meshes the copy of
    /// the last doubling stalled its frame for 0.7 s.  A pool that has the room stays as it is; the pools never shrink.  A pool
    /// grows at most to what the device binds as one storage buffer (Limits::max_storage_binding; the scenes bind each pool
    /// whole): a request beyond it reserves that much.  Err when the device refuses a buffer that large (the pools before it
    /// in the order vertices, 16-bit, 32-bit indices keep what they grew to)
    pub fn reserve_meshes(&mut self, vertices: u32, indices16: u32, indices32: u32) -> Result<()> {
        let dev = self.dev.clone();
        let caps = (self.vertices.cap, self.indices16.cap, self.indices32.cap);
        let r = self.vertices.reserve_total(&dev, vertices).and_then(|_| self.indices16.reserve_total(&dev, indices16)).and_then(|_| self.indices32.reserve_total(&dev, indices32.max(1)));
        // (the pools are bound: scenes make their groups again when one grew)
        if caps != (self.vertices.cap, self.indices16.cap, self.indices32.cap) {
            self.bindings_gen += 1;
        }
        r
    }

    /// (GAME2 L2) the texture arrays and the meshes' pools made as small as what they hold and an eighth more (4 layers, 64 Ki
    /// elements at least): for a world that puts up all it draws at once and keeps it (game 2's training area), where growing
    /// by doubling left up to half of each empty.  Each that shrinks is made anew, what it holds copied on the GPU (ids, layers
    /// and places stay); what comes beyond the room grows it again as before.  It waits for the GPU after each one, so that the
    /// old one is gone before the next is made: without that nearly all of them were there twice for a moment (game 2's training
    /// area: 4.8 GB, 7.1 GB while it trimmed), and a card of 8 GB had no room for it (the browser cannot wait: there they go
    /// when its event loop comes).  -> bytes of GPU memory freed
    pub fn trim(&mut self) -> Result<u64> {
        self.trim_to(64 << 10, 64 << 10, 64 << 10)
    }

    /// (GAME2, the region) as trim, but the meshes' pools keep room for at least so many more vertices, 16-bit and 32-bit indices:
    /// for a world that goes on streaming meshes.  A pool with less room than that stays as it is (reserve_meshes makes it)
    pub fn trim_to(&mut self, vertices: u32, indices16: u32, indices32: u32) -> Result<u64> {
        let dev = self.dev.clone();
        // (what loading left behind first)
        self.patience.settle(&dev)?;
        let mut freed = self.textures.trim(&dev, self.patience)?;
        for (p, least) in [(&mut self.vertices, vertices), (&mut self.indices16, indices16), (&mut self.indices32, indices32)] {
            let b = p.trim(&dev, least)?;
            if b > 0 {
                freed += b;
                // (the pools are bound: scenes make their groups again)
                self.bindings_gen += 1;
                self.patience.settle(&dev)?;
            }
        }
        Ok(freed)
    }

    /// (GAME2, the region) how long it waits for the GPU when it has to: before it hands out again what the GPU may still read (add_mesh, add_mesh_level), while
    /// it trims.  A scene waits for its frames' slots as its renderer did when the scene was made
    pub fn set_patience(&mut self, p: Patience) {
        self.patience = p;
    }

    /// a mesh of so many vertices and 16-bit or 32-bit indices finds room as the pools are now: add_mesh grows none of them (a pool
    /// that grows needs its new self beside the old one, more than a full card may have: a streamed world asks first and waits).  `vertices`:
    /// of 32 bytes; two of a compact mesh (add_compact_mesh) count as one
    pub fn meshes_fit(&self, vertices: u32, indices16: u32, indices32: u32) -> bool {
        self.vertices.fits(vertices) && self.indices16.fits(indices16) && self.indices32.fits(indices32)
    }

    /// (G7f; tests, tools) per pool (vertices of 32 bytes ((GAME2 L3) two compact ones), 16-bit, 32-bit indices): elements up to its end, its room, and the free
    /// elements below the end that removals left (ranges, handed out again before the end grows)
    pub fn pool_use(&self) -> [(u32, u32, u32); 3] {
        let u = |p: &Pool| (p.used, p.cap, p.holes());
        [u(&self.vertices), u(&self.indices16), u(&self.indices32)]
    }

    pub fn mesh_info(&self, id: MeshId) -> Option<MeshInfo> {
        self.mesh_ids.get(id.0).map(|m| self.meshes[m])
    }

    /// (G7f) the meshes a mesh's detail levels take count one more (or one less) user
    fn set_lod_users(&mut self, m: usize, add: bool) {
        for k in 0..self.lods[m].len() {
            if let Some(o) = self.lods[m][k].mesh {
                let u = &mut self.lod_users[slot(o.0)];
                *u = if add { *u + 1 } else { u.saturating_sub(1) };
            }
        }
    }

    /// (G5d) a mesh's detail levels: other meshes (or none) for its instances below a projected size, thresholds
    /// falling, at most LODS_MAX; empty: none.  The visibility picks per instance from the camera's distance (the shadow
    /// cascades take the camera's pick, so a shadow matches its caster); the sphere culling takes for the mesh's instances
    /// grows to hold every level (cull_sphere).  Scenes send the mesh's instances again with their next frame ((GAME2 before
    /// wave 5, S32) until then every instance they had).  Invalid for meshes the renderer does not have and thresholds not
    /// finite, not above 0 or not falling
    pub fn set_lods(&mut self, mesh: MeshId, lods: &[Lod]) -> Result<()> {
        let Some(m) = self.mesh_ids.get(mesh.0) else { return Err(GpuError::Invalid("set_lods: a mesh the renderer does not have")) };
        if lods.iter().any(|l| l.mesh.is_some_and(|x| self.mesh_ids.get(x.0).is_none())) {
            return Err(GpuError::Invalid("set_lods: a mesh the renderer does not have"));
        }
        // (GAME2 wave 2a) a posed mesh's vertices are its instance's: no detail levels for it, nor as one
        if self.skins.posed_source(m).is_some() || lods.iter().any(|l| l.mesh.is_some_and(|x| self.skins.posed_source(slot(x.0)).is_some())) {
            return Err(GpuError::Invalid("set_lods: posed meshes have no detail levels and are none"));
        }
        let falling = lods.windows(2).all(|w| w[1].below < w[0].below);
        if lods.len() > LODS_MAX || !falling || lods.iter().any(|l| !(l.below.is_finite() && l.below > 0.0)) {
            return Err(GpuError::Invalid("set_lods: at most LODS_MAX levels, thresholds finite, above 0 and falling"));
        }
        let base = self.meshes[m];
        let mut radius = base.radius;
        for o in lods.iter().filter_map(|l| l.mesh) {
            let o = self.meshes[slot(o.0)];
            radius = radius.max(math::len(math::sub(o.center, base.center)) + o.radius);
        }
        self.set_lod_users(m, false);
        self.bounds[m] = (base.center, radius);
        self.lods[m] = lods.to_vec();
        self.set_lod_users(m, true);
        self.log_mesh(m);
        Ok(())
    }

    /// (GAME2, the region's trees) a mesh's own band of the detail levels' cross-fade (Scene::set_lod_fade says what one is): its instances fade over the
    /// share `band` (0 to 1.9, in sixteenths) above each threshold in every scene, whether it has one or not; the wider of the two holds.  0: the scene's
    /// alone.  Invalid for a mesh the renderer does not have, another band
    pub fn set_lod_band(&mut self, mesh: MeshId, band: f32) -> Result<()> {
        let Some(m) = self.mesh_ids.get(mesh.0) else { return Err(GpuError::Invalid("set_lod_band: a mesh the renderer does not have")) };
        if !(0.0..=1.9375).contains(&band) {
            return Err(GpuError::Invalid("set_lod_band: a band of 0 ..= 1.9"));
        }
        if self.lod_bands.len() <= m {
            self.lod_bands.resize(m + 1, 0);
        }
        let b = (band * 16.0 + 0.5) as u8;
        if self.lod_bands[m] != b {
            self.lod_bands[m] = b;
            self.banded |= b > 0;
            self.views_gen += 1;
            self.log_mesh(m);
        }
        Ok(())
    }

    /// a mesh's own band (set_lod_band)
    pub fn lod_band(&self, mesh: MeshId) -> f32 {
        self.mesh_ids.get(mesh.0).and_then(|m| self.lod_bands.get(m)).map_or(0.0, |b| *b as f32 / 16.0)
    }

    /// (GAME2 foundation round, S35) in which views of its scenes a mesh's instances are drawn (MeshViews::ALL unless set; a new mesh
    /// has all).  A scene takes it with its next prepare.  Invalid for a mesh the renderer does not have
    pub fn set_mesh_views(&mut self, mesh: MeshId, v: MeshViews) -> Result<()> {
        let Some(m) = self.mesh_ids.get(mesh.0) else { return Err(GpuError::Invalid("set_mesh_views: a mesh the renderer does not have")) };
        let out = (0..CASCADES_MAX).fold(!v.camera as u8 * 16, |b, k| b | (!v.cascades[k] as u8) << k);
        if self.views.len() <= m {
            self.views.resize(m + 1, 0);
        }
        let out = out | self.views[m] & VIEWS_FAR;
        if self.views[m] != out {
            self.views[m] = out;
            self.views_gen += 1;
            // (its instances' records say nothing of the views: only its lists are looked at again, Scene::mark_levels)
            self.log_mesh(m | crate::VIEWS_ONLY);
        }
        Ok(())
    }

    /// (S35) in which views a mesh's instances are drawn
    pub fn mesh_views(&self, mesh: MeshId) -> MeshViews {
        let out = self.mesh_ids.get(mesh.0).and_then(|m| self.views.get(m)).copied().unwrap_or(0);
        MeshViews { camera: out & 16 == 0, cascades: [0, 1, 2, 3].map(|k| out >> k & 1 == 0) }
    }

    /// (G5d) a mesh's detail levels (empty: none)
    pub fn lods(&self, mesh: MeshId) -> &[Lod] {
        self.mesh_ids.get(mesh.0).map_or(&[], |m| &self.lods[m][..])
    }

    /// (G5d) the sphere (centre, radius in the mesh's coordinates) the visibility takes for a mesh's instances: its own,
    /// grown to hold its detail levels
    pub fn cull_sphere(&self, mesh: MeshId) -> Option<([f64; 3], f64)> {
        self.mesh_ids.get(mesh.0).map(|m| self.bounds[m])
    }

    /// a texture into the array of its size class with all its mip levels (texture.rs: resampled when it is
    /// not 128, 256, 512, 1024 or 2048 square).  The upload goes with the next submission.  (G7f) A layer a removed
    /// texture left is used first
    pub fn add_texture(&mut self, d: &TextureData) -> Result<TextureId> {
        let dev = self.dev.clone();
        self.textures.add(&dev, d)
    }

    /// (GAME2 wave 3a) a texture with its mip levels given (TextureLevels: a class's size, every level; a KTX2 file's,
    /// ktx2::Ktx2::levels): BC7 blocks go into BC7 arrays as they are and are decoded on the CPU into RGBA8 arrays (the
    /// same texels: BC7 decodes exactly); RGBA8 levels go into RGBA8 arrays as they are and are encoded into BC7 arrays.
    /// No resampling and no mip levels of its own (add_texture's)
    pub fn add_texture_levels(&mut self, d: &TextureLevels) -> Result<TextureId> {
        let dev = self.dev.clone();
        self.textures.add_levels(&dev, d)
    }

    /// (GAME2 wave 3a) the texture arrays are BC7 (RendererDesc::compressed_textures on a device with BC textures)
    /// (GAME2 wave 4b) room for `layers` textures of `size` texels (128 ..= 2048, a power of two) in one colour space, made
    /// now: an array grows by copying every layer it holds, so a stream of textures that grows it several times stalls a
    /// frame each time (a world's textures can be reserved before they stream in).  Invalid for another size; nothing when
    /// there is room; at most the device's array layers; exactly so many, where a growing array doubles
    pub fn reserve_textures(&mut self, size: u32, srgb: bool, layers: u32) -> Result<()> {
        self.textures.reserve(&self.dev, size, srgb, layers)
    }

    pub fn compressed_textures(&self) -> bool {
        self.textures.compressed()
    }

    /// (G7f) a texture goes: its id is invalid from now on, its layer is used again by the next texture of its class and
    /// colour space (the arrays do not shrink).  Invalid for a texture the renderer does not have and one that a material
    /// names (set_material without it, or remove_material, first).  A scene prepared before the removal does not record
    /// (Invalid): it prepares again
    pub fn remove_texture(&mut self, id: TextureId) -> Result<()> {
        self.textures.remove(id)?;
        self.removals = self.removals.wrapping_add(1);
        Ok(())
    }

    pub fn texture_info(&self, id: TextureId) -> Option<TextureInfo> {
        self.textures.info_of(id)
    }

    /// (GAME2 L2, R4) the texture `id` from now on these levels (TextureLevels, as add_texture_levels takes them; the same colour
    /// space): another size goes into its class's array, the layer it had comes free for the next texture, and every material
    /// that names it samples the new levels from the next frame on.  Its id stays: what streams a texture's levels in and out
    /// (larger as it comes near, smaller as it goes) does not touch the materials.  Frames in flight finish with the old
    /// layer first (as remove_texture).  Not for the textures of a material's detail (MaterialDesc::detail): their rows are
    /// not written anew.  Invalid for a texture the renderer does not have or another colour space
    pub fn replace_texture_levels(&mut self, id: TextureId, d: &TextureLevels) -> Result<()> {
        let dev = self.dev.clone();
        let info = self.textures.replace_levels(&dev, id, d)?;
        let Some(info) = self.textures.info_of(id).filter(|n| *n != info) else { return Ok(()) };
        for i in 0..self.materials.len() {
            let mut changed = false;
            for (k, &t) in self.material_tex[i].iter().enumerate() {
                if t == id.0 {
                    let w = &mut self.materials[i][TEXTURE_WORDS + k];
                    *w = texture::Textures::moved_word(*w, &info);
                    changed = true;
                }
            }
            if changed {
                self.mark_material(i as u32);
            }
        }
        Ok(())
    }

    /// (GAME2 wave 5) textures seen at a slant keep their detail along them: up to `samples` along the longer side of a pixel's
    /// print (1, as at first: trilinear; 2, 4, 8, 16), at most what the device has (Limits::max_anisotropy; 1 without
    /// Features::anisotropy) -> what it is now.  For textures with Sampling::LINEAR; frames in flight keep the old sampler
    pub fn set_anisotropy(&mut self, samples: u16) -> Result<u16> {
        self.textures.set_anisotropy(&self.dev, samples)
    }

    pub fn anisotropy(&self) -> u16 {
        self.textures.anisotropy
    }

    /// live textures
    pub fn texture_count(&self) -> u32 {
        self.textures.count()
    }

    /// bytes of GPU memory the texture arrays take
    pub fn texture_bytes(&self) -> u64 {
        self.textures.bytes()
    }

    /// (GAME2 foundation round, S35) the texture arrays there are: (texels a side, sRGB, layers in use, layers, bytes)
    pub fn texture_classes(&self) -> Vec<(u32, bool, u32, u32, u64)> {
        self.textures.classes()
    }

    /// (tests) the array of a size class and colour space (layers: TextureInfo::layer), None without a texture
    pub fn texture_array(&self, class: u32, srgb: bool) -> Option<&Texture> {
        self.textures.array(class, srgb)
    }

    /// a row of the table; its textures must be this renderer's
    pub fn add_material(&mut self, m: &Material) -> Result<MaterialId> {
        self.add_material_desc(&MaterialDesc::new(*m))
    }

    /// (G7f) a row of the table with glTF's BLEND and doubleSided (MaterialDesc); its textures must be this renderer's.
    /// The first blended or double-sided material makes the pipelines they need
    pub fn add_material_desc(&mut self, d: &MaterialDesc) -> Result<MaterialId> {
        let words = d.words(&self.textures)?;
        self.pipelines_for(d)?;
        let Some((i, id)) = self.material_ids.make() else { return Err(GpuError::Unsupported("add_material: no place left for a material (2^24)")) };
        let tex = d.textures();
        self.textures.use_all(&tex, true);
        if i == self.materials.len() {
            self.materials.push(words);
            self.material_tex.push(tex);
        } else {
            // (G7f) a place a removed material left (no instance used it); scenes see its class with the instances that
            // take the new id
            self.materials[i] = words;
            self.material_tex[i] = tex;
        }
        self.mark_material(i as u32);
        look::set_detail(self, i, d.second_row().as_ref())?;
        self.counts.reg.lock().set(Kind::Material, i, id);
        Ok(MaterialId(id))
    }

    /// (GAME2, the region's houses) materials that one mesh may mix, so that a whole block of a town is one draw instead of one for plaster, one for bricks,
    /// one for tiles: rows of the table one after the other, their ids.  An instance takes the first; which of them a triangle is of, the length of
    /// its corners' normals says (`family_normal(k)` for the k-th; a smooth surface's may shorten between its corners to a third).  2 ..= 31 opaque,
    /// single-sided materials without the cartoon look (Invalid otherwise); only scenes with look.wgsl's pipelines tell them apart
    pub fn add_material_family(&mut self, all: &[MaterialDesc]) -> Result<Vec<MaterialId>> {
        if !(2..=31).contains(&all.len()) || all.iter().any(|d| d.alpha_class() != AlphaClass::Opaque || d.double_sided || d.toon.is_some()) {
            return Err(GpuError::Invalid("add_material_family: 2 ..= 31 opaque, single-sided materials without the cartoon look"));
        }
        // (places in a row: those that removed materials left between others are given back)
        let mut ids: Vec<MaterialId> = Vec::new();
        let mut spare = Vec::new();
        while ids.len() < all.len() {
            let id = self.add_material_desc(&all[ids.len()])?;
            if let (Some(l), Some(i)) = (ids.last().and_then(|l| self.material_ids.get(l.0)), self.material_ids.get(id.0)) && i != l + 1 {
                spare.append(&mut ids);
                spare.push(id);
                continue;
            }
            ids.push(id);
        }
        for id in spare {
            self.remove_material(id)?;
        }
        if let Some(i) = self.material_ids.get(ids[0].0) {
            self.materials[i][FLAGS_WORD] |= FLAG_FAMILY;
            self.mark_material(i as u32);
        }
        Ok(ids)
    }

    /// a row of the table; the next frame shows it.  A new alpha class moves the material's instances to the lists of
    /// that class with their scenes' next prepare.  (G7f) The material stays blended, double-sided, cartoon and of leaves as it was
    /// (set_material_desc changes those)
    pub fn set_material(&mut self, id: MaterialId, m: &Material) -> Result<()> {
        let Some(i) = self.material_ids.get(id.0) else { return Err(GpuError::Invalid("set_material: no such material")) };
        let flags = self.materials[i][FLAGS_WORD];
        let w = self.materials[i][TOON_WORD];
        let unit = |k: u32| ((w >> k) & 255) as f32 / 255.0;
        let toon = (flags & FLAG_TOON != 0).then(|| Toon { bands: w & 255, softness: unit(8), rim: unit(16), rim_width: unit(24) });
        let detail = look::detail_of(self, i);
        // (rooms keep theirs in the same place)
        let rooms = detail.filter(|_| flags & (FLAG_ROOMS | FLAG_STOREYS) != 0).and_then(|d| Some(Rooms { inside: d.albedo?, cells: [d.scale as u32, (d.strength * 64.0) as u32], storeys: flags & FLAG_STOREYS != 0, weather: d.weather }));
        let detail = detail.filter(|_| rooms.is_none());
        self.set_material_desc(id, &MaterialDesc { material: *m, blend: flags & FLAG_BLEND != 0, double_sided: flags & FLAG_DOUBLE != 0, toon, detail, leaves: (flags & FLAG_LEAVES != 0).then(|| Leaves::of_word(self.materials[i][LEAVES_WORD])), rooms })
    }

    /// (G7f) a row of the table with glTF's BLEND and doubleSided; the next frame shows it.  A new alpha class or side
    /// moves the material's instances to their new lists with their scenes' next prepare
    pub fn set_material_desc(&mut self, id: MaterialId, d: &MaterialDesc) -> Result<()> {
        let Some(i) = self.material_ids.get(id.0) else { return Err(GpuError::Invalid("set_material: no such material")) };
        let mut words = d.words(&self.textures)?;
        self.pipelines_for(d)?;
        let row = &mut self.materials[i];
        // (the first of a family stays that)
        words[FLAGS_WORD] |= row[FLAGS_WORD] & FLAG_FAMILY;
        if Kindof::of_words(row) != Kindof::of_words(&words) {
            self.class_gen = self.class_gen.wrapping_add(1);
        }
        *row = words;
        let tex = d.textures();
        self.textures.use_all(&self.material_tex[i], false);
        self.textures.use_all(&tex, true);
        self.material_tex[i] = tex;
        self.mark_material(i as u32);
        look::set_detail(self, i, d.second_row().as_ref())
    }

    /// (G7f) a material goes: its id is invalid from now on, its textures lose a user, its place gets the next material
    /// with a new id.  Invalid for a material the renderer does not have and one that instances of a scene use.  A scene
    /// prepared before the removal does not record (Invalid): it prepares again
    pub fn remove_material(&mut self, id: MaterialId) -> Result<()> {
        let Some(i) = self.material_ids.get(id.0) else { return Err(GpuError::Invalid("remove_material: no such material")) };
        {
            let mut reg = self.counts.reg.lock();
            let e = &mut reg.materials[i];
            if e.scenes > 0 {
                return Err(GpuError::Invalid("remove_material: instances of a scene use it"));
            }
            e.id = store::DEAD;
        }
        self.textures.use_all(&self.material_tex[i], false);
        self.material_tex[i] = [u32::MAX; 5];
        look::drop_detail(self, i);
        self.material_ids.kill(i);
        self.removals = self.removals.wrapping_add(1);
        Ok(())
    }

    /// (G7f) live materials
    pub fn material_count(&self) -> u32 {
        self.material_ids.count()
    }

    /// whether the material is there (false once it was removed)
    pub fn has_material(&self, id: MaterialId) -> bool {
        self.material_ids.get(id.0).is_some()
    }

    /// the alpha class of a material (Opaque for one the renderer does not have)
    pub fn alpha_class(&self, id: MaterialId) -> AlphaClass {
        self.material_ids.get(id.0).map_or(AlphaClass::Opaque, |i| AlphaClass::of_words(&self.materials[i]))
    }

    /// (G7f) a material is double-sided (false for one the renderer does not have)
    pub fn double_sided(&self, id: MaterialId) -> bool {
        self.material_ids.get(id.0).is_some_and(|i| self.materials[i][FLAGS_WORD] & FLAG_DOUBLE != 0)
    }

    /// (G7f) what decides a live material's lists (scenes: their instances' materials are alive)
    pub(crate) fn kind_of(&self, id: u32) -> Kindof {
        self.material_ids.get(id).map_or(Kindof { class: AlphaClass::Opaque, double: false }, |i| Kindof::of_words(&self.materials[i]))
    }

    fn mark_material(&mut self, i: u32) {
        self.material_dirty = Some(self.material_dirty.map_or((i, i + 1), |(a, b)| (a.min(i), b.max(i + 1))));
    }

    /// (Scene::prepare) what the last prepare sent may not have reached a frame: the whole table again
    pub(crate) fn resend_materials(&mut self) {
        if !self.materials.is_empty() {
            self.material_dirty = Some((0, self.materials.len() as u32));
        }
        // (GAME2 wave 2b) and the detail table
        self.look.up_done.set(false);
    }

    /// a depth buffer the renderer keeps, for frames recorded with depth None (sampled too: the occlusion test builds
    /// its pyramid from it)
    pub fn set_size(&mut self, w: u32, h: u32) -> Result<()> {
        if self.depth.as_ref().is_some_and(|d| (d.width(), d.height()) == (w, h)) {
            return Ok(());
        }
        self.depth = Some(self.dev.create_texture(&TextureDesc::d2(w, h, Format::Depth32Float, TextureUsage::DEPTH_TARGET | TextureUsage::SAMPLED))?);
        self.depth_used.set(false);
        Ok(())
    }

    /// (G5d; tests) the renderer's own depth buffer (set_size)
    pub fn depth_texture(&self) -> Option<&Texture> {
        self.depth.as_ref()
    }

    /// (G5d; tests) the occlusion test's pyramid of a depth attachment as the last frame with it built it: mip k - 1
    /// holds level k (the smallest depth of 2^k x 2^k pixels), in Layout::Sampled; None when no record used it lately
    pub fn pyramid(&self, depth: &TextureView) -> Option<&Texture> {
        hiz::of(&self.hiz, depth).map(|p| p.texture())
    }

    /// (Scene::prepare) the table's changes for the next frame's commands
    pub(crate) fn prepare_materials(&mut self) -> Result<u64> {
        // (G5d) the pyramids of depth attachments no record used lately go; (G7f) the outlines' groups and FXAA's images too
        hiz::prune(&mut self.hiz, self.hiz_clock.get().saturating_sub(hiz::KEEP));
        post::prune(&mut self.post_nodes, self.hiz_clock.get().saturating_sub(hiz::KEEP));
        hdr::prune(&mut self.look.nodes, self.hiz_clock.get().saturating_sub(hiz::KEEP));
        // the last ones never reached a frame: all of it again
        if !self.material_up_done.get() {
            self.material_dirty = Some((0, self.materials.len() as u32));
        }
        // (GAME2 wave 2b) the detail table's changed rows
        let detail_bytes = look::prepare_details(self, false)?;
        let n = self.materials.len() as u32;
        if n > self.material_cap {
            self.material_cap = n.max(self.material_cap * 2);
            self.material_buf = self.dev.create_buffer(&BufferDesc { size: MATERIAL_BYTES * self.material_cap as u64, usage: BufferUsage::STORAGE, memory: MemoryKind::Device })?;
            self.bindings_gen += 1;
            self.material_dirty = Some((0, n));
        }
        let Some((a, b)) = self.material_dirty.take() else { return Ok(detail_bytes) };
        let size = (b - a) as u64 * MATERIAL_BYTES;
        let up = self.dev.create_buffer(&BufferDesc { size, usage: BufferUsage::NONE, memory: MemoryKind::Upload })?;
        up.write(0, &self.materials[a as usize..b as usize])?;
        self.material_up = Some((up, a as u64 * MATERIAL_BYTES, size));
        self.material_up_done.set(false);
        Ok(size + detail_bytes)
    }

    /// one frame of a prepared scene into e: its uploads, its culling, its render pass with a clear of
    /// colour and depth as the attachments say.  depth None: the renderer's own (set_size), cleared.
    /// (G5d) With the occlusion test (Scene::set_occlusion, and a depth attachment with TextureUsage::SAMPLED) the
    /// pass is two: phase 1 with the attachments' load and their `before`, phase 2 that keeps what phase 1 drew and
    /// ends in their `store` and `after`
    pub fn record<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, color: ColorAttachment<'a>, depth: Option<DepthAttachment<'a>>) -> Result<()> {
        if !Arc::ptr_eq(&s.counts, &self.counts) {
            return Err(GpuError::Invalid("record: a scene of another Renderer"));
        }
        if !s.prepared {
            return Err(GpuError::Invalid("record: Scene::prepare comes first"));
        }
        // (G7f) a frame may draw meshes: the next removal needs a submission after it
        self.records.set(self.records.get() + 1);
        // (what went up does not hold them: the visibility shader would read and write beyond its buffers)
        if s.stale {
            return Err(GpuError::Invalid("record: instances came or changed their mesh after Scene::prepare"));
        }
        // (G7f) a place prepare's lists and rows name may already hold another mesh, material or texture
        if s.seen_removals != self.removals {
            return Err(GpuError::Invalid("record: a mesh, material or texture was removed after Scene::prepare"));
        }
        if color.view.format() != self.desc.color {
            return Err(GpuError::Invalid("record: the colour target is not in the renderer's format"));
        }
        // (GAME2 wave 2b) as given: the background's radiance of a scene in linear light
        let clear_linear = color.clear;
        // (G5e2) the clear colour is linear light like the rest: encoded as the fragment shaders encode (an sRGB
        // target's hardware does the same with it)
        let color = if self.desc.encodes_srgb() { ColorAttachment { clear: srgb_clear(color.clear), ..color } } else { color };
        let depth = match depth {
            Some(d) => {
                if d.view.format() != Format::Depth32Float {
                    return Err(GpuError::Invalid("record: reverse Z wants a Depth32Float attachment"));
                }
                if d.load == Load::Clear && d.clear != DEPTH_CLEAR {
                    return Err(GpuError::Invalid("record: reverse Z: a depth attachment clears to DEPTH_CLEAR"));
                }
                d
            }
            None => {
                let Some(d) = &self.depth else { return Err(GpuError::Invalid("record: no depth attachment: Renderer::set_size") ) };
                if color.view.size() != (d.width(), d.height()) {
                    return Err(GpuError::Invalid("record: the colour target and the renderer's depth buffer differ in size"));
                }
                let before = if self.depth_used.replace(true) { Layout::DepthTarget } else { Layout::Undefined };
                DepthAttachment { view: d.view(), load: Load::Clear, clear: DEPTH_CLEAR, store: false, before, after: Layout::DepthTarget }
            }
        };
        let f = &s.frames[s.slot];
        let ts = match &s.ts {
            Some(ts) if s.stats_on => Some(ts),
            _ => None,
        };
        let base = s.slot as u32 * STAMPS;
        if let Some(ts) = ts {
            e.reset_timestamps(ts, base, STAMPS);
            e.timestamp(ts, base);
        }
        // (L1) the finer marks of Scene::set_pass_detail (none without it)
        let mut mk = match s.detail.stamps(s.stats_on) {
            Some(dts) => detail::Marks::begin(e, Some(dts), s.slot),
            None => detail::Marks::none(),
        };
        let cascades = s.cascades().len();
        let n = s.slots.len() as u32;
        let lists = s.lists.len() as u64;
        // (G5d) the occlusion test needs a depth buffer it can read; its pyramid is the attachment's
        let now = self.hiz_clock.get() + 1;
        self.hiz_clock.set(now);
        let pyramid = if s.occlusion && s.culling && n > 0 && lists > 0 && depth.view.usage().contains(TextureUsage::SAMPLED) {
            hiz::find(&self.hiz, &self.dev, &self.hiz_maker, depth.view, now)?
        } else {
            None
        };
        // (G7f) outlines read the depth buffer, FXAA draws the scene into an image of its own (both kept per depth attachment)
        let outline = s.outline.is_some();
        let fxaa = s.antialias == post::Antialias::Fxaa;
        // (FXAA reads its image through a bilinear sampler: 32-bit floats are not filterable everywhere, the browser
        // refuses them)
        if fxaa && matches!(self.desc.color, Format::Rgba32Float | Format::Rg32Float | Format::R32Float) {
            return Err(GpuError::Invalid("record: FXAA takes no 32-bit float target (it is not filterable everywhere)"));
        }
        if outline && !depth.view.usage().contains(TextureUsage::SAMPLED) {
            return Err(GpuError::Invalid("record: outlines need a depth attachment with TextureUsage::SAMPLED"));
        }
        let node = if outline || fxaa { Some(post::find(&self.post_nodes, depth.view, now)) } else { None };
        let outline_group = match (outline, node) {
            (true, Some(nd)) => Some(nd.outline(&self.dev, &self.post)?),
            _ => None,
        };
        let image = match (fxaa, node) {
            (true, Some(nd)) => Some(nd.image(&self.dev, &self.post, self.desc.color)?),
            _ => None,
        };
        // (G7f) the viewmodel's view, the particles
        let vm = s.vm.as_ref().filter(|_| s.viewmodel().is_some());
        let parts = s.particles.as_ref().filter(|p| p.cs_group.is_some() && p.render.is_some() && p.list.sort.is_some());
        // (engine wave 1) smoke, dust and fire
        let smoke = self.smoke_now(s, depth.view, now)?;
        // the frame before read and wrote everything this one writes (the shadow map: its passes' own layout
        // transitions, Sampled -> DepthTarget -> Sampled)
        e.barrier(Access::COPY_READ | Access::COPY_WRITE | Access::COMPUTE_READ | Access::COMPUTE_WRITE | Access::INDIRECT | Access::INDEX_VERTEX | Access::GRAPHICS_READ,
                  Access::COPY_READ | Access::COPY_WRITE | Access::COMPUTE_READ | Access::COMPUTE_WRITE);
        self.blank_now(e);
        // (G5d) every slot counts as seen (a new buffer, every slot sent anew); before scatter clears the bits of changed
        // slots, after the frame before's phase 2 wrote them (the barrier above)
        if s.reset_hidden {
            e.fill_buffer(&s.hidden, 0, s.hidden.size(), 0);
            if s.changed > 0 {
                e.barrier(Access::COPY_WRITE, Access::COMPUTE_READ | Access::COMPUTE_WRITE);
            }
        }
        e.copy_buffer(&f.stage, 0, &s.view.ubo, 0, VIEW_BYTES);
        e.copy_buffer(&f.stage, LIGHTS_AT, &s.lights, 0, LIGHTS_BYTES);
        // (GAME2 wave 1c) the terrain's uniform block and patches
        if let Some(t) = &s.terrain {
            t.copies(e, s.slot);
        }
        // (GAME2 wave 2a) the skinning pass's jobs and palettes
        self.skin_copies(e, s);
        // (GAME2 wave 5) what moved since the last frame (the posed vertices of then, before the skinning pass writes the new ones)
        self.temporal_copies(e, s);
        // (GAME2 engine wave 1) the plants' block and squares
        self.plant_copies(e, s);
        self.far_copies(e, s);
        // ((GAME2 wave 4b) with the casters' test the planes behind the view)
        let cascade_bytes = if s.casters_on() { CASCADE_VIEW_BYTES } else { VIEW_BYTES };
        for k in 0..cascades {
            e.copy_buffer(&f.stage, CASCADE_AT + k as u64 * CASCADE_STRIDE, &s.cascades[k].ubo, 0, cascade_bytes);
        }
        // (G5c) the point and spot lights, when they changed (the barrier below makes them visible to the
        // fragment shader; the one above waited for the frame before's reads)
        if let (n @ 1.., Some(up)) = (s.punctual_up, &f.punctual) {
            e.copy_buffer(up, 0, &s.punctual_buf, 0, n as u64 * scene::PUNCTUAL_BYTES);
        }

        if !self.material_up_done.replace(true) {
            if let Some((up, at, size)) = &self.material_up {
                e.copy_buffer(up, 0, &self.material_buf, *at, *size);
            }
        }
        // (GAME2 wave 2b) the detail table's rows; the scene's Look (behind draw.wgsl's Lights in its lights buffer) and, in linear
        // light, its Hdr block into the renderer's
        if !self.look.up_done.replace(true) {
            if let Some((up, at, size)) = &self.look.up {
                e.copy_buffer(up, 0, &self.look.buf, *at, *size);
            }
        }
        if let Some(v) = s.look.variant {
            e.copy_buffer(&f.stage, look::LOOK_AT, &s.lights, look::LOOK_OFFSET, look::LOOK_BYTES);
            if let (true, Some(p)) = (v != look::Variant::Plain, &self.look.post) {
                e.copy_buffer(&f.stage, look::HDR_AT, &p.ubo, 0, look::HDR_BYTES);
            }
            // (engine wave 1) the air's block (zeros without it: look.wgsl's pipelines read it)
            e.copy_buffer(&f.stage, look::AIR_AT, &self.shadow.air.ubo, 0, air::AIR_BYTES);
        }
        // (G7f) the blended instances' list: no instances yet; their blocks' arguments: none yet
        if let (true, Some(b)) = (s.blend_on, &s.blocks) {
            e.copy_buffer(&f.stage, BLEND_AT, &s.blend.buf, 0, BLEND_HEAD);
            e.copy_buffer(&f.stage, BLEND_AT + BLEND_HEAD, &b.args, 0, BLEND_ARGS);
        }
        // (G7f) the viewmodel's view; the outline's uniform block; the particles: a new ring cleared, those born for this frame
        // into it, the frame, the list's head (6 vertices per particle, none counted yet)
        if let Some(v) = vm {
            e.copy_buffer(&f.stage, VM_AT, &v.ubo, 0, VIEW_BYTES);
        }
        if outline {
            e.copy_buffer(&f.stage, POST_AT, &self.post.ubo, 0, post::OUTLINE_BYTES);
        }
        if let Some(p) = parts {
            p.ring.record(e, f.spawn.as_ref());
            e.copy_buffer(&f.stage, PFRAME_AT, &p.frame_ubo, 0, PFRAME_BYTES);
            e.copy_buffer(&f.stage, PHEAD_AT, &p.list.buf, 0, BLEND_HEAD);
        }
        self.smoke_copies(e, s);
        self.water_copies(e, s);
        if let Some(up) = &s.full_up {
            let n = s.slots.len() as u64;
            e.copy_buffer(up, 0, &s.spheres, 0, n * 16);
            e.copy_buffer(up, n * 16, &s.list_of, 0, n * 4);
            e.copy_buffer(up, n * 20, &s.instances, 0, n * 64);
        }
        if s.changed > 0 {
            let Some(group) = &f.scatter_group else { return Err(GpuError::Invalid("record: Scene::prepare comes first")) };
            e.set_compute_pipeline(&self.scatter);
            e.set_bind_group(0, group);
            e.push_constants(0, &[s.changed]);
            e.dispatch(s.changed.div_ceil(WG_SCATTER), 1, 1);
        }
        let lists = s.lists.len() as u64;
        if let Some(up) = &s.lists_up {
            let info = s.info_len as u64 * 16;
            e.copy_buffer(up, 0, &s.list_first, 0, info);
            e.copy_buffer(up, info, &s.template, 0, lists * DRAW_BYTES);
            e.barrier(Access::COPY_WRITE, Access::COPY_READ);
        }
        if lists > 0 {
            e.copy_buffer(&s.template, 0, &s.view.draws, 0, lists * DRAW_BYTES);
            e.copy_buffer(&s.template, 0, &s.late.draws, 0, lists * DRAW_BYTES);
            for v in &s.cascades[..cascades] {
                e.copy_buffer(&s.template, 0, &v.draws, 0, lists * DRAW_BYTES);
            }
            if let Some(v) = vm {
                e.copy_buffer(&s.template, 0, &v.draws, 0, lists * DRAW_BYTES);
            }
            // (GAME2 engine wave 1) the far shadows' view from above
            if let Some(v) = s.far.as_ref().filter(|f| f.tops).and_then(|f| f.view.as_ref()) {
                e.copy_buffer(&s.template, 0, &v.draws, 0, lists * DRAW_BYTES);
            }
        }
        // the copies (views, lights, draw records from the template, changes) and scatter's writes before culling
        // reads them and before the vertex and fragment shaders read views, lights, instances and materials (and
        // before the stats copy phase 2's untouched records when it does not run)
        e.barrier(Access::COPY_WRITE | Access::COMPUTE_WRITE, Access::COMPUTE_READ | Access::COMPUTE_WRITE | Access::GRAPHICS_READ | Access::COPY_READ);
        // (GAME2 wave 2a) the posed meshes' vertices (its time counts as the uploads'; the barrier after the visibility makes
        // them visible to the vertex shaders, the one at the frame's start waited for the frame before's reads)
        self.skin_dispatch(e, s);
        if let Some(ts) = ts {
            e.timestamp(ts, base + 1);
        }
        mk.at(e, detail::M_UPLOADS);
        // (G5d) with the occlusion test phase 1: what phase 2 of the frame before saw; (G7f) without it the camera's
        // culling collects the blended instances (main_blend)
        let all = !s.culling as u32;
        let collect = pyramid.is_none() && s.blend_on;
        let camera = if pyramid.is_some() { &self.cull_early } else if collect { &self.cull_blend } else { &self.cull };
        self.cull(e, s, &s.view, camera, &[n, all, 1 << 20], None);
        // (G7f) without the occlusion test: the blended instances sorted (each step waits for the writes before it)
        if collect {
            self.sort(e, s);
        }
        if let Some(ts) = ts {
            e.timestamp(ts, base + 2);
        }
        mk.at(e, detail::M_CULL);
        // (G5c) each cascade's own visibility: its planes, its counts and lists, nothing shared written
        for k in 0..CASCADES_MAX {
            if k < cascades && !s.cascade_skip[k] {
                self.cull(e, s, &s.cascades[k], &self.cull, &[n, all, 1 << (16 + k)], None);
            }
            if let Some(ts) = ts {
                e.timestamp(ts, base + 3 + k as u32);
            }
            mk.at(e, detail::M_CULL_CASCADE + k as u32);
        }
        // (GAME2 engine wave 1) the far shadows' view from above, when this frame draws it
        if let Some(v) = s.far.as_ref().filter(|f| f.tops).and_then(|f| f.view.as_ref()) {
            self.cull(e, s, v, &self.cull, &[n, all, far_shadow::FAR_BIT], None);
        }
        // (G7f) the viewmodel's view; the particles' motion into their list, sorted
        if let Some(v) = vm {
            self.cull(e, s, v, &self.cull_vm, &[n, all, 0], None);
        }
        if let (Some(p), Some(g), Some(sg)) = (parts, parts.and_then(|p| p.cs_group.as_ref()), parts.and_then(|p| p.list.sort.as_ref())) {
            e.set_compute_pipeline(&self.post.particles_cs);
            e.set_bind_group(0, g);
            e.dispatch(p.ring.cap.div_ceil(64), 1, 1);
            self.sort_list(e, sg, p.list.cap);
        }
        // (GAME2 engine wave 1) the plants around the camera that cast into the first cascades (their own lists: nothing of the
        // culls' is read)
        self.plant_place(e, s, true, None);
        // every view's counts and lists before the indirect draws and the vertex shaders read them; (G7f) the sorted
        // blended instances before their draw, the particles' list
        e.barrier(Access::COMPUTE_WRITE, Access::INDIRECT | Access::GRAPHICS_READ | Access::COPY_READ);
        if let (true, Some(rb), true) = (s.stats_on, &f.readback, lists > 0) {
            e.copy_buffer(&s.view.draws, 0, rb, 0, lists * DRAW_BYTES);
            // (G7f part 2: without blended instances nothing wrote the blended draw's place, and FrameStats added what the
            // memory held there: on llvmpipe garbage; 0 instead)
            if !s.blend_on {
                e.fill_buffer(rb, rb.size() - BLEND_HEAD, BLEND_HEAD, 0);
            }
            if pyramid.is_none() {
                e.copy_buffer(&s.late.draws, 0, rb, (rb.size() - BLEND_HEAD) / 2, lists * DRAW_BYTES);
                if s.blend_on {
                    e.copy_buffer(&s.blend.buf, 0, rb, rb.size() - BLEND_HEAD, BLEND_HEAD);
                }
            }
        }
        // (L1) the cascades' draw records for Scene::set_pass_detail (the barrier at the end makes them readable)
        if let Some((rb, stride)) = s.detail.readback(s.slot, s.stats_on) {
            for k in 0..cascades.min(CASCADES_MAX) {
                e.copy_buffer(&s.cascades[k].draws, 0, rb, k as u64 * stride, stride);
            }
        }
        mk.at(e, detail::M_CULL_OTHER);
        // (G5c) a depth pass per cascade into its layer; the pass's barriers: Sampled -> DepthTarget waits for
        // the shaders that read the map before (the last frame's main pass), DepthTarget -> Sampled makes the
        // depth writes visible to the shaders after (this frame's main pass)
        for k in 0..CASCADES_MAX {
            if k < cascades && !s.cascade_skip[k] {
                let layer = DepthAttachment { view: &self.shadow.layers[k], load: Load::Clear, clear: DEPTH_CLEAR, store: true, before: Layout::Sampled, after: Layout::Sampled };
                e.begin_render(&RenderPassDesc { color: &[], depth: Some(layer) });
                self.draw_shadow(e, s, &s.cascades[k]);
                mk.at(e, detail::M_CASCADE + 4 * k as u32);
                // (GAME2 wave 4b) impostors toward the sun
                self.draw_impostors(e, s, &s.cascades[k], &self.imp_shadow, false);
                mk.at(e, detail::M_CASCADE + 4 * k as u32 + 1);
                // (GAME2 engine wave 1) the plants cast into the near ones
                self.draw_plant_shadows(e, s, k);
                mk.at(e, detail::M_CASCADE + 4 * k as u32 + 2);
                // (GAME2 wave 1c) the terrain casts
                if let Some(t) = &s.terrain {
                    t.draw(e, self, 1 + k, true);
                }
                e.end_render();
            }
            if let Some(ts) = ts {
                e.timestamp(ts, base + 7 + k as u32);
            }
            mk.at(e, detail::M_CASCADE + 4 * k as u32 + 3);
        }
        // (GAME2 engine wave 1) the far shadows' maps, the part of them this frame makes
        if let Some(ts) = ts {
            e.timestamp(ts, base + STAMP_FAR);
        }
        self.far_passes(e, s);
        if let Some(ts) = ts {
            e.timestamp(ts, base + STAMP_FAR + 1);
        }
        mk.at(e, detail::M_FAR);
        // (GAME2 wave 2b) a scene in linear light: its passes into images of the renderer's and the passes after them (hdr.rs)
        if let Some(v) = s.look.variant.filter(|v| *v != look::Variant::Plain) {
            let ctx = hdr::Ctx { color, clear: clear_linear, depth, pyramid, outline: outline_group, image, vm, parts, smoke, ts, base, now, marks: mk };
            return self.record_hdr(e, s, v, ctx);
        }
        // (G5d) phase 1 keeps colour and depth for phase 2 and leaves the depth buffer to the pyramid's compute shader:
        // its pass ends with DepthTarget -> Sampled (late fragment tests and depth writes before the shaders' reads),
        // phase 2's begins with Sampled -> DepthTarget (the pyramid's reads before the depth test writes again).  (G7f) The
        // passes that write the scene's colour (the target, or FXAA's image): phase 1 (or the only one), phase 2, the outline,
        // one for the blended instances and particles after it (with an outline; else they end the last pass); those with
        // the depth buffer: phase 1, phase 2, that last one.  Between two of them colour and depth are kept, the depth in
        // Layout::Sampled (the pyramid and the outline read it)
        let scene_color = match image {
            Some(im) => ColorAttachment { view: im.tex.view(), load: Load::Clear, clear: color.clear, store: true, before: Layout::Undefined, after: Layout::Sampled },
            None => color,
        };
        // ((GAME2 engine wave 1) the plants: a pass of their own after the instances'; the smoke over all of it in one of its own, and an empty
        // one at the end that leaves the depth buffer as the caller wants it)
        let plants = s.plants_on();
        let n_color = 1 + pyramid.is_some() as usize + plants as usize + 2 * outline as usize + smoke.is_some() as usize;
        let n_depth = 1 + pyramid.is_some() as usize + plants as usize + outline as usize + smoke.is_some() as usize;
        let cat = |k: usize| {
            let (first, last) = (k == 0, k + 1 == n_color);
            ColorAttachment { load: if first { scene_color.load } else { Load::Keep }, before: if first { scene_color.before } else { Layout::ColorTarget },
                              store: if last { scene_color.store } else { true }, after: if last { scene_color.after } else { Layout::ColorTarget }, ..scene_color }
        };
        let dat = |k: usize| {
            let (first, last) = (k == 0, k + 1 == n_depth);
            DepthAttachment { load: if first { depth.load } else { Load::Keep }, before: if first { depth.before } else { Layout::Sampled },
                              store: if last { depth.store } else { true }, after: if last { depth.after } else { Layout::Sampled }, ..depth }
        };
        e.begin_render(&RenderPassDesc { color: &[cat(0)], depth: Some(dat(0)) });
        self.draw_lists(e, s, &s.view, false);
        mk.at(e, detail::M_P1_LISTS);
        self.draw_impostors(e, s, &s.view, &self.imp_draw, true);
        mk.at(e, detail::M_P1_IMPOSTORS);
        // (GAME2 wave 1c) the terrain after the camera's first lists (what they cover it skips at the depth test), in the
        // occlusion test's pyramid
        if let Some(t) = &s.terrain {
            t.draw(e, self, 0, false);
        }
        mk.at(e, detail::M_P1_TERRAIN);
        // (G7f) the viewmodel, in front of the world (its depth 0.5 ..= 1); with phase 1 (it hides what lies behind it from
        // phase 2)
        if let Some(v) = vm {
            self.draw_lists(e, s, v, true);
        }
        // (G7f) the blended instances last, over everything (with the occlusion test in phase 2, with an outline after it)
        if pyramid.is_none() && !outline && !plants {
            self.draw_blend(e, s);
            self.draw_particles(e, s, parts);
        }
        e.end_render();
        if let Some(ts) = ts {
            e.timestamp(ts, base + 11);
        }
        mk.at(e, detail::M_P1_REST);
        if let Some(p) = pyramid {
            p.record(e, &self.hiz_maker);
            if let Some(ts) = ts {
                e.timestamp(ts, base + 12);
            }
            mk.at(e, detail::M_PYRAMID);
            // phase 2: every instance in the view against the pyramid (its mips Layout::Sampled since the pyramid's
            // barriers); it reads and writes the bits phase 1 read (the barriers since have waited for phase 1)
            self.cull(e, s, &s.late, &self.cull_late, &[n, 0, p.w, p.h, p.levels], Some(&p.read));
            // (G7f) phase 2 collected the blended instances: sorted
            if s.blend_on {
                self.sort(e, s);
            }
            if let Some(ts) = ts {
                e.timestamp(ts, base + 13);
            }
            mk.at(e, detail::M_CULL_LATE);
            // phase 2's counts and lists before its indirect draws and vertex shaders read them
            e.barrier(Access::COMPUTE_WRITE, Access::INDIRECT | Access::GRAPHICS_READ | Access::COPY_READ);
            if let (true, Some(rb)) = (s.stats_on, &f.readback) {
                e.copy_buffer(&s.late.draws, 0, rb, (rb.size() - BLEND_HEAD) / 2, lists * DRAW_BYTES);
                if s.blend_on {
                    e.copy_buffer(&s.blend.buf, 0, rb, rb.size() - BLEND_HEAD, BLEND_HEAD);
                }
            }
            e.begin_render(&RenderPassDesc { color: &[cat(1)], depth: Some(dat(1)) });
            self.draw_lists(e, s, &s.late, false);
            mk.at(e, detail::M_P2_LISTS);
            self.draw_impostors(e, s, &s.late, &self.imp_draw, true);
            if !outline && !plants {
                self.draw_blend(e, s);
                self.draw_particles(e, s, parts);
            }
            e.end_render();
        } else if let Some(ts) = ts {
            e.timestamp(ts, base + 12);
            e.timestamp(ts, base + 13);
        }
        mk.at(e, detail::M_P2_REST);
        // (GAME2 engine wave 1) the plants, placed against this frame's pyramid
        self.plant_stamp(e, ts, base, 0);
        if plants {
            self.plant_place_now(e, s, pyramid);
            self.plant_stamp(e, ts, base, 1);
            mk.at(e, detail::M_PLANTS_PLACE);
            let k = 1 + pyramid.is_some() as usize;
            e.begin_render(&RenderPassDesc { color: &[cat(k)], depth: Some(dat(k)) });
            self.draw_plants(e, s, look::Variant::Plain, false);
            if !outline {
                self.draw_blend(e, s);
                self.draw_particles(e, s, parts);
            }
            e.end_render();
        } else {
            self.plant_stamp(e, ts, base, 1);
        }
        self.plant_stamp(e, ts, base, 2);
        mk.at(e, detail::M_PLANTS_DRAW);
        // (G7f) the outline over the opaque image (the depth buffer read in Layout::Sampled), then the blended instances and the
        // particles in a pass of their own (it takes the depth buffer back for their depth test and ends as the caller said)
        if let Some(g) = outline_group {
            let k = 1 + pyramid.is_some() as usize + plants as usize;
            e.begin_render(&RenderPassDesc { color: &[cat(k)], depth: None });
            e.set_render_pipeline(&self.post.outline);
            e.set_bind_group(0, g);
            e.draw(3, 1, 0, 0);
            e.end_render();
            e.begin_render(&RenderPassDesc { color: &[cat(k + 1)], depth: Some(dat(k)) });
            self.draw_blend(e, s);
            self.draw_particles(e, s, parts);
            e.end_render();
        }
        mk.at(e, detail::M_BLEND);
        // (engine wave 1) the smoke: its layer, then over the picture, its streaks with it
        if let Some(n) = &smoke {
            self.smoke_layer(e, n);
            e.begin_render(&RenderPassDesc { color: &[cat(n_color - 1)], depth: None });
            self.smoke_over(e, n, false);
            self.smoke_sparks(e, n, false);
            e.end_render();
            e.begin_render(&RenderPassDesc { color: &[], depth: Some(dat(n_depth - 1)) });
            e.end_render();
        }
        mk.at(e, detail::M_SMOKE);
        // (G7f) FXAA from the scene's image into the target (it covers every pixel)
        if let Some(im) = image {
            e.begin_render(&RenderPassDesc { color: &[ColorAttachment { load: Load::Discard, ..color }], depth: None });
            e.set_render_pipeline(&self.post.fxaa);
            e.set_bind_group(0, &im.group);
            e.draw(3, 1, 0, 0);
            e.end_render();
        }
        if let Some(ts) = ts {
            e.timestamp(ts, base + 14);
        }
        mk.at(e, detail::M_LAST);
        mk.end(e);
        if s.stats_on {
            e.barrier(Access::COPY_WRITE, Access::HOST_READ);
        }
        Ok(())
    }

    /// (G5c) one cascade's lists into its depth pass, both sides alike (no culling of faces): opaque lists depth only,
    /// MASK lists with fs_shadow (their holes) unless set_shadow_mask(false).  On Voll neighbouring runs with the same
    /// width of indices and pipeline are one multi-draw (the records lie by width, class and side)
    fn draw_shadow<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, v: &'a scene::ViewLists) {
        if !s.runs.iter().any(|r| r.room) {
            return;
        }
        let holes = |c: AlphaClass| c == AlphaClass::Mask && self.mask_in_shadow;
        // (G7f) blended instances cast no shadows (their lists are not in the cascades' either); (GAME2 wave 4b) impostors cast
        // with their own pipeline (draw_impostors)
        let casts = |c: AlphaClass| c != AlphaClass::Blend;
        let mut bound: Option<bool> = None;
        let mut set = |e: &mut CommandEncoder<'a>, h: bool| -> bool {
            if bound == Some(h) {
                return false;
            }
            bound = Some(h);
            e.set_render_pipeline(if h { &self.shadow_mask } else { &self.shadow_depth });
            e.set_bind_group(0, &v.render);
            e.set_bind_group(1, &self.textures.group);
            true
        };
        if self.multi {
            // (first record, count, wide, holes, room) of the merged runs
            let mut merged: Vec<(u32, u32, bool, bool, bool)> = Vec::new();
            // ((G7f) the viewmodel casts no shadows)
            for r in s.runs.iter().filter(|r| casts(r.class) && !r.vm && !r.imp) {
                let h = holes(r.class);
                match merged.last_mut() {
                    Some(m) if m.0 + m.1 == r.first && m.2 == r.wide && m.3 == h => {
                        m.1 += r.count;
                        m.4 |= r.room;
                    }
                    _ => merged.push((r.first, r.count, r.wide, h, r.room)),
                }
            }
            for &(first, count, wide, h, room) in &merged {
                if room {
                    if set(e, h) {
                        e.push_constants(0, &[0u32]);
                    }
                    self.bind_indices(e, wide);
                    e.draw_indexed_indirect_multi(&v.draws, first as u64 * DRAW_BYTES, count, DRAW_BYTES as u32);
                }
            }
        } else {
            let mut wide = None;
            for &i in &s.order {
                let l = &s.lists[i as usize];
                if l.room > 0 && casts(l.class) && !l.vm && !l.imp {
                    if set(e, holes(l.class)) {
                        wide = None;
                    }
                    if wide != Some(l.wide) {
                        self.bind_indices(e, l.wide);
                        wide = Some(l.wide);
                    }
                    e.push_constants(0, &[l.first]);
                    e.draw_indexed_indirect(&v.draws, l.record as u64 * DRAW_BYTES);
                }
            }
        }
    }

    /// one view's visibility (outside a pass): the camera's (G5d: phase 1 or 2 of the occlusion test), a shadow
    /// cascade's (G5c), each a ViewLists of its own; push: cull.wgsl's Push, hiz: group 1 of phase 2
    fn cull<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, v: &'a scene::ViewLists, pipe: &'a ComputePipeline, push: &[u32], hiz: Option<&'a BindGroup>) {
        let n = s.slots.len() as u32;
        if n == 0 {
            return;
        }
        e.set_compute_pipeline(pipe);
        e.set_bind_group(0, &v.group);
        if let Some(g) = hiz {
            e.set_bind_group(1, g);
        }
        e.push_constants(0, push);
        e.dispatch(n.div_ceil(WG_CULL), 1, 1);
    }

    fn bind_indices<'a>(&'a self, e: &mut CommandEncoder<'a>, wide: bool) {
        if wide {
            e.set_index_buffer(&self.indices32.buf, 0, IndexFormat::U32);
        } else {
            e.set_index_buffer(&self.indices16.buf, 0, IndexFormat::U16);
        }
    }

    /// one view's lists into the running pass: per side (those of instances as they are, then those of mirrored ones with
    /// the pipelines whose front faces are clockwise), alpha class (opaque without a discard, then MASK; blended ones are
    /// draw_blend's) and (G7f) faces (back faces culled, then double-sided), only the combinations with room; (G7f) vm: the
    /// viewmodel's lists, else the world's
    fn draw_lists<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, v: &'a scene::ViewLists, vm: bool) {
        for mirrored in [false, true] {
            for class in AlphaClass::LISTED {
                for double in [false, true] {
                    let mine = |r: &&scene::Run| r.mirrored == mirrored && r.class == class && r.double == double && r.vm == vm && r.room && !r.imp;
                    if !s.runs.iter().any(|r| mine(&r)) {
                        continue;
                    }
                    let pipe = if let Some(p) = s.look.variant.and_then(|v| self.look.pipes(v)) {
                        // (GAME2 wave 2b) look.wgsl's (Scene::prepare made those of its runs)
                        let Some(pipe) = &p.main[double as usize][class.index()][mirrored as usize] else { continue };
                        pipe
                    } else if double {
                        // (a double-sided material made them)
                        let Some(d) = &self.draw_double else { continue };
                        &d[class.index()][mirrored as usize]
                    } else {
                        &self.draw[class.index()][mirrored as usize]
                    };
                    // (GAME2, the region's woods) cards full of leaves lie over each other many times: first what they cover, then the light of
                    // the nearest (look.rs Pipes::mask_cover)
                    let mut passes = [Some(pipe), None];
                    if class == AlphaClass::Mask && s.mask_first {
                        if let Some([cover, lit]) = s.look.variant.and_then(|v| self.look.pipes(v)).and_then(|p| p.mask_cover[double as usize][mirrored as usize].as_ref()) {
                            passes = [Some(cover), Some(lit)];
                        }
                    }
                    for pipe in passes.into_iter().flatten() {
                    e.set_render_pipeline(pipe);
                    e.set_bind_group(0, &v.render);
                    e.set_bind_group(1, &self.textures.group);
                    e.set_bind_group(2, &self.shadow.group);
                    if self.multi {
                        // a combination's lists lie side by side, one run per width of indices (usually one)
                        e.push_constants(0, &[0u32]);
                        for r in s.runs.iter().filter(mine) {
                            self.bind_indices(e, r.wide);
                            e.draw_indexed_indirect_multi(&v.draws, r.first as u64 * DRAW_BYTES, r.count, DRAW_BYTES as u32);
                        }
                    } else {
                        // WebGPU and Vulkan 1.1: no first instance is sure to work; a list's start comes as a push constant
                        let mut bound = None;
                        for &i in &s.order {
                            let l = &s.lists[i as usize];
                            if l.room > 0 && l.mirrored == mirrored && l.class == class && l.double == double && l.vm == vm && !l.imp {
                                if bound != Some(l.wide) {
                                    self.bind_indices(e, l.wide);
                                    bound = Some(l.wide);
                                }
                                e.push_constants(0, &[l.first]);
                                e.draw_indexed_indirect(&v.draws, l.record as u64 * DRAW_BYTES);
                            }
                        }
                    }
                    }
                }
            }
        }
    }

    /// (GAME2 wave 4b) one view's impostor lists into the running pass with `pipe` (main: the shadow map's group too); Voll a
    /// multi-draw per run, Basis a draw per list (as draw_lists)
    pub(crate) fn draw_impostors<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene, v: &'a scene::ViewLists, pipe: &'a RenderPipeline, main: bool) {
        if !s.runs.iter().any(|r| r.imp && r.room) {
            return;
        }
        e.set_render_pipeline(pipe);
        e.set_bind_group(0, &v.render);
        e.set_bind_group(1, &self.textures.group);
        if main {
            e.set_bind_group(2, &self.shadow.group);
        }
        if self.multi {
            e.push_constants(0, &[0u32]);
            for r in s.runs.iter().filter(|r| r.imp && r.room) {
                self.bind_indices(e, r.wide);
                e.draw_indexed_indirect_multi(&v.draws, r.first as u64 * DRAW_BYTES, r.count, DRAW_BYTES as u32);
            }
        } else {
            let mut bound = None;
            for &i in &s.order {
                let l = &s.lists[i as usize];
                if l.room > 0 && l.imp {
                    if bound != Some(l.wide) {
                        self.bind_indices(e, l.wide);
                        bound = Some(l.wide);
                    }
                    e.push_constants(0, &[l.first]);
                    e.draw_indexed_indirect(&v.draws, l.record as u64 * DRAW_BYTES);
                }
            }
        }
    }

    /// (G7f) the particles into the running pass: one draw of their sorted list, six vertices each, blended (premultiplied),
    /// the depth tested and not written
    fn draw_particles<'a>(&'a self, e: &mut CommandEncoder<'a>, _s: &'a Scene, parts: Option<&'a scene::Particles>) {
        let Some(p) = parts else { return };
        let Some(g) = &p.render else { return };
        // (GAME2 wave 2b) into the scene's image in linear light: hdr.rs's pipeline
        match (_s.look.variant, &self.look.post) {
            // (engine wave 1) through the air
            (Some(look::Variant::Hdr | look::Variant::Split), Some(_)) if _s.look.air.is_some() && self.look.air.is_some() => {
                if let Some(a) = self.look.air.as_deref() {
                    e.set_render_pipeline(&a.particles);
                    e.set_bind_group(1, &a.over);
                }
            }
            (Some(look::Variant::Hdr | look::Variant::Split), Some(h)) => e.set_render_pipeline(&h.particles),
            _ => e.set_render_pipeline(&self.post.particles),
        }
        e.set_bind_group(0, g);
        e.draw_indirect(&p.list.buf, 0);
    }

    /// (G7f) the blended instances into the running pass: one draw of their blocks for all of them (the instances sorted
    /// back to front, each one's blocks in the order of its mesh's indices), blended over what is there, the depth tested
    /// and not written
    fn draw_blend<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let (true, Some(pipe), Some(group), Some(b)) = (s.blend_on, &self.blend, &s.blend.render, &s.blocks) else { return };
        // (GAME2 wave 2b) look.wgsl's
        let pipe = s.look.variant.and_then(|v| self.look.blend(v, s.look.air.is_some())).unwrap_or(pipe);
        e.set_render_pipeline(pipe);
        e.set_bind_group(0, group);
        e.set_bind_group(1, &self.textures.group);
        e.set_bind_group(2, &self.shadow.group);
        e.draw_indirect(&b.args, 16);
    }

    /// (G7f) the blended instances back to front (sort.wgsl), then cut into blocks.  The sort: the tiles of SORT_TILE sorted
    /// in workgroup memory, then the stages of a bitonic sort over the whole list (a power of two of them), the distances of
    /// SORT_TILE and more in steps over the list, the shorter ones in the tiles.  Between the steps: their writes before the
    /// next one's reads
    fn sort<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let Some(group) = &s.blend.sort else { return };
        self.sort_list(e, group, s.blend.cap);
        self.cut_blocks(e, s);
    }

    /// (third review) the sorted list cut into blocks (blocks.wgsl): the blocks before each place of it, by sums over tiles
    /// of BLOCK_TILE (a second level of them beyond BLOCK_TILE^2 places), then a dispatch over the blocks themselves; when
    /// every mesh fits into a block, without the sums.
    /// Between the steps: their writes before the next one's reads (and before the indirect dispatch's)
    fn cut_blocks<'a>(&'a self, e: &mut CommandEncoder<'a>, s: &'a Scene) {
        let Some(b) = &s.blocks else { return };
        let (n, k, room) = (s.blend.cap, s.blend_k, b.cap);
        // (where the sums of the tiles lie in `sums`, how many: scene.rs make_blocks)
        let (at1, n1) = (n, n.div_ceil(BLOCK_TILE));
        let (at2, n2) = (n + n1, n1.div_ceil(BLOCK_TILE));
        let step = |e: &mut CommandEncoder<'a>, pipe: usize, at: u32, len: u32, up: u32| {
            e.barrier(Access::COMPUTE_WRITE, Access::COMPUTE_READ | Access::COMPUTE_WRITE);
            e.set_compute_pipeline(&self.blocks[pipe]);
            e.set_bind_group(0, &b.sums_group);
            e.push_constants(0, &[k, at, len, up, room]);
            e.dispatch(len.div_ceil(BLOCK_TILE), 1, 1);
        };
        let [count, up, top, down, one] = [0, 1, 2, 3, 4];
        if s.blocks_one {
            step(e, one, 0, 1, 0);
        } else {
            step(e, count, 0, n, at1);
            if n1 > BLOCK_TILE {
                step(e, up, at1, n1, at2);
                step(e, top, at2, n2, 0);
                step(e, down, at1, n1, at2);
            } else {
                step(e, top, at1, n1, 0);
            }
            step(e, down, 0, n, at1);
        }
        e.barrier(Access::COMPUTE_WRITE, Access::COMPUTE_READ | Access::INDIRECT);
        e.set_compute_pipeline(&self.blocks_expand);
        e.set_bind_group(0, &b.expand_group);
        e.push_constants(0, &[k, 0, if s.blocks_one { 0 } else { n }, 0, room]);
        e.dispatch_indirect(&b.args, 0);
    }

    /// (G7f) a list laid out as the blended instances' (the particles' too) sorted by key: its group of the sort's layout, its
    /// room (a power of two of SORT_TILE)
    fn sort_list<'a>(&'a self, e: &mut CommandEncoder<'a>, group: &'a BindGroup, cap: u32) {
        self.sort_steps(e, group, cap, None);
    }

    /// (L2) sort_list with every step's groups from `args` when given (a dispatch's three words: cap / SORT_TILE groups, which both kinds
    /// of step have, or none; the smoke's list sets them to none when it is empty)
    pub(crate) fn sort_steps<'a>(&'a self, e: &mut CommandEncoder<'a>, group: &'a BindGroup, cap: u32, args: Option<(&'a Buffer, u64)>) {
        let step = |e: &mut CommandEncoder<'a>, pipe: &'a ComputePipeline, k: u32, j: u32, groups: u32| {
            e.barrier(Access::COMPUTE_WRITE, Access::COMPUTE_READ | Access::COMPUTE_WRITE);
            e.set_compute_pipeline(pipe);
            e.set_bind_group(0, group);
            e.push_constants(0, &[k, j, cap]);
            match args {
                Some((b, at)) => e.dispatch_indirect(b, at),
                None => e.dispatch(groups, 1, 1),
            }
        };
        step(e, &self.sort_local, 0, 0, cap / SORT_TILE);
        let mut k = 2 * SORT_TILE;
        while k <= cap {
            let mut j = k / 2;
            while j >= SORT_TILE {
                step(e, &self.sort_global, k, j, cap / 2 / 256);
                j /= 2;
            }
            step(e, &self.sort_local, k, 0, cap / SORT_TILE);
            k *= 2;
        }
    }
}

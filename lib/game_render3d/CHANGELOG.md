# Changelog of jflib-game-render3d

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Added

- `Figure` and `FigurePart` (G7i): a figure of rigid parts on an anim skeleton, its parts render3d instances moved by the posed bones (`part_transform`, `placement`, `FigureStats`)
- `SkinnedFigure` (G7i, game 2 wave 2a): lib/anim's skeleton drives render3d's GPU skinning; the parts of a skinned figure (`SkinnedPart`), their joints from a pose each frame (inverse binds as render3d takes them)
- (game 2 wave 3a) `cells::CellScene` (a streamed cell's meshes, instances and KTX2 textures in a render3d scene, at most `TEXTURES_PER_UPDATE` textures per update), `follow` (the scene origin after the cells' Origin), `KtxTexture`, `KtxTextureRgba`, `material_desc`, `sampling`
- (game 2 wave 4b) a streamed cell's levels of detail: `cells::CellLods` (beside each cell file: `path`, `encode`, `decode`, checked when read) and `CellLodsAsset`, `CellScene::set_lods(on)` (off by default), `cell_meshes(id)`; `CellScene::set_bytes_per_update(bytes)` (texture uploads spread over frames by size) and `reserve_textures(renderer, size)`
- (game 2 before wave 5, S22) `CellScene::set_mesh_bytes_per_update(bytes)`: a cell's meshes go up over several updates within a byte budget (one mesh always goes), the cell goes into the scene whole with its last mesh; `mesh_bytes(&CellMesh)`, `CellScene::meshes_up(id)`, `CellScene::reserve_meshes(&mut Renderer, cells)` (room in the mesh pools for the largest cells first), `CellScene::set_drop_off_thread(on)` (textures and levels no cell needs freed on a worker); `CellSceneStats::meshes_up`, `mesh_bytes_up`, `uploading`; `cell_meshes` stays empty for a cell that is not shown
- (game 2 before wave 5, S31) `CellScene::set_free_uploaded(on)` and `CellScene::release_meshes(&mut Streamer)`: a texture's file goes once it is up, the meshes of the cells in the scene leave the CPU (a cell shown again reads its file anew); off by default
- (game 2 before wave 5, S33) `CellScene::set_state`, `replace_world` and `swap`: a world baked anew while it is drawn -- textures and materials the new pack still has stay on the GPU under their new numbers, a changed cell takes the old one's place in one update once its textures, levels and meshes are up; `swapping()`, `held()`
- (game 2 wave 5) `horizon::Horizon`: a streamed world near and far -- full detail in small cells around the eye, stand-ins for everything, all of them always there; a near cell and its stand-in change places within one frame, out of the camera's view or once it is near (`Eye`, `before`, `after`, `set_proxies`: stand-ins that cast into the last cascade). `CellScene::set_hold`, `complete`, `let_in` (cells wait for their moment), `set_out`, `set_role`, `set_views`, `placing`
- (game 2 engine wave 1) `CellScene::set_far_casters(on)`: the meshes of a world of stand-ins cast render3d's far shadows; `Horizon` keeps such stand-ins in the scene where a near cell stands in their place

### Fixed

- (engine wave L2) With `set_free_uploaded` a cell that came later read the file of every texture it names again, also of those another cell had put up already, and kept it for good: game 2's town held 380 MB of such files after 90 s of walking. A texture that is up needs no file now, and files that came meanwhile are let go; `CellScene::texture_files()` tells what a scene holds

## [0.2.2] - 2026-12-02

First release on crates.io.

### Added

- The bridge from lib/game to render3d (G7b part 1): `MeshRef` (a mesh and a material), `Bridge::sync` (new MeshRefs added, switched meshes and materials set, gone entities removed, changed poses written at the frame's alpha: a pose between two ticks every frame, a standing one once; `SyncStats`), `follow` (the scene's origin follows the camera in steps of 512 m), `retire_mesh`, `retire_material` and `collect` (`Renderer::remove_mesh` / `remove_material` once no instance of the bridge uses them), `reset` (a new scene after a lost device), `clear`; `camera` (a game `View` as `render3d::Camera`), `transform`. A crate of its own so that a game's server never links render3d (Cargo unifies features over one build). docs/GAMECORE.md

### Fixed

- Models and Textures: what the renderer refuses to remove (the bridge's instances still use it until sync_models runs after the update, a material of the app names a texture) comes off with the next update (waiting()); the ids were dropped and the meshes, materials and textures stayed on the GPU for good, with every model unloaded or reloaded while an entity showed it
- Bridge::sync and sync_models: an entity render3d refuses (a removed mesh, a pose that is not finite) is left out and counted (SyncStats::failed), the others go on and the next sync tries it again; the error ended the sync and every later sync ran into the same entity, so nothing after it was added or moved any more. A model whose parts fail half way takes the instances it added off again
- Textures::update: an image the renderer refuses no longer stops the later ones of the update; it gives the first such error after the others went up and is tried again by the next update.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
- (G7b part 2) glTF models and images as lib/game assets: `Model` (lib/gltf) and `Image` (PNG, JPEG); `Models` and `Textures` put what became ready on a renderer and take off what was unloaded (`Renderer::remove_mesh`, `remove_material`, `remove_texture`); the component `ModelRef` and `Bridge::sync_models`: an entity gets an instance per part of its model once the model is up, at its pose, only changes written. docs/GAMECORE.md


# Changelog of jflib-render3d

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

### Added

- (game 2, the region) `Renderer::blank_indices(mesh, first, count)`: some of a mesh's triangles are gone from the next frame on, from every view and shadow, while the frames before still show them; for a building that is hit and leaves the one mesh of its neighbourhood

## [0.2.3] - 2026-12-30

### Added

- `Patience { turn_ns, turns }`, `Renderer::set_patience`: how long the renderer waits for a graphics card that other programs keep busy; between the turns it asks whether the device still lives. Without it everything waits as before
- (game 2, the region) Plants in beds: `PlantKind::rows` (`PlantRows`) with `Scene::set_plant_beds(&[PlantBed])` (`PlantLanes`): crops sown in the rows of convex fields, up to the field's line plant by plant; `PlantKind::toned` (the colour of the ground's map), `broad` (broader instead of higher where they thin out), `falls` (stalks that fall the way of what rolled over them); `PLANT_KINDS_MAX` is 32
- (game 2, the region) `Scene::set_ground_tracks(&GroundTracks)`, `move_tracks`, `put_tracks`, `clear_tracks`, `ground_tracks`: what tracks, wheels and feet pressed into the ground, a clipmap about the eye that the ground, the plants and their pixels read
- (game 2, the region) `Clouds::body` with `CloudBody`: clouds with a body, seen from below, beside and above and flown through, their own image at half size (averaged over time while one stands, the new frame alone in motion; `Antialias::Temporal` is told where they were and what they uncovered), their shadows from the same field, a veil, rain; `Air::stars` and `Air::moon`; without a body the plain layer as before, pixel by pixel
- (game 2, the region) Windows with rooms behind them: `MaterialDesc::rooms` (`Rooms`: a sheet of frames, a sheet of what is inside; `Rooms::code`, `Rooms::metres`): the fragment shader looks through a pane into a room with walls, a floor, furniture, cloth, the sun's patch and a lamp, no triangle of it in the mesh; `Rooms::storeys` for pictures of whole storeys in the distance
- (game 2, the region) `Renderer::add_material_family(&[MaterialDesc])`, `family_normal(k)`: one mesh of up to 31 materials, told apart by the length of its normals
- (game 2, the region) `Detail::weather` (`Weather`): patches, streaks, moss and lichens laid over the world on walls and roofs
- `Scene::blend_blocks()` (tests, tools): the arguments and the blocks of the blended instances' draw; `BLOCKS_WGSL` and its SPIR-V words
- `GpuClass` and `Quality` (G7h): a GPU's class from what its adapter says (`GpuClass::of`: Software for llvmpipe, lavapipe, SwiftShader and WARP; Low for Intel's HD and UHD Graphics, in the browser Intel's gen-7 to gen-9; Medium for the other integrated GPUs; High for discrete ones and browser adapters that name no kind) and the defaults that follow for an app's automatic settings (`Quality::of(&device)`, `for_adapter`, `for_class`: the sun's shadows, never more than `Shadows::for_level` of the device's level, and the scene's scale, 75 % on Low and Software); `Shadows::for_level` is unchanged
- Terrain as geometry clipmaps (G7j, game 2 wave 1c): `Scene::set_terrain(TerrainDesc)`, `update_terrain(&dyn TerrainSource)` (the windows follow the camera and pull only the samples that came in), `invalidate_terrain`, `terrain`, `terrain_info`, `terrain_textures`; crack-free rings with a morph, up to four material layers blended by weights, the sun's cascades cast and received, correct far from the origin, drawn in the first pass so hills hide instances through the Hi-Z pyramid, on Basis, Voll and WebGPU; 1 to 3.5 MiB on the GPU whatever the world's size; `TerrainDesc::for_class` by render3d::Quality's class
- Skinning on the GPU (G7i, game 2 wave 2a): `Renderer::add_skinned_mesh(&MeshData, &SkinData { joints, weights, joint_count })` and `add_posed_mesh` (a compute pass at the start of the frame blends each vertex by up to four joints into a posed mesh, which every pass then draws as an ordinary mesh: draw.wgsl and the look's pipelines unchanged), `Scene::set_joints(id, &[[f32; 12]])` per instance, `set_bounds` / `instance_bounds` (culling and shadows from the posed joints), `skin_stats`, `posed_bounds`, `skin_info`; `render3d::gltf::upload_skins` (a glTF's skinned nodes as `SkinnedNode`s). Normals by the joints' cofactor matrices; checked against a skinning in f64 on all four paths
- The picture of style 1 (game 2 wave 2b, docs/RENDER3D.md "Das Bild von Stil 1"): `Scene::set_ao` (GTAO over the depth buffer on the ambient and sky light, full or half resolution), `set_soft_shadows` (the sun's penumbra by PCSS, cascades blended along their edges), `set_bloom`, `set_auto_exposure` (a luminance histogram approached over time), `set_grading` (`Lut`, `Grade`: a 3D table after the tone mapper), `set_sky_light` (sky, ground and a glow towards the sun as the ambient light); `MaterialDesc::detail` (`Detail`: a finer albedo and normal fading with distance); `TerrainDesc::triplanar` and `normals`; `Quality::ao`, `soft_shadows`, `bloom` per GPU class. Each part is the scene's choice: a scene with none of them is drawn by the pipelines it was drawn by before, image for image
- (game 2 wave 3a) BC7 textures: `RendererDesc::compressed_textures` (every texture array BC7 on a device with BC), `Renderer::add_texture_levels` and `compressed_textures`, `TextureLevels`, `TexelFormat`, `bc7_to_rgba`, `rgba_to_bc7` (a device without BC decodes on the CPU), the module `ktx2` (the subset BC7 and RGBA8 with every mip level, sRGB or linear; a reader that refuses bad files)
- (game 2 wave 4b) `Scene::set_lod_fade(band)` / `lod_fade()`: a cross-fade between levels of detail -- in a band above a threshold both levels are drawn in an 8x8 Bayer dither, the share changing smoothly (shadow cascades do not fade); 0, the default, leaves every picture as before
- (game 2 wave 4b) `Scene::set_shadow_casters(on)` / `shadow_casters()`: the shadow cascades leave out casters whose shadow cannot fall on anything the camera sees (the view swept toward the sun as up to 12 planes, each caster grown by its cascade's filter reach); the picture stays the same, the cascades draw less; off by default
- (game 2 wave 4b) `impostor`: a model's pictures from a hemi-octahedron of directions baked on the CPU (`bake(parts, frames, size)` -> `ImpostorBake`, `ImpostorPart`, `hemi_oct_dir`, `frame_axes`, `frame_dir`, `IMPOSTOR_ATLAS_MAX`) and drawn as one quad that blends the nearest frames, with its shadow (`Renderer::add_impostor`, `is_impostor`; an impostor can be the last level of a mesh's levels of detail); the SPIR-V constants `VS_IMPOSTOR_SPV`, `FS_IMPOSTOR_SPV`, `VS_IMPOSTOR_SHADOW_SPV`, `FS_IMPOSTOR_SHADOW_SPV`, `FS_LOOK_IMPOSTOR_SPV`, `FS_LOOK_SPLIT_IMPOSTOR_SPV`
- (game 2 wave 4b) `Renderer::reserve_textures(size, srgb, layers)`: room for that many textures made now, so that streamed textures do not grow (and copy) a texture array several times while playing
- (game 2 before wave 5, S22) `Renderer::reserve_meshes(vertices, indices16, indices32)`: room in the mesh pools made at once (a doubling copies the whole pool: 0.7 s at 1 GB)
- (game 2 before wave 5, S31) `Scene::set_lod_bias(k)` / `lod_bias()`: the detail levels take an instance's projected size times `k` (1, the default: every picture as before)
- (game 2 before wave 5, S32) a scene works out only the lists that changed since its last `prepare` (their instances, their meshes' detail levels, the cross-fade switched), and `Renderer::set_lods` makes scenes send only that mesh's instances again: with 168 000 lists `prepare` takes 0.02 ms instead of 4.7 ms, 3.8 ms instead of 30 ms when 1 000 meshes come in; game 2's whole town with the cross-fade 0.1 to 0.2 ms of CPU per frame instead of 0.9 to 1.6 ms; every picture as before
- (game 2 wave 5) `Antialias::Temporal`: anti-aliasing over time -- every frame shifted by a part of a pixel and averaged with the frames before, which are brought to where their surfaces are now (the camera's motion from the depth, moved and posed instances through a motion image), drawn towards the colours around the pixel where they do not belong, sharpened; edges, wires thinner than a pixel, cross-fades and the noise of shadows and occlusion settle. `Temporal` with `Scene::set_temporal`, `temporal`, `set_temporal_cut` (another place: no blending), `temporal_stats`; `Scene::set_subpixel` (pictures of reference). About 0.35 ms of an RTX 2070 at 1920 x 1080
- (game 2 wave 5) `Renderer::set_anisotropy(samples)`, `anisotropy()` (textures seen at a slant keep their detail along them), `Scene::set_normal_spread(on)` (a normal map's mip levels keep the roughness of what they leave out: no sparkling highlights far away), `Scene::set_texture_bias(levels)`; `Quality::antialias` (over time on High and Medium, FXAA on Low, Software and in a browser) and `Quality::anisotropy` (8, 4, 2, 1)
- (game 2 wave 5) `Renderer::set_mesh_views(mesh, MeshViews)`, `mesh_views`: a mesh left out of the camera's picture or of single shadow cascades; `texture_classes()` (what the texture arrays hold); `gltf::upload_with` (a document uploaded with textures baked beside it)
- (engine wave 1) `Scene::set_wind([x, z])`, `wind()`: the wind in metres a second, for what moves with the air
- (game 2 engine wave 1) Plants as fields: `Scene::set_plants(&[PlantKind])` (`PlantLevel`, `PlantMask`, `PlantStats`, `set_plant_share`, `set_plant_mask`, `update_plant_mask`): heather, grass and flowers on the scene's terrain, placed by the GPU from a hash of their place around the camera, culled against the view and the depth pyramid, thinning out with the distance into the ground's colour, bent by the wind (`Scene::set_wind`) with their own motion for the anti-aliasing over time, flattened where the mask says so; `Quality::plants`
- (game 2 engine wave 1) The sun's shadows beyond the cascades: `Scene::set_far_shadows(Option<&FarShadows>)`, `Renderer::set_far_caster(mesh, on)`, `invalidate_far_shadows`, `far_shadow_stats`: hills, woods and houses throw their shadows as far as two maps of the shadows' height reach (2 km to each side), made anew only when the camera or the sun went far enough or a caster came or went, a part of them per frame; `Quality::far_shadows`. `Scene::take_pass_times` (`PassTimes`): the GPU time of plants and far shadows
- (engine wave L2) `Ktx2::write_zstd(level)`; `Ktx2::read` reads KTX2 files packed with Zstandard (supercompression scheme 2), files without as before. render3d depends on compress
- (engine wave L2) `Renderer::trim()` (texture arrays and mesh pools cut to what they hold and an eighth more, for a world that puts all it draws up at once) and `Renderer::replace_texture_levels(id, levels)` (a texture's levels changed in place, its id and the materials that name it stay); `Scene::set_cpu_clock`, `Scene::cpu_parts` (prepare's CPU time by part)
- (game 2's model list) `Renderer::add_mesh_level(of, &MeshData)`: a detail level over the vertices of the mesh it stands for -- only its indices take room in the pools (16 bits wide when the highest is below 65536), it draws the same pixels as a level with vertices of its own, and the vertices come free with the last mesh that uses them, in whatever order they are removed
- (GAME2, the terrain wave) `TerrainDesc::tints` with `TerrainSource::tints` (the land's own colour per sample, multiplied onto its layers: fields of one texture in many colours) and `PlantKind::land` (how much of it the plants take on); `Renderer::mean_color` is public
- (GAME2, the terrain wave) `Renderer::add_impostor_tinted` (an impostor's colours times its instance's material: one tree in many greens), `ImpostorBake::levels` with `Renderer::add_impostor_ready` (the atlases' mip levels worked out on another thread)
- (GAME2, the terrain wave) `Scene::set_mask_first(on)`, `mask_first()` (on by default): the camera's MASK lists draw their coverage into the depth first and their light once where they are the nearest -- the same picture, in a wood 10.4 instead of 14.5 ms
- (GAME2, the terrain wave) `Detail::flow`: flowing water, the normal maps go along the material's v with the scene's clock and its waves mirror the sky
- Water (docs/RENDER3D.md "Wasser"): `Scene::set_water(Option<&Water>)`, `set_water_look`, `set_ripples`, `set_water_dry` (`DryBox`: no surface inside a hull that floats), `has_water`, `ripple_field`; `Water`, `WaterCell`, `WaterLook`, `WaterDetail`, `Ripple`: a surface over the finished picture with current, waves, depth by Beer's law, a mirror of the picture and the sky, foam, rings from what stirs it, the eye under water; in the motion image of the temporal anti-aliasing
- `PlantKind::heights`: a kind of plant that keeps to a band of heights; `near`: a tall one draws back right before the eye
- `Effect::Splash`, `Churn`, `Mist`: water thrown up by what strikes it, what drives in it, a rotor over it
- (L3) `CompactVertices`, `CompactGrid`, `Renderer::add_compact_mesh`: a mesh's vertices in 16 bytes instead of 32 on the GPU, for the caller who asks; `center_uvs` moves repeating uv near 0 (docs/RENDER3D.md)
- (game 2, the region's trees) `Leaves::cards` (`CARD_FULL`, `CARD_LEAST`, `CARD_GROW`, `card_share`, `card_size`): a crown's cards thin out one by one with the distance while the others grow, no step to be seen; `Renderer::set_lod_band(mesh, band)`, `lod_band`: a mesh's own band of the levels' cross-fade; `impostor::bake_fine`, `Renderer::add_impostor_deep`: impostors that look at their pictures' depths, seen from the eye's true distance and lit where the leaves are; `Scene::reserve_instances(n)`: room for that many instances made at once instead of by doubling; `Scene::set_hands(Some(f))`, `Hands`: the app's threads share the work where a scene sends all of its instances anew (a new origin)
- `Renderer::meshes_fit(vertices, indices16, indices32)`: a mesh of that size finds room without a pool growing (a streamed world asks first and waits instead)

### Changed

- `Scene::set_transform` with the transform an instance has already sends nothing to the GPU (a game that sets what stands still with what moves: the training area's upload per frame from 1.0 to 0.2 ms on the CPU)
- (engine wave 1) Smoke, dust, steam and fire (docs/RENDER3D.md "Rauch, Staub, Feuer"): `Emitter::puff` (`Puff`, `Sheet`) shows pictures over a particle's life that the GPU makes at the first use, blended along their motion, lit from six sides by the sun with its shadows, the sky and the scene's lights, with heat that glows and cools, wind, a swirl, the ground, soft where it meets a surface; `Scene::emit_as` (`Emission`), `Scene::set_smoke` (`SmokeDetail`), `Quality::smoke`, for tests `smoke_buffers`, `smoke_origin`, `smoke_epoch`, `Renderer::smoke_sheets`, `smoke::place`; drawn at half the picture's size with a limit for what large ones cover, right with FXAA and with the anti-aliasing over time. An emitter without a puff draws as before, byte for byte
- (engine wave 1) `effects`: nineteen ready-made effects (`Effect`: chimney, fire, smoke, steam, dust, exhaust, spray, smoke screen, trail, jet, rotor wash, flare, explosion, muzzle, shot, hits on earth, steel and stone, dust blown up) from a few values (`Dose`), lasting (`Source`, `Effects::run`) or once (`Effects::once`), with the lights of what burns (`Effects::frame`)
- `Scene::set_gusts(Option<&Gusts>)`, `gusts()`: puffs of smoke feel gusts that travel with the wind, and more wind higher up (columns bend over and trail off, walls drift unevenly); `Scene::set_stirs(&[Stir])`, `stirs()`: up to `smoke::STIRS_MAX` things that drive smoke aside, such as a rotor or a vehicle. Both off by default: every picture stays as it was. For a game's rules and for tests, in `f64`: `smoke::gusts`, `gust_delay`, `place_among`, `Stir::drives`
- `effects`: five more (24): `Effect::Pyre` (the thick column over a wreck), `Pall` (what a blast leaves standing), `Fume` (a gun's hanging smoke), `Wake` (the dust behind a vehicle), `Wall` (a smoke screen's cloud that drifts and tears)
- (engine wave 1) `Scene::set_air(Option<&Air>)` (docs/RENDER3D.md "Luft"): a physical atmosphere after Hillaire 2020 over a scene: the sky with the sun's disc behind everything that is drawn, haze on everything far, `Fog` that lies on the land in banks (by height, everywhere or along a `FogBand`, shafts of sunlight in it), a layer of `Clouds` whose shadows drift over the land with `Scene::wind`; `Scene::air_light(sun)`: the sun's colour on the ground, the `SkyLight` and an exposure that follow from it; `AirModel` (the tables on the CPU in f64, the sky's radiance), `Air::for_class`; blended instances and particles are seen through the same air (air_over.wgsl); `AIR_WGSL`, `PARTICLES_AIR_WGSL`. Off as before: the same pictures byte for byte
- (engine wave L2) Impostors of the style-1 picture are drawn as coverage first and then lit once per pixel (0.85 -> 0.35 ms on the heath of game 2's training area); smoke's sort and its passes over the picture run only with a puff in view (0.17 -> 0.03 ms without); `prepare` allocates nothing per posed figure
- Anti-aliasing over time keeps its history while the view turns: what was uncovered is told by the depths, not by the motion on the screen, so thin bars no longer come and go. Smoke marks its own motion. `Scene::set_temporal_cut` also starts the phases anew
- Anti-aliasing over time while things move: a pixel that moves keeps 4 frames instead of 8 (`Temporal::moving`), what lies outside the colours around it for three frames in a row is gone (`row_moving`, new, with `row_still`), a pixel beside something nearer that goes another way over the picture keeps two, the sharpening comes with the number of frames, and the textures' finer mip levels (`mip_bias`) are for a camera that stands (`mip_moving`, new: 0 while it moves). In the test scene (`render3dtest --test temporal`, open ground passed at a run) the ground flickered 2.7 times as much as with FXAA; now as little.  In a game's scenes what stays behind of other frames went down by a third to a half, the flicker stayed as it was, and moving detail is a little softer (about nine tenths of a supersampled picture's)
- A pixel that has seen one or two frames is smoothed along its edges within the one frame, as FXAA does: with few frames a second, or a quick turn, every outline was a stair
- The clouds have no noise of each pixel's own any more: while the view turned, their edges fell into a pattern of dots
- The meshes' pools and the texture arrays grow by less where the device refuses twice the room: the new one lies beside the old one while it grows, and on a nearly full card the doubling failed the picture although a little more would have done
- (GAME2, the terrain wave) `Renderer::reserve_textures` makes exactly the room asked for (an array of 330 layers asked for 360 had 660)
- plants: a kind that keeps to a band of heights (PlantKind::heights, reeds at a river) is looked for only where the land comes to it, and squares beside the view are left out before their heights are looked up: the same plants, less of the CPU's time and of the plants' buffer

### Fixed

- Temporal anti-aliasing behind thin smoke: what lies behind it no longer turns soft along a visible border (the smoke's own motion is taken pixel by pixel by its cover, not from one threshold on)
- Temporal anti-aliasing with the eye inside smoke: no more angular outlines in it (a puff around the eye moves on the screen as what is seen of it does, not as its middle)
- Blended instances (glTF BLEND) no longer each run through the vertices of the largest blended mesh: the sorted list is cut into blocks of one number of vertices on the GPU (`blocks.wgsl`), still one draw in the same order. 2000 plates beside one blended grid of 298 374 indices: 44 -> 0.96 ms a frame on an RTX 2070 SUPER, 222.6 -> 2.1 ms on an Apple M2, 2120 -> 10.7 ms on an Intel HD 610. `Scene::blend_buffer()`'s first word is now the vertices of a block
- A growing buffer pool waits for compute writes as well as for draws before it copies (skinning writes posed meshes from a compute pass)
- (game 2 before wave 5) the mesh pools grow at most to `Limits::max_storage_binding` (the scenes bind each pool whole as a storage buffer): a pool past it failed the scene's bind group ("bind group: buffer range", game 2's market with the reservation on WSL's device); a need beyond it is "the mesh pool is full"
- (game 2 before wave 5, S32) the scene's statistics read the GPU's draw records in small lots instead of a new buffer per frame (10 MB in game 2's town)
- (GAME2 fix round) Temporal antialiasing settles what moves by itself but slowly on the screen (a tram ridden on, one coming into its stop, a figure standing) like what stands: screen motion alone decides whether the history is drawn in at once; thin parts no longer flicker and the noise of shadows and occlusion on them is averaged
- A scene no longer panics in `prepare` ("range start index ... out of range") when a list that had detail levels takes instances of a mesh without levels again after the scene made its levels anew (more than 1024 of them unused): such a list kept the place of its old levels beyond the new end; a mesh slot used again by `add_mesh` after `remove_mesh` or `set_lods(mesh, &[])` led there
- The outline of a figure that stands and only breathes no longer flickers: a thing counts as moving by itself from a quarter of a pixel a frame on; what still things uncover starts anew, told by the depths
- Temporal antialiasing knows the motion of a viewmodel (Scene::add_viewmodel): a weapon in automatic fire is solid instead of half transparent, and it leaves no trail beside it when the view turns
- clouds with a body no longer shine through what stands before them: the image of the clouds held their distance apart from their cover, a pixel beside a cloud took a little of its colour and none of its distance, and bright streaks lay over houses and trees along the clouds' flat undersides (a wall before single clouds is in the tests now)
- plants with PlantKind::broad that grow by themselves are broadened by 1.6 times at most seen from above, four times along the ground (up to nine before: plates of three metres that grew and shrank with every step of the camera); what they leave open they take the ground's colour for. Beds are as before

## [0.2.2] - 2026-12-02

### Added

- Removing meshes, materials and textures (G7f): `Renderer::remove_mesh`, `remove_material`, `remove_texture`; their places, vertex and index ranges and texture layers are used again, the ids of removed ones stay invalid (ids carry a generation in their high 8 bits; a renderer that removes nothing numbers 0, 1, 2 as before); refused while a scene's instances, a material or another mesh's detail levels use them, and a scene prepared before a removal does not record; `mesh_count`, `material_count`, `pool_use`. docs/RENDER3D.md section Entfernen
- Double-sided materials and glTF's BLEND (G7f): `MaterialDesc` (`#[non_exhaustive]`: `blend`, `double_sided`) with `Renderer::add_material_desc`, `set_material_desc`, `double_sided`; `AlphaClass::Blend`. Double-sided lists are drawn without culling, back faces lit with the shading normal turned round (`Scene::list_kinds`, `ListKind`); blended instances go into one list per frame, sorted back to front per instance on the GPU (sort.wgsl) and drawn by one indirect draw after the rest with premultiplied alpha, the depth tested and not written, without shadows and outside the occlusion test's pyramid (`Scene::blend_buffer`, `blend_drawn`). `gltf::upload` draws BLEND and doubleSided as the file says. docs/RENDER3D.md sections Doppelseitige Materialien, Durchsichtiges
- An orthographic camera (G7f part 2): `Camera::ortho` (`Some(h)`: the view h high) and `Camera::ortho_at`; culling, the occlusion test, detail levels (by size alone), blended instances (by depth) and the sun's cascades (the view's box split uniformly) work for it. docs/RENDER3D.md section Orthografische Kamera
- The cartoon look (G7f part 2): `MaterialDesc::toon` with `Toon { bands, softness, rim, rim_width }`: the sun's and the lights' n.l in bands (in shadow as if turned away), a flat ambient light, a rim; base colour, normal map, emission, MASK, BLEND and double-sided as for PBR. `render3dtest --toon-sheet DIR` draws four looks to choose from. docs/RENDER3D.md section Cartoon-Material
- Outlines and FXAA (G7f part 2): `Scene::set_outline` (`Outline { width, color, crease }`): lines on the edges of the depth buffer (silhouettes, creases), drawn over the opaque image before blended instances and particles; `Scene::set_antialias(Antialias::Fxaa)`: FXAA 3.11 (quality 12) from an image of the renderer's into the target. docs/RENDER3D.md sections Umrisse, Kantenglättung
- The viewmodel (G7f part 2): `Scene::set_viewmodel` (`Viewmodel { fov_y, near, far }`) and `Scene::add_viewmodel`: instances in the camera's space drawn with their own lens in front of the world (the world's depth takes 0 to 0.5, the viewmodel's 0.5 to 1), lit by the scene's sun, shadows, lights and environment; lists apart from the world's, no shadows cast. docs/RENDER3D.md section Waffe vor der Kamera
- Particles (G7f part 2): `Scene::set_particles`, `add_emitter` (`Emitter`: seed, additive or alpha, discs or streaks, life, speed, cone, size and colour over life, gravity, drag, the viewmodel's space), `emit`, `set_time`, `clear_particles`: born on the CPU from the emitter's seed (the same on every device), moved in closed form in a compute shader, sorted back to front on the GPU, one indirect draw; no read-back. docs/RENDER3D.md section Partikel
- Renderer::has_material

### Changed

- The camera's culling without the occlusion test and the shadow cascades claim the places of their lists in four turns by list: lists that share warps (opaque and MASK instances of a mesh, a few meshes in turn) no longer cost an atomicAdd per instance (10 % MASK: 0.145 to 0.067 ms for 1 million cubes). docs/RENDER3D.md section Zähler der Listen
- `render3d::Camera` has a field more, `ortho` (None: perspective as before); code that builds a `Camera` with all its fields adds `ortho: None` (`Camera::look_at` sets it)

### Fixed

- Textures taller than wide are resampled columns first: rows first held height x size floats (a 1 x 32768 texture: 1 GiB for 128 KB of texels).
- `Scene`: a buffer that could not be made while growing makes every capacity start again at the next frame (the raised ones no longer fit the buffers); `wait_slot` after a timeout waits again at the next call (it went on writing into a slot the GPU still used).
- A scene whose draw records grew without its list_first (once detail levels had made that grow first) drew nothing: the culling counted into the old records
- `FrameStats::visible` and `late` of a scene without blended instances added what the read-back's place of the blended draw happened to hold (G7f part 1; on llvmpipe garbage, elsewhere usually 0): it is cleared now
- Particles: the places of records older than the longest life (particles::LIFE_MAX, 4000 s) are zeroed before their age in 32-bit microseconds wraps (4295 s): a lasting emitter keeps the clock's epoch, and records the ring never overwrote woke 71.6 min after their birth for their life again (10 alive instead of 4 in render3dtest's particles check).

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

First release on crates.io.

### Added

- `Renderer` and `Scene`: meshes in shared pools (`Renderer::add_mesh`), a table of materials,
  scenes of instances (`Instance`, `Transform` with an `f64` position) relative to an origin
  (`Scene::set_origin`), a `Camera` with reverse Z, and one instance list per mesh, side and alpha
  class, filled by a compute shader: one multi-draw per side, class and pass on level `Voll`, one
  indirect draw per list on `Basis`. `RendererDesc` (`#[non_exhaustive]`, from `RendererDesc::new`)
  with `frames_in_flight` and `encode_srgb`.
- Materials after glTF 2.0's metallic-roughness model (`Material`) with its five textures and the
  alpha mode MASK (`AlphaClass`); textures in one array per size class from `CLASS_MIN` to
  `CLASS_MAX` and colour space (`Renderer::add_texture`, `TextureData`, `mip_chain`), glTF's wrap
  and filter modes in the shader (`Sampling`, `Wrap`, `Mip`).
- Mirrored instances: a transform with a negative determinant is drawn by a second pipeline with
  its faces turned the right way.
- Physically based shading after glTF 2.0 Appendix B (GGX, separable Smith, Schlick) with normal
  maps, exposure and Khronos PBR Neutral tone mapping (`Scene::set_exposure`,
  `Scene::set_tonemap`); a sun in lux (`Sun`), point and spot lights after `KHR_lights_punctual`
  (`Scene::set_lights`, `Light`), environment light from spherical harmonics and a prefiltered cube
  (`Renderer::set_environment` with a procedural `Sky` or six faces, `Scene::set_environment`).
- Cascaded shadow maps of the sun (`Scene::set_shadows`, `Shadows`): up to `CASCADES_MAX`
  cascades, culled on the GPU, snapped to the texel grid, filtered with PCF, with MASK's holes;
  `Shadows::DEFAULT` for level `Voll`, `Shadows::BASIS` and `Shadows::for_level(level)` for the
  rest.
- An occlusion test against a depth pyramid in two phases (`Scene::set_occlusion`, on by default
  when the depth buffer can be sampled), and detail levels per mesh (`Renderer::set_lods`, `Lod`,
  `LODS_MAX`): a simpler mesh, or none, below a projected size.
- sRGB encoding in the fragment shader for 8-bit colour targets without sRGB, such as a window's
  swapchain (`RendererDesc::encode_srgb`, on by default).
- `render3d::gltf::upload`: a jflib-gltf `Document` on the GPU, its primitives as meshes, its
  images as textures, its materials, and the instances, lights and suns of a scene (`Imported`).
- The same WGSL on Vulkan, Metal and WebGPU (`CULL_WGSL`, `DRAW_WGSL` and the others, compiled
  ahead as `*_SPV`); `FrameStats`, `UploadInfo` and `ListInfo` for measuring.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0

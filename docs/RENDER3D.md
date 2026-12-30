# RENDER3D -- der Kern der 3D-Engine

`lib/render3d` zeichnet Szenen aus sehr vielen Instanzen über [`lib/gpu`](GPU.md): Meshes in gemeinsamen Puffern, Materialien mit Texturen als Tabelle, Instanzen mit Position in `f64`, Sichtbarkeit im Rechen-Shader, eine Instanzliste je Mesh, Seite, Alpha-Klasse und Seitigkeit (gespiegelte Instanzen drehen ihre Flächen um, deckende Listen zeichnet eine Pipeline ohne `discard`, doppelseitige eine ohne Culling); durchsichtige Instanzen kommen in eine gemeinsame Liste, auf der GPU von hinten nach vorn sortiert und mit einem Befehl gezeichnet. Kein Befehl je Objekt, nirgends: Ein Bild sind ein Dispatch und ein indirekter Zeichenbefehl je Liste (Stufe Basis) oder ein Multi-Draw je Seite und Klasse für alle (Stufe Voll). Dieselben WGSL-Quellen laufen auf Vulkan Voll, auf Vulkan Basis und im Browser über WebGPU.

Stand: GAME2 Welle 2b (2026-12-07): das Bild von Stil 1, Umgebungsverdeckung (GTAO), weiche Schatten der Sonne (PCSS, Kaskaden überblendet), Himmelslicht, Detailtexturen, ein HDR-Bild mit Belichtung, Bloom und Farbkorrektur, jedes eine Wahl der Szene ([Das Bild von Stil 1](#das-bild-von-stil-1-game2-welle-2b)). GAME2 Welle 1c (2026-12-06): ein Gelände als Geometry Clipmaps, der erste Teil von G7j für Spiel 2 ([Gelände](#gelände-g7j)). G7h (Spiel 1, Welle 4): die Vorgaben einer GPU nach ihrer Klasse, Schatten und Auflösung für die „automatischen“ Einstellungen einer App ([Qualität nach der GPU](#qualität-nach-der-gpu-g7h)). G7f2 (Teil 2 von G7f, [GAME.md](GAME.md)): eine orthografische Kamera ([Orthografische Kamera](#orthografische-kamera-g7f)), das Cartoon-Material ([Cartoon-Material](#cartoon-material-g7f)), Umrisse aus dem Tiefenpuffer ([Umrisse](#umrisse-g7f)), FXAA ([Kantenglättung](#kantenglättung-g7f)), die Waffe vor der Kamera ([Waffe vor der Kamera](#waffe-vor-der-kamera-g7f)), Partikel ([Partikel](#partikel-g7f)). G7f1 (Teil 1): Meshes, Materialien und Texturen entfernen ([Entfernen](#entfernen-g7f)), doppelseitige Materialien ([Doppelseitige Materialien](#doppelseitige-materialien-g7f)), eine Klasse für Durchsichtiges ([Durchsichtiges](#durchsichtiges-g7f)), die Zähler der Listen in Runden ([Zähler der Listen](#zähler-der-listen-g7f)); Listen je Alpha-Modus ([Listen je Alpha-Modus](#listen-je-alpha-modus)); G5d: Verdeckung der Kamera gegen eine Hi-Z-Pyramide in zwei Phasen ([Verdeckung](#verdeckung-g5d)), Detailstufen ([Detailstufen](#detailstufen-g5d)); G5c: Materialien nach PBR (glTF 2.0, Anhang B) mit allen fünf Texturen, Belichtung und Tonemapping im Fragment-Shader; kaskadierte Schatten der Sonne; Punkt- und Spotlichter (auch aus glTF über `KHR_lights_punctual`); Umgebungslicht aus sphärischen Harmonischen und einer vorgefilterten Würfel-Textur; auf G5b (Texturen, glTF-Import ([GLTF.md](GLTF.md)), gespiegelte Instanzen) und dem Kern aus G5a. G5e1: eine Szene als Teil einer jfgui-Oberfläche, unter Windows gebaut und geprüft ([In der Oberfläche](#in-der-oberfläche-g5e1)). G5e3: Schatten-Vorgabe für Stufe Basis (`Shadows::BASIS`, `Shadows::for_level`, [Entscheidung](#g5e2-schatten-auf-basis-schwache-gpus)). G5e2: dieselbe Ansicht unter Linux, im Browser im echten Fenster und unter Android, andere GPUs, sRGB für 8-Bit-Ziele ([sRGB](#srgb-g5e2)).

| Teil | Wo |
| --- | --- |
| `Renderer`, Pools, Materialien, Aufzeichnen | [`lib/render3d/lib.rs`](../lib/render3d/lib.rs) |
| (G7f) Ids mit Generation, die Tabelle der Benutzer, Pools mit freien Bereichen | [`lib/render3d/store.rs`](../lib/render3d/store.rs) |
| `Scene`, Instanzen, Kamera, Hochladen | [`lib/render3d/scene.rs`](../lib/render3d/scene.rs) |
| Texturen: Klassen, Umrechnen, Mip-Stufen, Arrays | [`lib/render3d/texture.rs`](../lib/render3d/texture.rs) |
| ein glTF-Dokument auf die GPU | [`lib/render3d/gltf.rs`](../lib/render3d/gltf.rs); der Import selbst: [`lib/gltf`](GLTF.md) |
| Shader | [`cull.wgsl`](../lib/render3d/cull.wgsl), [`scatter.wgsl`](../lib/render3d/scatter.wgsl), [`draw.wgsl`](../lib/render3d/draw.wgsl), [`hiz.wgsl`](../lib/render3d/hiz.wgsl) (G5d), [`sort.wgsl`](../lib/render3d/sort.wgsl) (G7f), [`blocks.wgsl`](../lib/render3d/blocks.wgsl) (die Blöcke des Durchsichtigen), [`post.wgsl`](../lib/render3d/post.wgsl) (Umrisse, FXAA) und [`particles.wgsl`](../lib/render3d/particles.wgsl) (G7f Teil 2), vorübersetzt in [`shaders_spv.rs`](../lib/render3d/shaders_spv.rs) |
| (G7f Teil 2) Umrisse, FXAA, die Pipelines der Partikel | [`lib/render3d/post.rs`](../lib/render3d/post.rs) |
| (G7f Teil 2) Emitter, Geburt der Partikel auf der CPU | [`lib/render3d/particles.rs`](../lib/render3d/particles.rs) |
| Die Pyramide der Verdeckung (G5d) | [`lib/render3d/hiz.rs`](../lib/render3d/hiz.rs) |
| (GAME2 Welle 1c) das Gelände: Fenster, Stücke, Nachladen, Sichtbarkeit; seine Shader | [`lib/render3d/terrain.rs`](../lib/render3d/terrain.rs), [`terrain.wgsl`](../lib/render3d/terrain.wgsl) (an `draw.wgsl` gehängt) |
| (GAME2 Welle 2a) Skinning: gehäutete und posierte Meshes, Gelenke, Hüllen, der Pass; sein Shader | [`lib/render3d/skin.rs`](../lib/render3d/skin.rs), [`skin.wgsl`](../lib/render3d/skin.wgsl) |
| (GAME2 Welle 2b) das Bild von Stil 1: Einstellungen, Detail-Tabelle, Pipelines, Uniform-Blöcke; die Durchgänge danach | [`lib/render3d/look.rs`](../lib/render3d/look.rs), [`look.wgsl`](../lib/render3d/look.wgsl) und [`look_terrain.wgsl`](../lib/render3d/look_terrain.wgsl) (an `draw.wgsl` gehängt); [`hdr.rs`](../lib/render3d/hdr.rs), [`hdr.wgsl`](../lib/render3d/hdr.wgsl) |
| Tests und Messung | [`apps/render3dtest`](../apps/render3dtest/main.rs), (GAME2 Welle 2b) das Bild von Stil 1: [`looktest.rs`](../apps/render3dtest/looktest.rs), die Teststraße [`lookscene.rs`](../apps/render3dtest/lookscene.rs), das Bild der Galerie [`lookgallery.rs`](../apps/render3dtest/lookgallery.rs); (GAME2 Welle 2a) Skinning: [`skintest.rs`](../apps/render3dtest/skintest.rs), [`skingltf.rs`](../apps/render3dtest/skingltf.rs), [`skinlimb.rs`](../apps/render3dtest/skinlimb.rs); (GAME2 Welle 1c) das Gelände und die Höhenfelder: [`terraintest.rs`](../apps/render3dtest/terraintest.rs), die Referenz auf der CPU: [`cpu.rs`](../apps/render3dtest/cpu.rs); Texturen und Spiegeln: [`tex.rs`](../apps/render3dtest/tex.rs); glTF: [`gltftest.rs`](../apps/render3dtest/gltftest.rs) mit Dateien aus [`gltfgen.rs`](../apps/render3dtest/gltfgen.rs); (G7f) Entfernen, doppelseitig, durchsichtig: [`g7ftest.rs`](../apps/render3dtest/g7ftest.rs); (G7f Teil 2) orthografisch, Cartoon, Umrisse, FXAA, Waffe, Partikel: [`g7f2test.rs`](../apps/render3dtest/g7f2test.rs), die Arena in [`common.rs`](../apps/render3dtest/common.rs); im Browser: [`tests/engine_web.mjs`](../apps/render3dtest/tests/engine_web.mjs) |

## Ein Beispiel

```rust
let mut r = render3d::Renderer::new(&dev, &render3d::RendererDesc::new(gpu::Format::Rgba8Unorm))?;
let mesh = r.add_mesh(&render3d::MeshData { positions: &pos, normals: &nrm, uvs: &uv, indices: &idx })?;
let rot = r.add_material(&render3d::Material::color(0.8, 0.1, 0.1))?;
let holz = r.add_texture(&render3d::TextureData { width: 512, height: 512, rgba: &px, srgb: true, nearest: false })?;
let brett = r.add_material(&render3d::Material::textured(render3d::TextureRef { texture: holz, sampling: render3d::Sampling::LINEAR }))?;
r.set_size(1920, 1080)?;                        // ein Tiefenpuffer, den der Renderer hält

let mut scene = render3d::Scene::new(&r)?;
let cube = scene.add(render3d::Instance { mesh, material: rot, transform: render3d::Transform::at([1e7, 0.0, 1e7]) })?;
scene.set_origin([1e7, 0.0, 1e7]);              // (0, 0, 0) auf der GPU; nahe der Kamera halten
scene.set_camera(&render3d::Camera::look_at([1e7 + 5.0, 2.0, 1e7], [1e7, 0.0, 1e7], [0.0, 1.0, 0.0],
                                            1.0, 16.0 / 9.0, 0.1, f64::INFINITY));

// je Bild
scene.prepare(&mut r)?;                         // wartet auf das letzte Bild dieses Platzes, schickt, was sich änderte
let mut e = dev.encoder()?;
r.record(&mut e, &scene, color_attachment, None)?;      // None: der Tiefenpuffer des Renderers
let id = dev.queue().submit([e.finish()?])?;    // oder swapchain.present(frame, [e.finish()?])
scene.submitted(id);

// eine glTF-Datei (.gltf oder .glb): lesen ohne GPU, dann Meshes, Texturen, Materialien und die Instanzen
let doc = gltf::load(&bytes, &mut |uri| plat::read_file(&ordner_und(uri)), &gltf::Limits::DEFAULT)?;
let imported = render3d::gltf::upload(&mut r, &doc, None)?;
for i in &imported.instances { scene.add(*i)?; }
```

## API-Überblick

- **Renderer**: `Renderer::new(&device, &RendererDesc::new(farbformat))`, Felder danach einzeln ändern (`#[non_exhaustive]`, seit G5e2): `frames_in_flight` (1 bis 3 Bilder in Arbeit, Vorgabe 2), `encode_srgb` (G5e2, Vorgabe `true`: [sRGB](#srgb-g5e2)), `RendererDesc::encodes_srgb()`, `Renderer::desc()`; `add_mesh(&MeshData)`, `mesh_info(id)`, (G5d) `set_lods(mesh, &[Lod { mesh: Option<MeshId>, below }])`, `lods(mesh)`, `cull_sphere(mesh)`, `LODS_MAX` ([Detailstufen](#detailstufen-g5d)), `add_texture(&TextureData)`, `texture_info(id)`, `texture_count()`, `texture_bytes()`, `add_material(&Material)`, `set_material(id, &Material)`, `alpha_class(id)`, `set_size(b, h)`, `record(&mut encoder, &scene, farbe, tiefe)`, `multi_draw()`, `max_instances()`; (G7f) `remove_mesh(id)`, `remove_material(id)`, `remove_texture(id)`, `mesh_count()`, `material_count()`, `pool_use()` ([Entfernen](#entfernen-g7f)), `add_material_desc(&MaterialDesc)`, `set_material_desc(id, &MaterialDesc)`, `double_sided(id)`; (GAME2 L3) `add_compact_mesh(&CompactVertices, indizes)`, `is_compact(id)` mit `CompactGrid`, `CompactVertices` und `center_uvs` ([Ecken in 16 Byte](#ecken-in-16-byte-game2-l3)).
- **Scene**: `Scene::new(&renderer)`, `add(Instance)`, `remove(id)`, `set_transform`, `transform`, `set_material`, `set_mesh`, `len`, `set_camera`, `set_sun`, `set_origin`, `prepare(&mut renderer)`, `submitted(id)`, `wait_slot()`, (G5d) `set_occlusion(bool)` und `occlusion()` (die Verdeckung der Kamera, an; [Verdeckung](#verdeckung-g5d)); (G7f) `list_kinds()` (`ListKind { double_sided }`, neben `lists()`), zum Testen `blend_buffer()`, `blend_blocks()` und `blend_drawn()`.
- **Luft** (Engine-Welle 1): `Scene::set_air(Option<&Air>)`, `air()`, `air_light(sonne)`, `air_model()`; `Air`, `Fog`, `FogBand`, `Clouds`, `AirLight`, `AirModel` ([Luft](#luft-engine-welle-1)).
- **Werte**: `Transform { pos: [f64; 3], rot: [f32; 4], scale: [f32; 3] }` (`mirrored()`: das Produkt der Skalierungen ist negativ), `Camera` (`look_at`; Sichtfeld, Seitenverhältnis, near, far, `f64::INFINITY` heißt keine ferne Ebene), `Sun { direction, color, ambient }` (Einheiten von KHR_lights_punctual: `color` ist die Beleuchtungsstärke in Lux, eine weiße matte Fläche zur Sonne zeigt `color / π`; `ambient` die Strahldichte einer gleichförmigen Umgebung; `Sun::DEFAULT`: 0,75 π und 0,25), `Scene::set_exposure(f32)` (1), `Scene::set_tonemap(Tonemap::{Neutral, None})` (Neutral).
- **Materialien** (glTFs Metallic-Roughness-Material): `Material { base_color, metallic, roughness, emissive, base_color_texture, metallic_roughness_texture, normal_texture, normal_scale, occlusion_texture, occlusion_strength, emissive_texture, alpha_cutoff }`, `Material::color(r, g, b)` (metallic 0, roughness 1), `Material::textured(TextureRef)`. Alles wirkt, wie glTF es beschreibt ([PBR](#pbr-g5c)); `alpha_cutoff: Some(c)` ist glTFs MASK. `Material::alpha_class()` → `AlphaClass::{Opaque, Mask, Blend}` (`#[non_exhaustive]`; `Blend` seit G7f): die Listen und Pipelines seiner Instanzen ([Listen je Alpha-Modus](#listen-je-alpha-modus)). (G7f) `MaterialDesc { material, blend, double_sided }` (`#[non_exhaustive]`, `MaterialDesc::new`, `From<Material>`, `alpha_class()`): glTFs BLEND und `doubleSided` ([Doppelseitige Materialien](#doppelseitige-materialien-g7f), [Durchsichtiges](#durchsichtiges-g7f)).
- **(G7f Teil 2)** `Camera::ortho` (`Some(h)`: orthografisch, h hoch) und `Camera::ortho_at` ([Orthografische Kamera](#orthografische-kamera-g7f)); `MaterialDesc::toon`, `Toon { bands, softness, rim, rim_width }` (`Toon::new`, [Cartoon-Material](#cartoon-material-g7f)); `Scene::set_outline(Option<&Outline>)`, `Outline { width, color, crease }` (`Outline::new`, [Umrisse](#umrisse-g7f)); `Scene::set_antialias(Antialias::{None, Fxaa})` ([Kantenglättung](#kantenglättung-g7f)); `Scene::set_viewmodel(Option<&Viewmodel>)`, `Viewmodel { fov_y, near, far }` (`Viewmodel::new`), `Scene::add_viewmodel(Instance)`, zum Testen `viewmodel_buffers()` ([Waffe vor der Kamera](#waffe-vor-der-kamera-g7f)); `Scene::set_particles(n)`, `particle_capacity`, `set_time`, `time`, `add_emitter`, `set_emitter`, `remove_emitter`, `emit(id, ort, richtung, anzahl)`, `clear_particles`, `Emitter`, `EmitterId`, `ParticleBlend`, `ParticleShape`, zum Testen `particle_buffer()`, `particle_records()`, `particle_epoch()`, `particles::motion`, `particles::hash` ([Partikel](#partikel-g7f)).
- **(GAME2 Welle 1c) Gelände** ([Gelände](#gelände-g7j)): `Scene::set_terrain(Option<&TerrainDesc>)`, `update_terrain(&dyn TerrainSource) -> TerrainUpdate`, `invalidate_terrain(min, max)`, `terrain()`, zum Testen `terrain_info() -> Option<TerrainInfo>` und `terrain_textures()`; `TerrainDesc { origin, spacing, levels, block, morph, sharpness, layers }` (`#[non_exhaustive]`, `TerrainDesc::new(TerrainLayer)`, `for_class(GpuClass)`, `window()`, `reach()`, `texture_size()`, `morph_width()`), `TerrainLayer { material, scale }` (`TerrainLayer::new`), der Trait `TerrainSource` (`samples(stufe, x0, z0, b, h, höhen, gewichte)`), `TerrainUpdate { rects, samples, bytes }`, `TerrainInfo { window, texture, morph_start, morph_width, starts, patches, triangles, gpu_bytes }`; `TERRAIN_LEVELS_MAX` (16), `TERRAIN_LAYERS` (4), `TERRAIN_BLOCK_MIN` (4), `TERRAIN_BLOCK_MAX` (62); `TERRAIN_WGSL`, `VS_TERRAIN_SPV`, `FS_TERRAIN_SPV`, `VS_TERRAIN_DEPTH_SPV`.
- **(GAME2 Welle 2a) Skinning** ([Skinning](#skinning-g7i)): `Renderer::add_skinned_mesh(&MeshData, &SkinData)`, `add_posed_mesh(gehäutet)`, `skin_info(mesh) -> Option<SkinInfo { skinned, posed, joint_count, posed_meshes }>` (`#[non_exhaustive]`), `posed_bounds(mesh, &gelenke)`, zum Testen `vertex_buffer()`; `SkinData { joints, weights, joint_count }`; `Scene::set_joints(id, &[[f32; 12]])`, `joints(id)`, `set_bounds(id, Option<(mitte, radius)>)`, `instance_bounds(id)`, `skin_stats() -> SkinStats { instances, posed, vertices, joints, bytes }` (`#[non_exhaustive]`); `SKIN_JOINTS_MAX` (1024), `SKIN_WGSL`, `CS_SKIN_SPV`; `gltf::upload_skins(&mut renderer, &doc, &imported, szene) -> ImportedSkins { meshes, nodes, notes }`, `SkinnedNode { node, skin, parts }`.
- **(GAME2 Welle 2b) Das Bild von Stil 1** ([Das Bild von Stil 1](#das-bild-von-stil-1-game2-welle-2b)): `Scene::set_ao(Option<&Ao>)`, `set_soft_shadows(Option<&SoftShadows>)`, `set_bloom(Option<&Bloom>)`, `set_auto_exposure(Option<&AutoExposure>)`, `set_grading(Option<&Lut>)`, `set_sky_light(Option<&SkyLight>)`, ihre Getter `ao`, `soft_shadows`, `bloom`, `auto_exposure`, `grading`, `sky_light`, zum Testen `exposure_buffer()` und `look_path()`; `Ao`, `SoftShadows`, `Bloom`, `AutoExposure`, `SkyLight`, `Detail` (`#[non_exhaustive]`, `new`), `Lut` (`new`, `from_fn`, `identity`, `size`, `data`, `apply`, `SIZE`), `Grade` (`NEUTRAL`, `color`, `lut`); `MaterialDesc::detail`; `TerrainDesc::triplanar`, `normals`; `Quality::ao`, `soft_shadows`, `bloom`; `LOOK_WGSL`, `TERRAIN_LOOK_WGSL`, `HDR_WGSL` und die Wörter ihrer Einstiegspunkte (`FS_LOOK_SPV` … `CS_EXPOSURE_SPV`).
- **(GAME2 Welle 4b) Detailstufen, Schatten, Impostoren**: `Scene::set_lod_fade(band)`, `lod_fade()` ([Detailstufen
  überblenden](#detailstufen-überblenden-game2-welle-4b)); `Scene::set_shadow_casters(bool)`, `shadow_casters()` ([Werfer der
  Schatten](#werfer-der-schatten-game2-welle-4b)); `Renderer::add_impostor(&ImpostorBake)`, `is_impostor(mesh)`,
  `render3d::impostor::{bake, ImpostorPart, ImpostorBake, IMPOSTOR_ATLAS_MAX, hemi_oct_dir, frame_dir, frame_axes}`
  ([Impostoren](#impostoren-game2-welle-4b)); `Renderer::reserve_textures(size, srgb, layers)` (Platz in den Arrays vorweg: ein
  Array wächst durch Kopieren aller Ebenen), `Renderer::trim()` (Arrays und Pools so klein wie ihr Inhalt; wartet nach jedem auf die
  GPU, damit nie alle zugleich doppelt daliegen: der Übungsplatz von `game2` lud sonst auf 8 GB nicht mehr); `VS_IMPOSTOR_SPV`, `FS_IMPOSTOR_SPV`, `VS_IMPOSTOR_SHADOW_SPV`, `FS_IMPOSTOR_SHADOW_SPV`,
  `FS_LOOK_IMPOSTOR_SPV`, `FS_LOOK_SPLIT_IMPOSTOR_SPV`.
- **(GAME2 Geländewelle) Farben des Landes, Wasser, Wälder**: `TerrainDesc::tints` mit `TerrainSource::tints(…)`, `PlantKind::land`,
  `Detail::flow` ([Eigene Farben des Landes, Fließendes Wasser](#gelände-g7j)); `Renderer::add_impostor_tinted(&ImpostorBake)`,
  `add_impostor_ready(&bake, &stufen, getönt)`, `ImpostorBake::levels(bc7) -> Option<ImpostorLevels { size, format, albedo, normal }>`
  ([Impostoren](#impostoren-game2-welle-4b)); `Scene::set_mask_first(bool)`, `mask_first()`;
  `Renderer::mean_color(material)` (die mittlere Farbe eines Materials in linearem Licht).
- **(GAME2 Welle 5) Das ruhige Bild** ([Zeitliche Kantenglättung](#zeitliche-kantenglättung-game2-welle-5),
  [Texturen unter flachem Winkel](#texturen-unter-flachem-winkel-glanz-in-der-ferne-game2-welle-5)): `Antialias::Temporal`,
  `Scene::set_temporal(&Temporal)`, `temporal()`, `set_temporal_cut()`, `temporal_stats() -> TemporalStats`, `set_subpixel`,
  `set_texture_bias`, `set_normal_spread`; `Renderer::set_anisotropy(n)`, `anisotropy()`; `Quality::antialias`, `Quality::anisotropy`;
  `TEMPORAL_WGSL`, `VS_MOTION_SPV`, `FS_MOTION_SPV`, `FS_RESOLVE_SPV`, `FS_SHARPEN_SPV`.
- **(GAME2 Engine-Welle 1) Pflanzen und ferne Schatten** ([Pflanzen](#pflanzen-game2-engine-welle-1), [Ferne Schatten](#ferne-schatten-game2-engine-welle-1)):
  `Scene::set_plants(&[PlantKind])`, `plants()`, `set_plant_share(anteil)`, `set_plant_mask(Option<&PlantMask>)`, `update_plant_mask(at, size, proben)`,
  `plant_stats() -> PlantStats`, `set_wind([x, z])`, `wind()`; `PlantKind::new(stufen, hoehe)`, `PlantLevel::new(teile, bis)`, `PlantMask::new(min, spacing, width, height,
  samples)`; `Scene::set_far_shadows(Option<&FarShadows>)`, `far_shadows()`, `invalidate_far_shadows(min, max)`, `far_shadow_stats()`,
  `Renderer::set_far_caster(mesh, bool)`, `is_far_caster`, `FarShadows::{new, with_size, with_spacing, for_quality}`; `Quality::plants`, `Quality::far_shadows`;
  `Scene::take_pass_times() -> Vec<PassTimes>` (was Pflanzen und ferne Schatten je Bild auf der GPU brauchen); `PLANTS_WGSL`, `FAR_SHADOW_WGSL` und ihre SPIR-V-Wörter.
- **(GAME2, der Fluss) Wasser** ([Wasser](#wasser-game2-der-fluss)): `Scene::set_water(Option<&Water>)`, `has_water()`, `set_water_look(&WaterLook)`, `set_ripples(&[Ripple])`, `set_water_dry(Option<&DryBox>)`, zum Testen
  `ripple_field()`; `Water { corner, cell, size, cells, look, detail }` (`new`, `middle`, `look_around`), `WaterCell { level, flow, foam, skyline }` (`DRY`, `at`), `WaterLook`, `WaterDetail`
  (`for_class`), `Ripple` (`new`, `foaming`), `RIPPLES_MAX`; `PlantKind::heights`, `near`; `Effect::{Splash, Churn, Mist}`.
- **(GAME2, der Landstrich) Große Wasser, Löcher im Gelände**: `WaterSheet::new(&Water, &[WaterKind; WATER_KINDS], &[[u8; 4]])` (auf jedem Faden), `area`, `pieces`;
  `fading(meter)`; `WaterKind::{of, new, moving, glittering}`; `Scene::set_water_sheet(k, Option<Arc<WaterSheet>>, at_once)`, `water_sheets_coming()`, `WATER_SHEETS`, `WATER_KINDS`
  ([Wasserblätter](#wasserblätter-game2-der-landstrich)); `Scene::set_terrain_holes(&[TerrainHole])`, `TERRAIN_HOLES_MAX`
  ([Löcher](#löcher-im-gelände-game2-der-landstrich)).
- **(GAME2, der Landstrich) Bodenkarte** ([Bodenkarte](#bodenkarte-game2-der-landstrich)): `GroundMap::new(spacing, levels)` mit `tiles`, `kinds`, `materials: Vec<GroundMaterial>`, `own`, `shadows`,
  `shadow_level`, `sharp`, `crowns: Option<GroundCrowns>`; `GroundMap::{size, tile}`; `GroundTexels { color, shape, what }`, `GroundTile::pack(&texel, blöcke)`, `bytes`;
  `Scene::set_ground_map(&Renderer, Option<&GroundMap>)`, `ground_map`, `move_ground(stufe, ecke)`, `ground_room`, `put_ground_tile(stufe, kachel, &GroundTile, sofort) -> bool`,
  `fade_ground_tile(stufe, kachel, anteil)`; `GROUND_TILE`, `GROUND_KINDS`, `GROUND_LEVELS_MAX`, `GROUND_TILES_MAX`, `GROUND_MATERIALS`, `GROUND_HIGH`, `GROUND_TILES_A_FRAME`.
- **(GAME2, der Landstrich) Beete und Spuren** ([Beete](#beete-game2-der-landstrich), [Spuren](#spuren-game2-der-landstrich)): `PlantKind::{toned, broad, falls, rows}`, `PlantRows::new(crops, across)` mit `loose`,
  `along`, `edge`; `Scene::set_plant_beds(&[PlantBed])`, `PlantBed::new(crop, at, corners, along)` mit `margin`, `lanes: Option<PlantLanes>`, `seed`; `PLANT_BED_CORNERS_MAX`, `PLANT_KINDS_MAX` (jetzt 32);
  `Scene::set_ground_tracks(Option<&GroundTracks>)`, `ground_tracks`, `move_tracks(stufe, kachel)`, `put_tracks(stufe, kachel, ab, größe, &texel)`, `clear_tracks`; `GroundTracks::new(spacing, levels)` mit `soil`,
  `relief`; `TRACK_TILES`, `TRACK_SIZE`, `TRACK_LEVELS_MAX`.
- **(GAME2, die Wälder des Landstrichs) Laub**: `MaterialDesc::leaves: Option<Leaves>`, `Leaves { through, step, tints_impostor }` (`new`): Karten voller Blätter behalten von
  beiden Seiten die Normale ihrer Krone, lassen Licht durch (`through`), werden je ganzer Zahl in u dunkler (`step`), und ein Impostor nimmt ihre Grundfarbe als Ton. Welche Pflanzenarten auf einer
  Bodenkarte wachsen, sagt `PlantKind::on` (ein Bit je Art der Karte).
  `Renderer::add_impostor_levels(&bake, breite, &farbe, &normalen)` nimmt fertige Stufen, `ImpostorBake::broad()` sagt, wie schmal das Viereck sein darf.
- **(GAME2, die Häuser des Landstrichs) Fenster mit Räumen, Familien, Alterung** ([Fenster](#fenster-mit-räumen-game2-die-häuser-des-landstrichs)): `MaterialDesc::rooms: Option<Rooms>`,
  `Rooms { inside, cells, storeys, weather }`, `Rooms::code(seed, art, lampe, tuch)`, `Rooms::metres(m)`; `Renderer::add_material_family(&[MaterialDesc]) -> Vec<MaterialId>`, `family_normal(k)`; `Detail::weather: Option<Weather>`,
  `Weather { texture, strength }`.
- **(GAME2, die Bäume des Landstrichs) Bäume ohne Stufen** ([Bäume](#bäume-ohne-sichtbare-stufen-game2-der-landstrich)): `Leaves::cards` mit `CARD_FULL`, `CARD_LEAST`, `CARD_GROW`, `card_share(größe)`,
  `card_size(reihe, anteil)`; `Renderer::set_lod_band(mesh, band)`, `lod_band(mesh)`; `impostor::bake_fine(&teile, frames, size, samples)`, `Renderer::add_impostor_deep(&bake, breite, &farbe, &normalen)`; `Scene::reserve_instances(n)` (Platz für so viele Instanzen auf einmal: sonst verdoppelt er sich, und das Bild stockt); `Scene::set_hands(Option<Hands>)` (die Threads der App teilen sich die Arbeit, wenn eine Szene alle Instanzen neu schickt, etwa nach `set_origin`).
- **Die Tabelle der Split-Sum-Näherung**: `DFG`, `DFG_N`, `dfg_table()` ([PBR](#pbr-g5c)).
- **Umgebungslicht** ([Umgebung](#umgebungslicht-g5c)): `Renderer::set_environment(&EnvironmentData::{Sky(Sky), Faces { size, rgba }})`, `Sky { zenith, horizon, ground, sun, glow }` (`Sky::DEFAULT`, `radiance(richtung)`), `Scene::set_environment(Option<f32>)` (Some(k): die Umgebung mal k statt `Sun::ambient`), zum Testen `Renderer::environment() -> Option<&Environment { size, levels, sh }>`, `env_dir`, `env_face`, `to_half`, `from_half`, `SKY_SIZE`.
- **Punkt- und Spotlichter** ([Lichter](#punkt--und-spotlichter-g5c)): `Scene::set_lights(&[Light])`, `Scene::lights()`, `Light { kind, pos, direction, color, intensity, range }`, `Light::point(pos, color, intensity, range)`, `LightKind::{Point, Spot { inner, outer }}`; aus glTF `Imported::lights` und `Imported::suns`.
- **Schatten der Sonne** ([Schatten](#schatten-der-sonne-g5c)): `Scene::set_shadows(Option<&Shadows>)`, `Shadows { cascades, size, distance, split, reach }` (`Shadows::DEFAULT`: 4 Kaskaden zu 2048, bis 100, Aufteilung 0,75, Reichweite 100, für Stufe Voll; seit G5e3 `Shadows::BASIS`: 2 Kaskaden zu 1024, sonst wie `DEFAULT`, für Stufe Basis, und `Shadows::for_level(gpu::Level)`, die Vorgabe für die Stufe eines Geräts: [Entscheidung](#g5e2-schatten-auf-basis-schwache-gpus)), `CASCADES_MAX`, `Scene::cascades() -> &[Cascade]` (was `prepare` rechnete: Ausschnitt, Mitte, Radius, Texel, Achsen, Tiefenbereich), `Renderer::set_shadow_mask(bool)` (false: Tiefen-Durchgang ohne Fragment-Shader), zum Testen `Renderer::shadow_map()`, `Scene::cascade_buffers(k)`; `FrameStats::cascades` (je Kaskade Sichtbarkeit und Tiefen-Durchgang in ms) und `FrameStats::draw`.
- **Qualität nach der GPU** (G7h, [Qualität nach der GPU](#qualität-nach-der-gpu-g7h)): `GpuClass::of(&gpu::AdapterInfo)` → `GpuClass::{Software, Low, Medium, High}` (`#[non_exhaustive]`), `Quality::of(&device)`, `Quality::for_adapter(&info, level)`, `Quality::for_class(class, level)` → `Quality { class, shadows: Option<Shadows>, scale }` (`#[non_exhaustive]`): die Vorgaben einer GPU für die „automatischen“ Einstellungen einer App; `Shadows::for_level` bleibt, was es war.
- **Texturen**: `TextureData { width, height, rgba, srgb, nearest }` (Zeilen von oben, 4 Byte je Texel, gerades Alpha), `TextureId`, `TextureInfo { class, size, layer, srgb, width, height, resampled }`, `TextureRef { texture, sampling }`, `Sampling { mag_nearest, min_nearest, mip: Mip, wrap_u: Wrap, wrap_v: Wrap }` (`Sampling::LINEAR`, `Sampling::NEAREST`), `Wrap::{Repeat, Clamp, Mirror}`, `Mip::{None, Nearest, Linear}`, `CLASSES`, `CLASS_MIN`, `CLASS_MAX`, `class_of(b, h)`, `mip_chain(&TextureData)` (was hochgeht, ohne Gerät).
- **glTF**: `gltf::upload(&mut renderer, &gltf::Document, szene) -> Imported { meshes, materials, default_material, textures, instances, sheared, notes }` ([GLTF.md](GLTF.md)).
- **Zum Messen und Testen**: `set_stats(true)`, `take_stats()`, `collect_stats()` (`FrameStats`: sichtbare Instanzen, Zeitstempel; G5d: `late`, die Instanzen der Phase 2, und `occlusion`, die Zeiten von Pyramide, Sichtbarkeit und Durchgang der Phase 2), `upload_info()` (`UploadInfo`: was `prepare` geschickt hat), `lists()` (`ListInfo` mit `mirrored`, `class` und `record`, dem Platz ihres Zeichenbefehls; was das letzte `prepare` festlegte), `draws_buffer()`, `visible_buffer()` (mit Verdeckung die Listen der Phase 1), `late_buffers()` (G5d: die der Phase 2), `set_culling(false)`, `texture_array(klasse, srgb)`, `Renderer::depth_texture()`, `Renderer::pyramid(&tiefenansicht)` (G5d).

Konventionen: Reverse-Z (Tiefe 1 an der nahen Ebene, `Compare::Greater`, Löschen mit `DEPTH_CLEAR`, also 0, immer `Depth32Float`), rechtshändige Welt, Vorderseiten gegen den Uhrzeigersinn (gespiegelte Instanzen behalten ihre Außenseite vorn), Licht in den Einheiten von KHR_lights_punctual mal der Belichtung, im Fragment-Shader tongemappt, Farben linear (ein sRGB-Ziel kodiert sie, für ein 8-Bit-Ziel ohne sRGB seit G5e2 der Fragment-Shader: [sRGB](#srgb-g5e2)), was das Ziel erreicht, ist deckend (Alpha 1, wie glTF es für OPAQUE und MASK verlangt), außer durchsichtigen Instanzen (G7f: vorneweg multipliziertes Alpha über dem, was da ist). Texturkoordinate (0, 0) ist die erste Zeile der Daten. Fehler sind die von `lib/gpu`: `Invalid` für alles, was hier zu erkennen ist: tote Ids, Meshes, Materialien und Texturen, die der Renderer nicht hat (sofort bei `add`, `set_mesh`, `set_material`, `add_material`), nicht endliche Transformationen, ein negativer `alpha_cutoff`, (G7f) ein `alpha_cutoff` an einem durchsichtigen Material, entfernte Ids und was nicht entfernt werden darf ([Entfernen](#entfernen-g7f)), Texturen ohne Fläche oder mit zu wenigen Bytes, ein falsches Ziel, `record` vor `prepare`, nach einer Entfernung seit `prepare` oder mit Instanzen, die nach `prepare` dazukamen oder ihr Mesh oder ihre Seite wechselten (ein Wechsel der Alpha-Klasse nach `prepare` ist erlaubt: Das Bild zeigt den Stand von `prepare`). `Unsupported`, wenn eine Größenklasse mehr Texturen bekäme, als das Gerät Array-Ebenen hat. Eine Szene gehört zu dem Renderer, mit dem sie entstand; mit einem anderen verweigern `prepare` und `record` die Arbeit. Ein `prepare`, das kein Bild erreicht hat oder mittendrin scheiterte, schadet nicht: Das nächste schickt alles noch einmal.

## Aufbau

**Daten.**

| Was | Wie groß | Wer liest |
| --- | --- | --- |
| Ecken (ein Puffer je Renderer) | 32 Byte: `position_u`, `normal_v`, zwei `vec4f`, die UV in den `w`; (GAME2 L3) auf Wunsch des Aufrufers [16 Byte](#ecken-in-16-byte-game2-l3) | Vertex-Shader |
| Indizes (zwei Puffer je Renderer) | 16 Bit bis 65 536 Ecken je Mesh, darüber 32 Bit | Grafik-Pipeline |
| Materialien | 80 Byte: Grundfarbe, emissive, metallic, roughness, Normalen-Skala, Verdeckungs-Stärke, `alpha_cutoff` (negativ: deckend), fünf Texturwörter (Ebene, Klasse, Modus, Farbraum) | Fragment-Shader |
| Texturen (je Renderer) | je Größenklasse (128, 256, 512, 1024, 2048) und Farbraum ein Array mit allen Mip-Stufen, ein Sampler | Fragment-Shader |
| `spheres` | 16 Byte je Platz: Mittelpunkt relativ zum Ursprung, Radius | `cull` |
| `list_of` | 4 Byte je Platz: die Liste | `cull`, nur für Sichtbares |
| `instances` | 64 Byte je Platz: drei Zeilen der fertigen Matrix, Skalierung für die Normale, Material | Vertex-Shader |
| `list_first` | 16 Byte je Liste: erster Platz in der sichtbaren Liste, erste Detailstufe, Zahl der Stufen, Platz des Zeichenbefehls; dann die Stufen | `cull` |
| Sichtbare Liste, Zeichenbefehle | 4 Byte je Instanz, 20 Byte je Liste (nach Indexbreite, Klasse und Seite geordnet); je Ansicht | `cull` schreibt, Vertex-Shader und Grafik-Pipeline lesen |

Auf der CPU hält die Szene 80 Byte je Platz (`f64`-Position, Quaternion, Skalierung, Ids). Freie Plätze kommen auf eine Liste und werden zuerst wieder vergeben; ihr Radius ist `-f32::MAX`, sodass schon der erste Ebenentest sie verwirft und keine Shader-Zeile sie kennt. Eine Liste hält Platz für ihre Instanzen und verdoppelt ihn, wenn er nicht reicht, ihre Lage in der sichtbaren Liste ändert sich also selten. Kapazitäten schrumpfen nicht.

**Ein Bild** (`Renderer::record`):

| Schritt | Was geschieht |
| --- | --- |
| Barriere | gegen alle Zugriffe des Bildes davor |
| Kopien | Ansicht und Licht aus dem Upload-Puffer dieses Platzes; was sich an Materialien, Listen und (selten) an allen Instanzen geändert hat |
| `scatter` | geänderte Plätze, ein Dispatch |
| Vorlage | Zeichenbefehle mit Anzahl 0 aus einer Vorlage |
| `cull` | ein Dispatch über alle Plätze; je sichtbare Instanz ein `atomicAdd` auf die Anzahl ihrer Liste (G7f: in `main` in vier Runden je Liste, [Zähler der Listen](#zähler-der-listen-g7f)) und ein Eintrag; (G5c) dasselbe je Kaskade der Sonne in deren eigene Listen; (G5d) für die Kamera mit Verdeckung `early`, nur was Phase 2 des Bildes davor sah; (G7f) ohne Verdeckung mit durchsichtigen Instanzen `main_blend`: sie kommen in ihre gemeinsame Liste, die `sort` danach sortiert und `blocks` in Blöcke zerlegt |
| Tiefen-Durchgänge (G5c) | je Kaskade ein Durchgang in ihre Ebene der Schattenkarte, ihre Listen beidseitig ([Schatten](#schatten-der-sonne-g5c)) |
| Barriere, Durchgang | je Seite (erst wie sie sind, dann gespiegelt, mit den Pipelines, deren Vorderseiten im Uhrzeigersinn liegen) und Klasse (deckend mit `fs`, dann MASK mit `fs_mask`), nur wo Listen Platz haben: Voll: `draw_indexed_indirect_multi` über die Listen (je Indexbreite einer); Basis: je nicht leere Liste ein Push-Wert und ein `draw_indexed_indirect` |
| (G5d) Pyramide, `late`, Barriere, Durchgang | mit Verdeckung: die Pyramide aus dem Tiefenpuffer der Phase 1, die Sichtbarkeit der Phase 2 gegen sie, ein zweiter Durchgang mit dem, was neu sichtbar ist ([Verdeckung](#verdeckung-g5d)); (G7f) `late` legt die durchsichtigen Instanzen in ihre Liste, `sort` sortiert sie, `blocks` zerlegt sie in Blöcke |
| (G7f) die durchsichtigen Instanzen | am Ende des letzten Durchgangs ein `draw_indirect` für alle, sortiert von hinten nach vorn ([Durchsichtiges](#durchsichtiges-g7f)) |
| (G7f Teil 2) Waffe, Partikel | nach den Kaskaden die Sichtbarkeit der Waffe (`main_vm`) und der Rechen-Shader der Partikel mit seiner Sortierung; die Listen der Waffe am Ende des ersten Durchgangs, die Partikel nach dem Durchsichtigen (ein `draw_indirect`) |
| (G7f Teil 2) Umrisse | mit Umrissen endet der letzte deckende Durchgang (Tiefe nach `Sampled`), ein Durchgang über das Bild zeichnet die Linien, ein eigener Durchgang danach das Durchsichtige und die Partikel |
| (G7f Teil 2) FXAA | die Durchgänge schreiben in ein Bild des Renderers, ein letzter Durchgang glättet es ins Ziel |

**Entscheidungen und ihre Gründe.**

- **Vertex-Pulling statt fester Vertex-Eingaben.** Der erste Entwurf hatte Positionen, Normalen und die Instanznummer als Vertex-Attribute, wegen der einfachen Basis-Pfade. Er kostet in der Messszene rund drei Viertel mehr Zeichenzeit (Tabelle unten). Auf Kacheln rendernden Telefon-GPUs kann das anders aussehen: In G5e messen.
- **16-Bit-Indizes.** Der zweite Fund: Über Speicherpuffer kosten 32-Bit-Indizes auf der RTX 2070 SUPER bei gleichem Bild ein Drittel bis die Hälfte mehr als 16-Bit-Indizes (Tabelle unten; warum, ist nicht gesucht). Indizes sind relativ zur Basis-Ecke des Meshes, 16 Bit reichen also für jedes Mesh bis 65 536 Ecken. Lange Meshes gehen in einen zweiten Puffer; nebeneinanderliegende Listen gleicher Breite bleiben ein Multi-Draw.
- **Listen je Alpha-Klasse, festgelegt in `prepare`.** Begründung und Gegenwege: [Listen je Alpha-Modus](#listen-je-alpha-modus).
- **Listen im selben Durchgang gefüllt.** Die CPU kennt, wie viele Instanzen ein Mesh hat, also auch den Platz seiner Liste. Damit reicht ein Durchgang, kein Zählen vorweg und keine Präfixsumme auf der GPU.
- **Die Liste beginnt bei Voll an `first_instance`, bei Basis über einen Push-Wert.** `indirect-first-instance` ist in WebGPU und Vulkan 1.1 nicht sicher da; so gibt es einen Shader für beide Wege. Ein Push-Wert kostet je Liste wenig, und im Browser sind es dynamische Offsets auf einen schon gebundenen Puffer.
- **`scatter` statt vieler Kopien.** k geänderte Plätze wären k Kopierbefehle oder k Aufrufe von `writeBuffer`, und `Queue::write_buffer` läuft vor den Befehlen des Bildes, ohne Barriere gegen Bilder, die noch auf der GPU liegen (die Synchronisationsprüfung würde das melden). Also landet alles im Upload-Puffer des Platzes (96 Byte je Änderung), ein Dispatch verteilt es. Ab 4096 Änderungen und einem Achtel aller Plätze geht alles über einen temporären Puffer (84 Byte je Platz).
- **Fertige Matrix je Instanz, Normale ohne Rechnung je Ecke.** Eine Transformation ohne Scherung braucht für die Normale nur `m * (n * normal_scale)` mit `normal_scale = 1 / s²` je Achse. Das ist die Inverse-Transponierte, ohne sie zu speichern.
- **Material im Fragment-Shader.** Ferne Würfel haben mehr Ecken als Pixel; die Grundfarbe je Ecke zu holen, wäre teurer. PBR liest die Zeile ohnehin dort.
- **Große Koordinaten.** Auf der CPU `f64`, auf der GPU `f32` relativ zum Ursprung der Szene. Ein neuer Ursprung (`set_origin`) schickt alles einmal. Der Ursprung folgt der Kamera nicht von selbst: Wann das Hochladen sich lohnt, weiß das Programm.
- **Nichts Sichtbares darf fehlen.** `f32` rundet Kugeln und Ebenen. Beide werden deshalb um das geweitet, was das Runden kosten kann (Kugel: `2e-6` des Radius plus `5e-7` des größten Betrags ihres Mittelpunkts, Ebene ebenso). Das kostet fast nichts: Bei 1 Mio. Würfeln hielt die Liste im Prüflauf einen Eintrag mehr als `cull_ref` der Messszene (528 562 gegen 528 561, keiner fehlte).
- **Kein WGSL-Übersetzer im Programm.** Die Shader liegen wie die der UI vorübersetzt im Programm (SPIR-V 1.3, ohne Robustheit, für beide Stufen dieselben Wörter); `render3dtest --test shaders` vergleicht sie mit `wgsl::compile`, `--gen-shaders` schreibt sie neu. Der Browser bekommt den Text.

**Was die nächsten Stufen vorfinden.** Sichtbarkeit und Zeichnen nehmen eine `ViewLists` (eigener Uniform-Block, eigene Zeichenbefehle, eigene sichtbare Liste); Schatten-Kaskaden und die zweite Runde von Hi-Z sind weitere davon mit einer Pipeline ohne Fragment-Shader. Die erste `vec4f` einer Ecke reicht für reine Tiefendurchgänge. Das Material hat alle fünf Texturen von glTF (Grundfarbe, Metallic-Roughness, Normale, Verdeckung, Emission) mit ihren Faktoren; `sample_texture` in `draw.wgsl` liest jede davon, G5c muss nur die anderen vier abfragen. Die Bindungsgruppe 1 belegt 10 Texturen und einen Sampler von den 16, die WebGPU je Stufe sicher zulässt (G5c: Schattenkarte und Umgebung liegen in Gruppe 2, zusammen 12 Texturen und 3 Sampler; die Tabelle der Split-Sum ist ein Speicherpuffer in Gruppe 1).

## Ecken in 16 Byte (GAME2 L3)

Ein Mesh kann seine Ecken in 16 statt 32 Byte auf die Grafikkarte legen ([`compact.rs`](../lib/render3d/compact.rs), [`vertex.wgsl`](../lib/render3d/vertex.wgsl)). Der Aufrufer entscheidet je Mesh, beide Formen liegen nebeneinander im selben Puffer und in denselben Zeichenbefehlen. Ohne den neuen Aufruf ändert sich nichts.

```rust
let raster = CompactGrid::of(alle_orte_des_modells)?;              // ein Raster für alles, was sich berührt
render3d::center_uvs(&mut uv, &[&dreiecke, &dreiecke_der_stufe]);   // nur, wenn die Texturen sich wiederholen
match CompactVertices::new(&orte, &normalen, &uv, raster) {         // auf jedem Faden
    Some(v) => renderer.add_compact_mesh(&v, &dreiecke)?,
    None => renderer.add_mesh(&daten)?,                             // passt nicht: 32 Byte wie bisher
};
```

**Die 128 Bit**: Position 3 × 21, UV 2 × 17, Normale oktaedrisch 2 × 15, ein Bit der Rasternummer. Die übrigen drei Bit der Nummer stehen in der Basis-Ecke des Meshes (`MeshInfo::base_vertex`, Bit 28 bis 30; 0 heißt 32 Byte). Die Eckennummer allein sagt dem Shader also, was er liest: keine neue Bindung, kein Wert je Zeichenbefehl, ein Multi-Draw über Meshes beider Formen.

| Feld | Schritt | Fehler höchstens |
| --- | --- | --- |
| Position | 2⁻¹⁷ bis ±8, 2⁻¹⁶ bis ±16, 2⁻¹⁵ bis ±32, 2⁻¹⁴ bis ±64 | je Achse ein halber Schritt: 3,8 / 7,6 / 15 / 31 µm, wenn die Einheit ein Meter ist |
| UV | 2⁻¹⁶ bis ±1, 2⁻¹⁵ bis ±2, 2⁻¹⁴ bis ±4, 2⁻¹³ bis ±8, das feinste, das passt | 1/128 bis 1/16 Texel einer Textur von 1024 |
| Normale | 1/16383 im Oktaeder | 0,0075°; die sechs Achsen sind genau |

**Warum das hält.**

- **Keine Risse**: Die Schritte sind Zweierpotenzen und zählen vom Ursprung des Modells, nie von einer Ecke des Meshes. Derselbe Ort hat in jedem Mesh desselben Rasters dieselbe Zahl, und Ganzzahl mal Zweierpotenz ist in `f32` genau. Deshalb gehört das Raster dem Aufrufer: eines für alles, was in einem Bezug aneinanderstößt. Was davon bei 32 Byte bleibt, bekommt seine Orte mit `CompactGrid::nearest` auf dasselbe Raster. Ebenen quer zu einer Achse bleiben eben, ein Spiegelbild hat die gespiegelten Zahlen
- **Tiefe gleich Farbe**: Schatten, Tiefendurchgang, Bewegung und Farbe lesen die Position über dieselbe Funktion
- **Der Fehler ist durch das Raster begrenzt**, nicht gemessen: Was nicht passt (weiter als 64 vom Ursprung, UV über 8, Normale nicht der Länge 1), bekommt `None`
- **`center_uvs`** verschiebt jeden zusammenhängenden Teil um ganze Zahlen zum Nullpunkt der Textur. Bei `Wrap::Repeat` ändert das kein Pixel, und das Raster wird feiner. Nicht für `Detail` (die Texturen wiederholen sich in einem anderen Maß) und nicht für `Leaves` (die ganze Zahl in u trägt dort die Helligkeit)

**Bei 32 Byte bleiben** gehäutete und posierte Meshes (der Rechen-Shader schreibt sie), Gelände, Impostoren und alles aus `add_mesh`. Detailstufen über den Ecken eines Meshes (`add_mesh_level`) nehmen dessen Form. `Renderer::is_compact(id)` sagt, welche ein Mesh hat; `pool_use` zählt weiter in Plätzen von 32 Byte, ein Mesh von n Ecken in 16 Byte nimmt ⌈n/2⌉ davon.

## Texturen

**Das Bindungsmodell: ein Textur-Array je Größenklasse und Farbraum, auf allen drei Wegen.** Die Gruppe 1 hält zehn `texture_2d_array` (fünf Klassen in sRGB, fünf linear) und einen Sampler. Ein Texturwort im Material sagt Ebene, Klasse, Abtastmodus und Farbraum; der Fragment-Shader wählt das Array mit einem `switch` (jeder Fall tastet seine eigene Bindung ab). Gründe:

- **Bindless auf Voll hieße einen zweiten Shader.** `lib/wgsl` kennt kein `binding_array` (geprüft: keine Zeile dazu), und WebGPU hat es nicht im Kern; der Voll-Weg bräuchte also eigene Shader-Quellen, und „Voll gegen Basis Byte für Byte“ verglich dann zwei verschiedene Shader. Mit Arrays laufen alle drei Wege aus demselben WGSL, und die Tests zeigen es: 0 Pixel anders, auch im Browser.
- **Die Grenzen reichen überall.** Vulkan 1.1 und WebGPU garantieren 16 abgetastete Texturen und 16 Sampler je Stufe und 256 Array-Ebenen; NVIDIA meldet 2048 Ebenen.
- **Die Kosten:** Speicher für Texturen, die keine Klassengröße haben (sie werden umgerechnet, unten), und das Wachsen eines Arrays (Kopie auf der GPU). Mehr als die Ebenen des Geräts je Klasse geht nicht (`Unsupported`); dort wäre Bindless auf Voll der Ausweg, wenn eine Messung es verlangt.
- **Kein Befehl je Objekt bleibt:** weiter eine Liste je Mesh und Seite (seit den Listen je Alpha-Modus auch je Klasse), die Textur kommt je Instanz über ihr Material.

**Klassen und Umrechnen.** Klassen sind Quadrate von 128, 256, 512, 1024 und 2048 Texeln mit allen Mip-Stufen. Eine Textur anderer Größe kommt in die Klasse ihrer nächsten Zweierpotenz (128 bis 2048; glTF erlaubt das ausdrücklich) und wird auf der CPU umgerechnet: mit `nearest: true` (für Texturen, die nächstgelegen abgetastet werden) nächstgelegen, eine kleine also Texel für Texel wiederholt; sonst bilinear nach oben und mit einem Kasten nach unten, sRGB in linearem Licht. Größer als 2048 wird verkleinert. Nicht quadratische Texturen werden gestreckt (glTF adressiert über UV, das Bild bleibt).

**Mip-Stufen: ein 2 × 2-Kastenfilter auf der CPU** (`mip_chain` zeigt, was hochgeht). sRGB wird über eine Tabelle dekodiert, gemittelt und genau gerundet wieder kodiert (Schwellen-Tabelle; erst binär gesucht, dann über eine Tabelle von 4097 Startcodes mit höchstens einem Schritt, Messung unten). Gründe gegen einen Rechen-Shader: `lib/gpu` hat keine Mip-Erzeugung, sRGB-Formate sind keine Speicher-Texturen (der Shader müsste über einen Puffer schreiben und je Stufe kopieren), und der CPU-Weg ist genau, auf allen Wegen gleich und gegen einen eigenen Kastenfilter Byte für Byte prüfbar. Er kostet ungefähr so viel wie das Dekodieren des PNG oder JPEG selbst (Messung unten); wird das Laden großer Szenen zum Engpass, ist ein Rechen-Shader der Hebel (nicht gebaut).

**Abtasten.** Ein Sampler für alles: wiederholend, linear, mit linearen Mip-Stufen. Der häufigste Modus (wiederholend und trilinear) geht unverändert an ihn (`textureSampleGrad`). Die anderen macht der Shader genau, weil eine Klasse eine Zweierpotenz ist: Clamp über die Texelmitten der jeweiligen Stufe, Mirror als Clamp auf der gespiegelten Koordinate (an der Naht sind beide die Randtexel), Nearest an der Mitte eines Texels, die Stufe aus den Ableitungen, wie Vulkan sie definiert (ρ = die längere der beiden Ableitungen in Texeln, λ = log₂ ρ; nächste Stufe `floor(λ + 0.5)`, lineare zwischen `floor(λ)` und der nächsten). So braucht es keine Sampler-Tabelle und keine Fälle je Sampler. Anisotropie gibt es nicht (glTF verlangt sie nicht). Die Ableitungen sind `dpdxFine` und `dpdyFine`, gleich am Anfang des Fragment-Shaders, in gleichförmigem Kontrollfluss.

**MASK.** Ist das Alpha der Grundfarbe mal Textur kleiner als `alpha_cutoff`, verwirft der Shader das Fragment (`discard`). Bis zu den Listen je Alpha-Modus lief alles Deckende (Grenzwert −1, nie verworfen) durch dieselbe Pipeline; seitdem zeichnet es `fs` ohne `discard`, MASK `fs_mask` ([Listen je Alpha-Modus](#listen-je-alpha-modus)). BLEND ist nicht Teil von G5b.

**Hochladen.** `add_texture` schreibt alle Stufen über `Queue::write_texture` (vor der nächsten Übergabe, nach einer Barriere aus `Sampled`: Bilder, die das Array noch lesen, sind fertig). Ein volles Array wächst auf die doppelte Zahl von Ebenen (zuerst 4): ein neues Array, die alten Ebenen über einen Puffer von höchstens 64 MiB kopiert (`lib/gpu` hat keine Kopie von Textur zu Textur; die Zeilen sind dabei auf 256 Byte ausgerichtet, wie WebGPU es will), die Bindungsgruppe neu, das alte Array geht, wenn die GPU fertig ist. Klassen ohne Textur halten ein 1 × 1-Array, weil jede Bindung etwas halten muss.

## Gespiegelte Instanzen

Eine Transformation mit negativer Determinante (eine ungerade Zahl negativer Skalierungen) kehrt die Reihenfolge der Ecken um. Solche Instanzen kommen in eine eigene Liste ihres Meshes und werden mit einer zweiten Pipeline gezeichnet, deren Vorderseiten im Uhrzeigersinn liegen; so bleiben Rückseiten verworfen und die Außenseite vorn. Die Normale braucht nichts Neues: `m · (n / s²)` ist mit dem Vorzeichen in `m` genau die Inverse-Transponierte `r · (n / s)`. Die Kugel der Sichtbarkeit nimmt die Beträge der Skalierungen. Ein `set_transform`, das die Seite wechselt, verschiebt die Instanz in die andere Liste wie ein `set_mesh` (mit dem nächsten `prepare`). Auf Voll bleibt es bei einem Multi-Draw je Seite (seit den Listen je Alpha-Modus je Seite und Klasse: Die Zeichenbefehle liegen nach Indexbreite, Klasse und Seite); auf Basis ein Befehl je Liste wie bisher. Zwei negative Skalierungen sind eine Drehung um 180° und bleiben in der gewöhnlichen Liste.

## Listen je Alpha-Modus

**Eine Liste je Mesh, Seite und Alpha-Klasse** (Entscheidung des Nutzers vom 09.11.2026). `AlphaClass::Opaque` und `AlphaClass::Mask` (`Material::alpha_class`: `Mask` mit `alpha_cutoff`, sonst `Opaque`; glTFs BLEND wird weiter deckend gezeichnet und gehört zu `Opaque`). Deckende Listen zeichnet eine Pipeline, deren Fragment-Shader `fs` kein `discard` enthält (im SPIR-V kein `OpKill`, geprüft), MASK-Listen eine mit `fs_mask`; beide schattieren über dieselbe Funktion `shade`, `fs_mask` verwirft davor, was unter dem Grenzwert liegt. Im Schatten zeichnen deckende Werfer immer nur Tiefe (`shadow_depth`, kein Fragment-Shader), MASK-Werfer mit `fs_shadow` (ihre Löcher), nach `Renderer::set_shadow_mask(false)` auch nur Tiefe (volle Schatten).

- **`prepare` legt die Liste fest.** Das Material und damit die Klasse hält der Renderer, die Listen hält die Szene, und `Scene::add`, `set_material` und die anderen haben keinen Renderer in der Hand. Deshalb markieren `add`, `remove`, `set_mesh`, `set_transform` und `set_material` nur den Platz, und `prepare` vergleicht (Mesh, Seite, Klasse des Materials) mit der Liste, in der der Platz steht; wechselt etwas, kommt er in die andere Liste, und `list_of` geht über den vorhandenen Weg (`scatter` oder alles) hoch. Ändert `Renderer::set_material` die Klasse eines Materials, zählt der Renderer das mit; jede Szene sieht dann beim nächsten `prepare` alle Plätze an (selten, linear in den Plätzen) und schickt die verschobenen. `Scene::lists()` zeigt seitdem, was das letzte `prepare` festlegte (vorher galt eine neue Instanz sofort). Eine Klasse, die nach `prepare` wechselt, sperrt `record` nicht: Das Bild zeigt den Stand von `prepare`, auch das Material selbst geht erst mit dem nächsten hoch (der Test prüft beides). Verworfen: eine Tabelle der Klassen, die Szene und Renderer teilen; ohne `std` und ohne `unsafe` gibt es dafür keinen wachsenden, geteilten Speicher, und eine Instanz vorläufig in die deckende Liste zu stecken, ließe für jedes Mesh mit nur MASK-Instanzen eine leere Liste zurück.
- **Die Zeichenbefehle liegen nach Indexbreite, Klasse und Seite.** Listen entstehen in der Reihenfolge, in der Instanzen sie brauchen; eine deckende Liste nach einer MASK-Liste zerrisse die Läufe des Multi-Draws. Deshalb liegt der Zeichenbefehl einer Liste nicht mehr an ihrem Index, sondern an `ListInfo::record`: Ändert sich der Aufbau der Listen (eine neue Liste, mehr Platz), ordnet `prepare` die Befehle und schreibt den Platz in das vierte, bisher leere Wort ihres Eintrags in `list_first`, das `cull.wgsl` ohnehin liest (kein Zugriff mehr). Die Kennung einer Liste, der Wert in `list_of`, bleibt; eine neue Liste schickt also keine Instanz neu. Voll zeichnet so je Seite, Klasse und Durchgang einen Multi-Draw (je Indexbreite einer, wie bisher), und nur Kombinationen, deren Listen Platz haben (`room`, je `prepare` neu bestimmt). Die Tiefen-Durchgänge der Schatten fassen benachbarte Läufe mit derselben Pipeline und Indexbreite zusammen; ohne Rückseiten-Culling sind beide Seiten dort gleich, meist ist es also ein Multi-Draw je Klasse, ohne `set_shadow_mask` einer für alles. Basis: weiter ein Befehl je Liste mit Platz, in der Reihenfolge der Befehle.
- **Ausgeschnittenes in zwei Schritten** (GAME2, Geländewelle): `Scene::set_mask_first(true)` zeichnet die Listen der Klasse MASK zweimal: erst nur, was
  sie bedecken, in den Tiefenpuffer, dann ihr Licht dort, wo sie das Nächste sind (Tiefe gleich, nicht geschrieben). Das Bild ist Bit für Bit das
  alte. Im Wald liegt ein Dutzend Blätter hinter jedem Pixel, und jedes wurde beleuchtet; anderswo kostet es die Ecken doppelt. Nur mit
  `look.wgsl` (Stil 1), nicht für Ansichtsmodelle (`viewmodel`). `render3dtest --test look` prüft es auf allen drei Wegen.
- **Detailstufen**: Die Liste einer Stufe hat dieselbe Seite und Klasse wie die Ausgangsliste, denn das Material bleibt das der Instanz; `fit_lists` legt sie an und rechnet ihren Platz.
- **Verdeckung**: Beide Phasen zeichnen beide Klassen. MASK schreibt in Phase 1 Tiefe nur, wo es nicht verwirft (ein verworfenes Fragment schreibt keine Tiefe), die Pyramide sieht also durch die Löcher: konservativ. Geprüft im Test `alpha` mit einer Wand mit Fenstern vor 1500 kleinen Würfeln (ein Drittel MASK, ein Drittel gespiegelt) über sechs Bilder einer Fahrt: mit und ohne Verdeckung 0 Pixel anders, gegen den Strahlenwerfer 0 falsch, die Wand verdeckt (1259 von 1524 im Kegel gezeichnet), Phase 2 zeichnet beide Klassen (238 deckende, 113 MASK). **Mutation**: MASK-Listen in Phase 1 mit der deckenden Pipeline (Tiefe auch in den Löchern) lässt 12 Prüfungen je Stufe fehlschlagen, darunter jeden Vergleich mit dem Strahlenwerfer, der eine MASK-Instanz sieht, und die Fahrt (0 von 6 Bildern gleich).
- **Barrieren: keine geändert, keine neu.** Gelesen gegen die Zugriffe: `list_first` schreibt weiter nur die Kopie am Anfang des Bildes (vor der Barriere nach den Kopien), `cull` liest sein viertes Wort wie die anderen drei; die Zeichenbefehle schreibt weiter nur `cull` (jetzt an `record` statt am Index, derselbe Puffer, dieselbe Barriere davor); die neuen Pipelines lesen dieselben Bindungen wie die alten, ein Wechsel der Pipeline in einem Durchgang braucht keine Barriere. Die Validierung (mit der Heuristik für Shader-Zugriffe) zeigt 0 Fehler.
- **Eine dritte Klasse** (durchsichtig) war vorbereitet und ist seit G7f gebaut: [Durchsichtiges](#durchsichtiges-g7f). Ihre Listen haben keinen Platz in den sichtbaren Listen und werden nicht Liste für Liste gezeichnet.
- **Gemessen** ([Messwerte](#messung-der-listen-je-alpha-modus)): Hauptdurchgang 9 bis 23 % schneller (1 Mio. Würfel, PBR), die 0,31 ms von `fs_shadow` für deckende Werfer sind weg; dafür kostet die Sichtbarkeit mehr, wenn beide Klassen in denselben Arbeitsgruppen liegen (0,064 → 0,145 ms ohne Verdeckung, die Szene wird trotzdem schneller).
- **Mehrere Szenen eines Renderers**: Ändert ein `Renderer::set_material` die Klasse zwischen dem `prepare` von Szene A und ihrem `record`, und bereitet Szene B dazwischen vor, zeichnet A ein Bild lang mit der neuen Materialzeile in der alten Liste (die Tabelle der Materialien geht mit dem ersten `record` nach einem `prepare` hoch, das war schon so). Aus deckend in MASK fehlen dann die Löcher für dieses Bild; umgekehrt verwirft `fs_mask` mit dem Grenzwert −1 nichts. Nicht getestet.

## Listen von Bild zu Bild (GAME2, S32)

`prepare` rechnete bis zum 12.12.2026 jedes Bild über alle Listen: ihren Platz mit den Detailstufen und den MASK-Listen des
Überblendens (`fit_lists`), die Summen für die Puffer, die Läufe mit Platz; änderte sich der Aufbau, sortierte es alle
Zeichenbefehle und legte alles in einen neuen Puffer. In der Stadt von Spiel 2 hat jedes Mesh einer Zelle seine eigenen Listen,
je Stufe eine und je Stufe eine für das Überblenden, zusammen 77 000 bis 94 000. Seitdem merkt sich die Szene, was sich ändert:

- **`touched`**: Eine Liste, deren Instanzen sich ändern (`settle_lists`), und jede Liste eines Meshes, das andere Stufen oder
  einen neuen Inhalt seines Platzes bekam. Was der Renderer an Meshes ändert, schreibt er in ein Protokoll (`mesh_log`:
  `set_lods`, ein neues Mesh in einem alten Platz); jede Szene liest es von dort, wo sie zuletzt war, und rechnet alles neu,
  wenn es inzwischen gekürzt ist.
- **Der Platz** (`ListInfo::room`): `fit_lists` nimmt zurück, was eine solche Liste zuletzt gab (`take_back`: ihr eigener Platz,
  der der Listen ihrer Stufen und ihres Überblendens, aus den Stufeneinträgen, die die Szene behält), und gibt, was sie jetzt
  gibt. Neue Listen entstehen in derselben Reihenfolge wie vorher: dieselben Nummern, dieselbe Zeichenfolge, dieselben Bilder.
- **Die Läufe**: Ein Lauf ist eine von 96 Verbindungen aus Schicht, Impostor, Indexbreite, Klasse, Flächen und Seite
  (`List::run`); die Szene zählt ihre Listen und die mit Platz mit. Der Platz eines Zeichenbefehls folgt daraus in einem
  Durchgang ohne Sortieren.
- **Hochgeladen** wird nur, wenn sich der Aufbau ändert (neue Listen, mehr Platz, andere Stufen oder Meshes), dann ganz, aus
  einem Puffer des Bildes (`FrameSlot::lists`: sein letztes Bild ist fertig, wie bei den Änderungen).
- **`set_lods` schickt nur die Instanzen dieses Meshes neu** (ihre Kugel umschließt die Stufen), nicht mehr jede Szene ganz:
  Eine Zelle, die kam, setzte die Stufen ihrer Meshes und schickte damit alle Instanzen der Stadt neu, und das nächste Bild
  zeichnete ohne Verdeckung aus dem Bild davor.
- **Ein Bild, in dem sich keine Liste ändert**, geht über keine Liste mehr (bewegte Instanzen, Kamera, `set_lod_bias`, ein Band,
  das nur breiter wird). Auf Basis gehen die Durchgänge selbst weiter über `order`: ein Zeichenbefehl je Liste mit Platz.
- **Geprüft**: `render3dtest --test lists`: 90 zufällige Schritte (Zellen mit Stufen kommen und gehen, Stufen davor, danach oder
  Schritte später gesetzt, das Band an und aus, andere Stufen, Materialien, Seiten, Meshes, die Klasse eines Materials, Faktor,
  Schatten, Kamera), nach jedem das Bild Byte für Byte, die Listen mit ihrem Platz und die Einträge der sichtbaren Listen gegen
  eine Szene, die neu gebaut ist; eine zweite Szene des Renderers, die nur jeden neunten Schritt vorbereitet wird; was nicht
  noch einmal hochgehen darf, geht nicht. Voll und Basis.
- **Gemessen** (`render3dtest --bench-lists`, 20 000 Meshes mit je einer Instanz, Ryzen 5 3600, Release, nur die Zeit von
  `prepare` auf der CPU, Median; *vorher* mit dem `lib/render3d` davor):

| Szene | Listen | acht Instanzen bewegt | 1000 neue Meshes | 1000 weniger |
| --- | --- | --- | --- | --- |
| ohne Stufen | 21 000 | 0,01 ms (*0,21*) | 0,5 ms (*0,9*) | 0,05 ms (*1,5*) |
| drei Stufen | 84 000 | 0,02 ms (*3,3*) | 2,0 ms (*12,2*) | 0,08 ms (*11,7*) |
| drei Stufen, überblendet | 168 000 | 0,02 ms (*4,7*) | 3,8 ms (*30,3*) | 0,11 ms (*32,7*) |

## Entfernen (G7f)

**`Renderer::remove_mesh`, `remove_material`, `remove_texture`**: Die Id gilt danach nicht mehr (jede Verwendung ist `Invalid`, `mesh_info` und `texture_info` geben `None`), ihr Platz in den Tabellen und ihr Speicher werden wieder vergeben. Wofür: eine Karte wechseln, ohne einen neuen Renderer zu bauen.

- **Ids mit Generation** ([`store.rs`](../lib/render3d/store.rs)): Die unteren 24 Bit einer `MeshId`, `MaterialId` oder `TextureId` sind ihr Platz, die oberen 8 Bit, wie oft der Platz schon vergeben war. Ein Renderer, der nichts entfernt, zählt weiter 0, 1, 2, …; die Ids bleiben Tupelstrukturen mit einem `u32`, kein Feld kommt dazu. Der zuletzt frei gewordene Platz geht als nächster wieder weg, mit der nächsten Generation; ein Platz, dessen 255 Generationen verbraucht sind, wird nie wieder vergeben (2^24 Plätze je Art). Eine alte Id kann also nie eine neue meinen.
- **Verweigert wird** (Entscheidung wie vorgeschlagen: nichts verschwindet stillschweigend; `Invalid`):
  - ein Mesh oder Material, das Instanzen einer Szene benutzen (erst `Scene::remove`; eine fallengelassene Szene benutzt nichts mehr),
  - ein Mesh, das ein anderes als Detailstufe nimmt (erst `set_lods` des anderen oder das andere entfernen; die eigenen Stufen eines Meshes gehen mit ihm, verwaiste Ketten gibt es nicht),
  - eine Textur, die eine Materialzeile nennt (erst `set_material` ohne sie oder `remove_material`).
  Der Gegenweg, Instanzen und Materialien still mitzunehmen oder umzustellen, ließe Dinge ohne Fehler verschwinden oder anders aussehen. **`remove_material` ist dazugekommen**, obwohl nur Meshes und Texturen verlangt waren: Ohne es bliebe für eine Textur, die ein Material nennt, nur das Überschreiben der Zeile, und jede Karte ließe ihre Materialien in der Tabelle zurück. `mesh_count`, `material_count`, `texture_count` zählen die lebenden.
- **Wer was benutzt, über alle Szenen**: Eine Szene kennt bei `add` ihren Renderer nicht, also zählt jede Szene ihre Instanzen je Mesh und Material selbst, und eine geteilte Tabelle (`Counts`) hält je Platz die lebende Id und die Zahl der Szenen, die mindestens eine Instanz davon haben. `Scene::add` fragt die Tabelle nur bei der ersten Instanz eines Meshes oder Materials in dieser Szene, sonst genügt die eigene Zählung (was eine Szene benutzt, kann nicht entfernt werden, der Platz hält also noch dieselbe Id); `Drop` der Szene gibt alles zurück. Die Tabelle wächst und wird von Szenen und Renderer geteilt; ohne `std` und `unsafe` geht das nur hinter einer Sperre: die Spinsperre aus `rt`. **render3d hängt damit auch an `rt`** (das `gpu` ohnehin nimmt, kein neues Crate im Baum). `Scene::add` kostet dadurch rund 6 ns mehr (1 Mio. `add` der Messszene: 59 bis 61 ms vorher, 64 bis 67 ms nachher, je drei Läufe im Wechsel; die Sperre nimmt nur die erste Instanz jedes der 1024 Materialien, der Rest ist das Nachsehen in der eigenen Zählung).
- **Bereiche in den Pools**: Ecken und Indizes geben ihre Bereiche zurück. Ein Pool hält die freien Bereiche geordnet, verschmilzt Nachbarn, senkt sein Ende, wenn der letzte frei wird, und vergibt den kleinsten passenden, sonst am Ende (dort wächst er wie bisher). **Verschoben (kompaktiert) wird nichts**: keine Messung verlangt es; `Renderer::pool_use()` zeigt je Pool Ende, Platz und Löcher. Nach den 400 Schritten der Zufallsfolge des Tests `remove` lagen 4,6 % der Ecken und 3,5 % der 16-Bit-Indizes unter dem Ende in Löchern.
- **Ein Teil eines Netzes verschwindet** (`Renderer::blank_indices(netz, erster, zahl)`, 2026-12-25): Viele Häuser liegen in einem Netz; fällt eines, sind seine Dreiecke ab dem nächsten Bild aus allen Ansichten und Schatten weg, ohne dass das Netz neu gebaut wird. Das Bild löscht sie selbst (die Indizes werden 0), hinter der Barriere gegen die Bilder davor: Was schon unterwegs ist, zeigt sie noch ganz. Ganze Dreiecke; bei 16-Bit-Indizes an gerader Stelle in gerader Zahl, ein Teil beginnt also am besten bei einem Vielfachen von 6. Detailstufen und Fernersatz haben eigene Indizes und brauchen einen eigenen Aufruf; wird das Netz neu geladen, ist alles wieder da. Test: `render3dtest --test blank`.
- **Stufen, die sich die Ecken teilen** (`Renderer::add_mesh_level`, 2026-12-22): Ein Netz über den Ecken eines anderen belegt nur Indizes. Die Ecken gehören allen, die sie nehmen, und werden mit dem letzten frei, in welcher Reihenfolge auch immer sie gehen (`vertex_users` zählt je Bereich).
- **Wann ein Bereich wieder frei ist**: `Queue::write_buffer` legt seine Kopie ohne Barriere davor in die nächste Übergabe, und Bilder, die das entfernte Mesh noch zeichnen, können noch laufen. Ein Bereich wartet deshalb auf eine Übergabe nach der Entfernung (`Queue::flush` beim Entfernen; dieselbe gilt für weitere Entfernungen, solange weder ein Bild aufgezeichnet noch ein Mesh hochgeladen wurde). Das Hochladen zählt mit: Die Kopie eines eben hinzugefügten Meshes liegt womöglich noch in derselben ausstehenden Übergabe wie die des nächsten Meshes im selben Bereich; die Synchronisationsprüfung fand genau das (zwei Kopien in einen Bereich ohne Barriere), seitdem nicht mehr. `add_mesh` nimmt nur Bereiche, deren Übergabe fertig ist; passt nichts, ohne einen Pool wachsen zu lassen, wartet es lieber auf die Übergabe. Im Browser ist kein Warten nötig, `writeBuffer` läuft in der Reihenfolge der Warteschlange: Dort werden Bereiche sofort frei. **Texturen**: `write_texture` hat die Barriere aus `Sampled` schon (Bilder, die die Ebene noch lesen, sind fertig); die Ebene geht an die nächste Textur ihrer Klasse und ihres Farbraums, die Arrays schrumpfen nicht. **Materialzeilen** gehen mit der Kopie am Anfang des Bildes hoch, hinter der Barriere gegen das Bild davor.
- **Eine Szene, die vor einer Entfernung vorbereitet wurde, zeichnet nicht** (`record` → `Invalid`): Ihre Listen und die Tabelle der Materialien könnten schon einen anderen Inhalt desselben Platzes meinen; das nächste `prepare` nimmt die Entfernung. Die Listen einer Szene gehören zum Platz eines Meshes; wird ein neues in einen alten Platz gelegt, schreibt `prepare` die Zeichenbefehle neu.
- **Gefunden dabei, älter als G7f**: Wuchsen die Zeichenbefehle einer Szene (eine 17. Liste), ohne dass `list_first` mitwuchs, behielten die Bindungsgruppen der Sichtbarkeit die alten Zeichenbefehle: Die Sichtbarkeit zählte in Puffer, die kein Zeichenbefehl las, das Bild blieb leer. Das geht erst, seit Detailstufen `list_first` früher wachsen lassen (G5d). Die Zufallsfolge des Tests `remove` fand es (ab Schritt 341 ein leeres Bild), `grown_records` prüft es seitdem eigens (ohne die Korrektur: 0 Pixel gezeichnet).

## Doppelseitige Materialien (G7f)

**`MaterialDesc::double_sided`** (glTFs `doubleSided`): Rückseiten werden nicht verworfen, sondern von ihrer Seite beleuchtet.

- **Wie ein Material es sagt**: `Material` ist nicht `#[non_exhaustive]`; ein Feld mehr bräche jeden, der alle Felder schreibt (`api-diff` meldet das). Neu ist **`MaterialDesc`** (`#[non_exhaustive]`, `MaterialDesc::new(material)` oder `From<Material>`, Felder `material`, `blend`, `double_sided`) mit **`Renderer::add_material_desc`** und **`set_material_desc`**; `add_material(m)` ist `add_material_desc(&MaterialDesc::new(m))`, `set_material` lässt die beiden Schalter eines Materials, wie sie waren. `Renderer::double_sided(id)` fragt. In der Materialzeile ist eines der drei leeren Wörter jetzt `flags`.
- **Listen**: Die Seitigkeit gehört zum Schlüssel einer Liste (Mesh, Seite, Klasse, Seitigkeit). `ListInfo` ist nicht `#[non_exhaustive]`, darum steht sie in **`Scene::list_kinds() -> Vec<ListKind { double_sided }>`** in der Reihenfolge von `lists()`. Die Zeichenbefehle liegen nach Indexbreite, Klasse, Seitigkeit und Seite; je Kombination ein Multi-Draw (Voll) oder ein Befehl je Liste (Basis), kein Befehl je Objekt.
- **Pipelines**: je Klasse (deckend, MASK) und Seite eine ohne Culling mit der Pipeline-Konstante `DOUBLE_SIDED` (`@id(1)` in `draw.wgsl`), gemacht mit dem ersten doppelseitigen Material: Szenen ohne sie kosten nichts. Gespiegelte Instanzen behalten ihre eigenen Listen; deren Pipeline nimmt den Uhrzeigersinn als vorn, `front_facing` sagt also auch bei ihnen, welche Seite man sieht.
- **Die Normale**: Auf einer Rückseite wird die ganze Schattierungsnormale umgedreht, nach der Normalenkarte (so dreht der glTF Sample Viewer den Tangentenrahmen: Tangente, Bitangente und Normale), dazu die Normale, entlang der der Schatten-Bias den Punkt versetzt (sonst beschattete sich eine beschienene Rückseite selbst).
- **Schatten**: Beide Seiten warfen schon immer (`Cull::None` in den Tiefen-Durchgängen). Geprüft ist, dass von der Sonne beschienene Rückseiten gegen exakte Schattenstrahlen stimmen.
- **Die alten Bilder**: `fs` und `fs_mask` nehmen jetzt `front_facing` und reichen `DOUBLE_SIDED && !front` an `shade`; ohne die Konstante faltet der Treiber das weg. Alle Bilder der Galerie sind in allen sieben Formaten Byte für Byte die von vorher.
- **Kosten** (10 % doppelseitige Materialien in der Messszene, [Messung](#g7f-zähler-durchsichtiges-doppelseitiges)): Hauptdurchgang 0,326 → 0,335 ms mit Verdeckung (+3 %), 1,418 → 1,504 ms ohne (+6 %): Die Rückseiten der geschlossenen Würfel werden gerastert und am frühen Tiefentest verworfen.

## Durchsichtiges (G7f)

**`AlphaClass::Blend`, `MaterialDesc::blend`** (glTFs `alphaMode: BLEND`, bisher deckend gezeichnet und notiert).

- **Ein Zeichenbefehl für alle, je Instanz von hinten nach vorn sortiert.** Die Sichtbarkeit der Kamera legt jede durchsichtige Instanz im Kegel in eine gemeinsame Liste (`Scene::blend_buffer()`: ein nicht indizierter indirekter Zeichenbefehl, dann je Instanz Schlüssel, Platz, Zeichenbefehl ihrer Liste und Bits): ohne Verdeckung der Einstieg `main_blend`, mit Verdeckung Phase 2 (`late`, gegen die Pyramide; Phase 1 nimmt keine). Der Schlüssel sind die invertierten Bits des Quadrats des Abstands vom Auge zum Mittelpunkt der Kugel (positive Floats ordnen wie ihre Bits); aufsteigend sortiert kommt die fernste zuerst, bei Gleichstand der kleinere Platz, so ist die Reihenfolge in jedem Bild dieselbe. Dann sortiert [`sort.wgsl`](../lib/render3d/sort.wgsl) bitonisch: Kacheln zu 512 im Workgroup-Speicher, die weiten Schritte über die Liste. Die Liste hat Platz für alle durchsichtigen Instanzen der Szene (eine Zweierpotenz ab 512); die Arbeit folgt der Zahl im Kegel, Durchgänge darüber enden sofort. Danach zerlegt [`blocks.wgsl`](../lib/render3d/blocks.wgsl) die sortierte Liste in **Blöcke** einer festen Eckenzahl (nächster Punkt), und am Ende des letzten Durchgangs zeichnet **ein** `draw_indirect` alle Blöcke. `vs_blend` holt den Index selbst (die Indexpools als Speicherpuffer, 16-Bit-Indizes zu zweien je Wort); was über die Indizes des Blocks hinausgeht, legt es außerhalb des Bildes, das Dreieck fällt beim Clipping weg. Die GPU mischt die Dreiecke eines Zeichenbefehls in ihrer Reihenfolge: Instanz für Instanz von hinten nach vorn, innerhalb einer Instanz in der Reihenfolge der Indizes, auch über ihre Blöcke hinweg (sie werden nicht je Dreieck sortiert).
- **Blöcke** (dritte Review, 2026-12-02). Ein instanzierter Zeichenbefehl gibt jeder Instanz gleich viele Ecken. Bis dahin waren das die des größten durchsichtigen Meshes: 2000 Platten neben einem Gitter mit 298 374 Indizes liefen durch 600 Millionen Ecken. Jetzt ist eine Instanz des Zeichenbefehls ein Block, und eine Instanz der Szene nimmt so viele Blöcke hintereinander, wie ihr Mesh braucht. Die Rechen-Shader: `count` (Blöcke je Platz der sortierten Liste, Summen je 256), `up` (eine weitere Stufe ab 65 536 Plätzen), `top` und `down` (die Zahl der Blöcke vor jedem Platz), `expand` (je Block seine Instanz per Halbierung und sein Teil des Meshes, ein indirekter Dispatch über die Blöcke, die es wirklich gibt). Passt jedes Mesh in einen Block, ersetzt `one` die Summen. Die Eckenzahl wählt `Scene::prepare` auf der CPU (`block_vertices`, nur wenn sich die durchsichtigen Listen ändern): aus der Leiter 3, 6, 12 … und 9, 18, 36 … und den Indizes des größten Meshes die kleinste, die höchstens ein Viertel mehr kostet als die billigste; die Kosten sind Blöcke × (Ecken + 16), wenn alles im Bild ist. Unter 36 geht sie nur, wenn die billigste selbst kleiner ist. Die billigste allein wäre bei vielen großen Meshes deren Indexzahl, und die kleinen liefen wieder durch sie, sobald nur sie im Bild sind. Die Blöcke bekommen Platz für alle Instanzen der Szene (mit der Detailstufe, die am meisten hat), höchstens 2²⁰ zu 16 Byte; reicht das nicht, werden sie größer, und ein Block je Instanz geht immer.
- **Warum so**: Ein Befehl je Liste (je Mesh) kann Instanzen verschiedener Meshes nicht ineinander sortieren, ein Befehl je Instanz ist ausgeschlossen, und Basis und der Browser haben kein Multi-Draw. Ein Multi-Draw mit einem Befehl je sichtbarer Instanz, den die GPU schreibt, ginge nur auf Voll und wäre ein zweiter Weg. Der eine instanzierte Zeichenbefehl läuft auf allen Wegen aus demselben WGSL. Sein Preis: Ohne Indexpuffer gibt es keinen Cache der Ecken (jede Ecke je Dreieck einmal), und der letzte Block einer Instanz ist selten voll. Sortiert wird je Instanz nach dem Mittelpunkt ihrer Kugel: Instanzen, die einander durchdringen, oder ein großes Mesh vor einem kleinen können in der falschen Reihenfolge liegen; reihenfolgeunabhängige Durchsichtigkeit ist nicht gebaut.
- **Mischen: vorneweg multipliziert.** `fs_blend` gibt `(Farbe · a, a)` aus, `a` ist das Alpha der Grundfarbe mal dem der Textur (gerade, wie glTF Texturen speichert); der Mischzustand ist `Blend::PREMULTIPLIED` (`One, OneMinusSrcAlpha`). Für die Farbe ist das glTFs „over“ (wie das gerade Mischen des glTF Sample Viewer), und additive Beiträge (Partikel, Teil 2) gehen später mit demselben Zustand. Das ganze Licht samt Emission wird mit `a` gewichtet. Gemischt wird in den Werten des Ziels: in sRGB- und Float-Zielen linear, in 8-Bit-Zielen, für die der Shader sRGB kodiert ([sRGB](#srgb-g5e2)), in sRGB-Codes, eine Näherung (darum stehen die neuen Bilder `blend` und `churn` nicht in der Prüfung, die Bilder des Shaders mit kodierten Float-Bildern vergleicht). Die Tiefe wird geprüft (`Greater`), nicht geschrieben. Die Pipeline verwirft keine Seite (ein Befehl hält gespiegelte und doppelseitige Instanzen); `fs_blend` verwirft die Rückseiten einseitiger Materialien selbst, mit `front_facing` und dem Spiegel-Bit des Eintrags. `blend` zusammen mit `alpha_cutoff`: `Invalid` (glTFs `alphaCutoff` gehört zu MASK).
- **Verdeckung**: Durchsichtiges schreibt keine Tiefe, steht also nie in der Pyramide und verdeckt nichts. Es wird selbst gegen die Pyramide geprüft (hinter einer Wand fällt es weg) und erst nach den Listen der Phase 2 gezeichnet, wenn alles Deckende im Tiefenpuffer steht.
- **Schatten: keine** (Entscheidung). Glas lässt Licht durch; ein Schatten wie bei MASK mit festem Grenzwert machte Glas mit Alpha über dem Grenzwert zu einer schwarzen Scheibe, farbige oder halbe Schatten brauchten eigene Schattenkarten (nicht gebaut). Was Löcher hat, ist in glTF MASK. Durchsichtige Flächen *empfangen* Schatten wie alle anderen. Die Sichtbarkeit der Kaskaden (`main`) nennt die Liste gar nicht.
- **Detailstufen** wählen wie sonst; der Eintrag trägt den Zeichenbefehl der Liste der gewählten Stufe.
- **Bindungen**: `vs_blend` und `fs_blend` haben eine eigene Gruppe 0 (ohne die sichtbare Liste; mit den Blöcken und beiden Indexpools; im Vertex-Shader 5 Speicherpuffer, WebGPU erlaubt 8), Gruppen 1 und 2 wie der Hauptdurchgang; die Indexpools haben dafür jetzt auch `STORAGE`. Die Sichtbarkeit der Kamera ohne Verdeckung hat einen eigenen Einstiegspunkt `main_blend`, weil die Synchronisationsprüfung bei Shader-Zugriffen annimmt, ein Einstiegspunkt schreibe alles, was er nennt: Mit einem `main` für Kamera und Kaskaden meldete sie zehn Schreib-nach-Schreib-Gefahren auf der Liste, obwohl die Kaskaden nie hineinschreiben.
- **Barrieren** (selbst gegen die Zugriffe der Shader gelesen; die Validierung mit Synchronisationsprüfung meldet 0 Fehler):

| Wo | Was davor | Was danach | Warum |
| --- | --- | --- | --- |
| Kopf der Liste (Ecken je Instanz, Zähler 0) aus dem Upload-Puffer des Bildes | Barriere am Anfang: indirekte Befehle und Vertex-Shader des Bildes davor | Kopie schreibt | das Bild davor las den Zähler und die Einträge |
| nach den Kopien (wie bisher) | Kopie schreibt | Rechen-Shader | `main_blend` und `late` zählen mit `atomicAdd` weiter |
| vor jedem Schritt der Sortierung | Rechen-Shader schreibt | Rechen-Shader liest und schreibt | die Einträge der Sichtbarkeit bzw. des Schritts davor |
| vor jedem Schritt der Blöcke | Rechen-Shader schreibt | Rechen-Shader liest und schreibt | die sortierten Einträge, die Summen des Schritts davor |
| vor `expand` | Rechen-Shader schreibt | Rechen-Shader liest, indirekte Befehle | die fertigen Summen, die Argumente des indirekten Dispatches (`expand` bindet sie nicht: WebGPU erlaubt keinen Puffer zugleich als Argument und schreibbar) |
| nach der Sichtbarkeit (ohne Verdeckung) bzw. nach Phase 2 (wie bisher) | Rechen-Shader schreibt | indirekte Befehle, Vertex-Shader | die Zahl der Blöcke, die Blöcke |
| Zeichenbefehle als Speicher in `count` und `expand` | die Kopie aus der Vorlage, die Zähler der Phase 2 | Rechen-Shader | gedeckt durch die Barriere nach den Kopien bzw. die vor dem ersten Schritt der Sortierung |
| Indexpools in `vs_blend` | Uploads früherer Übergaben | Vertex-Shader | die Upload-Befehle enden mit einer globalen Barriere |

## Zähler der Listen (G7f)

Verlangt war, die Zähler der Listen in `cull.wgsl` je Arbeitsgruppe vorzusammeln (ROADMAP, Entscheidung vom 09.11.2026: mit der ersten richtigen 3D-App), weil zwei Listen in denselben Arbeitsgruppen teuer sind ([Messung der Listen je Alpha-Modus](#messung-der-listen-je-alpha-modus)).

**Im Workgroup-Speicher vorgesammelt: dreimal gebaut, dreimal langsamer.** (Wegwerf-Stände, gemessen wie unten, ohne Verdeckung, Sichtbarkeit der Kamera in ms; die Läufe zum Teil unter Last, die Spannen weit, die Richtung aber in jedem Lauf dieselbe.)

| Variante | eine Liste | 10 % MASK | zwei Listen im Wechsel |
| --- | ---: | ---: | ---: |
| vorher: ein `atomicAdd` je sichtbarer Instanz | 0,064 | 0,145 | 0,317 |
| Hash-Tabelle in Workgroup-Speicher (512 Einträge), Läufe je 8 Plätze eingetragen, ein `atomicAdd` je Liste und Gruppe | 0,147 | 0,145 | – |
| 32 Läufer zu 8 Plätzen, ein `atomicAdd` je Lauf | 0,188 | 0,181 | – |
| jeder Aufruf findet seinen Lauf in seinem Block von 8 (16) Plätzen, der letzte des Laufs zählt | 0,199 (0,210) | 0,184 (0,189) | 0,318 (0,318) |
| zur Kontrolle: nur zwei Barrieren und 1 KiB Workgroup-Speicher, Zähler wie vorher | 0,066 | 0,145 | – |

Barrieren und Workgroup-Speicher kosten also nichts (letzte Zeile; `lib/wgsl` nullt Workgroup-Speicher mit einem Aufruf, darum klein gehalten). Teuer wird es, wenn das globale `atomicAdd` hinter einer Barriere oder einer seriellen Schleife liegt: Dann wartet die ganze Gruppe auf seinen Weg zum L2, während vorher jeder Warp für sich wartete und die anderen weiterliefen.

**Gebaut: Runden je Liste in `main`.** Die Aufrufe eines Warps holen ihre Plätze in vier Runden, je Runde die mit `liste & 3` gleich der Runde (`add_turns` in `cull.wgsl`). Die Hardware fasst die `atomicAdd` eines Warps zusammen, wenn alle *aktiven* Aufrufe dieselbe Adresse haben; in einer Runde sind nur die Aufrufe einer Restklasse aktiv. Kein Workgroup-Speicher, keine Barriere. Mit acht Runden wäre es auch bei acht Listen im Wechsel schnell (0,112 statt 0,200 ms), kostet aber bei einer Liste 9 % und mit Verdeckung 14 %; vier Runden kosten bei 8 und 64 Listen im Wechsel 13 bis 16 % mehr (0,225 statt 0,200 ms, 0,153 statt 0,133 ms). **`early` und `late` bleiben, wie sie waren**: Mit Verdeckung sieht Phase 1 rund 30 000 Instanzen, dort kosten zwei Listen in denselben Gruppen nichts Messbares (0,0396 gegen 0,0383 ms) und die Runden mehr, als sie sparen (+6 %). Die Kaskaden laufen über `main` und sehen viel: dort sparen die Runden.

Vorher gegen nachher (`render3dtest --bench 1000000`, vorher origin/main c7347f07, nachher der fertige Stand, beide als Release gebaut; je Variante drei Läufe im Wechsel, Median der Mediane, in Klammern die Spanne; `nvidia-smi` zeigte vor den Runden 5 bis 72 %, meist direkt nach dem eigenen Lauf davor gemessen; die Spannen sind eng):

| 1 Mio. Würfel, ms | vorher | nachher | |
| --- | ---: | ---: | ---: |
| Sichtbarkeit der Kamera, nur deckend, mit Verdeckung: Phase 1 / Phase 2 | 0,0383 (0,0383–0,0394) / 0,0754 (0,0753–0,0765) | 0,0391 (0,0388–0,0391) / 0,0764 (0,0762–0,0765) | +2 % / +1 % |
| dasselbe, 10 % MASK (`--mask 10`) | 0,0396 (0,0395–0,0396) / 0,0758 (0,0757–0,0760) | 0,0405 (0,0404–0,0406) / 0,0772 (0,0771–0,0774) | +2 % / +2 % |
| nur deckend, ohne Verdeckung | 0,0634 (0,0633–0,0634) | 0,0660 (0,0659–0,0660) | +4 % |
| 10 % MASK, ohne Verdeckung | 0,1445 (0,1440–0,1447) | **0,0668** (0,0668–0,0674) | −54 % |
| zwei Listen im Wechsel (`--meshes 2`), ohne Verdeckung | 0,3173 (0,3160–0,3184) | **0,0674** (0,0673–0,0674) | −79 % |
| 10 % MASK, 4 Kaskaden, mit Verdeckung: Sichtbarkeit der Kaskaden | 0,2350 (0,2349–0,2352) | **0,1895** (0,1895–0,1896) | −19 % |
| dasselbe: GPU je Bild | 3,392 (3,389–3,399) | 3,353 (3,345–3,354) | |

Die Zeichenzeit ändert sich nicht. Was mit Verdeckung 1 bis 2 % mehr kostet, ist der Blick auf das Bit „durchsichtig“ der Liste in `early` und `late` (ein Lesen mehr je sichtbarer Instanz). Der ROADMAP-Punkt ist damit erledigt, nicht mit dem Weg, den er nannte: Messungen auf anderen GPUs (Intel, AMD, Apple) fehlen, dort fasst die Hardware gleiche Adressen vielleicht anders zusammen.

## Orthografische Kamera (G7f)

**`Camera::ortho: Option<f64>`** (vom Nutzer am 18.11.2026 angenommen): `Some(h)` zeichnet orthografisch, die Ansicht ist h Welteinheiten hoch und h · `aspect` breit, `fov_y` gilt nicht; `Camera::ortho_at(auge, ziel, oben, h, aspect, near, far)`. Wofür: Ansichten von oben, vorn und von der Seite, Editoren, `modeltool`. `near` darf 0 oder negativ sein (die Box beginnt dann hinter dem Auge), `far` muss endlich sein; sonst sagt `prepare` `Invalid`.

- **Das Feld** bricht den Bau von `Camera` mit allen Feldern (die Struktur ist nicht `#[non_exhaustive]`): in diesem Repository nur `lib/game_render3d::camera` (`ortho: None` dazu), `Camera::look_at` setzt `None`. Ein `#[non_exhaustive]` hätte jeden Aufrufer auf einen Konstruktor gezwungen, ohne dass einer da war.
- **Tiefe**: Reverse-Z auch hier, linear: 1 an der nahen, 0 an der fernen Ebene (`depth = zz + zw z`, `w = 1`). Der Uniform-Block einer Ansicht hat dafür zwei `vec4f` mehr (240 statt 208 Byte): die Blickrichtung mit einem Bit „orthografisch“ und ein Bit „die Kamera der Detailstufen ist orthografisch“ (die Kaskaden nehmen die Wahl der Kamera, also auch dieses Bit).
- **Sichtbarkeit**: Die sechs Ebenen sind die Seiten der Box, mit derselben Weitung gegen das Runden auf `f32` wie die Ebenen des Kegels.
- **Verdeckung**: `occluded` in `cull.wgsl` rechnet für eine orthografische Ansicht das Rechteck der Kugel ohne Division (`x ± r · sx`) und ihre nächste Tiefe linear (`zz + zw (z − r)`); der Rest (Stufe der Pyramide, vier Texel) ist derselbe.
- **Detailstufen**: Die Größe einer Instanz ist der Durchmesser ihrer Kugel über der Höhe der Ansicht, `r · sy` mit `sy = 2 / h`, in jedem Abstand gleich.
- **Durchsichtiges** wird nach der Tiefe entlang der Blickrichtung sortiert (der Schlüssel sind die Bits der Tiefe, die kleinste, also fernste, zuerst), nicht nach dem Abstand vom Auge: Bei parallelen Strahlen läge sonst eine seitlich weite Platte vor einer näheren.
- **Schatten**: Die Kaskaden teilen die Box der Ansicht von `near` bis zum kleineren von `far` und der Schattenweite gleichmäßig (logarithmisch gehört zur Tiefe einer Perspektive); die Kugel einer Kaskade umschließt ihren Ausschnitt der Box, ihr Radius hängt nur von h, `aspect` und der Aufteilung ab (stabil wie bisher).
- **Schattieren**: Der Vektor zum Auge ist überall −Blickrichtung (`View::dir` in `draw.wgsl`); für eine perspektivische Ansicht rechnet `shade` denselben Ausdruck wie vorher.

## Cartoon-Material (G7f)

**`MaterialDesc::toon: Option<Toon>`**, `Toon { bands, softness, rim, rim_width }` (`#[non_exhaustive]`, `Toon::new(bands)`): flache Farben, das Licht in Stufen. Wie es aussieht, entschied der Nutzer an Bildern (`render3dtest --toon-sheet DIR`: vier Varianten nebeneinander, unten): am 19.11.2026 Variante C für Spiel 1, vier weiche Stufen ohne Umrisse (`bands` 4, `softness` 0,5, `rim` 0,2, `rim_width` 0,35; das Randlicht nur auf Figuren und Requisiten).

- **Licht in Stufen**: `bands` Stufen 0, 1/(B−1), …, 1 des Lichts; die erste Stufe liegt am Terminator (n·l = 0), die anderen gleichmäßig bis n·l = 1; `softness` macht jede Stufe zu einem `smoothstep` von so viel Bändern Breite (0: hart; im Shader 10⁻⁴ als kleinste Breite, damit es keine Division durch 0 gibt), `bands = 1` heißt gar kein Schattieren. Das gilt für die Sonne und jedes Punkt- und Spotlicht (ihre Abschwächung bleibt stetig).
- **Im Schatten** zählt ein Punkt, als wäre er abgewandt: `x = Schatten · (n·l + 1) − 1` (voll beschattet −1, in voller Sonne n·l, am weichen Rand des Filters dazwischen). Die naheliegende Form `n·l · Schatten` gäbe im Schatten x = 0, also genau die halbe erste Stufe (der Test `toon` sah das: 894 Pixel „halb beleuchtet“ im Schatten).
- **Grundlicht flach**: `Sun::ambient`, oder mit Umgebung deren Mittel (die erste Harmonische), mal Verdeckung; keine Spiegelung, keine Rauheit, kein Metall.
- **Rand**: `rim` mal ein `smoothstep` ab 1 − `rim_width` über 1 − n·v, in der Farbe des Lichts auf einer weißen Fläche (Sonne/π plus Grundlicht).
- **Was bleibt**: Grundfarbe mit Textur, Normalenkarte, Emission, Belichtung, Tonemapping, MASK, BLEND, doppelseitig. Die Werte gehen in Bytes auf die GPU (das freie Wort 18 der Materialzeile; `flags` Bit 4): `softness`, `rim` und `rim_width` in Schritten von 1/255.
- **Warum im selben Shader** (ein Zweig in `shade` nach dem Bit), nicht als eigene Liste und Pipeline: Eine Liste je Look verdoppelte die Kombinationen (Seite × Klasse × Seitigkeit), und der Zweig ist je Material gleichförmig. Das Risiko waren Registerdruck und Spills (die Intel-Falle unten); die alten Bilder blieben in allen Formaten Byte für Byte gleich.

## Umrisse (G7f)

**`Scene::set_outline(Option<&Outline>)`**, `Outline { width, color, crease }` (`#[non_exhaustive]`, `Outline::new(breite, farbe)`; vom Nutzer am 18.11.2026 angenommen): Linien auf den Kanten des Tiefenpuffers, ein Durchgang über das ganze Bild nach dem Deckenden.

- **Gewählt: Kanten im Tiefenpuffer, nicht der umgedrehte Hüllkörper.** Reverse-Z-Tiefe (1/z, orthografisch linear in z) ist auf jeder Ebene linear im Bild: Ihre zweite Differenz über einen Pixel ist auf Ebenen 0, gleich wie schräg sie stehen, und nicht 0, wo die Fläche knickt (Falte) oder springt (Silhouette). Geteilt durch die Tiefe, die eine Pixelbreite entlang einer 45°-Fläche dort ausmacht, ist sie die Änderung der Steigung der Fläche (tan ihres Winkels zur Ansicht). Der umgedrehte Hüllkörper (Rückseiten eines aufgeblasenen Meshes) zeichnet nur Silhouetten geschlossener Meshes, reißt an harten Kanten auf (Würfel haben je Fläche eigene Ecken, also eigene Normalen), kostet je Instanz einen zweiten Durchgang durch die Ecken und kann keine Kanten innerhalb einer Fläche der Ansicht zeigen, genau das, was `modeltool`s Draufsichten fehlt (gleichfarbige, parallele Flächen in verschiedener Tiefe). Der Durchgang über das Bild kostet fest, je Pixel fünf Lesezugriffe.
- **Die Regel**: Linie, wo die Steigung um mehr als `crease` (0,5: rund 30° von vorn gesehen) wechselt, weich über das Anderthalbfache. Ein Sprung (über 16) bekommt seine Linie nur auf der nahen Seite (die zweite Differenz ist dort negativ), Falten auf beiden Seiten. `width` Pixel Abstand der Nachbarn: auf der nahen Seite einer Silhouette eine Linie von `width` Pixeln, über einer Falte rund doppelt so breit. Dort, wo nichts gezeichnet ist (Tiefe 0), keine Linie. Mit Waffe vor der Kamera nehmen ihre Pixel (Tiefe über 0,5) deren Linse.
- **Wo im Bild**: nach allem Deckenden und der Waffe, vor Durchsichtigem und Partikeln (die würden sonst übermalt); dafür endet der Durchgang, die Tiefe geht nach `Layout::Sampled`, die Linien kommen in einem Durchgang nur mit der Farbe dazu (vormultipliziertes Alpha), dann ein eigener Durchgang für Durchsichtiges und Partikel, der die Tiefe zurück zum Tiefentest nimmt und so endet, wie der Aufrufer es sagt. Ohne `TextureUsage::SAMPLED` am Tiefenanhang sagt `record` `Invalid` (der eigene des Renderers hat es).
- **Geprüft** gegen dieselbe Formel auf der CPU über den Tiefenpuffer der GPU (größte Abweichung 1) und gegen die exakte Tiefe des Strahlenwerfers: Jede Linie der GPU hat eine der Strahlen höchstens einen Pixel daneben und umgekehrt (0 von 3 722 bis 7 676 Linienpixeln ohne).

## Kantenglättung (G7f)

**`Scene::set_antialias(Antialias::{None, Fxaa})`**: FXAA 3.11 von Timothy Lottes (die Qualitätsstufe 12: Suchschritte 1, 1,5, 2, 4, 12 Pixel, Subpixel 0,75, Schwelle 0,166, mindestens 0,0833). Die Szene zeichnet in ein Bild des Renderers (Größe des Anhangs, Farbformat des Renderers), ein Durchgang schreibt es geglättet ins Ziel. Das alte Ziel wird ersetzt (`Load::Keep` wird zum Löschen). Kein 32-Bit-Float-Ziel (nicht überall filterbar, der Browser verweigert es): `Invalid`.

- **FXAA statt SMAA**: SMAA braucht zwei Tabellen-Texturen (Fläche und Suche, als Daten einzubetten) und drei Durchgänge mit einem Zwischenbild der Kanten; es glättet Kanten sauberer und verwischt Texturen weniger. Für ein Spiel im Cartoon-Stil mit flachen Farben, das mit G7k ohnehin TAA bekommt, reicht der eine Durchgang; SMAA bleibt der Weg, wenn das Bild es verlangt.
- **Luma**: aus den Werten, wie sie im Bild stehen (für 8-Bit-Ziele mit dem sRGB des Shaders sind das Codes, wie FXAA sie erwartet); bei sRGB- und Float-Formaten liefert der Sampler lineares Licht, dort die Wurzel davon (Pipeline-Konstante `LINEAR`).
- **Die Suchschritte sind ausgerollt** (eine Funktion `quality(i)` aus `select`, kein Feld mit Laufzeit-Index: die Intel-Falle).
- **Geprüft** gegen FXAA 3.11 noch einmal auf der CPU über das Bild der GPU ohne FXAA: Abseits von Entscheidungen, die weniger als 2 · 10⁻⁴ neben ihrer Schwelle liegen (die GPU filtert 8-Bit-Texel in eigener Genauigkeit, das Vorzeichen eines Werts nahe 0 entscheidet dort zwischen zwei Spannen), weicht kein Pixel um mehr als 1 ab; geändert werden nur Pixel an Kanten; über einer glatten Wand ändert FXAA nichts.

## Zeitliche Kantenglättung (GAME2 Welle 5)

**`Scene::set_antialias(Antialias::Temporal)`** ([`temporal.rs`](../lib/render3d/temporal.rs), [`temporal.wgsl`](../lib/render3d/temporal.wgsl)): jedes Bild wird um einen Teil eines Pixels verschoben gezeichnet und mit den Bildern davor gemittelt; jedes davon wird dorthin geholt, wo seine Punkte jetzt liegen. Ein Pixel sieht so viele Stellen seines Quadrats: Kanten, Drähte, feine Texturen, Glanzlichter und das Muster von Schatten, Verdeckung und Überblendung kommen zur Ruhe. FXAA glättet dagegen nur, was im einen Bild steht; was von Bild zu Bild springt, springt weiter.

Nach den Durchgängen der Szene, vor Belichtung, Bloom und Tonemapper, in linearem Licht (die Szene wird dafür immer in `Rgba16Float` gezeichnet, auch ohne Bloom und Belichtung):

1. **Bewegung** (`vs_motion`, `fs_motion`): nur, was sich selbst bewegt hat (eine andere Lage, andere Gelenke), noch einmal in ein `Rgba16Float`: wo der Punkt war minus wo er ist (Rauch schreibt seine Bewegung auch dorthin, mit einer 1 in z). Gehäutete Meshes lesen ihre Ecken des letzten Bilds (zu Beginn des Bilds kopiert, bevor das Skinning die neuen schreibt). Alles andere braucht keinen Aufruf: seine Bewegung ist die der Kamera und folgt aus der Tiefe.
2. **Auflösen** (`fs_resolve`): die Farbe von jetzt aus 3 × 3 Pixeln, gewichtet nach dem Abstand ihrer verschobenen Stellen von der Pixelmitte; die Geschichte an der Stelle, wo die nächste Fläche der 3 × 3 war (eine kubische Kurve, etwas schärfer als Catmull-Rom: Steigung −0,55 statt −0,5 an den Nachbarn, fünf Abgriffe, nicht über die vier Pixel um die Stelle hinaus; jedes Abtasten nimmt etwas vom Feinsten weg, und es wird jedes Bild einmal abgetastet), in den Bereich der Farben um das Pixel gezogen, wenn sie außerhalb liegt (Mittel und Streuung in YCoCg, höchstens Kleinstes und Größtes): was dort stand, ist weg, also kein Nachbild. In einem mit x / (1 + x) gestauchten Bereich, damit ein Glanzpunkt den Rest nicht überwiegt. Alpha zählt die Bilder, die ein Pixel gesehen hat: ein frisches nimmt das neue Bild ganz, dann halb, zu einem Drittel ... bis `still` (es steht) oder `moving` (es wandert um ein Pixel je Bild und mehr: jedes Abtasten macht weicher). Ein Draht, der schmaler ist als ein Pixel, fehlt in manchen Bildern; die Geschichte wird deshalb erst hineingezogen, wenn sie mehrere Bilder hintereinander außerhalb lag: Drähte und Sprossen schimmern nicht, ein Schatten, der weiterzieht, ist nach einer Zehntelsekunde fort. Sofort hineingezogen wird, was eben erst frei wurde: Ein zweites Ziel des Durchgangs (`R16Float`) hält je Pixel fest, wie weit weg das Nächste der 3 × 3 war; stand an der Stelle der Geschichte im letzten Bild etwas, das um mehr als 3 % und 2 cm näher war als das, was jetzt zu sehen ist, und ist es seither auf dem Bildschirm einen anderen Weg gegangen, dann war die Stelle verdeckt (der Nachkommateil von Alpha merkt sich beides: wie oft, und ob die Stelle eben frei wurde). Rauch hat keine Tiefe, und was hinter ihm steht, scheint durch und zieht nicht mit: Unter ihm gilt als frei, was sich um mehr als ein halbes Pixel gegen ihn verschiebt. Bis zum 22.12.2026 wurde das aus der Bewegung auf dem Bildschirm geraten: Alles, was um mehr als ein halbes Pixel je Bild wanderte, galt als eben erst frei. Beim Umsehen ist das das ganze Bild, und die Fenstersprossen kamen und gingen. Negativ ist Alpha, wo sich etwas selbst bewegte, um mehr als ein Viertel Pixel je Bild gegen die Kamera: was es freigibt, beginnt neu. (Bis zum 22.12.2026 genügte jede Bewegung; am Umriss einer Figur, die nur atmet, wechselte das von Bild zu Bild, und die Stelle begann jedes Mal neu.) Neu beginnt auch, was hinter einem stillen Ding frei wird, und eine solche Figur dort, wo sie eben etwas verdeckt hat; beides sagt die Entfernung vom letzten Bild. **In Bewegung zählt das neue Bild mehr** (2026-12-23, der Nutzer: alles, was sich bewegt, ist verwischt und flimmert): Wandert ein Pixel, hält sein Mittel höchstens 4 Bilder (`moving`, vorher 8), und was drei Bilder hintereinander außerhalb der Farben um das Pixel liegt, ist fort (`row_moving`, vorher 7). Neben etwas Näherem (zwischen Halmen, neben einer Figur) kommt die Geschichte von dort, wo das Nähere war; geht das Auge vorbei, wandert der Hintergrund aber anders über das Bild, und diese Geschichte zeigt eine andere Stelle: Solche Pixel mitteln höchstens zwei Bilder.
3. **Schärfen** (`fs_sharpen`): AMDs RCAS (FidelityFX FSR 1, MIT, nach den Formeln), bleibt im Bereich der Nachbarn; zurück ins Bild der Szene, das die Durchgänge danach lesen wie bisher. Voll wirkt es erst ab 8 gemittelten Bildern, gar nicht auf einem frischen Pixel (bis zum 23.12.2026 ab 5 Bildern voll und auf frischen mit einem Fünftel: geschärftes Raster flimmert).
   **Wer wenige Bilder gesehen hat, wird im einen Bild geglättet** (`along_edge`, 2026-12-23): ein Pixel mit einem Bild ganz, mit zweien zur Hälfte, entlang seiner Kante wie FXAA 3.11 (vier Schritte). Das sind die Umrisse von allem, was anders über das Bild zieht als sein Hintergrund, was eine schnelle Drehung freigibt und alles nach einem Schnitt. Davor stand dort eine einzige Stelle des Pixels, also ein Bild ohne Kantenglättung: bei wenigen Bildern je Sekunde (oder einem schnellen Ruck der Maus) zerfiel fast das ganze Bild in Treppen, Figuren, Bäume, Schatten. Die Geschichte bekommt das Ungeglättete. Der Preis: im dichtesten Dickicht, wo fast jedes Pixel neben etwas anderem steht, gut ein Zehntel weniger Feinheit als im Stehen.

- **`Scene::set_temporal(&Temporal)`**: `phases` (Stellen je Pixel, eine Halton-Folge), `still`, `moving`, `clamp` (wie weit die Geschichte vom Mittel liegen darf, in Standardabweichungen), `sharpness`, `mip_bias` (feinere Mip-Stufen, solange die Kamera steht: viele Stellen mitteln sie), `mip_moving` (dasselbe, während sie sich bewegt; 0: die wenigen Bilder in Bewegung mitteln keine feineren Stufen, im Test `temporal` flimmerte der offene Boden beim Laufen 2,7-mal so stark wie mit FXAA; dazwischen geht es über einige Bilder), `row_still` und `row_moving` (nach wie vielen Bildern hintereinander außerhalb die Geschichte ganz hineingezogen wird), `filter` (wie eng eine Stelle zu ihrem Pixel gehört). `Temporal::new()` sind die Werte, die in game2 gemessen wurden.
- **`Scene::set_temporal_cut()`**: das nächste Bild zeigt etwas anderes (Schnitt, Sprung der Kamera): es beginnt eine neue Geschichte, bei der ersten Stelle der Folge (dieselben Bilder danach geben dasselbe Ergebnis, was auch vorher gezeichnet wurde). Von selbst beginnt eine neue bei einer anderen Größe, einer anderen Szene auf demselben Tiefenanhang und nach einem Bild, das nie übergeben wurde.
- **Das Muster wandert mit**: die Drehungen von Schattenscheibe und Verdeckung und die Schwelle der Überblendung der Detailstufen wechseln von Bild zu Bild (Goldener Schnitt, umgekehrte Bits); gemittelt bleibt kein Raster stehen. Ohne zeitliche Glättung stehen sie still wie bisher.
- **Belichtung**: gemittelt wird Licht, nicht Belichtetes; die Geschichte wird mit dem Verhältnis von `Scene::exposure` mitgenommen, die automatische Belichtung wirkt danach und sieht das ruhige Bild.
- **Waffe vor der Kamera** (`Scene::add_viewmodel`): sie bewegt sich mit der Kamera; ihr Tiefenbereich sagt, welche Pixel sie sind. Was sich an ihr selbst bewegt (Rückstoß, Schwanken, Verschluss), steht mit ihrer eigenen Linse im Bild der Bewegung, und im Bild der Entfernungen steht sie mit einer Entfernung unter 0. So beginnt neu, was sie eben verdeckt und was sie freigibt, auch wenn sie still steht und sich die Welt hinter ihr dreht; ihre eigenen Farben werden in Bewegung sofort hineingezogen. (Bis zum 22.12.2026 meldete sie keine Bewegung: Im Dauerfeuer schien durch sie hindurch, was sie verdeckt hatte, und beim Umsehen zog sie eine Spur über den Himmel. `render3dtest --test temporal`, 1463 und 1811 Pixel daneben, jetzt keins.)
- **Beschränkungen**: Durchsichtiges schreibt keine Tiefe und bekommt die Bewegung dessen, was dahinter liegt; Spiegelungen und Schatten bewegter Dinge ebenso (das Ziehen in den Bereich der Nachbarn hält ihr Nachbild kurz). Das Ziel muss die Größe von `Renderer::set_size` haben (`Invalid`). Im Browser gebaut, dort bleibt die Vorgabe FXAA.
- **Proben und Referenzen**: `Scene::set_subpixel(Some([x, y]))` verschiebt ein Bild ohne zeitliche Glättung um Teile eines Pixels; das Mittel vieler ist ein Bild mit vielen Proben je Pixel. `Scene::temporal_stats()`: was sich bewegt hat.

## Texturen unter flachem Winkel, Glanz in der Ferne (GAME2 Welle 5)

- **`Renderer::set_anisotropy(n)`** (1, 2, 4, 8, 16; höchstens `Limits::max_anisotropy`, 1 ohne `Features::anisotropy`): so viele Proben entlang der langen Seite des Abdrucks eines Pixels. Trilinear nimmt die Mip-Stufe nach der langen Seite: eine Straße in Augenhöhe verschwimmt nach wenigen Metern quer zum Blick; anisotrop bleibt sie scharf und flimmert nicht. (lavapipe nimmt den Sampler an und filtert wie vorher.) Die Vorgabe bleibt 1 (die Bilder von vorher); die Klassen geben 8, 4, 2, 1 (`Quality::anisotropy`).
- **`Scene::set_normal_spread(true)`**: eine Normalenkarte verliert in ihren Mip-Stufen die Rauheit: zeigen die Normalen unter einem Texel in viele Richtungen, ist ihr Mittel kürzer als 1, und die glatte Fläche darunter wirft einen scharfen Glanzpunkt, der von Pixel zu Pixel springt. So geht die Streuung in die Rauheit ein (Toksvig, Kaplanyan): der Glanz wird so breit wie der aller Normalen zusammen.
- **`Scene::set_texture_bias(stufen)`**: alle Mip-Stufen verschoben (−4 bis 12; mit 12 jede Textur ihre mittlere Farbe: zum Messen).

## Waffe vor der Kamera (G7f)

**`Scene::set_viewmodel(Option<&Viewmodel>)`**, `Viewmodel { fov_y, near, far }` (`#[non_exhaustive]`, `Viewmodel::new`), **`Scene::add_viewmodel(Instance)`**: Instanzen im Raum der Kamera (x rechts, y oben, −z vorn, wie glTFs Kameras), mit eigenem Sichtfeld und Tiefenbereich gezeichnet, vor allem anderen, im Licht der Szene.

- **Nie in der Wand, ohne Tiefe zu löschen**: Mit einer Waffe nimmt die Tiefe der Welt 0 bis 0,5 (halbiert: 0,5 ist eine Zweierpotenz, jede Zeile der Matrix halbiert sich exakt; wie genau die GPU das interpoliert, steht unten), die Waffe 0,5 bis 1 (`depth · 0,5 + 0,5` ihrer eigenen Linse). So liegt sie immer vor der Welt, im selben Tiefenpuffer: Die Umrisse sehen ihre Silhouette, Partikel der Welt hinter ihr verschwinden hinter ihr. Ein Löschen der Tiefe vor ihr hätte die Tiefe der Welt für die Partikel danach verloren; ein Zeichnen mit Tiefentest gegen die Welt ließe sie in Wände ragen.
- **Ihre Instanzen sind Instanzen der Szene** mit eigenen Listen (Bit 27 der Liste, `cull.wgsl`): Keine Ansicht der Welt (Kamera, beide Phasen der Verdeckung, Kaskaden) nimmt sie, ihre eigene Ansicht (`main_vm`) nimmt nur sie; auf Voll ein Multi-Draw je Kombination, auf Basis ein Befehl je Liste, wie sonst. Ihre Transformation wird auf der CPU mit der Kamera zur Welt gerechnet (in `f64`) und geht bei jeder Bewegung der Kamera neu hoch (wenige Instanzen, `scatter`): Weltposition und Normalen stimmen, also gelten Sonne, Schatten der Kaskaden an ihrem Ort, Lichter und Umgebung ohne einen zweiten Shader. Sie wirft keine Schatten (in der Welt stünde sie am falschen Ort) und verdeckt nichts für die Pyramide der nächsten Phase außer dem, was sie wirklich verdeckt (sie wird mit Phase 1 gezeichnet und steht so in der Pyramide).
- **Durchsichtige Waffenteile**: nicht gebaut, `prepare` sagt `Invalid`.
- **Die halbierte Tiefe** ist auf dem M2 exakt die Hälfte; NVIDIA und Intel interpolieren die Tiefe in eigenen Schritten, dort weicht sie um bis zu 1,4 · 10⁻⁷ (RTX) bzw. 4,3 · 10⁻⁷ (Iris Xe) von der Hälfte ab. Das Bild der Welt bleibt dasselbe bis auf Gleichstände der Tiefe (auf der RTX 1 von 90 000 Pixeln im Test, auf der Iris Xe 0); ohne Waffe (`set_viewmodel(None)`) ist nichts halbiert und alles wie vorher.

## Partikel (G7f)

**`Scene::set_particles(n)`**, `add_emitter(&Emitter)`, `set_emitter`, `remove_emitter`, `emit(id, ort, richtung, anzahl)`, `set_time(s)`, `clear_particles()`; `Emitter { seed, blend, shape, stretch, viewmodel, life, speed, spread, radius, size, color, gravity, drag }` (`#[non_exhaustive]`, `Emitter::new(seed)`), `ParticleBlend::{Additive, Alpha}`, `ParticleShape::{Disc, Streak}`; zum Testen `particle_buffer()`, `particle_records()`, `particle_epoch()`, `render3d::particles::motion`.

- **Geboren auf der CPU, bewegt auf der GPU.** `emit` macht je Partikel einen Satz von 64 Byte (Ort, Geburt in Mikrosekunden, Geschwindigkeit, Leben, Größen, Farben, Schwerkraft und Widerstand als Halbe, Bits); seine Zufallszahlen kommen aus einem Hash aus dem Seed des Emitters und der laufenden Nummer des Partikels in ihm: dieselben Aufrufe geben auf jedem Gerät und in jedem Lauf dieselben Partikel. Die Sätze kommen in die nächsten Plätze eines Rings (die ältesten werden überschrieben), kopiert in den Befehlen des Bildes. Danach schreibt sie niemand: Der Rechen-Shader `cs_particles` rechnet jedes Bild die Bewegung in geschlossener Form zum Alter (Schwerkraft entlang −y, linearer Widerstand: `v(t) = a + (v₀ − a) e^(−kt)`, `a = g/k`), unabhängig von der Bildrate, ohne Zustand auf der GPU und ohne Rücklesen.
- **Sortiert, nicht reihenfolgeunabhängig**: Rauch braucht „über“ in der richtigen Reihenfolge; additive Funken sind in jeder Reihenfolge gleich. Der Rechen-Shader legt jedes lebende Partikel mit dem Schlüssel seines Abstands in eine Liste (das Format der Liste des Durchsichtigen), `sort.wgsl` sortiert sie (dieselben Pipelines, die Arbeit folgt der Zahl der lebenden), ein `draw_indirect` mit sechs Ecken je Partikel zeichnet alle. Reihenfolgeunabhängige Durchsichtigkeit (gewichtet, nach McGuire und Bavoil) hätte zwei Ziele in Float, einen Durchgang zum Zusammensetzen und ein ungefähres Ergebnis gebracht; die Sortierung ist exakt und auf allen Wegen gleich, ihr Preis steht unten. Partikel und durchsichtige Instanzen sind zwei Listen: Partikel kommen nach dem Durchsichtigen (Rauch hinter Glas liegt also vor ihm).
- **Mischen**: vormultipliziert wie das Durchsichtige (`Blend::PREMULTIPLIED`), additive Partikel geben Alpha 0 aus: ein Zustand für beide Arten. Die Farbe ist Strahldichte, belichtet und tongemappt wie die Szene; eine weiche Scheibe (Deckung 1 − r²). Die Tiefe wird geprüft, nicht geschrieben.
- **Formen**: `Disc` zur Kamera gedreht, `Streak` entlang der Geschwindigkeit auf dem Bild gestreckt (Länge Größe + Geschwindigkeit · `stretch`): Funken.
- **Partikel der Waffe** (`Emitter::viewmodel`): im Raum der Kamera, mit der Linse der Waffe und in ihrem Tiefenbereich gezeichnet (Mündungsfeuer vor dem Lauf), nach allen der Welt (das oberste Bit des Schlüssels).
- **Uhr**: Mikrosekunden in 32 Bit seit einer Epoche (läuft nach 71 Minuten über; Alter sind Differenzen); ist nichts mehr am Leben und die Epoche älter als 30 Minuten, beginnt eine neue. Ein neuer Ursprung (`set_origin`) tötet alle Partikel (ihre Orte sind relativ zu ihm).

## Gelände (G7j)

**`Scene::set_terrain(Some(&TerrainDesc))`**, **`update_terrain(&quelle)`**, **`invalidate_terrain(min, max)`**: ein Höhenfeld um die Kamera, in 1 m nahe der Kamera bis zu Kilometern in gröberen Stufen, mit vier Materialschichten nach Gewichten. Der erste Teil von G7j, gebaut für Spiel 2 ([GAME2.md](GAME2.md), Welle 1c); die Zellen und das Nachladen (Welle 2) speisen es über `TerrainSource`. Die Höhenfelder auf der CPU und die Testlandschaft stehen in [GEOM.md](GEOM.md#höhenfelder-game2-welle-1c).

```rust
let mut d = render3d::TerrainDesc::new(render3d::TerrainLayer::new(wiese, 6.0));   // Material, Meter je Textur
d.layers[1] = Some(render3d::TerrainLayer::new(weg, 3.0));                          // ... Acker, Fels
let d = d.for_class(render3d::Quality::of(&dev).class);                             // Block und Stufen nach der GPU
scene.set_terrain(Some(&d))?;
// je Bild, nach set_camera
scene.update_terrain(&quelle)?;      // was in die Fenster kam, fragt es die Quelle (impl TerrainSource)
scene.prepare(&mut r)?;
```

- **Gewählt: Geometry Clipmaps** (Losasso und Hoppe 2004, in der GPU-Form von Asirvatham und Hoppe 2005), nicht CDLOD. Gründe:
  - **Der Speicher auf der GPU hängt nicht an der Größe der Welt**: je Stufe ein Fenster von T × T Abtastungen (Block 62: T = 256, sechs Stufen 3 MiB mit den Gewichten). CDLOD liest aus dem ganzen Höhenfeld (3 × 3 km in 1 m: 36 MB Höhen, 10 × 10 km: 400 MB) oder bräuchte ein eigenes Nachladen darunter.
  - **Nachladen in Streifen**: Rückt die Kamera, rückt ein Fenster um zwei seiner Zellen; die Texturen sind Ringe (Texel = Abtastung mod T), nur die neuen Streifen werden gefragt und geschrieben. Das ist die Schnittstelle, die die Zellen der Welle 2 brauchen.
  - **Risse und Springen mit fester Struktur**: Übergänge liegen immer auf den Rändern der Fenster, eine Stufe geht am Rand ganz in die gröbere über. CDLOD ist rissfrei nur, wenn jede Stufe weit genug reicht, dass eine gröbere Nachbarin dort noch nicht selbst morpht; bei gleicher Dichte im Bild sind das mehr Dreiecke (bei 32 Zellen je Knoten reicht 1 m dann bis rund 275 m statt 125 m).
  - **Prüfbar**: Fenster, Stücke und Morph sind Formeln; eine Referenz auf der CPU baut dasselbe Netz unabhängig nach (Tests).
- **Fenster**: Stufe k hat Zellen von `spacing` · 2^k, ihr Fenster S = 4 · `block` + 2 Zellen. Das feinste beginnt bei der geraden Zelle, die die Kamera 2M bis 2M + 2 Zellen hineinsetzt (M = `block`), Stufe k + 1 bei der geraden Zelle an oder vor E_k / 2 − M. So ist das feinere Fenster das Loch des gröberen, höchstens eine Zelle neben dessen Mitte, und die Kamera liegt in jeder Stufe höchstens eine Zelle neben der Mitte. `TerrainDesc::reach()` sagt, wie weit das äußerste reicht (Block 62, 1 m, sechs Stufen: 4 km).
- **Stücke**: Spalten und Zeilen [0, M), [M, 2M), [2M, 2M + 2), [2M + 2, 3M + 2), [3M + 2, 4M + 2) zerlegen ein Fenster in Blöcke M × M, Ausgleichsstreifen 2 × M und M × 2 und eine Mitte 2 × 2; die feinste Stufe zeichnet alle 25, jede gröbere die 16 äußeren und um das Loch eine Leiste in L-Form, eine Zelle breit (welche Spalte und Zeile, sagt die Lage des feineren Fensters). Jede Stufe außer der letzten hat eine **Naht**: Dreiecke ohne Fläche entlang ihres Rands (jede ungerade Ecke mit ihren zwei geraden Nachbarn), in beiden Umlaufrichtungen, damit eine vorn ist, wo das Runden sie zu einem Splitter macht; sie schließt, was das Rastern an den T-Kreuzungen offen lässt. Ein Stück sind 16 Byte (erste Zelle, Stufe, Ecken je Zeile seines Netzes); je Art (sieben) und Ansicht ein instanzierter Zeichenbefehl, kein Befehl je Stück. Jede Zelle aller Stufen ist an der Diagonalen von (x, z) nach (x + 1, z + 1) geteilt: Die Diagonale einer groben Zelle läuft durch die Ecken der feineren, wie in `geom::height::Heightfield::surface`.
- **Der Morph** (gegen Springen und Risse): Zum Rand eines Fensters hin geht eine Ecke in die Fläche der gröberen Stufe über, a = clamp((d − (2M − W)) / (W − 1), 0, 1), d der Chebyshev-Abstand von der Kamera in Zellen ihrer Stufe, W = `morph` (Vorgabe `block` / 2); auf dem Rand selbst immer a = 1, auch wenn die Kamera seit `update_terrain` weitergezogen ist. Die gröbere Fläche an (x, z) ist ihre Abtastung (x und z gerade) oder die Mitte der Kante oder Diagonale der groben Zelle, auf der der Punkt liegt. Mit a = 1 ist eine Stufe genau die gröbere Fläche: Was ein Fenster beim Rücken abgibt oder neu nimmt, sieht vorher und nachher gleich aus, und a hängt stetig an der Kamera, nicht an den Fenstern: kein Springen. Am Rand treffen die Ecken die Kanten der gröberen Stufe: keine Risse. W ≤ M − 1 hält die innere Kante der gröberen Stufe frei von ihrem eigenen Morph. Höhe, Steigung (die Normale) und Gewichte morphen gleich.
- **Genau, auch weit vom Ursprung**: Eine Ecke rechnet ihren Ort aus ganzen Zahlen, (x · 2^k − Anker) in `i32`, exakt in `f32`, mal `spacing` (eine Zweierpotenz), plus den Ort des Ankers relativ zum Ursprung der Szene (in `f64` auf der CPU, einmal gerundet). Dieselbe Ecke hat so in jeder Stufe, die sie hat, dieselben Bits: die gröbere Stufe, die feinere und die Naht treffen sich ohne Riss. Mit dem Ursprung bei der Kamera ist das Bild 10 km und 1e7 vom Ursprung der Welt dasselbe (Test). Grenze: die Zellen einer Stufe in `i32` (`update_terrain` sagt sonst `Unsupported`).
- **Normalen** im Vertex-Shader aus zentralen Differenzen der Höhen (jedes Fenster hat dafür einen Rand von einer Abtastung), als (−∂h/∂x, 1, −∂h/∂z) ungenormt interpoliert: Der Morph mischt Steigungen, die gröbere Stufe gibt mit a = 1 dieselbe Normale. Keine Normalentextur (kein Rechenschritt beim Nachladen, eine Textur weniger); die Normale hat die Auflösung der Ecken.
- **Materialien**: vier Schichten, je ein Material des Renderers (Grundfarbe mit Textur; UV = Welt-(x, z) / `scale`, der Rest des Ursprungs im Raster der Textur auf der CPU in `f64`), gemischt nach den Gewichten der Abtastungen (je Ecke, gemorpht, interpoliert). `sharpness` zieht von jedem Gewicht `sharpness` mal das stärkste ab, bevor normiert wird: 0 weich wie geliefert, gegen 1 harte Kanten (der Cartoon-Stil; die Bilder nehmen 0,35). Geschattet wird mit `shade()` aus `draw.wgsl` nach dem Material der ersten Schicht (PBR oder das Cartoon-Material), mit den gemischten Werten von Rauheit, Metall und Emission; Normalen-, Verdeckungs- und Metallic-Roughness-Texturen der Schichten nicht. Eine fehlende Schicht ist die erste. Acht Schichten (`geom::height` hält sie) kosteten eine zweite Gewichtstextur und doppelt so viele Abtastungen je Pixel; Spiel 2 braucht vier (Wiese, Weg, Acker, Fels).
- **Schatten**: Das Gelände wirft in jede Kaskade (ein Tiefen-Durchgang mit denselben Ecken, also dem Morph der Kamera, wie Detailstufen die Wahl der Kamera nehmen: Schatten und Fläche passen zusammen) und empfängt wie jede Fläche. Nur bis `Shadows::distance`; weiter reichen die [fernen Schatten](#ferne-schatten-game2-engine-welle-1).
- **Sichtbarkeit und Hi-Z**: Je Ansicht (Kamera, jede Kaskade) prüft die CPU die Box jedes Stücks (seine Zellen; kleinste und größte Höhe seiner Stufe und der gröberen aus Zellen von 8 × 8 Abtastungen der Kopie) gegen die Ebenen der Ansicht: 26 + 19 · (Stufen − 1) Stücke, Mikrosekunden. Das Gelände wird im ersten Durchgang der Kamera gezeichnet, nach ihren Listen (was die verdecken, verwirft der frühe Tiefentest), und steht so in der Pyramide der Verdeckung: Instanzen hinter einem Hügel fallen in Phase 2 weg. Gegen die Pyramide prüft das Gelände sich selbst nicht (es bräuchte die Stücklisten auf der GPU; die Stücke sind groß und meist sichtbar).
- **Nachladen**: `update_terrain(&quelle)` nach `set_camera`, vor `prepare`: je Stufe das neue Fenster mit Rand, was davon fehlt (bis zu vier Rechtecke) und was `invalidate_terrain` meldete; die Quelle füllt Höhen und Gewichte, in die Kopie auf der CPU (für die Boxen) und mit `Queue::write_texture` in die Texturen (vor der nächsten Übergabe, mit der Barriere aus `Sampled`: Bilder in Flug lesen die alten Texel zu Ende). Gröbere Stufen darf die Quelle gefiltert liefern (der Morph nimmt die eigenen Abtastungen der gröberen Stufe); `Heightfield::downsampled` filtert mit einem Zelt.
- **Bindungen**: eine eigene Gruppe 0 (Ansicht, Licht, Materialien, Punktlichter, Höhen `R32Float`, Gewichte `Rgba8Unorm`, der Uniform-Block des Geländes, die Stücke), Gruppen 1 und 2 wie der Hauptdurchgang; im Browser die Push-Werte als Gruppe 3. Die Shader sind `draw.wgsl` mit `terrain.wgsl` dahinter (`TERRAIN_WGSL`), vorübersetzt als drei neue Einstiegspunkte; die Wörter der alten sind dieselben. Die Pipelines macht der Renderer mit dem ersten Gelände einer Szene.
- **Barrieren: keine neue.** Uniform-Block und Stücke gehen mit den Kopien am Anfang des Bildes hoch (hinter der Barriere gegen das Bild davor, vor der nach den Kopien); die Texturen schreibt `write_texture` mit seinen eigenen Übergängen; das Gelände liest nur in Vertex- und Fragment-Shadern. Die Validierung mit Synchronisationsprüfung meldet 0 Fehler (`validate_terrain.uis`).
- **Qualität nach der GPU**: `TerrainDesc::for_class(class)` setzt den Block (High 62, Medium 46, Low und Software 30) und so viele Stufen, dass es so weit reicht wie vorher; Begründung bei den [Messwerten](#g7j-gelände).

### Bodenkarte (GAME2, der Landstrich)

`Scene::set_ground_map` legt eine Karte von oben auf das Gelände: bis zu zwölf Stufen, jede ein Fenster um das Auge, das im Kreis überschrieben wird (`move_ground`), aus Kacheln von 128 × 128 Texeln.
Der Aufrufer malt Kacheln (`GroundTexels`: Farbe mit Anteil, Neigung, Höhe über dem Gelände, Nässe; auf den ersten `kinds` Stufen dazu je 2 × 2 Texel ein Wort: Stoff, Pflanzenart, Dichte, Richtung der
Reihen), packt sie auf irgendeinem Faden (`GroundTile::pack`: BC7 und BC5 aus eigenem Kodierer, ohne diese Formate die rohen Texel) und gibt sie hinein (`put_ground_tile`, höchstens
`GROUND_TILES_A_FRAME` je Bild; false: in diesem Bild nicht mehr). `fade_ground_tile` blendet eine Kachel ein. Wo eine fehlt, zeigt sich die nächstgröbere.

- **Im Shader** (`look_ground.wgsl`): Stufe nach der Größe des Pixels, zwischen zweien gemischt. Nahebei kommen die Stoffe dazu (`GroundMaterial`: ein Material des Renderers, Meter je Kachel, wie viel
  eigene Farbe, entlang der Reihen oder nicht); wo zwei aneinanderstoßen, entscheidet ihre Höhe. Die Farbe der Karte bleibt, der Stoff gibt nur das Muster.
- **Schatten**: Zwischen `shadows[0]` und `shadows[1]` Metern geht das Sonnenlicht von den Kaskaden auf einen Strahl über die Höhen der Karte über (ab Stufe `shadow_level`).
- **Wald** (`crowns: Option<GroundCrowns { through, side, from }>`): Grüne Texel, die höher als gut zwei Meter liegen, sind Laub (Licht wie bei `MaterialDesc::leaves`, heller mit der Sonne im Rücken,
  dunkler gegen sie; näher als `from`, wo die Bäume selbst stehen, nur geschlossener Wald); wo die Quelle das Gelände um den Wald hebt, haben seine steilen Seiten die Farbe `side`.
- **Grenzen**: 16 abgetastete Texturen je Stufe des Shaders sind in WebGPU das Höchste; darum liegen Neigung, Höhe und Nässe aller Stufen in einem Feld von Texturen und die Arten in einem Puffer.
- **Ohne Karte** ist jedes Bild Byte für Byte, was es war. Geprüft mit `render3dtest --test region`.

### Spuren (GAME2, der Landstrich)

Was in den Boden gedrückt wurde: Ketten, Räder, Schritte, Einschläge. `Scene::set_ground_tracks` legt bis zu acht Stufen um das Auge, jede ein Fenster von 1 024 × 1 024 Texeln aus 8 × 8 Kacheln, das wie die
Bodenkarte im Kreis überschrieben wird (`move_tracks`). Ein Texel sagt, **wohin** es ging mal **wie flach** es ist (x, z), wie flach (rund 0,6: einmal überrollt, 1: bis auf die Erde), wie sehr es nur gestreift wurde.
Der Aufrufer malt sie, jede Kante nach dem Anteil, den sie von einem Texel deckt, und gibt geänderte Rechtecke hinein (`put_tracks`; das erste einer Kachel ist die ganze). Eine Kachel, in der nie etwas war, kostet nichts.

- **Drei lesen sie**: der Boden (`look_ground.wgsl::ground_trod`: liegende Halme, heller entlang als gegen ihre Richtung, dazwischen Erde, nahebei der Rand der Rinne; schräg gesehen mit bis zu vier Abtastungen je Pixel), die
  Pflanzen ([Pflanzen](#pflanzen-game2-engine-welle-1): was überrollt wurde, fällt in die Fahrtrichtung oder wird niedergedrückt, `PlantKind::falls`) und deren Pixel: Eine breite Karte in der Ferne, die über eine Spur ragt, wird dort
  abgeschnitten (`fs_plant`).
- **Welche Stufe**: die, deren Texel so groß sind wie die Pixel, zwischen zweien gemischt, am Rand eines Fensters in die nächste übergehend. Jede Stufe ist für sich gemalt; es gibt keine Mips.
- **Auf dem Boden** wirken sie nur, wo `look_ground.wgsl` zeichnet (Bodenkarte oder Löcher), auf Pflanzen immer. Ohne Spuren und nach `clear_tracks` ist das Bild Byte für Byte, was es war.
- **Speicher**: 4 MB je Stufe auf der GPU. Hinauf geht es mit den Kopien des Bildes, nichts wartet.
- **Geprüft**: `render3dtest --test region` (dunkler auf der Spur, gleich daneben, aus 6 und aus 60 m dasselbe) und `--test plants` (was in ihr steht, liegt in Fahrtrichtung, daneben steht alles, wo sie blank ist, wächst nichts).

### Löcher im Gelände (GAME2, der Landstrich)

`Scene::set_terrain_holes(&[TerrainHole])`: bis zu acht Kästen in beliebiger Lage, in denen das Gelände nicht gezeichnet wird (in Schatten schon): Tunnelmünder, vor denen der Hang fehlen muss. Ohne
Löcher laufen die alten Shader. Sie wirken nur in einer Szene mit Luft oder dem Bild von Stil 1. Geprüft mit `render3dtest --test region`.

## Skinning (G7i)

**`Renderer::add_skinned_mesh(&MeshData, &SkinData)`**, **`add_posed_mesh(gehäutet)`**, **`Scene::set_joints(id, &gelenke)`**: Figuren als glatte Meshes, deren Ecken je bis zu vier Gelenken folgen (Linear Blend Skinning). Gebaut für Spiel 2 (S11 in [GAME2.md](GAME2.md), Welle 2a); die Posen kommen aus [`lib/anim`](ANIM.md), `game_render3d::SkinnedFigure` macht aus ihnen die Gelenke ([ANIM.md](ANIM.md#figuren-mit-haut-game2-welle-2a)).

```rust
let haut = r.add_skinned_mesh(&mesh_daten, &render3d::SkinData { joints: &gelenke_je_ecke, weights: &gewichte, joint_count: 60 })?;
let figur = r.add_posed_mesh(haut)?;                    // eigene Ecken, die Indizes des gehäuteten Meshes: eins je Figur
let id = scene.add(render3d::Instance { mesh: figur, material, transform })?;
// je Bild: je Gelenk die drei Zeilen von (Modellplatz des Gelenks) * (inverse Bindematrix)
scene.set_joints(id, &palette)?;
scene.prepare(&mut r)?;                                 // die Hülle aus den Gelenken, die Aufträge des Passes
```

- **Gewählt: ein Rechen-Pass am Anfang des Bildes schreibt die Ecken jedes posierten Meshes**, nicht Skinning im Vertex-Shader. Ein posiertes Mesh ist ein Mesh mit eigenen Ecken im Pool des Renderers und den Indizes seines gehäuteten Meshes; für alles nach dem Pass (Sichtbarkeit, beide Phasen der Verdeckung, die Kaskaden der Sonne, Durchsichtiges, Detailstufen der Kamera, Umrisse) ist es ein Mesh wie jedes andere, gezeichnet mit `draw.wgsl` unverändert. Gründe:
  - **Nichts außer dem Pass kennt Haut**: keine zweite Reihe von Pipelines (Klasse × Seite × Seitigkeit × Kaskade), keine Listen nach „gehäutet“, kein zweites `VsOut`. Die Schattierung, die eine andere Stufe gerade umbaut (GTAO, HDR), muss davon nichts wissen.
  - **Einmal je Bild statt je Durchgang**: Der Pass skinnt jede Ecke einmal. Ein Vertex-Shader skinnte sie in jedem Durchgang, der sie zeichnet: Kamera, bis zu vier Kaskaden, Phase 2. Gemessen: 100 Figuren zu 11 176 Ecken (1,12 Mio.) kosten den Pass auf der RTX 2070 SUPER 0,23 ms (rund 0,2 ns je Ecke); im Vertex-Shader wären es, bei gleicher Arbeit je Ecke, das Drei- bis Fünffache je Bild (geschätzt aus diesem Pass, nicht gebaut).
  - **Die Kosten**: Speicher (32 Byte je Ecke und Figur: 100 Figuren 36 MiB, 300 kleine 21 MiB); eine Liste je Figur und Teil (Voll: weiter ein Multi-Draw je Kombination, gemessen kein Unterschied im Hauptdurchgang; Basis und Browser: ein Zeichenbefehl je Liste und Durchgang, gemessen 0,2 bzw. 0,8 ms mehr Aufzeichnen bei 400 bzw. 1200 Listen auf dem Ryzen 5 3600, 2,1 bzw. 4,3 ms mit Mesa auf dem i7 der Iris Xe; [Messwerte](#game2-welle-2a-skinning)); die Durchgänge lesen die Ecken jeder Figur für sich statt einmal gemeinsamer Ecken aus dem Cache.
- **Gewichte**: je Ecke vier Gelenke (`u16`) und Gewichte, geprüft (endlich, nicht negativ, nicht alle 0, Gelenke unter `joint_count`), normiert und in 16 Bit gerundet, die zusammen genau 65 535 ergeben (abgerundet, dann die größten Reste aufwärts, bei Gleichstand das vordere). Auf der GPU 16 Byte je Ecke in einem eigenen Pool (mit dem ersten gehäuteten Mesh gemacht).
- **Der Pass** ([`skin.wgsl`](../lib/render3d/skin.wgsl)): eine Invokation je Ecke, ein Auftrag je posiertem Mesh (erste Ecke des gehäuteten und des posierten Meshes, Ecken, erste Attribute, erste Zeile der Palette, Gelenke, erste Arbeitsgruppe); eine Arbeitsgruppe findet ihren Auftrag durch Halbieren über die ersten Arbeitsgruppen. Die Zeilen der vier Gelenke nach den Gewichten gemischt, der Ort durch die Mischung, die Normale durch ihre Kofaktoren (die Inverse-Transponierte bis auf einen Faktor; ein ungleich skaliertes Gelenk bleibt richtig, ein spiegelndes dreht die Determinante zurück), normiert; die UV wie sie sind. Ohne Gelenke kopiert er die Bindepose. Aufträge und Paletten gehen je Bild aus dem Upload-Puffer des Platzes in einen Puffer der GPU, mit den anderen Kopien; mehr Arbeitsgruppen, als das Gerät je Dimension erlaubt, werden mehrere Dispatches.
- **Die Hülle** (nie fehlt ein sichtbares Stück, während die Figur sich bewegt): `add_skinned_mesh` rechnet je Gelenk die Kugel der Ecken, die es bewegt (Gewicht über 0, in der Bindepose). Mit den Gelenken einer Instanz geht jede Kugel durch ihre Matrix: die Mitte durch die Matrix, der Radius mal einer Schranke der größten Streckung (die Wurzel der Gershgorin-Schranke des größten Eigenwerts von AᵀA: genau für eine Drehung mal einer Skalierung). Eine Ecke ist eine Mischung der Bilder ihrer Gelenke, liegt also in der konvexen Hülle dieser Kugeln, und damit in der Kugel um alle; dazu ein Zuschlag für das Runden in `f32` (1e-5 der beteiligten Zahlen). `prepare` rechnet sie für jede Instanz, deren Gelenke sich änderten, und schickt ihre Kugel neu (wie ein `set_transform`); `Renderer::posed_bounds` sagt dieselbe Kugel. Gemessen über einen Schwung von 120 Bildern (gebeugt, verdreht, ein Gelenk ungleich skaliert): jede Ecke darin, höchstens 0,999 des Radius von der Mitte, der Radius höchstens 1,31-mal der um die Box der Ecken. `Scene::set_bounds` setzt eine eigene Kugel (für Meshes, die sich anders bewegen, und für Tests).
- **Weit vom Ursprung**: Die Gelenke sind im Raum der Instanz (kleine Zahlen); die Transformation der Instanz bringt sie wie immer in `f64` relativ zum Ursprung der Szene. Bei 1e7 dasselbe Bild wie am Ursprung.
- **Ein posiertes Mesh, eine Instanz je Szene**: Zwei Aufträge schrieben dieselben Ecken; `prepare` sagt dann `Invalid`. Zwei Szenen dürfen dasselbe posierte Mesh zeigen: Jede skinnt es in ihrem Bild, und die Barriere am Anfang jedes Bildes wartet auf die Zugriffe der Bilder davor. Ein gehäutetes Mesh bleibt, solange posierte Meshes von ihm leben (`remove_mesh`: `Invalid`); ein posiertes Mesh hat keine Detailstufen und ist keine (`set_lods`: `Invalid`).
- **Barrieren: keine neue.** Die Kopien von Aufträgen und Paletten laufen mit den anderen Kopien vor der Barriere nach den Kopien; der Pass direkt danach (seine Zeit zählt in `FrameStats` zu den Uploads); die Barriere nach der Sichtbarkeit macht seine Ecken den Vertex-Shadern sichtbar; die am Anfang des Bildes wartete auf die Zugriffe des Bildes davor. Neu ist nur, dass das Wachsen eines Pools (`store.rs`) vor seiner Kopie auch auf Schreibzugriffe von Rechen-Shadern wartet. Die Validierung mit Synchronisationsprüfung meldet 0 Fehler (`validate_skin.uis`).
- **WebGPU**: dasselbe WGSL (drei Speicherpuffer, Push-Werte); im Browser in allen drei Bündeln Pixel für Pixel das Bild von Vulkan (Galerie `skin`).
- **glTF**: `render3d::gltf::upload_skins` macht aus den Primitiven mit `JOINTS_n` und `WEIGHTS_n` gehäutete Meshes (je Ecke die vier stärksten Gelenke, so viele Gelenke wie der größte Skin eines Knotens, der das Mesh zeichnet) und nennt die Knoten der Szene mit Skin als Figuren (`SkinnedNode`); posierte Meshes und Gelenke macht der Aufrufer, z. B. `game_render3d::SkinnedFigure` mit `anim::Rig::from_skin` ([GLTF.md](GLTF.md)).
- **Nicht gebaut**: Detailstufen posierter Meshes (jede Stufe ein eigenes posiertes Mesh mit derselben Palette), mehr als vier Gelenke je Ecke (die vier stärksten), Dual-Quaternion-Skinning (gegen das Einknicken bei Drehungen um die Achse), Morph-Ziele, Skinning nur der Figuren, die eine Ansicht sieht, eine gemeinsame Palette für alle Teile einer Figur (heute je Teil eine Kopie).

## Das Bild von Stil 1 (GAME2 Welle 2b)

Was Spiel 2 vom Cartoon-Bild aus Spiel 1 unterscheiden soll ([GAME2.md](GAME2.md), S10): weiches Licht mit Umgebungsverdeckung, weiche Schatten der Sonne, ein Himmelslicht, Detailtexturen in der Nähe, ein HDR-Bild mit Belichtung, Bloom und Farbkorrektur. Jeder Teil ist eine Wahl der Szene ([`look.rs`](../lib/render3d/look.rs), [`look.wgsl`](../lib/render3d/look.wgsl), [`look_terrain.wgsl`](../lib/render3d/look_terrain.wgsl), [`hdr.rs`](../lib/render3d/hdr.rs), [`hdr.wgsl`](../lib/render3d/hdr.wgsl)); eine Szene ohne einen davon wird von denselben Pipelines mit denselben Wörtern gezeichnet wie vorher (die Galerie in acht Formaten und beiden Stufen Byte für Byte die von vorher, 320 Bilder).

```rust
let q = render3d::Quality::of(&dev);
scene.set_shadows(q.shadows.as_ref())?;
scene.set_soft_shadows(q.soft_shadows.as_ref())?;          // PCSS, Kaskaden überblendet
scene.set_ao(q.ao.as_ref())?;                               // GTAO auf dem Umgebungslicht
scene.set_bloom(q.bloom.as_ref())?;
scene.set_auto_exposure(Some(&render3d::AutoExposure::new(0.18)))?;
scene.set_grading(Some(&render3d::Grade::NEUTRAL.lut(render3d::Lut::SIZE)?))?;
scene.set_sky_light(Some(&render3d::SkyLight::new([0.27, 0.33, 0.45], [0.17, 0.15, 0.12])))?;
let mut putz = render3d::MaterialDesc::new(material);
putz.detail = Some(detail);                                 // render3d::Detail: feine Albedo und Normale, verblassend
```

- **API**: `Scene::set_ao(Option<&Ao>)`, `set_soft_shadows(Option<&SoftShadows>)`, `set_bloom(Option<&Bloom>)`, `set_auto_exposure(Option<&AutoExposure>)`, `set_grading(Option<&Lut>)`, `set_sky_light(Option<&SkyLight>)` und ihre Getter; `Ao { radius, falloff, strength, slices, steps, half, thickness }`, `SoftShadows { sun_angle, taps, search, max_texels, blend }`, `Bloom { threshold, knee, strength, radius, levels }`, `AutoExposure { key, min, max, speed_up, speed_down, low, high }`, `SkyLight { sky, ground, glow }`, `Detail { albedo, normal, scale, strength, normal_scale, fade }` (alle `#[non_exhaustive]`, mit `new`), `Lut` (`identity`, `from_fn`, `new`, `apply`, `SIZE`), `Grade` (`NEUTRAL`, `color`, `lut`); `MaterialDesc::detail`, `TerrainDesc::triplanar` und `normals`; `Quality::ao`, `soft_shadows`, `bloom`; zum Testen `Scene::exposure_buffer()` und `Scene::look_path()`. Die Setter prüfen die Werte (`Invalid`); `Shadows` ist nicht `#[non_exhaustive]`, darum steht der weiche Filter in einem eigenen Setter statt in `Shadows`.
- **Drei Wege** (`prepare` entscheidet je Bild, `look_path()` sagt welchen): ohne einen Teil die alten Pipelines (0). Mit weichen Schatten, Himmelslicht, Detail-Materialien im Renderer oder den neuen Optionen des Geländes die Pipelines von `look.wgsl` ins Ziel, tongemappt und kodiert wie bisher im Fragment-Shader (1: ohne Durchgang danach, der billige Weg für schwache GPUs). Mit Umgebungsverdeckung, Bloom, automatischer Belichtung oder Farbkorrektur in linearem Licht in ein `Rgba16Float`-Bild des Renderers (2), mit Umgebungsverdeckung direktes und Umgebungslicht getrennt in zwei Bilder (3); danach die Durchgänge von `hdr.wgsl` ins Ziel.
- **Warum Pipelines neben den alten, nicht Zweige in `draw.wgsl`**: `LOOK_WGSL` ist `draw.wgsl` mit `look.wgsl` dahinter, die neuen Einstiegspunkte (`fs_look`, `fs_look_mask`, `fs_look_split`, `fs_look_split_mask`, `fs_blend_look`; im Gelände `fs_terrain_look`, `fs_terrain_look_split`) rufen die Funktionen von `draw.wgsl` (BRDF, Texturen, Tonemapper) und haben ihre eigenen. Die alten Einstiegspunkte bleiben Wort für Wort (geprüft von `--test shaders`), also bleiben alte Bilder bitgleich, auch auf Treibern, die anders zusammenziehen. Der Preis: rund 400 Zeilen WGSL, die `shade()` in getrennten Teilen nachbauen.
- **Ein Renderer mit einem Detail-Material** zeichnet jede seiner Szenen mit `look.wgsl` (der Weg 1), damit das Material überall gleich aussieht; Renderer ohne solche Materialien bleiben auf dem alten Weg.
- **Pipelines bei Bedarf**: Der Renderer macht die Pipelines eines Weges erst, wenn eine Szene ihn nimmt, und nur die, mit denen ihre Listen zeichnen (doppelseitig, Alpha-Klasse, gespiegelt; die Durchsichtigen, das Gelände); kommt später eine Instanz dazu, die eine andere braucht, macht `prepare` sie dann (geprüft im Test `look`). Grund ist die Zeit, die ein Browser zum Übersetzen braucht (unten).
- **Kurz für die Übersetzer**: `look_shade` holt seine Texturen (Metall und Rauheit, Normale, die beiden des Details, Verdeckung, Emission) durch einen einzigen Aufruf von `sample_texture` in einer Schleife über sechs Plätze, `terrain_look` die Schichten über ihre Projektionen ebenso in einer Schleife; der Schatten der Sonne wird einmal gesucht (für den Cartoon-Look und PBR), der weiche Filter einmal aufgerufen (die nächste Kaskade im Band im zweiten Durchlauf). Die Grenzen der Schleifen stehen im Block `Look`, nicht als Konstanten, damit kein Übersetzer sie ausrollt. Grund: `sample_texture` ist ein großer `switch` über die Texturarrays, den die Übersetzer je Aufruf kopieren. Chrome (Windows, D3D12, RTX 2070 SUPER) brauchte für eine Pipeline mit `fs_look` 10,5 s, mit `fs_terrain_look` 17 s, und die Galerie im Browser stand darüber zwei Minuten; jetzt 2,0 bis 2,3 s und 2,4 s (die alte `fs` aus `draw.wgsl`: 4,5 s; die Durchgänge von `hdr.wgsl` 0,05 bis 0,2 s; gemessen mit `createRenderPipelineAsync` je Einstiegspunkt).

### Umgebungsverdeckung (GTAO)

**Gewählt: GTAO** (Jimenez, Wu, Pesce, Jarabo 2016) statt SSAO mit Zufallspunkten in einer Halbkugel oder HBAO. GTAO integriert die kosinusgewichtete Sichtbarkeit zwischen zwei Horizonten je Ebene in geschlossener Form: Für das Tiefenbild als Höhenfeld ist das Ergebnis die „wahre“ Verdeckung, und es braucht für ein ruhiges Bild wenige Abtastungen (SSAO braucht ein Vielfaches und hat keine Kosinusgewichtung; HBAO hat sie nicht exakt). Strahlen im Tiefenbild (SSRT) wären genauer bei dünnen Dingen und kosten deutlich mehr.

- **Je Pixel** `slices` Ebenen durch den Blickstrahl, ihre Richtungen je Pixel einer 4 × 4-Kachel gedreht (eine Tabelle der CPU), in jeder auf beiden Seiten `steps` Abtastungen des Tiefenpuffers bis zum Radius auf dem Bild, **linear verteilt** (die übliche quadratische Verteilung verfehlte im Test die Verdeckung am Rand des Radius: in der Ecke 0,15 statt 0,06 größte Abweichung), mit einem Versatz je Pixel der Kachel. Der höchste Horizont jeder Seite, eine Abtastung blendet über den letzten Anteil `falloff` des Radius aus, dann die Formel der Veröffentlichung gegen die Projektion der Normale. **Keine transzendente Funktion**: der Arkuskosinus als Polynom (Abramowitz und Stegun 4.4.45, höchstens 6,7 · 10⁻⁵ daneben), Sinus und Kosinus der Winkel über Identitäten.
- **Die Normale** kommt aus dem Bild, nicht aus Ableitungen der Tiefe: Mit Verdeckung schreiben die Pipelines direktes und Umgebungslicht in zwei `Rgba16Float`-Bilder und die (geometrische) Normale oktaedrisch in deren Alphas. Gegenweg war ein Tiefen-Vordurchgang (die Verdeckung vor dem Hauptdurchgang, dort auf das Umgebungslicht): ein zweiter Durchgang durch alle Ecken in beiden Phasen der Verdeckung, und die Normale fehlte trotzdem. Die zwei Bilder kosten 8 Byte je Pixel mehr und einen Durchgang `fs_compose`.
- **Entrauschen**: eine 4 × 4-Unschärfe über die Kachel der Drehungen (jede Drehung einmal), Gewichte fallen mit dem Abstand eines Nachbarn von der Ebene des Pixels (ein Zelt; Kanten in der Tiefe bleiben). Halbe Auflösung (`half`): Verdeckung und Unschärfe je 2 × 2 an der Tiefe des Pixels oben links, `fs_compose` nimmt die vier nächsten Werte bilinear, gewichtet nach der Ähnlichkeit ihrer Tiefe.
- **Nur auf das Umgebungslicht**: `fs_compose` rechnet direktes Licht + Umgebungslicht · (1 − `strength` (1 − ao)); Sonne, Punkt- und Spotlichter und Emission bleiben. Die Verdeckungstextur eines Materials wirkt weiter im Shader, beide multiplizieren sich.
- **Grenzen** (die Methode, gemessen im Test): Was außerhalb des Bildes liegt, verdeckt nicht (am Bildrand zu hell); was hinter etwas Näherem verborgen ist, auch nicht (der Boden vor einer Wand hinter einer Säule); hinter einer dünnen Säule nimmt GTAO alles als massiv (ein Hof um den Fuß der Säule). `thickness` (XeGTAOs Ausgleich dünner Dinge) mildert den Hof und schwächt dafür echte Verdeckung von vorn; Vorgabe 0. Eine Waffe vor der Kamera (Tiefe über 0,5) verdeckt nichts und wird nicht verdeckt; orthografische Kameras gehen.

### Weiche Schatten der Sonne

**Gewählt: PCSS** (Fernando 2005) auf den vorhandenen Kaskaden statt eines breiten PCF fester Breite: Der Halbschatten wächst mit dem Abstand zum Verdecker, Kontakte bleiben scharf, so wie unter einer echten Sonnenscheibe.

- **Suche**: `search` Punkte einer Vogel-Scheibe (je Pixel einer 4 × 4-Kachel gedreht) im Umkreis des breitesten Halbschattens (`max_texels`) lesen die Karte (`textureLoad`) und mitteln die Tiefe der Verdecker; ohne Verdecker Sonne.
- **Halbschatten**: Abstand der Verdecker (Welteinheiten, aus der Tiefe der Kaskade) mal tan(`sun_angle` / 2) ist sein Radius; in Texeln der Kaskade, mindestens 1, höchstens `max_texels`.
- **Filter**: `taps` Punkte der Vogel-Scheibe mit diesem Radius, je ein bilinearer Vergleich (das Zelt von 2 × 2 Texeln). Die Tiefe jedes Punkts folgt der **Ebene des Empfängers** (aus den Ableitungen der Weltposition gegen u, v und Tiefe der Kaskade gelöst, auf 8 Einheiten Tiefe je Einheit quer begrenzt): Ohne sie beschatteten breite Filter auf schrägen Flächen sich selbst. Dazu wie bisher 2 Texel entlang der Normale und 0,25 Texel zur Sonne.
- **Überblenden der Kaskaden**: Ein Band entlang des Randes dessen, was die Karte einer Kaskade hält (`blend`, Anteil ihrer halben Breite), mischt sie mit der nächsten Kaskade, die den Punkt hält, glatt (`smoothstep`); jenseits der letzten in Sonne. So gibt es keine Naht: Wo der Punkt die Kaskade verlässt, ist der Wert schon der der nächsten.
- **Kosten**: `taps` + `search` Lesezugriffe je beleuchtetem Pixel statt 9, im Band doppelt. Schwache GPUs nehmen weniger (`Quality`).

### Himmelslicht

`SkyLight { sky, ground, glow }`: eine Halbkugel Himmel oben, eine Boden unten (die Bestrahlungsstärke einer Fläche ist (1 + n_y) / 2 vom Himmel, kosinusgewichtet exakt) und eine Halbkugel Glühen um die waagerechte Richtung der Sonne obendrauf: Wände zur Sonnenseite sind heller als abgewandte, beschattete Seiten nicht flach. Spiegelnd die Strahldichte entlang der Spiegelung, die Grenze am Horizont so weich wie die Rauheit. Es ersetzt `Sun::ambient` und die Umgebung (`set_environment`) für das Grundlicht. Gegenweg war, nur die vorhandene Umgebung (`Sky` über sphärische Harmonische und eine Würfel-Textur) zu nehmen: Die kann mehr, kostet aber 200 bis 300 ms auf der CPU je neuer Tageszeit; das Himmelslicht ist ein Uniform-Block und darf sich jedes Bild ändern (Dämmerung). Die Umgebungsverdeckung wirkt auf beide.

### Detailtexturen

`MaterialDesc::detail: Option<Detail>`: eine zweite Albedo (linear, 0,5 ändert nichts: Grundfarbe mal 1 + `strength` (2 a − 1)) und Normale (im Tangentenraum zur Normalenkarte des Materials addiert) bei `scale` mal den UV des Materials, ausgeblendet zwischen `fade[0]` und `fade[1]` Abstand vom Auge (`smoothstep`). Ein Bit im Wort `flags` der Materialzeile (8) und eine Zeile von 32 Byte je Platz des Materials in einer eigenen Tabelle (Gruppe 2, Bindung 4: die alten Pipelines lesen sie nicht, die Zeile des Materials bleibt 80 Byte). `set_material` behält das Detail wie den Cartoon-Look.

**Fließendes Wasser** (GAME2, Geländewelle): `Detail::flow` lässt die Normalenkarten entlang v wandern, die des Details um so viele UV-Einheiten
des Materials je Sekunde der Szenenuhr (`Scene::set_time`), die eigene des Materials mit dem 0,6-fachen; die Farben bleiben stehen (0: nichts
bewegt sich, das Bild ist das alte). Wellen, die vom Auge weg geneigt sind, spiegeln bei fließendem Wasser den Himmel statt des Bodens unter dem
Horizont: Neben Wasser liegt Wasser. Die Uhr läuft innerhalb einer Stunde (32 Bit). Auf Stufe Basis ohne `look.wgsl` steht das Wasser.
`render3dtest --test detail` prüft: nach der Zeit einer ganzen Kachel dasselbe Bild, nach einer halben ein anderes.

**Gelände**: `TerrainDesc::triplanar` legt die Texturen der Schichten an steilen Hängen auch von der Seite auf (entlang x und z, die drei Projektionen nach der vierten Potenz der Normale gemischt, kleine Anteile weggelassen); `TerrainDesc::normals` nimmt die Normalenkarten der Schichten auf jeder Projektion (der Rahmen aus Ableitungen wie bei Meshes). Beides nur mit `look_terrain.wgsl`.

**Eigene Farben des Landes** (GAME2, Geländewelle): Mit `TerrainDesc::tints` fragt `update_terrain` nach den Höhen und Gewichten auch
`TerrainSource::tints(stufe, x0, z0, w, h, &mut [[u8; 4]])`: je Probe, womit die Farben der Schichten malgenommen werden, je Kanal in 128steln
(128: wie sie sind, 0: schwarz, 255: fast doppelt so hell; lineares Licht; das vierte Byte ist frei). So sind Felder aus einer Textur in vielen
Farben möglich, feuchte und trockene Stellen, der Schatten unter einem Wald. Die Farbe geht wie die Gewichte durch den Morph (Vertex-Shader,
Bindung 15), auf allen drei Wegen; `PlantKind::land` (0 bis 1) gibt sie den Pflanzen weiter, die darauf wachsen. Speicher: 4 Byte je Probe und Stufe
(262 KB je Stufe mit Block 62). Ohne `tints` ist die Textur ein Texel je Stufe, und das Bild ist Byte für Byte das alte.
`render3dtest --test terrain` prüft sie gegen den Strahlenverfolger (auch nach einer Fahrt), `--test plants` Pflanzen mit 0, 0,6 und 1 gegen
dieselben Farben ohne `tints`.

### HDR, Belichtung, Bloom, Farbkorrektur

- **Das Bild in linearem Licht** (`Rgba16Float`, Größe des Tiefenanhangs, je Tiefenanhang beim Renderer wie die Bilder von FXAA) mal `Scene::exposure`, ohne Tonemapper; die Durchsichtigen, die Partikel und die Umrisse kommen darauf (Pipelines für dieses Format). Danach in dieser Reihenfolge:
- **Automatische Belichtung**: ein Histogramm von log2 der Leuchtdichte jedes zweiten Pixels in x und y, 8 Fächer je Oktave von 2^-10 bis 2^6, das Fach aus Exponent und den drei obersten Bits der Mantisse (exakt, auf CPU und GPU dieselben), in Gruppenspeicher gezählt und mit Atomics in einen Puffer der Szene; ein Rechen-Shader nimmt den Mittelwert zwischen den dunkelsten `low` und hellsten `high` Anteilen, das Ziel `key` / 2^Mittel (auf `min` ..= `max`) und nähert sich ihm mit den Raten 1 − e^(−dt · speed), die die CPU aus der Zeit (`set_time`) rechnet. Das erste Bild nimmt das Ziel sofort. Kein Rücklesen.
- **Bloom**, energieerhaltend: Stufe 1 ist der helle Teil (über `threshold`, ein weiches Knie darunter, unter `threshold − knee` exakt nichts) von 2 × 2 Pixeln gemittelt (die Summe des Lichts genau die des hellen Teils), dann 13 bilineare Abgriffe je Stufe hinab (Jimenez 2014, Gewichte mit Summe 1), hinauf je Stufe (1 − `radius`) der eigenen und `radius` eines 3 × 3-Zelts der gröberen. Im letzten Durchgang ersetzt `strength` mal das gestreute Licht den hellen Teil: Die Summe des Lichts bleibt (im Test 0,4 % neben der ohne), unter der Schwelle ändert sich kein Bit. Gegenweg war das übliche Addieren (Licht kommt dazu, das Bild wird heller, je mehr Stufen).
- **Farbkorrektur**: eine 3D-Tabelle (`Lut`, n³ Farben, r am schnellsten) nach dem Tonemapper, im Shader trilinear aus einem Speicherpuffer (nicht über den Sampler: dessen 8-Bit-Gewichte trafen die Punkte nicht genau). Mit n = 2^k + 1 (17, 33, 65) ist die Identität exakt, a + t (b − a) an den Punkten k / (n − 1): Eine Tabelle der Identität ändert kein Byte (geprüft). `Grade` macht eine Tabelle aus Lift, Gamma, Gain, Kontrast, Sättigung und Wärme auf der CPU. Die Tabelle gilt für 0 ..= 1: Mit `Tonemap::None` wird darüber geklemmt.
- **Der letzte Durchgang**: Belichtung, Bloom, Tonemapper (der der Szene), Tabelle, sRGB für 8-Bit-Ziele; ins Ziel oder ins Bild von FXAA (FXAA danach). Wie mit FXAA wird das Ziel ganz ersetzt (`Load::Keep` gilt nicht). Die Löschfarbe ist hier Strahldichte des Hintergrunds: Sie wird belichtet, tongemappt und korrigiert wie die Szene.

### Bindungen, Barrieren

- **Bindungen**: Gruppe 0 der Pipelines bekam Bindung 8, `Look` (640 Byte: weiche Schatten, Himmelslicht, Gelände, die Drehungen und Vogel-Scheiben), im Licht-Puffer der Szene ab Byte 512 hinter `Lights` (er wuchs von 480 auf 1152 Byte); Gruppe 2 Bindung 4, die Detail-Tabelle. Die alten Pipelines haben dieselben Layouts und lesen beides nicht. Die Durchgänge von `hdr.wgsl` haben eigene Layouts; der Uniform-Block `Hdr` (304 Byte) gehört dem Renderer, jedes Bild kopiert den seiner Szene hinein (wie der der Umrisse).
- **Barrieren**: Die Bilder gehen je Bild `Undefined` → Zielbild → `Sampled` durch ihre Durchgänge (ganz neu gezeichnet; der Übergang aus `Undefined` wartet über die erste Barriere des Bildes auf die Leser des Bildes davor). Der Tiefenpuffer bleibt `Sampled` zwischen den Durchgängen, die ihn lesen (Verdeckung, Umrisse), und nimmt dann wieder den Tiefentest für die Durchsichtigen. Histogramm und Belichtung: Schreiben des Rechen-Shaders vor dem nächsten Lesen, dann vor dem Lesen der Fragment-Shader je eine Barriere; das Nullen des Puffers im ersten Bild vor beiden. Die Validierung mit Synchronisationsprüfung meldet 0 Fehler (`validate_look.uis`).

### Qualität nach der GPU

| Klasse | Umgebungsverdeckung | Weiche Schatten | Bloom | Kantenglättung (Welle 5) | Anisotropie (Welle 5) |
| --- | --- | --- | --- | --- | --- |
| `High` | voll, 3 Ebenen zu 5 Schritten | 16 Abgriffe, Suche 12 | 6 Stufen | zeitlich | 8 |
| `Medium` | halb, 2 Ebenen zu 3 Schritten | 12, Suche 8 | 5 Stufen | zeitlich | 4 |
| `Low` | keine | 8, Suche 6, höchstens 12 Texel | keiner | FXAA | 2 |
| `Software` | keine | keine (3 × 3) | keiner | FXAA | 1 |

Im Browser (WebGPU) bleibt es bei FXAA.

### Stufen und Browser

Alles läuft auf Voll und auf Basis (die Tests laufen auf beiden, dieselben Zahlen; das Bild `look` der Galerie mit allen Teilen auf beiden 0 Pixel anders, RTX 2070 SUPER und M2) und im Browser über WebGPU (das Bild `look` gegen Vulkan 1 von 57 600 Pixeln um 1 anders, in allen drei Bündeln): `Rgba16Float` und `R8Unorm` als Ziele, Speicherpuffer im Fragment-Shader, Atomics im Gruppenspeicher sind Kern von WebGPU. Kein Teil braucht im Browser einen Ersatz; was dort kostet, ist das Übersetzen der Pipelines beim ersten Bild (oben: rund 2 s je Pipeline in Chrome unter Windows, bei Bedarf gemacht).

## PBR (G5c)

**Die BRDF ist die von glTF 2.0, Anhang B**, so wie dessen Beispiel-Implementierung sie schreibt: `c_diff = lerp(Grundfarbe, schwarz, metallic)`, `f0 = lerp(0,04, Grundfarbe, metallic)`, `α = roughness²` (höchstens bis 0,001 herab: Rauheit 0 teilte am Glanzpunkt 0 durch 0), Schlicks Fresnel `F = f0 + (1 − f0)(1 − v·h)⁵`, GGX/Trowbridge-Reitz `D`, die getrennte Smith-Sichtbarkeit `V = G / (4 |n·l| |n·v|)` des Anhangs, `f = (1 − F) c_diff / π + F D V`. Keine transzendente Funktion außer Wurzeln (die fünfte Potenz sind Produkte): Das hält die Wege gleich, im Browser wie auf Vulkan sind es 0 Pixel Unterschied.

**Texturen.** Grundfarbe (sRGB) mal Faktor; Metallic-Roughness (linear, g mal roughness, b mal metallic, danach auf 0 bis 1 geklemmt); Normalenkarte (linear, `(t · 2 − 1)` mit `normal_scale` auf x und y); Verdeckung (linear, `1 + strength (r − 1)`, nur auf das Grundlicht, nie auf die Sonne: der Test prüft, dass sie ohne Grundlicht kein Pixel ändert); Emission (sRGB mal Faktor, Strahldichte vor der Belichtung).

**Tangenten: der Rahmen des Dreiecks aus Ableitungen im Fragment-Shader**, nicht im Vertex-Format. Die Tangente ist `∂p/∂u` des Dreiecks, aus `dpdxFine`/`dpdyFine` der Weltposition und der UV gelöst, gegen die interpolierte Normale orthogonalisiert; die Bitangente ist `n × t`, so gedreht, dass sie zu fallendem v zeigt (glTF: +y ist oben im Bild). Damit kommen gespiegelte UV-Inseln und gespiegelte Instanzen ohne Vorzeichen in den Daten richtig heraus. Gründe:
- **Die andere Möglichkeit kostet Zeichenzeit.** Tangenten im Vertex-Format (48 statt 32 Byte je Ecke, eine `vec4f` mehr gezogen und als Varying weitergegeben, dafür keine Ableitungen der Position): Wegwerf-Änderung, 1 Mio. Würfel, 1080p, drei Läufe im Wechsel, 17 bis 53 % GPU-Last anderer Sitzungen: Zeichnen 1,989 ms (1,817–2,032) gegen 1,767 ms (1,564–1,786) mit Ableitungen, rund 13 % mehr. Der Würfel-Szene liegt die feste Funktion und das Ziehen der Ecken am Herzen ([G1](#messwerte)); jedes Byte je Ecke zählt dort.
- **MikkTSpace auf der CPU** wäre ein großer, eigener Algorithmus (und glTF verlangt ihn nur ohne TANGENT-Attribut; `lib/gltf` liest TANGENT nicht).
- **Die Abweichung von MikkTSpace**, dokumentiert und gemeldet (`gltf::upload` notiert sie bei jeder Normalenkarte): MikkTSpace mittelt Tangenten je Ecke über die anliegenden Dreiecke und interpoliert sie; hier hat jedes Dreieck seinen eigenen, exakten Rahmen. Auf ebenen Flächen und bei stetiger UV sind beide gleich; auf gekrümmten Meshes mit wenigen Dreiecken zeigt eine mit MikkTSpace gebackene Normalenkarte hier leichte Facetten, an UV-Nähten kein Glätten. Dreiecke ohne UV-Gefälle (alle UV gleich) behalten die Normale.

**Belichtung und Tonemapping im Fragment-Shader**: Licht linear in den Einheiten von KHR_lights_punctual, mal `Scene::set_exposure`, dann **Khronos PBR Neutral** oder nichts (`Tonemap::None`, für HDR-Ziele wie `Rgba16Float` und für Messungen). Neutral statt einer ACES-Näherung: Es hält Grundfarben unter weißem Licht bis 0,76 unverändert (bis auf einen kleinen Versatz im Schwarz), komprimiert nur die Lichter und entsättigt sie leicht; ACES verschiebt Kontrast und Sättigung jeder Farbe, eine Produkt- oder CAD-Ansicht zeigte also nicht mehr die Farben ihrer Materialien. Neutral braucht keine transzendente Funktion. Kein Nachbearbeitungs-Pass: Das Ziel bekommt die fertige Farbe.

**Das Grundlicht** (`Sun::ambient`, eine gleichförmige Umgebung) geht über die Split-Sum-Näherung: spiegelnd `ambient · (f0 A + B)`, diffus `ambient · c_diff · (1 − (f0 A + B))` (was die Spiegelung nicht nimmt, geht in die Streuung; ein weißes Dielektrikum zeigt im Weiß-Ofen also genau 1), beides mal Verdeckung. **A und B kommen aus einer Tabelle, nicht aus einer analytischen Näherung**: Karis' Näherung (nach Lazarov) lag für diese BRDF mit ihrer getrennten Smith-Sichtbarkeit bis 0,19 neben dem Integral (Rauheit 0,5, n·v 1; gemessen vom `pbr`-Test), die Tabelle 0,004. Sie hat 32 × 32 Einträge über n·v und Rauheit (`dfg.rs`, `render3dtest --gen-dfg` schreibt sie, `--test shaders` vergleicht sie Bit für Bit mit einer frischen Rechnung: GGX-Wichtigkeitsabtastung des Halbvektors, 4096 Hammersley-Punkte je Eintrag in `f64`), liegt als Speicherpuffer in Gruppe 1 (kein Texturplatz) und wird im Shader bilinear mit eigenen Gewichten gelesen (auf allen Wegen genau dieselben). Schritt 4 (Umgebungslicht) nimmt dieselbe Tabelle.

**Nächstgelegenes Abtasten lädt jetzt das Texel** (`textureLoad`) statt die Mitte eines Texels über den linearen Sampler zu lesen: Die Hardware mischt dort mit ihren 8-Bit-Gewichten 1/256 eines Nachbarn bei, was G5b nicht sah (±1), ein metallischer Glanzpunkt aber auf 2 Stufen vervielfachte (zuerst schlug der Test der Metallic-Roughness-Textur an einem Pixel so fehl).

## Schatten der Sonne (G5c)

**Kaskadierte Schattenkarten**, eine `Depth32Float`-Array-Textur mit vier Ebenen, die der Renderer hält (sie wird erst angelegt, wenn eine Szene Schatten will, und bleibt zwischen den Bildern in `Layout::Sampled`). Jede Kaskade ist eine weitere `ViewLists`: eigener Uniform-Block, eigene Zeichenbefehle und sichtbare Liste, dieselbe Sichtbarkeit `cull.wgsl` auf der GPU, dann ein Tiefen-Durchgang in ihre Ebene. Ein Bild: Kopien, `scatter`, die Sichtbarkeit der Kamera, die der Kaskaden, eine Barriere, die Tiefen-Durchgänge, der Hauptdurchgang.

- **Vier Kaskaden** (1 bis 4 wählbar). Gemessen kostet die Zahl kaum etwas: Den Preis macht die ferne Kaskade, die bis zur Schattenweite reicht (1 Mio. Würfel: 1,8 bis 2,3 ms Tiefen-Durchgang, unten); jede weitere nahe Kaskade kostet 0,04 ms Sichtbarkeit und 0,2 bis 0,5 ms Tiefe und bringt Auflösung, wo man hinsieht (Kaskade 0 hat bei Schattenweite 90 ein Texel von 6,6 mm statt 9,8 cm mit einer Kaskade). Mit vier war das ganze Bild sogar am schnellsten (der Hauptdurchgang liest kleinere Karten).
- **Aufteilung**: zwischen gleichmäßig und logarithmisch (`split`, 0,75 als Vorgabe), bis `distance` entlang der Blickrichtung.
- **Stabil**: Eine Kaskade deckt ihren Ausschnitt mit der Kugel um ihn ab; deren Radius hängt nur von Sichtfeld, Seitenverhältnis und Aufteilung ab, ändert sich also nicht, wenn sich die Kamera dreht (der Test prüft 40 Kameras, gedreht und verschoben, die Hälfte bei 1e7: dieselben Radien Bit für Bit). Die Mitte wird in der Basis des Lichts auf das Raster der Texel gerastet, in Weltkoordinaten (`f64`, nicht relativ zum Ursprung): Eine Kamera, die sich innerhalb eines Texels bewegt, zeichnet dieselbe Karte (gelesen: 0 von 4,2 Mio. Texeln anders), eine, die sich um ganze Texel bewegt, dieselbe verschoben (keine Bedeckung anders; die Tiefen weichen im letzten Bit ab, höchstens 7,5 · 10⁻⁹, weil die Konstanten der Matrix anders runden). Die Basis des Lichts hängt nur von der Sonne ab (z zur Sonne, x und y von der Welt-y-Achse, bei Sonne im Zenit von x).
- **Tiefe**: Reverse-Z auch hier (1 an der Seite zur Sonne). Die Sichtbarkeit einer Kaskade testet vier Seiten und die ferne Seite, keine nahe: Werfer zwischen Sonne und Kaskade bleiben in der Liste, der Vertex-Shader drückt sie auf die nahe Ebene (Pancaking), so braucht die Tiefe nicht bis zur Sonne zu reichen. `reach` sagt, wie weit vor der Kugel die Tiefe noch stimmt; ein Dreieck, das diese Ebene schneidet, bekommt dahinter eine falsche Tiefe (bekannte Grenze des Pancaking, nicht getestet).
- **Beide Seiten werfen** (`Cull::None` im Tiefen-Durchgang): glTFs einseitige Platten werfen auch Schatten, wenn die Sonne von hinten kommt.
- **PCF**: 3 × 3 Abtastungen des bilinearen Vergleichs (ein Vergleichs-Sampler, `GreaterEqual`), zusammen ein Zelt über 4 × 4 Texel. Die Kaskade ist die erste, deren Karte den Punkt mit dem Rand des Filters enthält; jenseits der letzten ist Sonne. Kein Überblenden zwischen Kaskaden.
- **Bias auf der Seite des Empfängers**, im Shader, nicht im Rasterizer: Der Punkt wird um 2 Texel seiner Kaskade entlang der (geometrischen) Normalen versetzt, der Vergleichswert um 0,25 Texel zur Sonne. Zwei Texel reichen für die Reichweite des Filters auf jeder Neigung (Versatz `k` entlang `n` gibt `k / cos θ` Abstand, das Zelt sieht bis `2 tan θ` Texel weit); weil der Versatz in Texeln der Kaskade gemessen wird, passt er sich der Auflösung an. `lib/gpu` hat keinen Tiefen-Bias im Pipeline-Zustand (`RenderPipelineDesc` ist nicht erweiterbar, ohne SemVer zu brechen), und so ist es auf allen Wegen derselbe Code. Gemessen: 0 Pixel Akne (gegen exakte Schattenstrahlen keine abweichenden Pixel abseits von Schattenkanten), der Preis ist eine um bis zu zwei Texel verschobene Kante (unten im Test).
- **MASK im Schatten** (seit den [Listen je Alpha-Modus](#listen-je-alpha-modus) zeichnen deckende Werfer immer nur Tiefe, MASK-Werfer mit `fs_shadow`, außer nach `set_shadow_mask(false)`; das Folgende ist der Stand von G5c): beide Wege gemessen: Tiefen-Durchgang ohne Fragment-Shader (MASK wirft volle Schatten) gegen einen mit `fs_shadow`, das die Materialzeile liest und nur für MASK verwirft. **Gebaut ist der richtige Weg mit Fragment-Shader**: Die Löcher lassen die Sonne durch (der Test sieht es: ohne ihn 504 Pixel anders, 209 davon dunkler, gegen die Strahlen 498 statt 230 auf der falschen Seite). Er kostet in der Messszene ohne ein einziges MASK-Material 0,31 ms je Bild (12 % der Tiefen-Durchgänge; die nahen Kaskaden am meisten, 0,175 statt 0,079 ms: Ein Fragment-Shader mit `discard` nimmt dem Durchgang den frühen Tiefentest). `Renderer::set_shadow_mask(false)` ist der schnelle Weg für Szenen ohne MASK. Listen je Alpha-Modus holten beides.
- **Bindungen**: Die Schattenkarte und ihr Vergleichs-Sampler liegen in einer eigenen Gruppe 2, die nur der Hauptdurchgang bindet: WebGPU verbietet eine Textur als Anhang und gleichzeitig als gebundene Textur im selben Durchgang (auch wenn der Shader sie nicht liest), und Gruppe 1 braucht der Tiefen-Durchgang für die Texturen von MASK. Gruppe 1 hat weiter 10 Texturen und einen Sampler, Gruppe 2 eine Textur und einen Sampler; mit den Push-Werten (im Browser Gruppe 3) sind alle vier Gruppen belegt.
- **`lib/wgsl` und `lib/gpu` konnten alles schon**: `texture_depth_2d_array`, `sampler_comparison`, `textureSampleCompareLevel` (SPIR-V `OpImageSampleDrefExplicitLod`, im Browser als WGSL), Tiefentexturen als Sampled, Vergleichs-Sampler, Ansichten einzelner Ebenen als Tiefenanhang, Layout-Übergänge Tiefe → Lesen über `DepthAttachment::after`. Keine Änderung an veröffentlichten Crates.

**Barrieren** (selbst gegen die Zugriffe der Shader gelesen):

| Wo | Was davor | Was danach | Warum |
| --- | --- | --- | --- |
| Anfang des Bildes (wie G5a, um die Kopien der Kaskaden erweitert) | alle Zugriffe des Bildes davor (Kopien, Rechen-, Vertex- und Fragment-Shader, indirekte Befehle) | Kopien, Rechen-Shader | die Uniform-Blöcke der Kaskaden, ihre Zeichenbefehle und Listen werden neu geschrieben, während das Bild davor sie gelesen haben kann |
| nach den Kopien (wie G5a) | Kopien, `scatter` | Rechen-Shader (Lesen und Schreiben), Vertex- und Fragment-Shader | `cull` liest die Uniform-Blöcke der Kaskaden und schreibt in die aus der Vorlage kopierten Zeichenbefehle; `vs_shadow`/`vs_depth` lesen die Uniform-Blöcke |
| nach aller Sichtbarkeit (wie G5a, deckt jetzt alle Ansichten) | Rechen-Shader schreibt | indirekte Befehle, Vertex-Shader, Kopie | die Zeichenbefehle und Listen jeder Kaskade vor ihrem Tiefen-Durchgang |
| Anfang eines Tiefen-Durchgangs (Layout `Sampled` → `DepthTarget`, nur diese Ebene) | Vertex-, Fragment-, Rechen-Shader | frühe und späte Fragment-Tests, Lesen und Schreiben der Tiefe | der Hauptdurchgang des Bildes davor hat die Ebene gelesen (Schreiben nach Lesen) |
| Ende eines Tiefen-Durchgangs (`DepthTarget` → `Sampled`) | späte Fragment-Tests, Schreiben der Tiefe | Vertex-, Fragment-, Rechen-Shader, Lesen | der Hauptdurchgang liest die Ebene (Lesen nach Schreiben); **Mutation**: ohne diesen Übergang (`after: DepthTarget`) meldet die Validierung 30 Fehler (Layout und `READ_AFTER_WRITE`, „Shader stage FRAGMENT reads … previously written … by the attachment storeOp“), die Bilder bleiben auf dieser GPU richtig |
| Lichtliste hochladen (G5c; die Kopie liegt vor der Barriere nach den Kopien) | Kopie schreibt | Fragment-Shader liest (die Barriere nach den Kopien) | die Lichter dieses Bildes; gegen das Lesen des Bildes davor wartet die Barriere am Anfang (Schreiben nach Lesen). **Mutation**: die Kopie hinter alle Barrieren, direkt vor den Hauptdurchgang gelegt: die Validierung meldet 12 Fehler (`READ_AFTER_WRITE`, „Shader stage FRAGMENT reads VkBuffer … previously written by vkCmdCopyBuffer“), die Bilder bleiben auf dieser GPU richtig |
| Anlegen der Karte (eigene Übergabe) | — (`Undefined`) | wie oben nach `Sampled`, gelöscht | jede Ebene ist definiert und im erwarteten Layout, auch die einer Kaskade, die nie gezeichnet wird |

## Luft (Engine-Welle 1)

**`Scene::set_air(Some(&Air))`** ([`air.rs`](../lib/render3d/air.rs), [`air.wgsl`](../lib/render3d/air.wgsl), [`air_over.wgsl`](../lib/render3d/air_over.wgsl), [`air_cloud.wgsl`](../lib/render3d/air_cloud.wgsl)): Himmel, Sonnenscheibe, Dunst in der Ferne, Nebel auf dem Land und eine Wolkenschicht mit ihren Schatten, alles aus einem Modell der Atmosphäre und dem Stand der Sonne (`Sun::direction`), vom Zenit bis rund zehn Grad unter dem Horizont.

```rust
let mut luft = render3d::Air::new([4.5, 4.9, 5.6]).for_class(q.class);   // die Sonne über der Atmosphäre, in den Einheiten von Sun::color
luft.haze = 1.6e-4;                                                       // 3,9 / Sichtweite
luft.fog = Some(render3d::Fog::new(170.0, 0.0, 22.0));                    // 170 m Sicht bei y = 0, nach 22 m Höhe ein e-tel
luft.clouds = Some(render3d::Clouds::new(0.22));                          // 22 % des Himmels
scene.set_air(Some(&luft))?;
let l = scene.air_light(richtung).unwrap();                               // was daraus folgt:
scene.set_sun(&Sun { direction: richtung, color: l.sun, ambient: [0.0; 3] });
scene.set_sky_light(Some(&l.sky))?;
scene.set_exposure(l.exposure);
scene.set_wind([3.0, 1.1]); scene.set_time(t);                            // Wolken und Nebel ziehen
```

- **Gewählt: Hillaire 2020** („A Scalable and Production Ready Sky and Atmosphere Rendering Technique“) mit der Aufteilung der Transmittanz-Tabelle von Bruneton und Neyret 2008 („Precomputed Atmospheric Scattering“). Moleküle (Rayleigh), Dunst (Mie, mit der Phasenfunktion von Cornette und Shanks 1992) und Ozon über einer runden Erde; die Werte aus seiner Tabelle 1, bis auf das Ozon: seine drei Wellenlängen (680, 550, 440 nm) verfehlen die stärkste Absorption um 600 nm, wo das Rot von sRGB sein Gewicht hat, und jede Dämmerung wurde purpurn; hier ist sie über die drei Grundfarben gewichtet. Brunetons volle Vorberechnung (vierdimensionale Tabellen) trifft die Mehrfachstreuung genauer, kostet aber Sekunden je Änderung des Dunstes; ein Analysehimmel (Preetham, Hosek und Wilkie) kennt weder die Dämmerung noch Orte über dem Boden, und der Dunst vor den Dingen passte nicht zu ihm.
- **Zwei Tabellen von der CPU, eine von der GPU.** `AirModel` rechnet in `f64` mit eigenen Funktionen (überall dieselben Zahlen) die Transmittanz (128 × 40: nach Höhe und Winkel) und die Mehrfachstreuung (28 × 16: nach Höhe und Sonnenstand); beide hängen weder an der Sonne noch an der Kamera, also einmal je Luft (rund 60 ms; `set_air` mit anderer Sonne, anderem Nebel oder anderen Wolken behält sie). Aus denselben Tabellen rechnet die CPU das Licht (`AirLight`) und die GPU (`fs_sky`) zwei kleine Bilder des Himmels (192 × 108, nach Azimut zur Sonne und Höhe über und unter dem Horizont, nahe dem Horizont feiner): nur, wenn sich Sonne, Licht oder Augenhöhe geändert haben.
- **Warum zwei Bilder**: Der Dunst streut scharf nach vorn. Im Bild selbst wäre der Hof um die Sonne so grob wie ein Texel (zwei Grad); so steht im zweiten Bild das einmal vom Dunst gestreute Licht ohne Phasenfunktion, und sie kommt je Pixel dazu.
- **Die Spitze der Phasenfunktion**: Was der Dunst fast geradeaus wirft (der Anteil g² seines Streulichts), zählt als nicht gestreut (Joseph, Wiscombe, Weinman 1976, „The Delta-Eddington Approximation“); das einfach gestreute Licht behält die ganze Phasenfunktion, seine Spitze mit der ganzen Extinktion gewichtet (Nakajima und Tanaka 1988). Ohne das war ein dunstiger Himmel bei tiefer Sonne bis zu 44 % zu dunkel. Darum heißt `haze` auch, was man sieht (3,9 / Sichtweite), nicht die volle Extinktion.
- **Der Dunst vor den Dingen, ohne Tabelle und ohne Schritte**: In Bodennähe sind die Dichten Exponentialfunktionen der Höhe; ihr Mittel entlang eines geraden Wegs ist eine geschlossene Formel, das Licht der Sonne über der Höhe drei Exponenten. In zwei Hälften des Wegs, weil sich das Licht von oben herab unter tiefer Sonne ändert. Das Übliche ist ein Volumen von 32³ Zellen vor der Kamera (Hillaire): ein Durchgang mehr in jedem Bild, grobe Zellen nahe am Auge, eine Textur mehr für alles Durchsichtige. So genügt allen der Uniform-Block.
- **Ein Durchgang über das Bild** (`fs_compose_air`: die Komposition der Umgebungsverdeckung und die Luft in einem; ohne Verdeckung `fs_air`, vormultipliziert darüber, ein Alpha für die drei Farben): wo nichts gezeichnet ist, Himmel, Scheibe, Wolken; sonst die Luft davor; der Nebel über beidem. Danach Umrisse, Durchsichtiges, Partikel, die zeitliche Glättung, Belichtung, Bloom, Tonemapper wie bisher: Himmel und Sonne gehen durch alles. Die Löschfarbe sieht man nicht. Eine Szene mit Luft wird immer in linearem Licht gezeichnet; der Tiefenanhang muss `SAMPLED` sein.
- **`air_over(farbe_vormultipliziert, ort)`** (`air_over.wgsl`): dieselbe Formel am Ende des Fragment-Shaders alles Durchsichtigen (`fs_blend_look_air`, `fs_particle_air`); sie braucht nur den Block (`AirBlock`), keine Textur. Den Ort eines Partikels rechnet `air_place` aus der Position des Fragments. Ohne Luft in der Szene ändert sie nichts.
- **Nebel** (`Fog { density, base, height, banks, size, forward }`): Dichte nach der Höhe, Bänke aus einem Rauschen, die mit `Scene::wind` ziehen; je Pixel in Schritten, die mit dem Weg wachsen (die Dichte über der Höhe je Schritt exakt), von der Sonne nach vorn gestreut, von oben her dunkler, dazu Himmelslicht. **Strahlen** zwischen Bäumen und Häusern (`shafts`): je Schritt ein Vergleich in der Schattenkarte der Kaskaden (bis `Shadows::distance`).
- **Entlang einer Linie** (`Fog::along`, `FogBand`): Dunst nur über einem Fluss oder in einer Senke. Der Strahl wird zuerst auf das Stück beschnitten, auf dem es Nebel geben kann (unter fünf seiner Höhen, in der Breite der Linie); wo keiner ist, kostet er nichts.
- **Wolken** (`Clouds { cover, height, thickness, size, sharpness, shadow, light, drift }`): eine Schicht Schönwetterwolken über der runden Erde, darum zum Horizont hin kleiner, blasser und tiefer. Ihr Feld sind zwei Kacheln eines Rauschens, die zweite 2,37-mal so groß und gedreht (zusammen wiederholen sie sich nicht); die Werte der Kachel sind gleich verteilt, also ist `cover` ein Schwellwert. Der Strahl geht in Schritten durch die Schicht; zwischen zwei Stellen gilt das Feld als linear, so zeigen sich keine Stufen. (Darum auch kein Rauschen je Pixel, seit dem 23.12.2026: es verdeckte nichts, und sobald sich das Bild bewegte, mittelten die Bilder es nicht weg: die Ränder der Wolken zerfielen in ein Punktraster, das mitlief. Der Nebel behält es, seine Schritte sieht man sonst.) Flach gesehen springt die Stelle von Schritt zu Schritt weit in Blickrichtung und kaum quer dazu: was kleiner ist als dieser Sprung, stünde je Schritt einmal untereinander und franste die Ränder aus wie ein Kamm. Das Rauschen wird darum durch ein Fenster gelesen, das so lang ist wie ein Schritt und so breit wie ein Pixel (der anisotrope Filter des Samplers, 4 Proben; mit 16 sah es kaum anders aus und kostete 4,7 statt 0,4 ms). Drei grobe Proben vorweg sagen, wo sicher keine Wolke ist. Licht von der Sonne durch das, was vor der Stelle liegt, vom Himmel oben und vom Land unten. `cloud_shadow(ort)` multipliziert die Sicht der Sonne in `look.wgsl` an einer Stelle (auch fürs Gelände): dieselben Wolken, entlang der Sonne auf das Land geworfen. Steigt die Kamera zur Schicht, bleibt diese über ihr.
- **Das Licht folgt daraus** (`Scene::air_light`, `AirModel::light`): die Sonne am Boden, das `SkyLight` (oben, Wände zur Sonne und von ihr weg bekommen, was ihnen der Himmel gibt; der helle Hof um die Sonne, den das breite Glühen nicht fasst, geht zur Sonne), eine Belichtung. 0,15 bis 0,2 ms: für eine Sonne, die sich bewegt, nicht in jedem Bild nötig (die Szene behält es, bis sie um ein Hundertstel Grad weiter ist).
- **Gegen Bänder** im Himmel: `fs_final_air` legt vor den 8 Bit ein stehendes Muster von einer halben Stufe auf die Farben.
- **Bindungen**: Gruppe 2 bekam 5 (der Block), 6 (das Rauschen, 512² mit vier Kacheln in den Kanälen) und 7 (ein wiederholender Sampler); die Durchgänge haben eine eigene Gruppe 1. Im Fragment-Shader der Meshes sind es damit 13 von 16 Texturen. Ohne Luft geht ein Block aus Nullen mit.
- **Barrieren**: Die beiden Himmelsbilder gehen `Undefined` → Zielbild → `Sampled`, wenn sie neu gezeichnet werden; der Tiefenpuffer ist beim Durchgang `Sampled` (wie bei der Verdeckung). 0 Fehler der Validierung mit Synchronisationsprüfung (`validate_air.uis`).

| Klasse (`Air::for_class`) | Wolken | Nebel | Strahlen |
| --- | --- | --- | --- |
| `High` | 8 Schritte | 6 Schritte | ja |
| `Medium` | 6 | 4 | nein |
| `Low` | 3 | ein Schritt, ohne Bänke | nein |
| `Software` | keine | ein Schritt | nein |

### Wolken mit Körper (GAME2, der Landstrich)

**`Clouds::body = Some(CloudBody)`** ([`air_body.rs`](../lib/render3d/air_body.rs), [`air_body.wgsl`](../lib/render3d/air_body.wgsl), [`air_trace.wgsl`](../lib/render3d/air_trace.wgsl)): Wolken, die man von unten, von der Seite und von oben sieht und durch die man fliegt. Ohne `body` bleibt die flache Schicht von oben, Bildpunkt für Bildpunkt.

```rust
let mut w = render3d::Clouds::new(0.25);                                 // ein Viertel des Himmels
(w.height, w.thickness, w.size) = (1350.0, 1500.0, 2600.0);             // die ebene Unterseite, die höchsten Köpfe darüber, wie breit eine große ist
let mut k = render3d::CloudBody::new();
(k.groups, k.rows, k.along) = (0.6, 0.35, 0.46);                        // in Gruppen mit Lücken, in Reihen mit dem Wind
(k.veil, k.breath) = (0.35, 90.0);                                      // Schleier in 8,5 km; über zehn Minuten wachsen und schrumpfen sie um 90 m
w.body = Some(k);
```

- **Das Feld**: eine Karte von 512 × 512 Stellen (`tile`, 48 km, kommt wieder), wie hoch die Wolken über ihrer ebenen Unterseite stehen: Kuppeln, große zuerst, dann immer kleinere, jede mit ein paar angelehnten, wo Gruppen und Reihen sie haben wollen,
  bis der Anteil `cover` erreicht ist. Neben den Wolken sagt sie, wie weit die nächste ist (0,6 m Gefälle je Meter), dazu wie steil die Haut dort steht. Sie liegt als zweite Schicht in der Textur des Rauschens; andere Wolken, eine neue Karte (10 bis 30 ms). Quellen in fünf Größen
  aus einer Kachel 3D-Rauschen (128³, einmal je Renderer; das erste Bild mit solchen Wolken dauert im Ganzen rund eine halbe Sekunde) heben und senken die Haut; an der Unterseite sind sie abgerissen.
- **Kein Streifen**: Jede Stelle hat eine Zahl, wie viele Meter unter oder über der Haut sie liegt. Ein Strahl schreitet so weit, wie er sicher nichts trifft; wo er durch die Haut geht, wird die Stelle nachgesucht, und zwischen zwei Stellen geht die Zahl gleichmäßig (ihr Mittel ist eine
  geschlossene Formel). Die Kante liegt dort, wo sie 0 ist, nicht dort, wo ein Schritt steht. Schritte gibt es höchstens 8 × `Air::cloud_steps` (64, 48, auf `Low` 32: gröbere, sie reichen so weit), dazu ein Viertel für das, was in der Nähe kürzere brauchen, für alle Bildpunkte gleich; im Inneren zählen sie ab der Haut, und wo einer knapp an der Haut vorbeigeht, wird auch in seiner Mitte nachgesehen (gegen ein Bild aus 16-mal so vielen: 1,0 % der Bildpunkte mehr als 12 Stufen daneben). Ein Rauschen je Bildpunkt gibt es nicht: Seit die Haut genau gesucht wird,
  verdeckt es nichts mehr, und in Bewegung zerfiele ein dünner Bausch in Punkte. Der Regen unter ihnen hat nur 24 Stellen je Strahl; er wird so grob gelesen, wie sie auseinander liegen.
- **Licht**: je Stelle vier Blicke zur Sonne (immer weiter auseinander), drei Ordnungen der Streuung (Wrenninge: jede tiefer, schwächer, runder), der Himmel von oben, das Land von unten, in den Falten zwischen den Quellen weniger.
- **Ein eigenes Bild** in halber Auflösung (`Low`: einem Drittel), **ohne Tiefenpuffer**: als stünde nichts vor den Wolken, dazu, wo sie beginnen und im Mittel liegen. Beim Zusammensetzen zählt je Bildpunkt, was davor liegt. Darum reißen Bäume und Tragflächen keine Löcher hinein, und
  es muss nichts kantentreu hochgerechnet werden. Wer still steht, sieht das Mittel von bis zu 20 Bildern, gelesen dort, wo die Haut der Wolke im letzten Bild war (Abstand, Kamera, Wind), nie weiter von den Farben ringsum weg, als diese streuen: ruhig mit jeder Kantenglättung, auch ohne. **In Bewegung zählt das
  neue Bild allein** (ab einem Drittel Bildpunkt je Bild): Jedes Umrechnen nimmt Schärfe, zwanzig davon ließen beim Umsehen 43 % der Feinheit übrig.
- **Zeitliche Kantenglättung**: Wolken stehen in keinem Tiefenpuffer. `fs_body_moved` schreibt darum in das Bild der Bewegung, wo sie im letzten Bild waren, auch für ihre dünnsten Ränder und die Bildpunkte daneben (z = 3), und was sie eben freigegeben haben (z = 2). Ohne das hielte die Glättung
  ihre Ränder für ruhendes Land und zöge Schweife.
- **Dasselbe Feld** liest `cloud_shadow` (drei Höhen entlang der Sonne): Der Schatten liegt unter seiner Wolke. Wasser spiegelt sie mit 14 Schritten; Wolken zwischen Auge und Wasser verdecken es.
- `rain`: graue Schleier unter den schwersten. `veil`: Eiswolken in Fäden, von unten hinter, von oben vor den Wolken. `Air::stars`, `Air::moon`: Sterne, die Sonne als Mond mit seinen Meeren.
- **Weites Wasser** (nur mit diesen Wolken): Windfelder machen es streckenweise rauer und glatter, sein Glanz wird nie heller als eine weiße Wand in der Sonne; auch auf der Bodenkarte jenseits der Wasserblätter.
- **Bindungen**: Gruppe 1 der Luft bekam 11 (3D-Rauschen), 12 und 13 (das Bild der Wolken); `air_noise` ist ein Feld aus zwei Schichten. Im Shader des Wassers sind es damit 15 von 16 Texturen. Speicher: 3D-Rauschen 9,6 MB, Karte 1,4 MB, Bilder bei 1080p 25 MB.
- **Nicht**: orthografische Ansichten (dort gar keine Wolken mit Körper); Schatten der Wolken im Dunst (Strahlenbüschel); Blitze; zwei Szenen eines Renderers mit verschiedenen Karten im selben Bild (jede machte die Karte neu).

**Geprüft** (`render3dtest --test air`, [`airtest.rs`](../apps/render3dtest/airtest.rs)) gegen eine eigene Integration in `f64`, die keinen Code und keine Tabelle mit der Engine teilt (jeder Strahl in Schritten, die der Dichte folgen, von jedem ein zweiter Gang zur Sonne; alle Ordnungen der Streuung mit zufälligen Lichtwegen):

| Was | Abweichung |
| --- | --- |
| Licht der Sonne in 0 bis 60 km Höhe aus der Tabelle | höchstens 0,0005 (von 1) |
| Himmel, einfach gestreut, Sonne 85° bis −10°, Auge 2 m bis 10 km, 434 Strahlen | im Mittel 0,34 %, höchstens 9,4 % (Sonne −1,5°, Licht 0,0002) |
| ein halbes Grad über und unter dem Horizont | höchstens 11 % (2 m über dem Boden) |
| Himmel, alle Ordnungen, gegen Lichtwege, klar und dunstig | am Tag höchstens 20 % über das Rauschen der Wege hinaus, in der Dämmerung 32 % (die Näherung für die Mehrfachstreuung; einfach gestreut allein läge bei dunstiger Luft um die Hälfte darunter) |
| Dunst vor schwarzen Tafeln, 60 m bis 8 km, vom Boden und aus 1200 m | höchstens 7,2 % (Sonne 3°, von oben), was er durchlässt 0,0008 |
| dieselbe Tafel durchsichtig und deckend; ein Partikel in 4 km | 0,0005; 0,1 % |
| eine schwarze Tafel in 30 km gegen den Himmel neben ihr (die Naht am Horizont) | höchstens 22 % (zur tiefen Sonne hin) |
| Nebel gegen exp(−Tiefe); in acht Schritten und in einem | 0,0003; 0,34 % |
| dieselbe Welt 2200 km vom Ursprung von zwei Ursprüngen | 0 Werte mehr als 0,01 verschieden |
| Wolken mit Körper: Anteil am Himmel gegen `cover` 0,15 / 0,35 / 0,6 / 0,95 | 0,18 / 0,45 / 0,73 / 0,92 |
| von der Sonne aus gesehen verdecken sie ihre Schatten | 9 % des offenen Landes liegen in einem Schatten, den keine verdeckt |
| senkrecht durch eine geschlossene Decke; von Bild zu Bild; von zwei Ursprüngen in 80 km | innen auf 1,2 % gleichmäßig; im Mittel 0,22 % (alle bis auf einen von 500 höchstens 6,5 %); 0,00 % |
| ausgeschaltet | Byte für Byte wie vorher; Voll = Basis exakt; im Browser (Chrome, WebGPU) ein Pixel von 57 600 um eine Stufe anders (Bild `air` der Galerie) |

344 Bilder mit der Sonne von −120° bis 90° und dem Auge von 0 bis 200 km: kein Wert, der keine Zahl ist. Ohne Luft sind alle 88 Bilder der Galerie (`--dump`, zwei Formate, beide Stufen) Byte für Byte die eines Programms von vor dieser Welle. Dass der Test etwas merkt: mit einer um ein Zwanzigstel falschen Skalenhöhe der Moleküle in der Engine schlagen fünf seiner Prüfungen an (der Himmel im Mittel 5,7 statt 0,34 % daneben).

**Kosten** auf der RTX 2070 SUPER in 1080p, GPU je Bild, mit und ohne Luft abwechselnd in Blöcken von 30 Bildern (game2, 17.12.2026; andere Programme liefen mit, darum auch das ruhigste Zehntel):

| | ohne Luft, Median | mit | Mehr (Median; ruhigstes Zehntel) |
| --- | --- | --- | --- |
| Stadt, das gespielte Skript (2106 Bilder), klar, Dunst am Fluss | 5,43 ms | 5,60 ms | 0,17; 0,15 ms |
| Übungsplatz, der Hof (halb Himmel), klar | 3,99 ms | 4,40 ms | 0,41; 0,37 ms |
| aus der Luft, klar | 3,73 ms | 3,92 ms | 0,19; 0,15 ms |
| der Hof im Nebel, mit Strahlen | 4,00 ms | 4,54 ms | 0,54; 0,55 ms |
| aus der Luft im Nebel | 3,46 ms | 3,80 ms | 0,34; 0,36 ms |

Himmel und Dunst allein kosten nichts Messbares (sie stecken in der Komposition), die Wolken je nach Anteil des Himmels bis 0,3 ms, Nebel bis 0,5 ms. Auf der CPU ist kein Unterschied zu messen. Das erste Bild mit Luft dauert 0,09 s länger (Tabellen, Rauschen).

**Nicht gebaut**: Schatten der Wolken im Dunst (Nacht, Regen und Wolken, durch die man fliegt, gibt es mit „Wolken mit Körper“); das Spiegelbild des Himmels auf glatten Flächen bleibt das `SkyLight`. **Nicht gesehen**: andere GPUs als die RTX 2070 SUPER und lavapipe, Telefone (gebaut für Android).

## Qualität nach der GPU (G7h)

**Was eine GPU sich leisten kann, nach dem, was sie über sich sagt** ([`quality.rs`](../lib/render3d/quality.rs)). Seit G5e3 wählt `Shadows::for_level` die Schatten nach der Stufe des Geräts; die HD 610 und die Iris Xe melden aber Stufe Voll und bekamen damit 4 × 2048, das Teuerste (Spiel 1, Welle 3: die HD 610 schaffte so in 1080p 36 bis 50 Bilder/s, mit 2 × 1024 und 75 % rund 60). Vom Nutzer angenommen (der Vorschlag aus Welle 3 von Spiel 1, gebaut in Welle 4): **die Schatten nach der Art der GPU, integrierte bekommen die billigeren; 75 % Auflösung als Vorgabe auf den schwächsten; in `render3d`, damit spätere Spiele es auch haben.**

- `GpuClass::of(&AdapterInfo)` (Art, Hersteller, Name; im Browser, der keine Art nennt, Hersteller und Architektur):

  | Klasse | Welche GPUs | Schatten | Auflösung |
  | --- | --- | --- | --- |
  | `High` | diskrete GPUs (`AdapterKind::Discrete`); im Browser alles, was nicht integriert heißt | `Shadows::for_level(Stufe)`: 4 × 2048 auf Voll, 2 × 1024 auf Basis | 100 % |
  | `Medium` | die übrigen integrierten (Intel Iris, Xe, Arc integriert, AMDs APUs, Apple, Telefone) und virtuelle; im Browser Apple, ARM, Qualcomm, Imagination, Samsung und Intel ab Generation 11 | 2 × 1024 (`Shadows::BASIS`) | 100 % |
  | `Low` | Intels HD und UHD Graphics (der Name enthält „HD Graphics“: Generation 9 bis 12 mit bis zu 32 Ausführungseinheiten, auch auf Intel-Macs); im Browser Intels `gen-7` bis `gen-9` | 2 × 1024 | 75 % |
  | `Software` | auf der CPU: `AdapterKind::Cpu` (llvmpipe, lavapipe, der Ersatzadapter des Browsers), dazu nach dem Namen SwiftShader, softpipe, WARP | 2 × 1024 | 75 % |

- `Quality::of(&device)` gibt Klasse, Schatten (`Option<Shadows>`, nie mehr als `Shadows::for_level` der Stufe des Geräts) und `scale`, die Breite und Höhe der Szene gegen die des Ziels (unter 1 zeichnet die App die Szene in ein kleineres Bild und streckt es, wie Spiel 1 mit seiner Einstellung „Auflösung“; `render3d` selbst streckt nichts). `Quality::for_adapter` und `for_class` sind dasselbe ohne Gerät.
- **Nichts ändert sich von selbst**: Keine Szene liest die Klasse; `Shadows::DEFAULT`, `BASIS` und `for_level` geben, was sie gaben. Eine App nimmt `Quality` für ihre „automatischen“ Einstellungen (Spiel 1: [GAME1.md](GAME1.md#einstellungen)), was der Spieler wählt, bleibt.
- **Warum nach dem Namen**: Die Art (integriert, diskret) trennt die HD 610 nicht von der Iris Xe, und die Stufe auch nicht (beide Voll). Die Namen der schwächsten sind auf jedem Weg dieselben: Vulkan unter Windows („Intel(R) UHD Graphics 615“), Mesa („Intel(R) HD Graphics 610 (KBL GT1)“), Metal auf Intel-Macs („Intel(R) UHD Graphics 630“, der Hersteller heißt dort „Apple“); Mesa nennt Tiger Lake „Intel(R) Xe Graphics“, Alder Lake und Meteor Lake „Intel(R) Graphics“. Gerätekennungen hätten eine Tabelle gebraucht, die mit jeder Generation wächst, und Metal und der Browser nennen keine.
- **Apple M2 ist `Medium`** (Metal meldet geteilten Speicher, also integriert) und bekommt damit 2 × 1024, obwohl er die vollen Schatten in 1080p mit 2,9 ms je Bild zeichnet: so entschieden (integrierte bekommen die billigeren); eine Ausnahme für Apple Silicon wäre eine Zeile in `GpuClass::of` ([Frage](GAME1.md#fragen-an-den-nutzer)).

Geprüft: `render3dtest --test quality` (ohne Gerät: jede Klasse auf beiden Stufen, die GPUs der Messungen mit ihren Namen auf jedem Weg, auch der Browser; mit Gerät: jeder Adapter, den diese Maschine sieht, mit seiner Klasse) und im Browser die Zeile `quality` von `tests/engine_web.mjs` (Stufe Basis: nie mehr als 2 × 1024). Gemessen mit Spiel 1 auf der RTX 2070 SUPER, der Iris Xe, der T500, der HD 610 und dem M2: [GAME1.md](GAME1.md#schwache-gpus-welle-4).

## Punkt- und Spotlichter (G5c)

**Eine Liste im Speicherpuffer** (`Scene::set_lights`, 64 Byte je Licht: Position relativ zum Ursprung und Reichweite, Farbe mal Intensität und Art, Achse, Kegel als Skala und Versatz des Kosinus), Gruppe 0, Bindung 6, nur der Fragment-Shader liest sie. Sie geht mit dem nächsten Bild hoch, wenn sie sich änderte, der Ursprung wanderte oder ein `prepare` sein Bild nicht erreichte; sonst kostet sie nichts (ein Bild ohne Änderung schickt weiter 496 Byte; seit G5d 688, der Uniform-Block der Ansicht wuchs). Der Fragment-Shader läuft für jedes Fragment über alle Lichter.

- **Abfall nach `KHR_lights_punctual`**: Intensität in Candela, `1 / d²`, mit Reichweite das Fenster `clamp(1 − (d / Reichweite)⁴, 0, 1)` (der Test: das Licht der Reichweite 4 ändert 3842 Pixel innerhalb, 0 außerhalb); Spot: `t = clamp(cos · Skala + Versatz, 0, 1)`, `t²`, mit `Skala = 1 / max(0,001, cos innen − cos außen)` und `Versatz = −cos außen · Skala`, beides auf der CPU in `f64` (kein Kosinus im Shader). Dieselbe BRDF wie die Sonne. Keine Schatten (offen).
- **Kosten je Licht** (unten): etwa 0,11 ms je Licht und Bild in der Messszene, auch wenn fast alle Fragmente außerhalb der Reichweiten liegen: Die Schleife lädt jedes Licht für jedes Fragment. **Gebaut ist keine Aufteilung in Cluster oder Kacheln**: Die Messung verlangt sie ab etwa acht Lichtern (acht kosten 0,75 ms, 64 schon 7,2 ms, 256 30 ms), aber sie ist ein eigener Baustein (ein Rechen-Shader, der die Lichter in Cluster des Sichtvolumens sortiert, Indexlisten je Cluster, der Fragment-Shader schlägt seinen Cluster nach) und blieb nicht im Rahmen dieser Stufe. Offener Punkt.
- **Aus glTF** ([GLTF.md](GLTF.md)): `render3d::gltf::upload` setzt Punkt- und Spotlichter an die Stelle ihres Knotens (Achse: dessen −z) in `Imported::lights`; gerichtete Lichter werden zu `Imported::suns` (Richtung zur Sonne, Grundlicht 0), mehr als eines ist eine Notiz (eine Szene hat eine Sonne).

## Umgebungslicht (G5c)

**Diffus über 9 sphärische Harmonische, spiegelnd über eine vorgefilterte Würfel-Textur mit Mip-Stufen je Rauheit**, beides mit der Tabelle der Split-Sum ([PBR](#pbr-g5c)) zusammengesetzt wie das gleichförmige Grundlicht: `spiegelnd · (f0 A + B) + diffus · c_diff · (1 − (f0 A + B))`, mal Verdeckung. `Renderer::set_environment` rechnet alles einmal auf der CPU in `f64`; `Scene::set_environment(Some(k))` nimmt es mal `k` statt `Sun::ambient` (None, die Vorgabe: das gleichförmige Grundlicht wie bisher; das Bild ist dann Pixel für Pixel dasselbe wie in einer Szene, die nie eine Umgebung hatte).

- **Quelle**: ein prozeduraler Himmel (`Sky`: Zenit, Horizont, Boden, ein weicher Schein um die Sonne mit cos⁸; überall glatt, keine Sonnenscheibe) oder sechs Seiten des Aufrufers (`Faces`: Zweierpotenz 4 bis 1024, RGBA `f32` linear, Seiten in der Reihenfolge von Vulkan; RGBE, Halbfloats und Ähnliches rechnet der Aufrufer um). Kein Download, keine Datei: Die Tests erzeugen ihre Umgebungen.
- **Diffus: 9 Koeffizienten im Uniform-Block der Lichter** (kein Texturplatz): die Projektion der Quelle (ein Himmel über 32 × 32 Punkte je Seite, Seiten über ihre Texel, nach Raumwinkel gewichtet und auf 4π normiert), mal den Faktoren der Kosinuskeule (π, 2π/3, π/4 nach Ramamoorthi und Hanrahan), geteilt durch π. Der Shader wertet ein Polynom in der Normalen aus, keine Textur, keine transzendente Funktion. Gemessen: 9 Koeffizienten geben die Bestrahlungsstärke des Himmels auf 1,7 % genau wieder (24 Normalen gegen das Integral).
- **Spiegelnd: eine `Rgba16Float`-Würfel-Textur**, Stufe 0 die Quelle (ein Himmel mit 64 × 64 je Seite), Stufe k die GGX-Faltung für Rauheit k / (Stufen − 1) mit N = V = R (128 Hammersley-Punkte je Texel; eine Seiten-Quelle wird auf der Stufe ihrer eigenen Kastenfilter-Kette gelesen, die der Raumwinkel des Punkts verlangt), **bis 4 × 4 herab**. Der Shader liest mit `textureSampleLevel` entlang der Spiegelung bei `roughness · (Stufen − 1)`. Gemessen: die Stufen 2,4 % neben einer Faltung mit 8192 Punkten (das Rauschen der 128 Punkte). Die Stufen enden bei 4 × 4, weil die breiteste Keule nicht weniger Texel braucht und weil eine 1 × 1-Seite beim nahtlosen Filtern nur aus Ecken besteht (zuerst gingen sie bis 1 × 1: der Test sah bei Rauheit 1 Abweichungen bis 6 Stufen, die Referenz kannte die Eckenregel von Vulkan nicht; mit Eckenregel und 4 × 4 bleibt die größte Abweichung 1).
- **Split-Sum mit der Tabelle**, nicht mit einer analytischen Näherung: dieselbe Tabelle wie das Grundlicht (Karis' Näherung lag 0,19 daneben). Für einen gleichförmigen Himmel ist die Split-Sum-Näherung genau (der Weiß-Ofen aus sechs weißen Seiten zeigt ein weißes Dielektrikum mit 1,0000).
- **Bindungen**: Die Würfel-Textur und ihr Sampler (linear, lineare Stufen) liegen in Gruppe 2 neben der Schattenkarte (Bindungen 2 und 3); vor dem ersten `set_environment` hält sie einen weißen 1 × 1-Würfel. Gruppe 2: 2 Texturen und 2 Sampler, Gruppe 1: 10 Texturen und 1 Sampler: zusammen 12 von 16 Texturen je Stufe. `lib/wgsl` und `lib/gpu` konnten `texture_cube`, `textureSampleLevel` auf Würfeln, Würfel-Texturen mit Stufen und ihr Hochladen schon.
- **Hochladen**: `Queue::write_texture` je Stufe, alle sechs Seiten auf einmal, `Undefined` → `Sampled`; die Übergabe danach trägt die Barriere der Uploads (Transfer → alle Befehle, `vk_dev.rs`). Eine neue Umgebung ist eine neue Textur; die alte geht, wenn die GPU fertig ist (Bilder in Flug lesen weiter die alte).
- **Zeit**: `set_environment(Sky)` 210 bis 340 ms im Testprogramm (Debug-Optionen der Bibliothek), vor allem die Faltung.

## Verdeckung (G5d)

**Zwei Phasen gegen eine Hi-Z-Pyramide, für die Kamera.** Phase 1 (`early` in `cull.wgsl`) nimmt, was Phase 2 des Bildes davor sichtbar fand und was im Sichtkegel liegt, und zeichnet es. Dann baut ein Rechen-Shader (`hiz.wgsl`) aus dem Tiefenpuffer eine Pyramide der kleinsten Tiefe (Reverse-Z: das Fernste). Phase 2 (`late`) prüft jede Instanz im Sichtkegel gegen sie, schreibt für jede ein Bit für das nächste Bild (verdeckt oder nicht) und nimmt in ihre Listen, was sichtbar ist und Phase 1 nicht gezeichnet hat; ein zweiter Durchgang zeichnet das. Normale und gespiegelte Listen, Voll, Basis und der Browser laufen durch denselben Code aus demselben WGSL. Die Schatten-Kaskaden haben keine Verdeckung (nicht verlangt; dort wäre die Pyramide eine je Kaskade).

| Schritt | Was geschieht |
| --- | --- |
| `early` | je Platz: Bit des Bildes davor gesetzt (verdeckt)? sonst Sichtkegel, dann in die Liste (die Listen der Kamera, `draws_buffer()`) |
| Durchgang der Phase 1 | Farbe und Tiefe mit `load` und `before` des Aufrufers, beide gespeichert; die Tiefe endet in `Layout::Sampled` |
| Pyramide | `Undefined → General` für alle Stufen; je Stufe ein Dispatch (8 × 8) und `General → Sampled` für diese Stufe |
| `late` | je Platz: Sichtkegel, dann der Test gegen die Pyramide; neu sichtbar: in die Listen der Phase 2 (`late_buffers()`); die Bits einer Arbeitsgruppe (256 Plätze, 8 Wörter) in Workgroup-Speicher gesammelt und nach der Barriere geschrieben |
| Durchgang der Phase 2 | `load: Keep`, Tiefe `Sampled → DepthTarget`, endet mit `store` und `after` des Aufrufers |

**Die Pyramide.** Stufe k (ab 1) hält das Minimum der Pixel `[x·2^k, (x+1)·2^k) × [y·2^k, (y+1)·2^k)`, am Bildrand abgeschnitten, also `⌈b/2^k⌉ × ⌈h/2^k⌉` Texel, bis 1 × 1. Sie liegt in einer quadratischen `R32Float`-Textur von 2^(Stufen−1) Texeln, Mip k−1 ist Stufe k: Mip-Stufen einer Textur halbieren mit Abrunden, die Stufen hier brauchen Aufrunden (1080 → 540 → 270 → 135 → 68 statt 67); was jenseits des Bildes liegt, liest niemand (1080p: 1024 × 1024, 11 Stufen, 5,6 MiB). Ein Texel nimmt die 2 × 2 darunter, bei ungerader Größe den Rand doppelt. Die halbe Auflösung als erste Stufe spart einen Durchgang über den ganzen Tiefenpuffer; ein Objekt kleiner als ein Pixel wird gegen Stufe 1 geprüft, das ist konservativ.

**Der Test.** Die Kugel einer Instanz (dieselbe wie im Sichtkegel, schon gegen das Runden von `f32` geweitet) wird noch einmal geweitet (×1,0001 plus 4 · 10⁻⁶ der größten Koordinate von Mittelpunkt und Auge) und im Raum der Kamera als Würfel um die Kugel projiziert: Die Grenzen in x/z und y/z sind Minimum und Maximum über die nahe und ferne Seite (`(c ± r) / (z ∓ r)`), ohne Wurzel und ohne Auslöschung, dafür etwas weiter als die genaue Projektion der Kugel. Das Rechteck in Pixeln wird auf jeder Seite um einen Pixel größer; die Stufe ist die erste, in der es höchstens 2 × 2 Texel trifft (`k = firstLeadingBit(Ausdehnung) + 1`, mindestens 1). Verdeckt ist die Instanz, wenn ihre nächste Tiefe (`zz + zw / (z − r)`) kleiner ist als das Minimum dieser Texel. Schneidet die Kugel die nahe Ebene, gilt sie als sichtbar. Die Skalen der Projektion stehen seit G5d im Uniform-Block der Ansicht (`proj`; mit `lod` für die Detailstufen 208 statt 176 Byte), Größe des Ziels und Zahl der Stufen kommen als Push-Werte.

**Nichts darf fehlen, auch nicht beim Sprung.** Phase 2 prüft immer gegen die Pyramide dieses Bildes, die nur aus Instanzen entsteht, die wirklich gezeichnet wurden; was sie verdeckt, ist im fertigen Bild verdeckt. Vom Bild davor bleibt nur, *welche* Instanzen Phase 1 zeichnet, und das ändert nur die Zeit. Deshalb fällt nichts zurück: Ein Kamerasprung macht Phase 1 nutzlos (sie zeichnet, was vorher sichtbar war und jetzt im Kegel liegt), die Pyramide ist dünn, Phase 2 zeichnet fast alles; ab dem nächsten Bild stimmen die Bits wieder. Eine neue Größe des Ziels ist eine neue Tiefenansicht und damit eine neue Pyramide. Ein neuer Ursprung, neue Kapazitäten und jedes Hochladen aller Plätze löschen alle Bits (alles gilt als gesehen, das erste Bild zeichnet alles im Kegel in Phase 1); eine geänderte Instanz (`scatter`) löscht ihr Bit, sie kommt also in Phase 1. Entschieden habe ich das „alles als sichtbar markieren“, nicht das Zurückfallen ohne Verdeckung: Es kostet ein Bild, in dem Phase 1 mehr zeichnet, und braucht keinen zweiten Weg.

**Phase 1 und die Pyramide des Bildes davor.** Verlangt war, dass Phase 1 gegen die Pyramide des Bildes davor prüft. Das tut sie mittelbar: Das Bit ist das Ergebnis dieses Tests, gerechnet in Phase 2 des Bildes davor, mit der Kamera und den Instanzen, zu denen die Pyramide gehört. Den Test zu Beginn des neuen Bildes zu wiederholen, gäbe mit derselben Kamera dasselbe; mit der neuen Kamera passte die Pyramide nicht mehr zu den Projektionen (sie wäre zu einer anderen Kamera gerastert, ein Reprojizieren ist nicht gebaut). Für die Richtigkeit ist es gleich, was Phase 1 zeichnet; die Pyramide hält dann weniger Verdecker.

**Bindungen und das Ziel.** Die Pyramide gehört zum Tiefenanhang: Der Renderer hält je Tiefenansicht, die er in den letzten 16 Aufzeichnungen sah, eine (eine Kette, die `record` mit `&self` verlängern kann, weil der Kodierer borgt, was er bindet; `Scene::prepare` mit `&mut` räumt auf). Erkannt wird die Ansicht an `TextureView::same` (neu in `lib/gpu`, additiv), ob sie lesbar ist, an `TextureView::usage` (dort jetzt öffentlich). Ohne `TextureUsage::SAMPLED` am Tiefenpuffer, ohne Culling (`set_culling(false)`) oder mit `set_occlusion(false)` bleibt es bei einem Durchgang wie in G5c. Der eigene Tiefenpuffer des Renderers (`set_size`) ist jetzt lesbar. Die Bindungen: `cull` hat in Gruppe 0 eine Bindung mehr (die Bits), `late` in Gruppe 1 die Pyramide als `texture_2d<f32>` (im Browser `unfilterable-float`); die Pyramide wird über `textureLoad` je Stufe gelesen und über eine `texture_storage_2d<r32float, write>` je Stufe geschrieben. Zwei Layouts für den Bau, weil der Browser einen Tiefen- von einem Float-Eingang im Layout unterscheidet.

**`draw_indexed_indirect_count` mit Zusammenschieben leerer Listen: nicht gebaut.** In der Messszene gibt es eine Liste; leere Listen kosten auf Voll im Multi-Draw einen leeren Befehl, auf Basis nur CPU (je Liste ein Befehl, wie bisher). Eine Messung, die das trägt, gab es nicht.

**Reihenfolge.** Mit zwei Phasen zeichnet die GPU Instanzen in anderer Reihenfolge. Fragmente gleicher Tiefe (genau gleiche, überlappende Flächen) entscheidet die Reihenfolge; die war schon vorher nicht fest (die Listen füllt ein `atomicAdd`).

**Barrieren** (selbst gegen die Zugriffe der Shader gelesen):

| Wo | Was davor | Was danach | Warum |
| --- | --- | --- | --- |
| Bits löschen (`fill_buffer`, nur wenn alle Plätze neu hochgehen oder der Puffer neu ist), danach eine Barriere, wenn auch `scatter` läuft | Kopie schreibt | Rechen-Shader liest und schreibt | `scatter` löscht die Bits geänderter Plätze mit `atomicAnd` (Lesen, Ändern, Schreiben). **Mutation**: ohne sie meldet die Validierung im Test `pixels` 10 Fehler (`READ_AFTER_WRITE`, „Shader stage COMPUTE reads VkBuffer … previously written by vkCmdFillBuffer“) |
| nach den Kopien (wie G5c, jetzt auch nach `COPY_READ`) | Kopie, `scatter` | Rechen-Shader, Vertex- und Fragment-Shader, Kopie | die Zeichenbefehle der Phase 2 aus der Vorlage; die Kopie für die Statistik liest sie, wenn Phase 2 nicht läuft |
| Ende des Durchgangs der Phase 1 (Tiefe `DepthTarget → Sampled`) | späte Fragment-Tests, Schreiben der Tiefe | Vertex-, Fragment-, Rechen-Shader, Lesen | `from_depth` liest den Tiefenpuffer (Lesen nach Schreiben). **Mutation**: mit `after: DepthTarget` meldet die Validierung 30 Fehler (`READ_AFTER_WRITE` „Shader stage COMPUTE reads VkImageView … written … by the attachment storeOp“, dazu falsche Layouts); die Bilder blieben richtig |
| Anfang des Baus (alle Stufen `Undefined → General`) | Farbausgabe, Kopie, Rechen-Shader (ohne Zugriff) | alle Befehle, Lesen und Schreiben | die Pyramide wird ganz neu geschrieben, der alte Inhalt darf gehen; die Rechen-Shader der Phase 2 des Bildes davor haben sie gelesen (Schreiben nach Lesen) |
| nach jeder Stufe (diese Stufe `General → Sampled`) | alle Befehle, Schreiben | Vertex-, Fragment-, Rechen-Shader, Lesen | die nächste Stufe liest sie, Phase 2 liest alle (Lesen nach Schreiben, und das Layout des Deskriptors). **Mutation**: ohne sie 30 Fehler (Layouts, `VUID-vkCmdDispatch-imageLayout-00344`); auf dieser GPU auch falsche Bilder (bis 112 Pixel anders, 8 sichtbare Instanzen fehlten) |
| Anfang des Durchgangs der Phase 2 (Tiefe `Sampled → DepthTarget`) | Shader (ohne Zugriff) | frühe und späte Fragment-Tests, Lesen und Schreiben | der Bau der Pyramide hat gelesen, der Tiefentest schreibt wieder (Schreiben nach Lesen) |
| Farbe zwischen den Durchgängen (`ColorTarget → ColorTarget`) | Farbausgabe, Schreiben | Farbausgabe, Lesen und Schreiben | zwei Durchgänge schreiben dasselbe Ziel |
| nach `late` | Rechen-Shader schreibt | indirekte Befehle, Vertex-Shader, Kopie | die Zeichenbefehle und Listen der Phase 2 vor ihrem Durchgang (und der Kopie für die Statistik). **Mutation**: ohne sie 10 Fehler (`READ_AFTER_WRITE`, „vkCmdDrawIndexedIndirect … VERTEX reads VkBuffer … written by vkCmdDispatch“), und auf dieser GPU falsche Bilder (bis 515 Pixel) |
| Bits zwischen Phase 1 und Phase 2 | Phase 1 liest | Phase 2 liest und schreibt | Schreiben nach Lesen: gedeckt durch die Barrieren dazwischen (nach den Kulls, die der Pyramide mit Quelle „alle Befehle“) |
| Bits zwischen den Bildern | Phase 2 schreibt | `scatter` und Phase 1 des nächsten Bildes | die Barriere am Anfang des Bildes (Rechen-Shader schreibt → Rechen-Shader). **Mutation** (Barriere am Anfang ohne Quelle): 0 Meldungen, auch mit sieben Bildern in Flug (`frames`). Der Grund steht seit Schritt 3 fest: Die Schicht (1.4.363) prüft nicht zwischen Übergaben, auch nicht auf einer Warteschlange (`gputest --test queues`, [GPU.md](GPU.md#rechen-warteschlange-g5d)); jedes Bild ist eine Übergabe. Gelesen: Die Kette aus der Barriere nach `late` (ihr Ziel schließt Kopien ein) und der Barriere nach den Kopien des nächsten Bildes deckt das Lesen der Phase 1 auch ohne sie; `scatter` liegt vor jener Barriere und braucht die am Anfang. Sie bleibt |

## Detailstufen (G5d)

**Ein Mesh bekommt Stufen, die der Aufrufer vorgibt**: `Renderer::set_lods(mesh, &[Lod])`, je Stufe ein anderes Mesh (oder `None`: gar nicht zeichnen) und eine Schwelle; die Schwellen fallen, höchstens `LODS_MAX` (8). Die Größe einer Instanz ist der Durchmesser ihrer Kugel über der Höhe der Ansicht, `r · fy / d` mit dem Abstand d zum Auge (nicht der Tiefe entlang der Blickrichtung: Ein Drehen der Kamera wechselt keine Stufe). Eine Instanz nimmt die letzte Stufe, deren Schwelle über ihrer Größe liegt. Gewählt wird in der Sichtbarkeit je Instanz, in allen Wegen (`main`, `early`, `late`), ohne einen Befehl mehr.

- **Listen**: Jede Stufe ist die Liste ihres Meshes, ihrer Seite und ihrer Klasse (gespiegelte Instanzen kommen in die gespiegelte Liste des Meshes der Stufe, MASK-Instanzen in seine MASK-Liste: Das Material bleibt das der Instanz). Eine Liste hat jetzt Platz für ihre eigenen Instanzen und für die der Meshes, die sie als Stufe nehmen (`ListInfo::room`); die Listen der Stufen legt `prepare` an. Der Puffer `list_first` hält je Liste 16 Byte (erster Platz, erste Stufe, Zahl der Stufen, seit den Listen je Alpha-Modus der Platz des Zeichenbefehls) und danach die Stufen (Schwelle, Liste); er geht mit dem Aufbau der Listen hoch.
- **Die Kugel**: Die Sichtbarkeit (Sichtkegel und Verdeckung) nimmt eine Kugel, die jede Stufe einschließt (`cull_sphere`: um den Mittelpunkt des Meshes, so groß, dass die Kugel jeder Stufe hineinpasst). Sonst könnte eine Stufe, die über ihr Mesh hinausreicht, falsch weggelassen werden. Ein `set_lods` lässt jede Szene beim nächsten Bild die Instanzen dieses Meshes neu hochladen (bis S32 alle).
- **Schatten nehmen die Wahl der Kamera** (Auge und `fy` der Kamera stehen im Uniform-Block jeder Ansicht, `lod`): Ein Schatten zeigt dasselbe Mesh wie sein Werfer; mit der Größe in der Kaskade wählte die ferne Kaskade gröbere Meshes, und die Kante von Schatten und Werfer passte nicht mehr zusammen (der Bias der Empfänger ist auf das Mesh selbst ausgelegt).
- **Keine Vereinfachung in der Bibliothek**: Der Aufrufer gibt die Meshes; `render3dtest` erzeugt sie (Kugeln mit weniger Segmenten). glTF bleibt, wie es ist (kein `MSFT_lod`).

**Kleine Objekte auslassen (contribution culling) passt auf denselben Weg**: eine Stufe ohne Mesh. Sie kostet nichts, wenn sie keiner setzt, und gilt wie jede Stufe auch für die Schatten. Für die fernen Schattenkaskaden habe ich zusätzlich eine eigene Grenze in Texeln der Kaskade gebaut und gemessen (eine Wegwerf-Änderung, `Shadows::min_size`): In der Messszene sind die Würfel in der fernsten Kaskade 10 bis 30 Texel groß. Bis 4 Texel ließ sie nichts aus (Tiefe der fernsten Kaskade 1,81 ms gleich), mit 10 Texeln 1,65 ms, mit 30 Texeln fiel alles weg. Ihre 1,8 ms kommen also von der Zahl der Werfer, nicht von winzigen Werfern; eine Grenze, die etwas spart, nähme sichtbare Schatten weg. Die Messung trägt es nicht, die Grenze ist wieder entfernt.

## Detailstufen überblenden (GAME2 Welle 4b)

**`Scene::set_lod_fade(band)`**: Eine Instanz, deren Größe im Band über der Schwelle einer Stufe liegt (`t ≤ Größe < t (1 + band)`),
wird mit beiden Stufen gezeichnet, die gröbere in den Zellen eines festen 8 × 8-Bayer-Musters unter ihrem Anteil
`q / 128 = (t (1 + band) − Größe) / (t band)`, die feinere in den übrigen; unter der Schwelle nur die gröbere, wie ohne Band.
So wächst der Anteil der gröberen Stufe mit dem Abstand stetig, statt an der Schwelle umzuspringen. 0 (die Vorgabe): kein Band,
jedes Bild wie vorher.

- **Wie es geht**: `cull.wgsl` (`fading`, `add_faded`) legt eine überblendende Instanz in die MASK-Listen der Meshes beider Stufen
  (die Stufeneinträge in `list_first` nennen sie in ihren bisher leeren Wörtern z und w) und schreibt in die oberen 8 Bit ihres
  Eintrags der sichtbaren Liste den Anteil (Bit 7 für die feinere Stufe); der Platz bleibt in den unteren 24 Bit. Die
  Vertex-Shader maskieren den Eintrag (`SLOT_BITS`) und geben die 8 Bit als flaches `fade` weiter; `fs_mask`, `fs_look_mask`
  und `fs_look_split_mask` verwerfen die Pixel der anderen Stufe (`faded`), zusammen mit dem Alpha-Test. Deckende Instanzen
  bleiben in ihren deckenden Listen ohne `discard`, nur wer gerade überblendet, geht durch eine MASK-Pipeline. `prepare` legt
  die MASK-Listen der Stufen mit Platz für alle an, die überblenden können (`fit_lists`).
- **Die Kaskaden** überblenden nicht: Ihr Block hat kein Band, sie nehmen die Stufe der Kamera wie bisher (der Schatten springt
  an der Schwelle, die Instanz nicht).
- **Grenzen**: nicht für durchsichtige Materialien, die Waffe vor der Kamera und Szenen mit 2^24 Plätzen oder mehr (sie springen
  an der Schwelle). Mit FXAA bleibt das Muster in der Überblendung sichtbar (Rasterpunkte über wenige Bilder); TAA würde es
  über die Bilder mitteln.
- **Geprüft**: `render3dtest --test fade` (142 Prüfungen auf Voll und Basis): zwei Platten an einem Ort (feinere links, gröbere
  rechts, rot und grün über eine Textur) gegen das Muster auf der CPU Pixel für Pixel über, in und unter dem Band, die Einträge
  der sichtbaren Listen (Platz, Byte des Anteils, MASK-Liste), beide Phasen der Verdeckung und die einfache Sichtbarkeit,
  gespiegelt, MASK, die Kaskaden ohne einen überblendeten Eintrag, ein Flug, in dem der Anteil der gröberen Platte nie fällt;
  ein Band ohne Stufen ändert kein Pixel. Die Galerie in sieben Formaten, die Bilder der Teststraße und der Cartoon-Bogen
  bleiben Byte für Byte gleich.

## Werfer der Schatten (GAME2 Welle 4b)

**`Scene::set_shadow_casters(true)`**: Die Kaskaden lassen Werfer aus, deren Schatten nichts treffen kann, was die Kamera
sieht. Ein Werfer bei P schattet einen Punkt R nur von R + t L aus (t ≥ 0, L zur Sonne); er liegt also in der Ansicht der
Kamera, entlang L zur Sonne gezogen. Diese Hülle sind höchstens 12 Ebenen (`shadow::caster_planes`): jede Seite der Ansicht
(die vier Seiten, die nahe Ebene, die ferne, wenn es eine gibt), deren Normale nicht gegen L zeigt, und für jedes Paar aus
einer, die gegen L zeigt (a), und einer, die es nicht tut (b), die positive Kombination (b·L) a + (−a·L) b, die parallel zu L
liegt. Sie gilt für die Hülle, ob die beiden Seiten eine Kante teilen oder nicht (eine positive Kombination gültiger
Ungleichungen), und ist entlang ihrer gemeinsamen Kanten genau. Die Kugel eines Werfers wächst um die Reichweite der Filter
seiner Kaskade (Versatz entlang der Normale, PCF, die Suche der weichen Schatten: 8 Texel plus `max_texels`), dann
`in_view` in `cull.wgsl` gegen die Ebenen (`lodx.z` ihre Zahl, `lodx.w` die Reichweite).

- **Genau**: Was ausgelassen wird, schattet kein Pixel; das Bild bleibt dasselbe. Die Ebenen stehen hinter dem Block der Kaskade
  in ihrem Uniform-Puffer (jeder Ansicht 432 statt 240 Byte, `CASCADE_VIEW_BYTES`); die Kamera und die Kaskaden ohne den Test
  laden weiter nur ihre 240 Byte hoch (`UploadInfo` unverändert).
- **Geprüft**: `render3dtest --test casters`: eine Stadt aus Kästen, fünf Kameras (eine orthografisch), vier Sonnen (hoch, flach
  von der Seite, von hinten, von vorn), der 3 × 3-Filter und weiche Schatten, am Ursprung und bei 1e6: 80 Bilder Byte für Byte
  wie ohne den Test, die Kaskaden zeichnen 78 % der Werfer; ein kleiner Kasten knapp neben der Ansicht bleibt durch die
  Reichweite der Filter. Bruchtest: die Ansicht von der Sonne weg gezogen ändert 32 von 80 Bildern.
- **Gemessen** (der Markt, `--vergleich`): in den Ansichten der Straßen und Häuser 0,1 bis 0,4 ms weniger Schatten, auf dem
  offenen Markt kaum (dort sieht die Kamera weit). Eine Prüfung gegen die Tiefe der Kamera (Werfer, deren gezogene Kugel hinter
  allem liegt, was die Kamera sieht) spräche in einer Stadt mehr aus, braucht aber einen Tiefen-Vorpass vor den Kaskaden: nicht
  gebaut (Frage in GAME2.md).

## Bäume ohne sichtbare Stufen (GAME2, der Landstrich)

Drei Dinge, die zusammen dafür sorgen, dass an einem Baum nichts springt, während man näher kommt.

- **Karten, die einzeln gehen** (`Leaves::cards`, `draw.wgsl` `leaf_card`): Das Laub ist ein Mesh aus Karten von vier eigenen Ecken. Ihr u sagt neben dem Ort in der Textur, wie tief die Karte hängt und welche Ecke es
  ist, ihr v, wann sie an der Reihe ist (0 bis 63). Der Vertex-Shader rechnet aus der Größe der Karte auf dem Bildschirm (Diagonale mal Skalierung mal fy durch Abstand) den Anteil, der noch da ist
  (`CARD_FULL`, `CARD_LEAST`); jede Karte schrumpft um ihre eigene Mitte, wenn sie dran ist, die übrigen wachsen mit Anteil hoch −`CARD_GROW`: Die Krone bleibt gleich voll. Alles folgt stetig aus dem Abstand. Eine
  gröbere Stufe (`add_mesh_level`) lässt nur Karten weg, die dort, wo sie beginnt, schon ganz geschrumpft sind. Der Schalter ist eine Konstante der Pipeline (`LEAF_CARDS`, nur MASK und beidseitig), alle anderen
  Pipelines sind, wie sie waren.
- **Ein eigenes Band je Mesh** (`set_lod_band`, in Sechzehnteln, bis 1,9): Das Überblenden der Detailstufen gilt für die Instanzen dieses Meshes, auch wenn die Szene keins hat (`set_lod_fade` 0). Bits 22 bis 26 der
  Liste, das breitere Band von Szene und Mesh gilt.
- **Tiefe Impostoren** (`add_impostor_deep`, `draw.wgsl` `impostor_deep`): Der Alpha-Kanal der Normalen ist die Tiefe des Bilds. Der Strahl des Pixels geht vom Viereck weiter, bis er trifft, was das Bild dort zeigt: Die
  vier Bilder um die Blickrichtung treffen sich am selben Blatt (vorher verwischten sie, was mehr als ein paar Dezimeter vor oder hinter der Mitte liegt), gesehen aus dem wirklichen Abstand. Beleuchtet wird der Ort des
  Blatts, nicht das Viereck. `bake_fine` tastet feiner ab und füllt Farbe, Normale und Tiefe neben der Krone aus gröberen Mitteln. Ab 550 bis 850 m liegt ein tiefes Impostor in der Tiefe um seinen Radius vor seiner
  Mitte: Ein Gelände, dessen grobe Stufen so hoch sind wie die Kronen darauf, schnitte sonst von oben gesehen die untere Hälfte ab. Holz im Bild (nicht grüner als rot) lässt kein Licht durch.
- **Licht**: Eine Krone aus Karten beschattet sich selbst. Wo keine Kaskade hinreicht, gilt dafür ein Mittel (`CROWN_LIT`), und der Übergang dahin geht über die halbe letzte Kaskade; vorher wurde ein Baum an ihrem Rand auf
  einmal heller. Für die fernen Schatten werden Blätter 9 m weiter zur Sonne nachgesehen (`CROWN_OUT`): Ein Baum, der einen fernen Schatten wirft, steht nicht in seinem eigenen.
- **Geprüft**: `game2 --test baeume`: was die Karten sagen, wie voll eine Krone mit weniger Karten ist, Modell gegen Bild an neun Bäumen aus je drei Richtungen (Helligkeit, Farbe, Deckung), Waldstücke gegen ihre Bäume;
  `game2 --landstrich-bilder … --baumfilm` verfolgt einzelne Bäume Bild für Bild.

## Fenster mit Räumen (GAME2, die Häuser des Landstrichs)

Ein Fenster ist ein Viereck in der Wand. Was dahinter zu sehen ist, rechnet der Fragment-Shader (`look.wgsl`, `room_seen`): Der Blick geht durch die Scheibe in einen Kasten aus Wänden, Boden und
Decke und trifft dort auf Bilder. Kein Dreieck, kein Schatten, kein Speicher je Raum, und jeder Raum ist anders.

- **Die Tafel** (`MaterialDesc::material.base_color_texture`): `cells` Fenster, jedes eine Zelle: Rahmen und Sprossen, mit ihrem Alpha multipliziert; Alpha 0 ist Glas. Die Normalentextur gibt dem Rahmen
  seine Kanten. Das Glas liegt 5 cm hinter der Vorderseite des Rahmens: Schräg gesehen zeigt eine Sprosse ihre Seite.
- **Die Räume** (`Rooms::inside`): 8 × 8 Kacheln, mit Alpha multipliziert. Zeile 0: was hinter der Scheibe hängt; 1 und 2: Wände von Wohnungen und anderen Räumen; 3 und 6: was in ihnen steht; 4 und 5: Wände und
  Auslagen von sechs Arten Läden.
- **Was ein Fenster ist, sagen seine Ecken**: die ganzen Zahlen in uv plus 1 seine Breite und Höhe in Sechzehnteln eines Meters (`Rooms::metres`), die Länge der Normalen seine Nummer (`Rooms::code`: ein Samen, die Art des
  Raums, ob eine Lampe brennt, welches Tuch hängt). Beides ist an allen Ecken gleich und kommt darum unverändert im Fragment an.
- **Licht**: Der Tag fällt durch das Fenster, je tiefer im Raum, desto weniger; scheint die Sonne auf die Wand, liegt ihr Fleck auf Boden oder Wand dahinter, mit dem Schatten der mittleren Sprosse. Tuch hinter der Scheibe
  wird von außen beschienen. Läden haben auch am Tag Licht. `Material::emissive` ist, was eine Lampe abends gibt: eine Kugel unter der Decke, warm, in jedem Raum etwas anders hell.
- **Spiegelung** (`pane_mirror`): Häuser gegenüber als Zeile von Giebeln um den Horizont, darüber Himmel und die Wolken aus deren Karte. Jeder Flügel hängt ein wenig schief und zeigt ein anderes Stück davon.
- **Die Listen**: Fenster sind von der Alpha-Klasse MASK (es fällt nichts weg). So stehen sie in eigenen Listen mit eigener Pipeline (`WINDOWS`), und weder Wände noch Laub zahlen für einen Shader, der einen ganzen
  Raum enthält. Gemessen: Dieselben Fenster im Shader aller undurchsichtigen Dinge kosteten jeden Bildpunkt der Wände und Straßen mit.
- **`Rooms::storeys`**: dasselbe Fenster in einem Bild ganzer Geschosse für die Ferne: undurchsichtig, die Scheiben dunkel mit dem Himmel darin, kein Raum. Was in `emissive_texture` steht, leuchtet abends.
- Nur in Szenen mit Himmelslicht (`set_sky_light`); auf dem alten Weg (`draw.wgsl`) ist das Glas schwarz.
- Geprüft von `render3dtest --test rooms` (`roomtest.rs`): Familie gegen einzelne Netze, Rahmen, Raum mit und ohne Lampe, Alterung, Ablehnungen.

**Familien** (`Renderer::add_material_family`): Eine Stadt besteht aus zwei Dutzend Werkstoffen, und jedes Stück von ihr war ein Netz je Werkstoff. Eine Familie sind bis zu 31 undurchsichtige Werkstoffe hintereinander in der
Tabelle; ein Netz darf aus allen sein. Zu welchem ein Dreieck gehört, sagt die Länge seiner Normalen, 4 hoch k (`family_normal(k)`); auf gerundeten Flächen darf sie zwischen den Ecken auf ein Drittel schrumpfen. Die Instanz
bekommt die erste Nummer. Ein Quadrat der Stadt ist damit eine Zeichnung statt fünfzehn und darf viermal kleiner sein, was Kamera und Schattenkaskaden mehr aussortieren lässt.

**Alterung** (`Detail::weather`): was Jahre hinterlassen, über die Welt gelegt statt über uv: Es läuft von Wand zu Wand und Dach zu Dach weiter, ist in jeder Stufe eines Netzes gleich
(eine Textur, 25,6 m je Kachel). Rot: hellere und dunklere Flecken; Grün: Bahnen, die herunterlaufen; Blau: wo Moos wächst (auf allem, was nach oben sieht, nach Norden, −z, mehr); Alpha: Flechten. `strength` in Siebteln. Es
blendet nicht mit der Entfernung aus: Von weitem bleibt das Mittel seiner Mips. `Look::place` ist der Ursprung der Szene modulo 1024 m, damit nichts springt, wenn der Ursprung wandert.

## Impostoren (GAME2 Welle 4b)

**`render3d::impostor::bake(&teile, frames, size)`** rechnet auf der CPU Bilder eines Objekts aus `frames × frames` Richtungen der
oberen Halbkugel (hemi-oktaedrisch: der Punkt p des Quadrats −1 ..= 1 ist die Richtung (a, 1 − |a| − |b|, b) normiert mit
a = (p.x + p.y)/2, b = (p.x − p.y)/2): je Richtung eine orthografische Ansicht der Kugel um die Teile, 2 × 2 Abtastungen je
Texel, Texturen (nächstgelegen) und MASK-Löcher der Teile, zwei Atlanten: Albedo (sRGB, Alpha die Deckung) und Normalen im
Bezug der Teile; leere Texel erben die Farbe ihres Nachbarn (der bilineare Filter holt an einer Kante kein Schwarz).
**`Renderer::add_impostor(&bake)`** macht daraus ein Mesh: die zwei Atlanten als Texturen, ein Viereck, dessen vier Ecken statt
einer Fläche das Impostor tragen (Mitte und Radius der Kugel, die Ecke, die Zahl der Bilder, die Texturwörter). Es ist ein
Mesh wie jedes: Instanzen, Detailstufen (die letzte Stufe einer Krone), das Überblenden. Seine Listen sind MASK-Listen in
eigenen Läufen (`ListInfo`, `Run::imp`), gezeichnet mit eigenen Pipelines ohne Culling.

- **Zeichnen** (`draw.wgsl`): `vs_impostor` dreht das Viereck um die Mitte der Instanz zum Auge (orthografisch gegen die
  Blickrichtung), Radius mal Skalierung; die Fragment-Shader nehmen die vier Bilder um die Richtung von der Mitte zum Auge (im
  Bezug der Instanz), projizieren den Punkt des Pixels in jedes, mischen sie bilinear, verwerfen, was nicht gedeckt ist (und
  im Überblenden die Pixel der anderen Stufe), und schattieren die Albedo mit der Normale des Atlas durch dieselbe Funktion
  wie jedes Mesh (`shade`, `look_shade`; das Material der Instanz gibt die Antwort aufs Licht, matt). `fs_impostor` für den
  alten Weg, `fs_look_impostor` und `fs_look_split_impostor` für die Wege des Bildes von Stil 1. Die Kaskaden drehen es zur
  Sonne und nehmen die Bilder um ihre Richtung (`vs_impostor_shadow`, `fs_impostor_shadow`): der Schatten hat den Umriss des
  Objekts von der Sonne aus.
- **Geprüft**: `render3dtest --test impostor` (33 Prüfungen auf Voll und Basis) gegen das Objekt (eine Kugel, ein Kasten mit
  Löchern, ein Pfosten) als Meshes in render3d: entlang von sechs Bildern die Deckung bis auf ihre Kanten gleich (ein Texel
  des Atlas ist dort 3,6 Pixel), die Farben 0,4 bis 3,2 Stufen auseinander; zwischen den Bildern, gedreht und skaliert, 82
  bis 92 % gemeinsame Deckung und Licht und Schatten auf derselben Seite; der Schatten auf dem Boden 97 % der Fläche des
  Objekts; das Überblenden vom Objekt in sein Impostor; der Weg mit Himmelslicht, weichen Schatten, HDR und Verdeckung; zweimal
  gebacken dieselben Bytes; die Konventionen gegen Formeln des Tests; was `add_impostor` verweigert.
- **Getönt** (GAME2, Geländewelle): `add_impostor_tinted` nimmt die Farben der Bilder mit der Grundfarbe des Materials der Instanz mal
  (`add_impostor` lässt sie, wie sie gebacken sind). So hat eine Krone nah und fern dieselben Grüntöne, mit einem Paar Atlanten für alle.
- **Vorgerechnet** (GAME2, Geländewelle): Das Teure an `add_impostor` ist das Verpacken der Atlanten in BC7. `ImpostorBake::levels(bc7)`
  rechnet die Stufen ohne Renderer, also auf jedem Thread, `add_impostor_ready` lädt sie nur noch hoch. Das Bild ist dasselbe (geprüft).
- **Ein Objekt aus Teilen** (ein Baum: Stamm, Äste, Laub, Blätter je ein Mesh): Das Impostor ist die letzte Stufe eines
  Teils (der Krone), die anderen Teile enden dort in keiner Stufe. Die Größe, nach der render3d eine Stufe wählt, ist die der
  Kugel, die alle Stufen eines Meshes umfasst (`Renderer::cull_sphere`); die Kugel der Krone umfasst ihr Impostor und ist
  größer als die Krone. Die Schwellen der anderen Teile müssen aus diesen Kugeln kommen (Schwelle × Kugel des Teils / Kugel
  der Krone), sonst verschwinden Stamm und Blätter vor dem Wechsel oder die Krone vor ihnen (`modeltool --park` zeigte
  beides, bevor es so rechnete); etwas später als die Krone (×0,92), so überlappen sich die Teile mit dem Impostor statt
  eine Lücke zu lassen.
- **Grenzen**: Bilder aus Richtungen unter dem Horizont gibt es nicht (der Blick von unten nimmt den Horizont); keine Parallaxe
  aus der Tiefe (das Alpha des Normalen-Atlas trägt sie, die Shader lesen sie nicht); zwischen den Bildern mischen sich vier
  Umrisse (etwas weich). Gebackene Atlanten werden erzeugt, nicht eingecheckt.

## Zweite Warteschlange (G5d)

`lib/gpu` hat seit G5d eine Rechen-Warteschlange, nur auf Wunsch (`DeviceOptions::compute_queue`,
[GPU.md](GPU.md#rechen-warteschlange-g5d)). **render3d benutzt sie nicht**: Die Messung zeigt keinen klaren Gewinn.

- **Was danebenlaufen könnte.** Die Sichtbarkeit der Kaskaden (0,19 ms) braucht der Tiefen-Durchgang desselben Bildes,
  und der Hauptdurchgang braucht die Schattenkarte; neben ihr läge nur die Sichtbarkeit der Kamera (0,04 ms). Neben dem
  Zeichnen des laufenden Bildes liefe nur Arbeit des *nächsten* Bildes, mit doppelt gepufferten Listen oder
  Instanzdaten: `scatter` der Änderungen für das nächste Bild (bei 100 000 Änderungen je Bild 1,5 ms GPU) oder die
  Sichtbarkeit der Kaskaden des nächsten Bildes.
- **Gemessen** (`render3dtest --bench 1000000 --async-work N --async-on compute|main`; `compute` fordert die
  Rechen-Warteschlange an, `--compute-queue 1` auch ohne Arbeit daneben): neben jedem Bild läuft der
  echte `scatter`-Shader mit N Änderungen in eine zweite Kopie der Instanzdaten, auf der Rechen-Warteschlange oder
  nach dem Bild auf der des Geräts; gemessen wird der Bildabstand auf der GPU (Tabelle unter
  [Messwerte G5d](#g5d-verdeckung-detailstufen-zweite-warteschlange)). Ohne Schatten (Bild 0,57 ms) versteckt die
  Rechen-Warteschlange nichts: 100 000 Änderungen kosten nach dem Bild 1,57 ms mehr, daneben 1,62 ms (die GPU teilt
  sich zwischen beiden auf, der Bau der Pyramide dauert dann 1,6 statt 0,045 ms). Mit vier Kaskaden (Bild 3,83 ms)
  versteckt sie rund die Hälfte (5,43 gegen 4,70 ms, die Läufe streuen von 4,32 bis 5,01), mit 10 000 Änderungen
  0,04 von 0,13 ms. Das wäre der Gewinn, wenn render3d die Instanzdaten doppelt hielte (bei 1 Mio. Plätzen 84 MB
  mehr) und jede Änderung in beide Kopien schriebe; bei 10 000 Änderungen je Bild ist aber die CPU der Engpass
  (rund 5 ms je Bild), und große Änderungsmengen gehören in einen eigenen Rechen-Shader zum Bewegen (nicht gebaut).
  Kein klarer Gewinn: render3d bleibt bei einer Warteschlange.
- **Concurrent sharing kostet hier nichts Messbares**: dieselbe Szene mit Rechen-Warteschlange (Puffer concurrent) und mit
  `jfgui_GPU_COMPUTE=0` (exklusiv): 0,551 gegen 0,550 ms GPU je Bild. Gemessen nur auf der NVIDIA; weil andere GPUs
  (AMD) dafür Kompression aufgeben könnten und render3d die Warteschlange nicht nutzt, legt `lib/gpu` sie seit dem
  Review nur auf Wunsch an.

## WebGPU

Es läuft dasselbe WGSL, `lib/gpu` macht `var<immediate>` zu einem Uniform-Block ([GPU.md](GPU.md#ausgabe-im-browser)). Das Bündel läuft in einem Worker und kann nicht warten: `Scene::wait_slot` wartet dort nicht, das ist in Ordnung, weil `writeBuffer` in der Reihenfolge der Warteschlange liegt.

| Grenze | Was daraus folgt |
| --- | --- |
| Speicherpuffer im Vertex-Shader: nur lesend | so gebaut: `cull` schreibt, `draw` liest über ein zweites Layout |
| Speicherpuffer je Stufe (mindestens 8) | `cull` 5, `scatter` 4, `draw` 3 im Vertex-, 1 im Fragment-Shader |
| Speicherpuffer im Vertex-Shader im Kompatibilitätsmodus (kann 0 sein) | geht nicht; ein Rückweg über Vertex-Puffer ist nicht gebaut |
| Bindungsgröße (mindestens 128 MiB, `gpu.js` verlangt, was der Adapter kann; hier 2047 MiB) | `Renderer::max_instances`: Bindung / 64 Byte, höchstens das, was ein Dispatch erreicht (hier 16,7 Mio.) |
| `indirect-first-instance` optional | wird nicht gebraucht |
| kein Multi-Draw | je Liste ein Zeichenbefehl |
| Zeitstempel fehlen | keine GPU-Zeiten im Browser |
| `writeBuffer` in Vielfachen von 4 Byte | 16-Bit-Indizes werden auf eine gerade Anzahl aufgefüllt |
| abgetastete Texturen und Sampler je Stufe (mindestens 16) | Gruppe 1: 10 Arrays und 1 Sampler; Gruppe 2 (G5c): die Schattenkarte und ihr Vergleichs-Sampler |
| eine Textur nicht als Anhang und gebunden im selben Durchgang | die Schattenkarte in einer Gruppe, die der Tiefen-Durchgang nicht bindet |
| kein `binding_array` im Kern (und keins in `lib/wgsl`) | ein Array je Klasse und Farbraum, im Shader gewählt |
| Kopien zwischen Puffer und Textur: Zeilen in Vielfachen von 256 Byte | das Wachsen eines Arrays richtet jede Stufe so aus |
| `rgba8unorm-srgb` ist keine Speicher-Textur | Mip-Stufen auf der CPU |

## sRGB (G5e2)

render3d rechnet in linearem Licht und schreibt am Ende des Fragment-Shaders die Farbe. Ein sRGB-Ziel (`Rgba8Srgb`, `Bgra8Srgb`) kodiert sie in der Hardware; ein 8-Bit-Ziel ohne sRGB nahm sie bis G5e1 roh, das Bild war zu dunkel. Solche Ziele sind häufig: die Swapchain eines Fensters (`Bgra8Unorm`, so `render3dtest --test window`) und die Ansicht der UI (`ui::GPU_VIEW_FORMAT`, ebenfalls `Bgra8Unorm`, damit der Framebuffer die Bytes ohne Umweg bekommt).

**Was gebaut ist** (Entscheidung des Nutzers vom 09.11.2026): Ist das Farbformat des Renderers ein 8-Bit-Unorm-Format ohne sRGB (`Rgba8Unorm`, `Bgra8Unorm`, `Rg8Unorm`, `R8Unorm`), kodiert der Fragment-Shader des Hauptdurchgangs nach sRGB, nach der Definition (IEC 61966-2-1: unter 0,0031308 mal 12,92, darüber 1,055 · v^(1/2,4) − 0,055, nach dem Klemmen auf 0 bis 1), nicht als Gamma 2,2. Gesteuert über eine Pipeline-Konstante (`@id(0) override ENCODE_SRGB` in `draw.wgsl`, gesetzt nur für `fs` und `fs_mask`): ein Shader, auf Vulkan dasselbe SPIR-V, im Browser dasselbe WGSL; Pipelines für andere Formate bekommen die Konstante nicht und sind die von vorher. Auch die Löschfarbe ist lineares Licht: `record` kodiert sie für solche Ziele auf der CPU (in `f64`), wie die Hardware es bei einem sRGB-Ziel tut. sRGB-Formate kodiert weiter die Hardware, Float-Formate (`Rgba16Float`, `Rgba32Float`) bleiben linear, 10-Bit-Formate (`Rgb10a2Unorm`) ebenfalls (die Regel nennt 8 Bit; offen).

**Abschalten:** `RendererDesc::encode_srgb = false` lässt ein 8-Bit-Ziel linear, wie vor G5e2. Dafür gibt es das Feld: Die Vergleiche mit dem Strahlenwerfer (alle Tests außer `srgb`, `window` und den Ansichten von `uigputest`) prüfen Licht in linearen Stufen auf ±1, und in sRGB-Stufen ist eine Stufe bei hellen Farben 2,3 lineare Stufen breit: Die Tests behalten ihre Schärfe, indem sie linear bleiben (`linear_desc` in `common.rs`); dazu kommen Programme, die ein 8-Bit-Zwischenbild selbst weiterverarbeiten. `RendererDesc` ist dafür `#[non_exhaustive]` geworden: `RendererDesc::new(format)`, dann Felder setzen (`render3dtest`: `frames_desc`, `linear_desc`). `RendererDesc::encodes_srgb()` sagt, ob die Shader kodieren; `Renderer::desc()` gibt die Beschreibung zurück.

**Tests** (`render3dtest --test srgb`, Voll und Basis, RTX 2070 SUPER): die zehn Bilder der Galerie (G5a bis G5d, mit Texturen in sRGB und linear, PBR, Schatten, Lichtern, Umgebung, Verdeckung)

| Vergleich | Ergebnis (je Stufe, 576 000 Pixel) |
| --- | --- |
| `Rgba8Unorm` (der Shader kodiert) gegen dasselbe Bild in `Rgba32Float`, auf der CPU nach der Definition kodiert | größte Abweichung 1; 14 877 Pixel um 1 (2,6 %), keins um 2 |
| `Bgra8Unorm` gegen `Rgba8Unorm` | 0 Pixel anders |
| `Rgba8Srgb` (die Hardware kodiert) gegen den Shader | größte Abweichung 1; 25 485 Pixel um 1 (4,4 %) |
| `encode_srgb = false` gegen das Float-Bild gerundet | größte Abweichung 1; 18 237 Pixel um 1 (die Hardware rundet beim Schreiben ins 8-Bit-Ziel nicht immer wie die CPU) |
| fünf Formen über einem Boden aus drei Richtungen (die Szene der Ansichten) gegen den Strahlenwerfer in sRGB-Stufen (`RefScene::srgb`) | 0 falsch, größte Abweichung 1 |
| die Löschfarbe (0,2; 0,4; 0,6) | (124, 170, 203), die sRGB-Stufen |

`window`: das dargestellte Bild (`Bgra8Unorm`) gegen dasselbe Bild offscreen 0 Pixel anders, gegen das Float-Bild auf der CPU kodiert größte Abweichung 1 (1921 Pixel um 1). Die Ansichten von `uigputest` vergleichen mit dem Strahlenwerfer in sRGB-Stufen (0 falsch, größte Abweichung 1).

**Was sich nicht ändert, vorher gegen nachher** (`render3dtest --dump DIR --format F [--linear]`, je Stufe die zehn Bilder, vor der Änderung geschrieben): `Rgba8Srgb`, `Rgba16Float`, `Rgba32Float` und `Rgba8Unorm`/`Bgra8Unorm` mit `encode_srgb = false`: 0 von je 1 152 000 Pixeln anders, Byte für Byte. Im Browser (`engine_web.mjs --save`, drei Bündel, Chrome 156): die Galerie im sRGB-Ziel (`srgb_NAME`) und die linearen Bilder 0 von 3 110 400 Pixeln anders. `Rgba8Unorm` mit Kodieren: jedes Pixel anders, wie es soll.

**Im Browser** (`engine_web.mjs`, Chrome 156 kopflos, drei Bündel): die Galerie mit dem Kodieren des Shaders (`enc_NAME`) gegen Vulkan in einem von 57 600 Pixeln um 1 (`gltf`, `pbr`, `occl`), sonst 0; gegen dasselbe Bild in `Rgba32Float` im Browser auf der CPU kodiert größte Abweichung 1; im sRGB-Ziel (`srgb_NAME`) gegen Vulkan 0 Pixel anders.

## In der Oberfläche (G5e1)

Eine Szene als Teil einer jfgui-Oberfläche, neben Widgets, unter Popups und Tooltips, in einem gewöhnlichen Fenster: `ui.gpu_view` ([GPU.md, 3D-Ansicht](GPU.md#3d-ansicht-g5e1); dort auch, wie die Ansicht ins Bild kommt, was sie kostet und was ohne GPU geschieht). `lib/ui` kennt render3d nicht und hängt nicht davon ab: Die Verbindung ist ein `ui::GpuContent` in der App, der `Renderer` und `Scene` hält, rund 40 Zeilen. So sieht sie aus (getestet als `View3d` in [`apps/uigputest/view.rs`](../apps/uigputest/view.rs)):

```rust
struct Ansicht { r: Option<render3d::Renderer>, s: Option<render3d::Scene>, kamera: render3d::Camera }

impl ui::GpuContent for Ansicht {
    // das erste Gerät, oder ein neues nach einem verlorenen: alles auf ihm neu bauen
    fn attach(&mut self, dev: &gpu::Device) -> gpu::Result<()> {
        let mut r = render3d::Renderer::new(dev, &render3d::RendererDesc::new(ui::GPU_VIEW_FORMAT))?;
        // ... Meshes, Texturen, Materialien
        let mut s = render3d::Scene::new(&r)?;
        // ... Instanzen, Sonne, Lichter; Schatten nach der Stufe des Geräts, das die Ansicht bekam (G5e3)
        s.set_shadows(Some(&render3d::Shadows::for_level(dev.level())))?;
        (self.r, self.s) = (Some(r), Some(s));
        Ok(())
    }
    // das Gerät geht: was darauf lag, fallen lassen
    fn detach(&mut self) {
        (self.s, self.r) = (None, None);
    }
    fn draw<'a>(&'a mut self, e: &mut gpu::CommandEncoder<'a>, target: gpu::ColorAttachment<'a>, (w, h): (u32, u32)) -> gpu::Result<()> {
        self.kamera.aspect = w as f64 / h as f64;
        if let (Some(r), Some(s)) = (self.r.as_mut(), self.s.as_mut()) {
            r.set_size(w, h)?;                     // der Tiefenpuffer folgt der Ansicht
            s.set_camera(&self.kamera);
            s.prepare(r)?;
        }
        let me: &'a Self = self;
        let (Some(r), Some(s)) = (&me.r, &me.s) else { return Err(gpu::GpuError::Invalid("nicht angebunden")) };
        r.record(e, s, gpu::ColorAttachment { clear: [0.1, 0.1, 0.12, 1.0], ..target }, None)
    }
    fn submitted(&mut self, id: gpu::SubmitId) {
        if let Some(s) = &mut self.s { s.submitted(id) }
    }
}

// im Bild der App: ein neues `ver`, wenn Szene oder Kamera sich ändern; die Eingabe wie bei ui.canvas
let inp = ui.gpu_view(ID, &self.ansicht, self.ver).clone();
```

- **Das Ziel** hat `ui::GPU_VIEW_FORMAT` (`Bgra8Unorm`), der Renderer entsteht mit diesem Format. Seit G5e2 kodiert render3d dafür nach sRGB ([sRGB](#srgb-g5e2)), die Ansicht zeigt also dieselben Farben wie ein sRGB-Ziel; bis G5e1 war sie zu dunkel.
- **Der Durchgang** beginnt in `target.before` und endet in `target.after` (lib/ui setzt beide: `Sampled`, beim ersten Bild `Undefined`). Mit Verdeckung teilt `record` ihn in zwei Durchgänge, Phase 1 mit `before`, Phase 2 mit `after`; render3d muss nichts weiter wissen. Lädt der Inhalt anders (`load`, `clear`), überschreibt er nur diese Felder.
- **Ein neues Gerät** (Treiberreset, `Ui::gpu_test_lose`, ein Wechsel vom eigenen Gerät zu dem der UI-Ausgabe): `detach`, dann `attach` auf dem neuen; der Renderer wird neu gebaut, das nächste Bild folgt von selbst. Bis dahin zeigt die Ansicht ihr letztes zurückgelesenes Bild. Geprüft im Test `viewlose`: 2 Anbindungen, dasselbe Bild auf dem neuen Gerät (0 Pixel anders als offscreen).
- **Stufe**: Mit `AF_GPU_3D` legt die UI ihr Gerät auf Stufe Voll an (ein Multi-Draw je Seite und Klasse); ohne den Wunsch läuft dieselbe Ansicht auf dem Basis-Gerät der UI (ein indirekter Aufruf je Liste), geprüft im Test `viewbasis`. Welche Stufe ein Inhalt bekam, sagt `dev.level()` in `attach`; Schatten danach wählt `Shadows::for_level` (G5e3: auf Basis 2 Kaskaden zu 1024, [Entscheidung](#g5e2-schatten-auf-basis-schwache-gpus)).
- **Eine Szene je Ansicht.** Zwei Ansichten mit zwei Inhalten teilen das Gerät (Test `views2`); zwei Ansichten mit *einem* Inhalt hieße `attach` zweimal auf demselben Inhalt: nicht vorgesehen.

## Pflanzen (GAME2 Engine-Welle 1)

**`Scene::set_plants(&[PlantKind])`**: Heide, Gras und Blumen als Felder auf dem [Gelände](#gelände-g7j) der Szene. Die GPU setzt sie in jedem Bild um die
Kamera, immer dieselben an denselben Orten; nah stehen alle, weiter weg immer weniger, die letzten in der Farbe des Bodens. Sie biegen sich im Wind.

```rust
let mut heide = render3d::PlantKind::new(vec![render3d::PlantLevel::new(&[(polster, stoff), (rispen, stoff)], 11.0),   // bis 11 m
                                              render3d::PlantLevel::new(&[(polster_grob, stoff)], 0.0)], 0.48);          // danach; 0,48 m hoch
(heide.spacing, heide.full, heide.reach) = (2.2, 65.0, 320.0);      // Meter zwischen zwei Orten; bis hier alle, bis hier überhaupt welche
(heide.layers, heide.from, heide.to) = ([1.0, 0.0, 0.0, 0.0], 0.22, 0.48);   // auf der ersten Schicht des Geländes
scene.set_plants(&[heide])?;
scene.set_plant_mask(Some(&render3d::PlantMask::new(min, 1.0, breite, hoehe, &proben)))?;   // [wie dicht, wie flach] je Meter
scene.set_wind([3.2, 1.6]);                                          // m/s; die Uhr der Szene (set_time) bewegt sie
scene.update_plant_mask([x, z], [w, h], &neue)?;                     // gegraben, überfahren
```

- **Ein Gitter, kein Streuen.** Eine Art hat ein Gitter über die ganze Welt, ein Ort je `spacing` Meter. Alles an einer Pflanze folgt aus einem Hash
  ihres Orts (ganze Zahlen): ob sie wächst, wo in ihrem Feld sie steht, Drehung, Größe, Farbe. Es gibt keine Liste und keinen Zustand; nach einer
  Reise stehen dieselben Pflanzen Bit für Bit wieder da.
- **Ausdünnen nach Rang.** Von je 2 × 2 Orten gehört einer (der Hash sagt, welcher) auch zum nächstgröberen Gitter, von je vieren davon wieder einer.
  Wie oft ein Ort gewählt wurde, ist sein Rang c; seine Pflanze verschwindet zwischen D · 2^c und D · 2^(c + 1) (D: `full`), jede in einer eigenen
  Entfernung, und schrumpft davor in den Boden. Was bleibt, wird bis `grow`-mal so groß. Weit weg sieht der Shader nur das grobe Gitter an: die Arbeit
  für jede Verdoppelung der Entfernung ist dieselbe, und es hängt nichts an der Blickrichtung oder am Bild davor: nichts springt. Dieselbe Idee
  trägt das Ausdünnen in „Procedural Grass in Ghost of Tsushima" (Wohllaib, GDC 2021) und die Kacheln von Jahrmann und Wimmer („Responsive Real-Time Grass
  Rendering for General 3D Scenes", I3D 2017); das Gitter mit Rang ist von hier.
- **Wer was rechnet.** Die CPU teilt das Land um die Kamera in Quadrate von 8 × 8 Orten (ein Viererbaum: fern große Quadrate auf dem groben Gitter),
  läßt weg, was außerhalb der Ansicht oder über der Reichweite liegt, und gibt der GPU rund tausend davon. `cs_plants` geht für jeden Ort die Regeln durch
  (Reichweite, Maske, Flecken aus Rauschen, Schicht und Steigung des Bodens, Ansicht, Tiefenpyramide) und schreibt 64 Byte je Pflanze in die Liste ihrer
  Detailstufe; `cs_plants_end` macht daraus indirekte Zeichenbefehle. Die Höhe kommt aus den Texturen des Geländes mit seinem Morph: Pflanzen stehen auf
  der Fläche, die gezeichnet wird.
- **Detailstufen** (bis vier, je bis zwei Teile) gehen in einem Band von 12 % vor ihrem Ende ineinander über (das Muster der
  [Überblendung](#detailstufen-überblenden-game2-welle-4b)), jede Pflanze in einer eigenen Entfernung.
- **Wind**: Böen ziehen als Rauschen mit dem Wind über das Land; `cs_plants` rechnet die Biegung am Ort für dieses und das letzte Bild, der Vertex-Shader
  biegt (oben mehr als unten, dazu ein Flattern je Halm) und gibt beide Orte weiter: die Bewegung für die [zeitliche Kantenglättung](#zeitliche-kantenglättung-game2-welle-5).
  Was sich auf dem Schirm um weniger als 0,12 Pixel bewegt, gilt als still: die Ferne kommt so zur Ruhe wie das Land.
- **Vor dem Auge**: `near` (m, 0: nie) lässt eine hohe Art dicht vor der Kamera zurückweichen, bei `near` ist sie weg, beim Doppelten ganz da: Schilf ist höher als ein Mensch.
- **Höhenband**: `heights = [von, bis]` lässt eine Art nur zwischen zwei Höhen der Welt wachsen (Vorgabe: überall), an beiden Enden auf einem Zehntel (höchstens 25 cm) dünner: Schilf im Flachwasser und am nassen Rand. (Mit einem harten Rand kamen und gingen dort Pflanzen: Der Boden unter ihnen rückt mit den Stufen des Geländes um Millimeter.)
- **Niedergefahren**: Der zweite Wert der Maske legt sie hin. Nah fragt jede Ecke die Maske selbst: eine Spur von einem halben Meter geht durch ein
  Polster von zwei Metern, dunkler und flach.
- **Licht**: weiche Blätter (Licht kommt auch von hinten durch, `through`), unten dunkler (`foot`), die Normalen zum Boden hin gedreht (`soft`), und mit der
  Entfernung immer mehr die mittlere Farbe des Bodens unter ihnen, mit der eigenen Farbe des Landes dort (`ground`; die Mittel kommen aus der letzten Stufe der Texturen, dunkler um das, was die Normalenkarte des Bodens nimmt: ihr Mittel ist kürzer als 1, weil seine Flächen vom Licht weg kippen; ohne das standen die letzten Polster als helle Striche auf dem Boden). Die Sonne kommt aus
  einer Abfrage der Kaskade je Ecke, jenseits davon aus den [fernen Schatten](#ferne-schatten-game2-engine-welle-1) (einmal je Pflanze), ebenso der Schatten der Wolken.
- **Ihre Schatten** fallen nur in die ersten zwei Kaskaden und nur von Teilen ohne Löcher (`shadow`: welche Stufe wirft): auf der Heide 1,4 ms mit allen,
  0,25 ms so.
- **Der Durchgang**: nach dem Gelände und allen Instanzen, ein eigener, hinter der zweiten Phase der Verdeckung: so prüft jede Pflanze gegen die fertige
  Pyramide. Durchsichtiges kommt danach. Die Pipelines macht der Renderer mit den ersten Pflanzen; eine Szene ohne läuft durch die alten Befehle, Byte für
  Byte dasselbe Bild.
- **Qualität**: `Quality::plants` (High 1, Medium 0,6, Low 0,4, Software 0) mal `full` und `reach` (`Scene::set_plant_share`).

### Beete (GAME2, der Landstrich)

Eine Art mit `rows` (`PlantRows`) steht nicht auf dem Gitter der Welt, sondern in den **Beeten** der Szene (`Scene::set_plant_beds`), in denen ihre Frucht wächst: Felder als konvexe Vielecke mit der Richtung ihrer Saat. Jedes Beet hat sein
eigenes Gitter, gedreht wie die Reihen: `spacing` Meter von Pflanze zu Pflanze, `across` von Reihe zu Reihe, `loose` sagt, wie weit eine neben ihrem Platz steht.

- **Bis genau an die Linie**: Der Shader prüft jeden Fuß gegen die Kanten des Vielecks, nicht gegen Kacheln; am Rand lehnen einige nach außen. `lanes` lässt die Fahrgassen frei. Was über dem Feld liegt (Weg, Wald, Teich),
  sagt die Bodenkarte: `plant_map` mittelt zwischen den vier Texeln um den Ort, wie viel dort von dieser Art wächst, und die Grenze liegt bei der Hälfte. So ist auch der Rand einer Wiese eine Linie und keine Treppe.
- **Breiter statt höher** (`broad`: die halbe Breite des Modells): Wo eine Frucht mit der Entfernung ausdünnt, werden die übrigen so viel breiter, wie weniger da sind; von oben bleibt das Feld geschlossen. Neben einer Kante reichen sie
  nur bis an sie. Aus steilem Blick enden sie früher: Dort zeigt die Karte dasselbe.
- **Farbe** (`toned`): Eine Pflanze nimmt die Farbe der Bodenkarte über rund zwei Meter um sich, ihre Textur sagt nur, was heller und dunkler ist. Nah und fern haben so von selbst dieselbe Farbe.
- **Gegen die Sonne** leuchten breite Arten (Ähren, Blüten; `through`), wie es ein Kornfeld am Morgen tut.
- **Erst die Pflanzen, dann das Licht des Bodens**: Wo sie ihn schließen (mindestens 48 Quadrate breiter Arten im Blick, eine Bodenkarte, keine Löcher), gibt das Gelände in Phase 1 nur seine Tiefe, ein
  Hunderttausendstel ferner, als es ist; gezeichnet wird es nach den Pflanzen, nur wo man es sieht (`hdr.rs`, `late`). Unter einem Kornfeld spart das 0,8 ms, das Bild bleibt gleich (`--test region`).
- **Schatten** breiter Arten dünnen doppelt so früh aus wie sie selbst (`SHADOW_FULL`): halb so nah, dafür breiter, so dicht wie vorher.
- **Kosten**: Die CPU sucht nur in den Beeten in Reichweite; dieselben Beete in anderer Reihenfolge geben dieselben Pflanzen, Bit für Bit.

**Geprüft** (`render3dtest --test plants`, auf Voll und Basis): alle Pflanzen von drei Arten gegen eine Referenz auf der CPU (das Gitter, die Regeln, der Boden über Strahlen
in das Referenznetz des Geländes, die Ansicht): fünf Kameras, mit Maske, nach einem geänderten Rechteck, mit halber Reichweite, bis zum Ende des Geländes: keine fehlt,
keine zuviel, Höhe auf 0,01 mm; nach einer Reise dieselben 1467 Bit für Bit; in einem Flug von 5 cm je Bild ändert sich keine Größe um mehr als 0,06; die Biegung des
letzten Bildes ist die, die es hatte; mit und ohne Verdeckung dasselbe Bild; ohne Pflanzen wie vorher Byte für Byte; was verweigert wird.
Bruchtests: fehlt die Barriere zwischen `cs_plants_end` und dem Zeichnen, meldet die Validierung fünf Fehler.

**Gemessen** (RTX 2070 SUPER, 1600 × 900, die Heide von Spiel 2 am Boden: sieben Arten, 1150 Quadrate, Platz für 114 000 Pflanzen): setzen 0,03 ms, zeichnen 2,0 ms, ihre Schatten
0,25 ms; die CPU 0,27 ms je Bild. Dazu [GAME2.md](GAME2.md#engine-welle-1-land-und-pflanzen-stand-17122026).

**Nicht gebaut**: Kronen der Bäume im Wind (es ginge an alle Wörter von `draw.wgsl` und bräuchte ihre Bewegung im Bewegungsbild), Pflanzen ohne Gelände
(auf Meshes, also in der Stadt), einzelne Halme als Kurven, Schatten der Pflanzen in fernen Kaskaden, Pflanzen mit einer orthografischen Kamera gemessen.

## Ferne Schatten (GAME2 Engine-Welle 1)

**`Scene::set_far_shadows(Some(&FarShadows::new(tiefste, hoechste)))`** und **`Renderer::set_far_caster(mesh, true)`**: Hügel, Wälder und Häuser werfen den
Schatten der Sonne, so weit man sieht (Vorgabe: 2 km nach jeder Seite), jenseits der letzten Kaskade. Das Gelände wirft von selbst, Meshes nur, wenn sie es
sollen: was feststeht.

- **Gewählt: Karten der Schattenhöhe.** Das Land mit allem, was darauf steht, von oben gesehen, ist ein Bild aus Höhen. Ein Strahl zur Sonne steigt über
  dem Boden um tan(Sonnenhöhe) je Meter, also liegt ein Ort p im Schatten bis zur Höhe H(p) = max über t von oben(p + t L) − t · tan(Sonnenhöhe). Diese
  eine Zahl je Texel (dazu, wie weit weg der Werfer steht: der Halbschatten) genügt für jeden Punkt über p: Boden, Wand, Dach, Baum. Gerechnet wird H
  durch Verdoppeln: aus dem Besten der ersten 2^k Schritte zur Sonne das der ersten 2^(k + 1); nach zehn kleinen Durchgängen sind 1024 Schritte gesehen. Verwandt:
  Schattenhöhen entlang von Linien zur Sonne (Timonen und Westerholm, „Scalable Height Field Self-Shadowing", Eurographics 2010), Höhenfelder in Stufen (Snyder und
  Nowrouzezahrai, „Fast Soft Self-Shadowing on Dynamic Height Fields", EGSR 2008); das Verdoppeln ist von hier.
- **Warum nicht eine fünfte Kaskade**: Sie ginge durch dieselbe Ansicht wie die anderen, müsste also mit der Kamera mit und bei jedem Tausch einer nahen Zelle
  neu, mit Texeln von 4 m und der Tiefe eines ganzen Kilometers (bei 12° Sonne streifend: Streifen). **Warum nicht nur Horizontkarten** (Max 1988; Sloan und Cohen 2000):
  Sie gelten für jede Sonne, aber nur für Punkte auf dem Boden, und brauchen ein Bild je Himmelsrichtung. Hier steht die Sonne fast immer still, und Wände und
  Kronen sollen den Schatten auch bekommen.
- **Zwei Karten** zu 1024² Texeln: eine nahe mit 1 m, eine weite mit 4 m je Texel, beide in Ringen von je zwei Ebenen eines Arrays (`Rg16Float`): eine wird gelesen,
  die andere gemacht, dann tauschen sie. Über den Rand der nahen geht die Rechnung in der weiten weiter (der Hügel draußen wirft herein).
- **Selten neu, in Teilen.** Eine Karte entsteht neu, wenn die Kamera ein Achtel der Karte gegangen ist (nah 128 m), die Sonne sich um 0,15° bewegt hat oder ein Werfer
  kam, ging oder sich um mehr als 0,4 Texel bewegte (die Szene merkt es selbst; `invalidate_far_shadows(min, max)` für alles andere). Die Sicht von oben in einem
  Bild, dann zwei Durchgänge je Bild: rund sieben Bilder für eine Karte. Nur beim ersten Mal jede in einem Bild. Die Texel liegen fest auf der Welt: eine neue Karte
  sagt über denselben Ort dasselbe, darum flimmert nichts, wenn die Kamera geht oder sich dreht.
- **Im Bild**: eine Funktion, `far_shadow(ort, normale, nah)` in `look.wgsl`, an einer Stelle (`look_shade`, für Gelände, Meshes und Impostoren): Was die letzte Kaskade an ihrem
  Rand ausblendet, übernimmt sie, ohne Naht. 3 × 3 Texel unter einem glatten Fenster, jeder gegen die Höhe des Punkts in seiner eigenen Ebene; die Breite des Übergangs wächst
  mit der Entfernung des Werfers (`sun_angle`). Ein Punkt an einer Wand schaut anderthalb Texel vor ihr nach, ein Impostor (dessen Punkte in der Mitte der
  Krone liegen) um seinen Radius zur Sonne hin. `bias` und `bias_far`: um wie viel ein Punkt darunter liegen darf (fern ist das Land gröber gezeichnet als beim Machen).
- **Der Boden unter einer Krone**: Von oben sieht man nicht darunter. Ein Baum wirft in der Ferne, was eine volle Säule würfe. Ab 60 m fällt es nicht auf.
- **Gestreamte Welten**: Werfen sollen die Platzhalter, die immer da sind (`CellScene::set_far_casters`); ob an ihrer Stelle gerade das echte Stück steht, ändert die Karten
  nicht. `Horizon` lässt sie dafür in der Szene, auch wo keine Ansicht sie zeichnet.
- **Bindungen**: Gruppe 2, Bindung 8 (die Karten) und 10 (`FarMap`, 64 Byte). Ohne ferne Schatten steht dort eine Größe von 0, und das Bild ist Byte für Byte das alte.
  Speicher mit ihnen 28 MB auf der GPU (1024: vier Ebenen, ein Tiefenbild, zwei Zwischenbilder). Zwei Szenen eines Renderers teilen sich die Karten und machen sie
  bei jedem Wechsel neu.
- **Qualität**: `Quality::far_shadows` (High 1024, Medium 512 mit doppelten Texeln, Low und Software keine): `FarShadows::for_quality`.

**Geprüft** (`render3dtest --test farshadow`, Voll und Basis): Hügel und Kästen gegen einen Strahl zur Sonne von jedem Punkt, von oben und entlang des Lands, beide Karten,
Sonne 12° bis 26° hoch, und mit Kaskaden davor: 4000 Punkte je Bild, 0 falsch (was näher als ein paar Texel an einer Schattenkante liegt, zählt nicht); die Karten bleiben, wenn die
Kamera 20 m geht und sich dreht, anderes sich bewegt, ein Werfer um 20 cm; um einen anderen Ort neu gemacht sagen sie dasselbe; ein Werfer geht und kommt, die Sonne bewegt
sich; zwei Szenen eines Renderers; ohne sie wie vorher Byte für Byte. Bruchtest: 15 % zu viel Höhe je Schritt macht 30 von 3588 Punkten falsch.

**Gemessen** (RTX 2070 SUPER): im Bild 0,2 ms auf der Heide in 1600 × 900 (dort liegt fast alles jenseits der Kaskaden), 0,07 ms in den Straßen der Stadt in 1920 × 1080; beide
Karten neu zusammen 1,0 ms, verteilt auf neun Bilder, das teuerste 0,5 ms (die Sicht von oben mit 45 000 Bäumen); die CPU unter 0,1 ms.

**Nicht gebaut**: Schatten bewegter Dinge jenseits der Kaskaden, Licht unter Kronen hindurch, ein Überblenden zwischen alter und neuer Karte (bei einer Sonne, die sichtbar wandert).

## Rauch, Staub, Feuer (Engine-Welle 1)

Die Partikel aus G7f sind weiche Scheiben in einer Farbe: Ein Feuerball daraus ist eine leuchtende Kugel, eine Nebelwand eine Reihe von Ballen, und wo eine Scheibe eine Wand trifft, steht eine Kante. **Ein Emitter mit `Emitter::puff = Some(Puff)`** zeigt stattdessen Bälle aus Rauch, Staub, Dampf oder Feuer: erzeugte Bildfolgen über ihr Leben, beleuchtet von Sonne (mit ihren Schatten), Himmel und Lichtern der Szene, mit Wind, Wirbeln und Boden, weich an jeder Fläche ([`smoke.rs`](../lib/render3d/smoke.rs), [`smoke.wgsl`](../lib/render3d/smoke.wgsl)). **[Fertige Effekte](#fertige-effekte)** setzen daraus zusammen, was ein Spiel braucht. Ein Emitter ohne `puff` zeichnet wie bisher, mit denselben Pipelines und denselben Worten; eine Szene ohne einen `puff` hat nichts von alledem (Galerie, 88 Bilder auf beiden Stufen: Byte für Byte die von vorher).

```rust
let q = render3d::Quality::of(&dev);
scene.set_particles(4096)?;
scene.set_wind([1.5, 0.3]);
let mut fx = Effects::new(&mut scene, q.smoke.as_ref(), &[Effect::Chimney, Effect::Explosion])?;   // None: die alten Scheiben
let mut kamin = Source::new(Effect::Chimney);
// je Bild
scene.set_time(t);
fx.run(&mut scene, &mut kamin, &Dose::new(schornstein), dt)?;
if knall { fx.once(&mut scene, Effect::Explosion, &Dose::new(ort).sized(1.5).over_ground(boden))?; }
let mut lichter = fx.frame(&mut scene, dt, auge, 8)?;       // was brennt, leuchtet: höchstens 8
```

- **API**: `Puff { sheet, glow, cool, grow, fade, thin, turn, upright, wind, swirl, shade, through }` (`Puff::new(Sheet)`), `Sheet::{Smoke, Wisp, Dust, Fire, Blast, Spray}`, `Scene::emit_as(id, &Emission)` (`emit` mit mehr dazu: entlang eines Wegs und über eine Zeit geboren, mitgetragen, größer, dünner, anders gefärbt, mit dem Boden darunter), `Scene::set_smoke(Option<&SmokeDetail>)`, `Quality::smoke`; zum Testen `smoke_buffers()`, `smoke_origin()`, `smoke_epoch()`, `Renderer::smoke_sheets()`, `render3d::smoke::place`. Eine Streifen-Form (`ParticleShape::Streak`) mit `puff` ist ein Funke oder Splitter, der hinter dem Rauch vor ihm liegt.
- **Die Bilder sind keine Dateien.** Beim ersten Emitter einer Art rechnet die GPU sie ([`smoke_sheet.rs`](../lib/render3d/smoke_sheet.rs), [`smoke_sheet.wgsl`](../lib/render3d/smoke_sheet.wgsl)): ein Würfel Rauschen, eine Strömung (ein Wirbelring und die Rotation eines Rauschfelds nach Bridson, Hourihan und Nordenstam, 2007: ohne Quellen, also ohne Klumpen), je Bild ein kleines Volumen von Dichte und Wärme, das die Strömung verzogen hat, laufende Summen in sechs Richtungen. Daraus je Pixel die Deckung, das Licht von rechts, oben, hinten, links, unten und vorn, die Wärme und die Bewegung zum nächsten Bild. Sechs Arten, zwei Spielarten je Art, 16 Bilder von 128²: 37,7 MB für alle, 12 ms CPU und 125 ms mit der GPU (das erste Mal nach dem Einbau 362 ms: der Treiber übersetzt die Shader); ein Spiel nimmt nur die Arten seiner Effekte (Spiel 2 in der Stadt drei). Dateien wären größer als alles andere der Szene, aus fremder Hand oder vorher gebacken; ein echtes Volumen je Wolke (Raymarching) kostet je Wolke mehr als hier alle zusammen.
- **Überblenden mit Bewegung**: Ein Ball steht zwischen zwei Bildern seiner Folge; beide werden entlang ihrer Bewegung zum Zeitpunkt dazwischen getragen und dann gemischt. Ohne das sieht man bei 16 Bildern das Überblenden zweier Standbilder.
- **Licht von sechs Seiten**: Die Sonne trifft einen Ball aus einer Richtung seines eigenen Achsenkreuzes, und das Bild sagt, wie viel davon an jedem Pixel ankommt: dunkle Kerne, helle Ränder, je nach Stand der Sonne. Ihr Schatten kommt an vier Ecken aus den Kaskaden, das Himmelslicht und bis zu 24 Punkt- und Spotlichter als Anteil je Seite; gegen die Sonne kommt Licht hindurch (`through`), und Bälle auf der Schattenseite ihrer Wolke sind dunkler (`shade`). Was viel Licht zurückwirft, streut es viele Male: Die Schattenseite von weißem Rauch ist nicht dunkel. Feuer leuchtet aus seiner Wärme (kühlere Stellen röter) und kühlt zu Rauch ab (`cool`).
- **Bewegung in geschlossener Form** wie in G7f, mit mehr darin: der Widerstand zieht zum Wind der Szene (`v' = −k (v − w) + g`), ein Wirbel aus fünf Wellen, jede quer zu ihrer Richtung (sie drücken nichts zusammen; was nacheinander geboren ist, geht fast denselben Weg, also kringelt sich die Fahne), und der Boden als glattes Maximum: Staub sinkt nicht ein, er läuft an ihm entlang. Kein Zustand auf der GPU, keine Abhängigkeit von der Bildrate.
- **Weich an Flächen**, auf allen Wegen: Der Shader liest die Tiefe und rechnet, wie viel vom Ball zwischen der nahen Ebene und der Fläche liegt; seine Deckung folgt dem Gesetz von Beer und Lambert über diesen Teil. Steht das Auge im Ball, ist er kein Bild von außen mehr, sondern ein Schleier über der ganzen Sicht.
- **Eine Schicht in halber Auflösung** (Cantlay, GPU Gems 3, Kapitel 23), in zwei Bildern: Licht und Deckung; Bewegung und Entfernung. Die Entfernungen nehmen im Schachbrett die nächste und die fernste von vier Pixeln; beim Hochrechnen zählen von den vier Texeln um einen Pixel die mit seiner Entfernung (Kopf u. a., 2007), also bleibt die Kante eines Mastes vor Rauch scharf. **Die Grenze gegen das Übermalen**: Der Rechen-Shader summiert, wie oft die großen Bälle das Bild bedecken; über `SmokeDetail::cover` gehen sie reihum und die übrigen werden dichter. Gemessen (RTX 2070 SUPER, 1080p, Spiel 2): mitten in acht Nebelwolken kostet die Schicht in voller Größe 1,50 ms, in halber 0,48 ms.
- **Mit der zeitlichen Kantenglättung** kommt die Schicht vor ihr ins Bild und bringt die Bewegung des Rauchs mit (auch die der Dinge vor ihm, an ihren Kanten): Ziehender Rauch schmiert nicht und lässt nichts zurück. Streifen kommen danach: Ein Funke, der ein Bild lang an einer Stelle steht, zählte in einem Mittel aus 64 Bildern nur ein Vierundsechzigstel (so ging es dem Mündungsfeuer bisher). Mit FXAA oder ohne geht alles ins Ziel, bevor geglättet wird.
- **Durch die Luft**: `fs_puff` und `fs_spark` enden mit `air_over` ([Luft](#luft-engine-welle-1)): Rauch, Feuer und Leuchtspuren verblassen im Dunst und im Nebel. Der Schatten der Wolken fällt nicht auf sie.
- **Braucht**: einen Tiefenanhang mit `TextureUsage::SAMPLED` und `Renderer::set_size`. Im Raum der Waffe gibt es keine Bälle.

| `Quality` | Bilder | Schicht | Übermalen | Teilchen der Effekte |
| --- | --- | --- | --- | --- |
| `High` | 128², 16 | halb | 16 mal | 100 % |
| `Medium` | 64², 16 | halb | 8 mal | 70 % |
| `Low` | 64², 12 | halb | 4 mal | 45 % |
| `Software` | keine: die Scheiben aus G7f | | | 60 % |

### Fertige Effekte

[`effects.rs`](../lib/render3d/effects.rs): 27 Effekte, jeder aus wenigen Werten (`Dose`: wo, wohin, wie groß, wie stark, wie viel Rauch, welche Farbe, welcher Boden), mit einem Licht, wo es brennt. `Effects::run` lässt eine Quelle (`Source`) weiterlaufen, `once` löst etwas aus, `frame` gibt die Lichter des Bildes, die am Auge am meisten zählen.

- **Dauernd**: `Chimney` (dünner Rauch eines Schornsteins), `Fire` (Flammen, Glut, schwarzer Rauch), `Smoke`, `Steam`, `Dust` (hinter Rädern und Ketten), `Exhaust`, `Spray` (Wasser), `Screen` (eine Nebelwolke), `Trail` (die Fahne eines Flugkörpers, entlang seines Wegs), `Jet` (sein Triebwerk), `Wash` (Staub unter einem Rotor), `Flare` (eine Stichflamme), `Pyre` (die dicke schwarze Säule über einem Wrack), `Wake` (die Wolke, die hinter einem Fahrzeug stehen bleibt), `Wall` (die Wolke einer Nebelwand: sie zieht mit und reißt, wenn ihre Quelle nachlässt).
- **Einmal**: `Explosion` (Blitz, Feuerball, der zu dunklem Rauch abkühlt, Staubring, Stücke mit Rauchfahnen, Licht), `Muzzle` (Mündungsfeuer und Rauch), `Shot` (ein Maschinengewehr), `Earth` (ein Einschlag im Boden), `Steel` (auf Stahl), `Blow` (aufgewirbelter Boden), `Chip` (eine Kugel in Stein oder Erde), `Pall` (was ein Knall zehn Sekunden lang in der Luft stehen lässt), `Fume` (der Rauch, der vor einem Geschütz hängt).
- **Am Wasser** (GAME2, der Fluss): `Splash` (einmal: Wassersäule und Tropfen, wo etwas einschlägt), `Churn` (dauernd: was Räder, Ketten und Rümpfe aufwerfen), `Mist` (dauernd: der Dunst unter einem Rotor).

### Böen und was den Rauch rührt

Ein gleichmäßiger Wind trägt jede Fahne gerade fort. Zwei Dinge kommen dazu, beide aus, solange niemand sie setzt (dann bleibt jedes Bild Byte für Byte, wie es war):

- **`Scene::set_gusts(Some(&Gusts { strength, rise, clock }))`**: Der Wind weht in drei Wellen längs und drei quer (zusammen bis zu 45 % seiner Stärke), und sie ziehen mit ihm: Zwei Orte nebeneinander spüren dieselbe Böe, der in Windrichtung später. `rise` gibt mehr Wind je Meter über dem Ort der Geburt: Eine Säule biegt sich oben um und zieht eine Fahne. Alles in geschlossener Form (die Wellen sind über das Leben des Balls integriert, mit seinem Widerstand), also weiter kein Zustand auf der GPU. `clock` legt die Uhr der Böen auf die eines Spiels, dessen Regeln denselben Wind kennen.
- **`Scene::set_stirs(&[Stir])`** (höchstens `smoke::STIRS_MAX` = 24): Was den Rauch zur Seite drückt, etwa die Luft unter einem Rotor oder ein Fahrzeug, das hindurchfährt. Über seinem Ort öffnet sich ein Loch, was darin war, staut sich am Rand (die Abbildung verdichtet nirgends von selbst); dazu Drehung, Hub und Mitnahme. Es wirkt auf den Ort, an dem ein Ball gerade ist, nicht auf seine Geschichte: Wer es weich an- und abschwellen lässt, sieht Luft, die auffrischt und sich legt.
- **Für die Regeln eines Spiels** gibt es dasselbe in `f64`: `smoke::gusts`, `smoke::gust_delay`, `smoke::place`, `smoke::place_among`, `Stir::drives`. Spiel 2 rechnet damit nach, dass die Nebelwand seiner Regeln dort steht, wo das Bild sie zeigt.
- **Zeitliche Kantenglättung**: Ob an einem Pixel die Bewegung des Rauchs oder die der Fläche dahinter zählt, entschied eine feste Schwelle der Deckung; an ihr stand eine sichtbare Grenze, hinter der Gras weich wurde. Jetzt streut die Schwelle je Pixel (0,30 bis 0,75, Interleaved Gradient Noise). Steht das Auge im Rauch, zählt nicht mehr die Bewegung der Mitte eines Balls (dicht vor dem Auge quert sie in einem Bild das halbe Bild, dahinter gibt es keine), sondern die dessen, was man von ihm sieht, einen Radius voraus; vorher lagen kantige Umrisse im Nebel.

Kleinere Klassen nehmen weniger, dafür dichtere Teilchen, mindestens eins je Schicht. Ohne `SmokeDetail` werden dieselben Effekte aus Scheiben und Streifen gemacht, die das Licht haben, das die Bälle am Tag hätten. `render3dtest --smoke-shots DIR` zeichnet jeden in zwölf Augenblicken, `--smoke-sheets DIR` die Bilder der Bälle.

**Geprüft**: `render3dtest --test smoke` (Voll und Basis), gegen eigene Referenzen: die Orte der GPU gegen die auf der CPU geschrittene Bewegungsgleichung (Runge und Kutta, 1 ms; 480 Orte mit und ohne Widerstand, mit Wirbel, am Hang: unter 0,01 mm); ein Ball halb in einer Wand, im Licht von Sonne, Umgebung und zwei Lampen, Pixel für Pixel gegen die CPU (Rauch und Feuer, rund 7 000 Pixel, davon 5 000 in der Überblendung an der Fläche: höchstens 1 von 255 daneben); die Reihenfolge; dieselben Aufrufe, dasselbe Bild; was ein Bild Byte für Byte lassen muss; die Grenze gegen das Übermalen; ziehender Rauch mit der zeitlichen Kantenglättung gegen das Mittel aus 16 verschobenen Bildern (1,2 von 255) und was er zurücklässt (höchstens 2); die Bewegung von 24 Bällen vor, um und hinter dem Auge gegen die CPU; alle Effekte. Sieben Fehler, je einer in den Shadern (Wind vertauscht, ein Wirbel, der sich zu schnell dreht, die alte lineare Überblendung, Licht von der falschen Seite, der Schlüssel der Sortierung, die Deckung ohne den Ort, die Bewegung nicht weitergegeben), lassen die Gruppe scheitern. Unter der Validierungsschicht mit Synchronisationsprüfung 0 Meldungen. Im Browser (Chrome 159, WebGPU) die Bilder `smoke` (linear, halbe Auflösung) und `puffs` (direkt ins Ziel, FXAA) der Galerie gegen Vulkan: 1 095 von 57 600 Pixeln um höchstens 2 von 255 anders; 425, davon vier um bis zu 18.

## Wasser (GAME2, der Fluss)

**`Scene::set_water(Option<&Water>)`**: Fluss, Graben oder Teich über dem Land der Szene. Der Grund ist der der Szene (Gelände, Meshes); wie tief er liegt, sagt der Tiefenpuffer. Die Szene
braucht eine [Luft](#luft-engine-welle-1) (`set_air`).

```rust
let mut w = render3d::Water::new([x, z], 2.0, [breite, laenge]);        // eine Karte aus Zellen von 2 m
for i in 0..w.cells.len() {
    let [x, z] = w.middle(i);
    if nass(x, z) { w.cells[i] = WaterCell { flow: stroemung(x, z), foam: schaum(x, z), ..WaterCell::at(spiegel) }; }
}
w.look_around(&|x, z| wipfel(x, z), 160.0);                             // wie hoch Wald und Ufer ringsum stehen
w.detail = WaterDetail::for_class(q.class);
scene.set_water(Some(&w))?;
scene.set_ripples(&[Ripple::new([x, z], 1.2, 0.8).foaming(1.0)])?;      // je Bild: Rümpfe, Räder, Einschläge, Rotorwind
```

- **Wo im Bild**: ein eigener Durchgang über das fertige Bild alles Festen, vor Durchsichtigem und Rauch. Er liest eine Kopie des Bildes und den Tiefenpuffer. Ohne Wasser im Blick kostet er
  nichts, und eine Szene ohne `set_water` zeichnet Byte für Byte wie vorher.
- **Durchblick**: Das Licht vom Grund nimmt nach Beer mit dem Weg durch das Wasser ab (`WaterLook::absorb`, je Farbe; der Strahl ist gebrochen, das Licht kommt durch 1,15 mal die Tiefe hinunter),
  dafür kommt die eigene Farbe (`body`). Die Wellen verschieben den Grund, im Flachen weniger. Am letzten Fingerbreit läuft das Wasser über dunklen, nassen Boden aus.
- **Spiegelung**: nach Fresnel für eine rauhe Fläche. Ein Strahl geht in höchstens 48 wachsenden Schritten durch das Bild (`WaterDetail::steps`); was er nicht findet, kommt aus dem Himmel der Luft
  samt Wolken, davor die Silhouette aus `look_around` (acht Richtungen je Zelle). Die Sonne glitzert nach der Verteilung der Wellenhänge.
- **Wellen**: eine Textur aus 64 Wellen, dreimal in verschiedener Größe und Richtung, von der Strömung getragen (zwei Phasen lösen sich ab), dazu die des Windes. Was ferne Texel an Hängen
  weglassen, wird Rauheit: Die Ferne bleibt ruhig.
- **Am Ufer ruhiger**: über flachem Grund werden die Wellen kleiner. `WaterCell::deep` sagt, wie tief es dort ist; ohne die Angabe zählt auch ein Schwimmer dicht unter der Fläche als Ufer, und die Wellen über ihm liegen still.
- **Keine Reihen aus der Luft**: eine Störung, die nie wiederkehrt (`wave_drift`, Zellen von 90 m), verschiebt die Kacheln um bis zu 8 m, dieselbe Kachel liegt größer und gedreht noch einmal darunter, und der Wind greift an manchen Stellen stärker als an anderen.
- **Ringe**: ein Feld von 512 × 512 Zellen zu 0,2 m geht mit dem Auge mit und rechnet sechzigmal in der Sekunde die Wellengleichung (2,3 m/s, neun Punkte). `Ripple` drückt die Fläche und macht
  Schaum; höchstens 128 je Bild, die nächsten zählen.
- **Schaum**: aus der Karte (`WaterCell::foam`), aus den Ringen und am Rand, mit der Strömung. Wenig davon liegt in Fäden um Löcher, viel als Decke mit Löchern; in der Ferne bleibt das Mittel davon.
- **Unter Wasser**: Liegt das Auge unter dem Spiegel seiner Zelle, kommt der Dunst des Wassers über das Bild, und die Fläche zeigt von unten die Welt darüber.
- **Trocken** (`set_water_dry(Some(&DryBox { center, axes, half }))`): ein Quader, in dem keine Fläche gezeichnet wird und in dem das Auge nicht unter Wasser ist: der Innenraum eines
  schwimmenden Rumpfs, der tiefer liegt als der Spiegel draußen. Er liegt zwischen Innen- und Außenhaut; ragt er hinaus, fehlt draußen Wasser. Einer je Szene, ohne ihn wie vorher.
- **Bewegung**: Das Wasser schreibt sich mit seiner Strömung in das Bewegungsbild der [zeitlichen Kantenglättung](#zeitliche-kantenglättung-game2-welle-5), wo der Grund nicht mehr durchscheint.
- **Qualität** (`WaterDetail::for_class`): High 24 Schritte und 512 Zellen, Medium 16 und 512, Low 10 und 256, Software weder Schritte noch Ringe.

Was schwimmt, wie tief etwas eintaucht, wohin es treibt: Das sagt das Spiel, hier wird nur gezeichnet. `ripple_field()` gibt den Tests das Feld.

**Geprüft** (`render3dtest --test water`, auf Voll und Basis): an stillem Wasser mit leuchtenden und dunklen Platten, der Unterschied zweier Bilder gegen das Gesetz auf der CPU. Was der Grund aus
0,3 bis 6 m Tiefe übrig lässt (unter 3 %); was davor oder heraus steht, Byte für Byte wie ohne Wasser; eine Platte im Spiegel (98 von 100 Pixeln unter 5 % neben Fresnel, daneben nichts von ihr);
die Ringe nach allen Seiten gleich, 2,3 m/s schnell, nach einer halben Minute weg, am Ort, auch wenn das Auge fährt; der Blick unter Wasser; im trockenen Quader Byte für Byte wie ohne Wasser, daneben wie mit; aus und wieder wie vorher; was verweigert wird.

### Wasserblätter (GAME2, der Landstrich)

Ein Land mit Hunderten Flüssen, Seen und einem Meer passt nicht in eine Karte. Dafür hat eine Szene bis zu vier Blätter (`WATER_SHEETS`), jedes eine eigene Karte mit eigener Zellengröße, eines
im anderen: Wo ein feineres Blatt liegt, zeichnet ein gröberes nichts.

```rust
let b = Arc::new(WaterSheet::new(&karte, &arten, &anteile)?);           // im Hintergrund: Flächen und Texturen fertig gepackt
scene.set_water_sheet(0, Some(b), false)?;                              // geht in Stücken von rund 4 MB je Bild hoch, bis dahin liegt das alte
if scene.water_sheets_coming() == 0 { /* das nächste */ }
```

- **Arten**: Je Zelle ein Gemisch aus vier `WaterKind` (Trübung, eigene Farbe, Wellen der Strömung, Wind, Dünung). So geht ein Fluss ohne Kante in das Meer über, ein Moorsee ist braun, ein Bergbach klar.
- **Gefälle**: Die Flächen sind Vierecke mit vier eigenen Höhen, so wenige, wie dem Spiegel auf einen Fingerbreit folgen. Zellen nebeneinander dürfen also verschieden hoch liegen (ein Fluss fällt).
- `at_once: true` lädt ganz in diesem Bild (für Bilder ohne Fenster).
- Das Blatt des einfachen Wassers (`set_water`) ist davon unberührt.
- **Geprüft** (`render3dtest --test region`, auf Voll und Basis): Zwei Blätter, die sich treffen, zeigen das Bild einer Karte (höchstens 0,00025 auseinander); ein großes Blatt in Stücken lässt das alte
  Bild Byte für Byte stehen, bis es ganz da ist; weggenommen das Bild von vorher; was verweigert wird.

**Nicht gebaut**: Flächen, die sich heben (Wellen sind nur im Licht), Fälle und Gefälle innerhalb eines Wassers von `set_water`, Schatten auf der Fläche außer denen der Wolken, Kaustik am Grund.

## Tests

`python -u build_rs.py test render3dtest --target win` führt `apps/render3dtest/tests/*.uis` aus, alles offscreen außer `window.uis`, die meisten auf Voll und auf einem auf Basis begrenzten Gerät. Ohne GPU `SKIP`. Die Referenz ist unabhängig von der Engine: ein Strahlenwerfer in `f64` (eigene Wurzel, eigene Drehung über Quaternionen-Produkte, die Ebenen als Abstände im Kameraraum). Seit G5c schattiert er mit derselben BRDF, aus der Spezifikation neu geschrieben (Neutral-Tonemapper, Tangentenrahmen des Dreiecks aus seinen Kanten und UV); die Tabelle der Split-Sum ist für ihn Daten wie die Texel einer Textur, ihr Inhalt wird gegen sein eigenes Integral geprüft. Alle Bilder der G5a- und G5b-Tests haben ihre neue Referenz aus ihm, keine aus der GPU. An Kanten darf ein einfarbiges Objekt jede Farbe zwischen denen zeigen, die sein Dreieck mit den Normalen seiner Ecken und am Treffer hätte (vorher: jede Helligkeit zwischen Grundlicht und voller Sonne; mit Glanz und Fresnel ist die Farbe kein Vielfaches der Grundfarbe mehr). **Jenseits eines Rands:** Die GPU rastet Ecken auf 1/256 Pixel ein, deckt also auch ein Pixel, dessen Mitte ein Haar außerhalb des Dreiecks liegt, und liest die Attribute an genau dieser Stelle. Am Rand eines Würfels ist u dann etwa −0,00002, und `Repeat` liest die andere Seite der Textur, bei MASK womöglich ein deckendes Texel statt eines Lochs. Das folgt aus den Regeln von Vulkan und ist kein Fehler der Engine. Der Vergleich rechnet diese Stelle nach (`RefScene::beyond_rim`: die Mitte höchstens 1/128 Pixel außerhalb einer Vorderseite eines texturierten Objekts, nichts davor, die Farbe dort ±Toleranz), zählt solche Pixel und lässt nur wenige zu. Gefunden auf llvmpipe (Mesa 25.2.8): 14 Prüfungen in `alpha`, `mirror` und `textures` scheiterten an 1 bis 2 solchen Pixeln, jedes 0,0001 bis 0,0005 Pixel außerhalb und in der Farbe dieser Stelle (±1); auf dem Stand von G5e1 sind es dieselben Pixel, die Tests liefen dort nur nie unter Linux. Auf der RTX 2070 SUPER kommt in diesen drei Tests keins vor.

| Skript | Prüft | Ergebnis (RTX 2070 SUPER, Treiber 610.88) |
| --- | --- | --- |
| `pixels` | gedrehter Würfel, zwei Würfel in beiden Reihenfolgen, Kugel 2,5 × 1 × 0,5 mit glatten Normalen, Rückseiten von innen, ferne Ebene, Platten 1 auseinander in 100 000 Abstand mit near 0,01; Farbe je Pixel ±1 und die Werte des Tiefenpuffers (über einen Rechen-Shader gelesen) | 0 falsche Pixel; Tiefe: größter relativer Fehler 4,5 · 10⁻⁴, in 100 000 Abstand 6 · 10⁻⁸ |
| `visibility` | Zufallsszenen mit festem Seed (5000, 20 000, 60 000 Instanzen, 3 Meshes) gegen den exakten Test: nichts fehlt, nichts zu viel, nichts doppelt, keine falsche Liste; Kugeln genau an jeder der sechs Flächen (berührend: in der Liste, 0,01 dahinter: nicht); Bild mit Sichtbarkeit gegen Bild mit allem | 975, 2322 und 8820 sichtbar, Abweichung 0; 12 von 12 Kugeln richtig; 0 Pixel anders |
| `changes` | Hinzufügen, Verschieben, Entfernen, Plätze wieder vergeben, Material und Mesh ändern, eine Tabellenzeile; das Bild gegen eine neu aufgebaute Szene (in umgekehrter Reihenfolge); was hochgeht, in Byte; beide Wege des Hochladens; ein `prepare` ohne Bild; seit den Listen je Alpha-Modus die Plätze der Listen nach dem Bild, das sie festlegt (vorher wurde vor `prepare` verglichen, das konnte nicht fehlschlagen), und ein Fall innerhalb der Kapazität | 0 Pixel anders; ein Bild ohne Änderung schickt 224 Byte, 200 Änderungen 19 424 Byte; 15 von 48 Listen wuchsen (mehr Instanzen als Platz), 0 ohne Grund; innerhalb der Kapazität bleiben alle Plätze |
| `many` | 160 Meshes und 400 Materialien gegen den Strahlenwerfer; wachsende Pools; 16- und 32-Bit-Listen im Wechsel, ein Mesh mit ungerader Indexzahl | 0 falsche Pixel, 0 anders |
| `levels` | Voll gegen Basis, (seit G7f mit `sides`, `blend`, `churn`) die Bilder der Galerie, darunter fünf: drei aus G5a (3000 Instanzen, 48 Meshes, 96 Materialien), die texturierte (7 Texturen in 4 Klassen, jeder Abtastmodus, MASK, 600 Instanzen, ein Drittel gespiegelt) und die glTF-Szene | 0 von 57 600 Pixeln anders, in jedem Bild |
| `coords` | Ursprung und 1e7 mit gleicher relativer Kamera; dasselbe mit Positionen, die `f64` bei 1e7 runden muss; Ursprung nachträglich setzen; als Gegenprobe ohne Ursprung | 0 Pixel anders; ohne Ursprung 30 365 von 57 600 anders (der Test kann es also erkennen) |
| `frames` | sieben Bilder in Flug mit eigener Kamera und eigener Änderung gegen jedes einzeln gezeichnet; der Tiefenpuffer des Renderers | 0 Pixel anders |
| `errors`, `shaders` | was die API verweist; leere Szene, auch mit Ursprung und nach einem `prepare` ohne Bild; Instanzen nach `prepare`; ein Bild, das nie abgeschickt wurde; eine Szene mit fremdem Renderer; verlorenes Gerät; die eingebetteten Wörter | bestanden |
| `window` | ein echtes Fenster, sechs Bilder, das dargestellte Bild gegen dasselbe Bild offscreen, mit Validierung; ein einziger, kurzer Lauf; seit G5e2 dazu gegen das Float-Bild, auf der CPU nach sRGB kodiert | 0 Pixel anders; gegen das Float-Bild größte Abweichung 1 |
| `srgb` (G5e2) | [sRGB](#srgb-g5e2): die Galerie mit dem Kodieren des Shaders gegen `Rgba32Float` auf der CPU kodiert, gegen ein sRGB-Ziel, `Bgra8Unorm` gegen `Rgba8Unorm`, abgeschaltet gegen das Float-Bild gerundet; fünf Formen gegen den Strahlenwerfer in sRGB-Stufen; welche Formate kodieren | größte Abweichung 1, `Bgra8Unorm` 0 Pixel anders, 0 falsch |
| (G5e1) `uigputest --test view*` | eine Szene in einer jfgui-Oberfläche: das Bild im Framebuffer gegen dasselbe Bild offscreen auf demselben Gerät und gegen den Strahlenwerfer, jedes dargestellte Bild gegen den Framebuffer ([GPU.md](GPU.md#3d-ansicht-g5e1)) | 0 Pixel anders, gegen den Strahlenwerfer 0 falsch |
| `bench_shadows` (G5c) | ein kurzer Messlauf mit vier Kaskaden unter Validierung | 0 Fehler; die Listen der Kamera wie `cull_ref` |
| `validate`, `bench_smoke`, `bench_textures` | alles außer `window` unter der Validierungsschicht mit Synchronisationsprüfung, auch der Shader-Zugriffe (seit 2026-11-13 in vier Skripten, die die Suite nebeneinander laufen lässt: `validate_textures`, `validate_pbr` mit `srgb` und `pbr`, `validate_scenes` mit `alpha`, `occlusion`, `shadows` und `env`, `validate` mit dem Rest: `--test all --except ...`, ein neuer Test landet dort); kurze Messläufe mit Änderungen und mit 16 Texturen: die Listen enthalten alles aus `cull_ref` der Messszene | 0 Fehler, 0 Warnungen; 0 fehlen |
| `textures` (G5b) | die Wrap-Modi vergrößert, nächstgelegen und bilinear; die Stufen 1 und 2 (ρ 2,6 und 5,2) nächstgelegen und zwischen zwei Stufen gemischt; die 8 Stufen einer 128er-Textur (sRGB und linear) aus dem Array zurückgelesen gegen den eigenen Kastenfilter; ein Boden unter flachem Winkel trilinear über den Sampler und im Shader (Clamp × Repeat, Mirror mit nächster Stufe); jede Klasse vergrößert; 40 Würfel einer Liste mit 40 Texturen (sRGB und linear); 90 Texturen mehr (die Arrays wachsen von 3 auf 15 MiB); 100 × 60 bilinear und 48 × 20 nächstgelegen umgerechnet gegen eigenes Umrechnen; 4096 × 64 in Klasse 2048; MASK mit Löchern und mit einem Faktor-Alpha unter der Schwelle; was verweigert wird | 0 falsche Pixel; größte Abweichung genau gefordert ±1: gemessen 1; bilinear (±2): 1; trilinear über den Sampler (±6): 5, im Shader: 1; Stufen: 0 Byte anders |
| `mirror` (G5b) | gespiegelte Würfel und Prismen (ungerade und gerade Zahl negativer Skalierungen) neben ungespiegelten, texturiert, damit die Spiegelung der UV zu sehen ist; die Listen je Mesh und Seite; jede Instanz mit `set_transform` auf die andere Seite gegen eine neu gebaute Szene; von innen aus einem gespiegelten Würfel; 20 000 Zufallsinstanzen, etwa die Hälfte gespiegelt, gegen den exakten Test | 0 falsche Pixel; Listen (Mesh, gespiegelt, Anzahl) wie erwartet; 0 Pixel anders; nur die Löschfarbe; 2458 sichtbar, 0 fehlen, 0 zu viel |
| `gltf` (G5b) | [GLTF.md](GLTF.md#tests): drei Formen derselben Szene, was gelesen wird, kaputte Dateien, die Szene gezeichnet gegen den Strahlenwerfer (aus der Beschreibung, nicht aus dem Import; seit G5c mit allen fünf Texturen, sRGB und linear) | bestanden; gezeichnet 0 falsche Pixel |
| `lights` (G5c) | Zwei Punktlichter (eins mit Reichweite 4), zwei Spotlichter (schmal mit innerem Kegel, weit ohne), eine schwache Sonne über Boden, Kugeln (eine metallisch) und Würfeln; dasselbe Licht in `Rgba16Float`; nichts jenseits der Reichweite; 64 Lichter auf der laufenden Szene und gegen eine neu gebaute; was hochgeht; dasselbe bei 1e7; was `set_lights` verweigert. glTF: eine Datei mit fünf Lichtern aller Arten (eins zweimal von Knoten gesetzt, eins unter einem Elternknoten), was gelesen wird, wohin die Knoten sie setzen, `extensionsRequired`, jede Länge abgeschnitten (2337), 600 verfälschte, 17 gebrochene Regeln, die Grenze, die Datei gezeichnet gegen den Strahlenwerfer aus der Beschreibung | 0 falsche Pixel, größte Abweichung 1 (64 Lichter: auch); `Rgba16Float` 0 falsch, größte relative Abweichung 6,2 · 10⁻³ an einem Glanzpunkt am Rand einer Kugel (der Vergleich erlaubt dort ein Viertel dessen, was 1/64 Pixel ändert: die GPU rastet Ecken auf 1/256 Pixel; zuerst schlug er an diesem einen Pixel fehl); 3842 Pixel innerhalb der Reichweite, 0 außerhalb; 0 Pixel anders als neu gebaut und als bei 0; 1704 Byte mit den Lichtern, 496 im Bild danach; 7 von 7 verweigert. glTF: wie geschrieben, Weltmatrizen 4,4 · 10⁻¹⁶ neben den hier zusammengesetzten; 0 der abgeschnittenen laden; von den verfälschten laden 12, 588 Fehler, keine Panik; alle 17 `Invalid`; Grenze 4: `Limit`; gezeichnet 0 falsche Pixel |
| `env` (G5c) | Auf der CPU: die 9 Koeffizienten des Himmels gegen eine eigene Projektion (64 × 64 je Seite), die Bestrahlungsstärke der Koeffizienten gegen ihr Integral (24 Normalen, 16 384 Punkte), die Stufen der Würfel-Textur gegen eine GGX-Faltung mit 8192 Punkten. Auf der GPU: 8 Kugeln (Rauheit 0 bis 1, dielektrisch und metallisch) nur im Himmel und mit Sonne gegen den Strahlenwerfer, der die Stufen wie Texel liest und abtastet, wie Vulkan Würfel definiert (Wahl der Seite, bilinear über Kanten hinweg, an Ecken das Mittel der drei Texel, linear zwischen Stufen); die Umgebung wieder aus; Weiß-Ofen aus sechs weißen Seiten in `Rgba16Float`; ein Würfel aus Seiten des Aufrufers (16 × 16, Farbe nach Richtung); was `set_environment` verweigert | 6,2 · 10⁻⁴; 1,7 %; 2,4 %; 0 falsche Pixel, größte Abweichung 1 (mit Sonne auch); aus: 0 Pixel anders; Weiß-Ofen 1,0000 (Metall 0,3069 bis 1,0000), 0 falsch; Seiten: größte Abweichung 1; 3 von 3 verweigert |
| `bench_lights` (G5c) | ein kurzer Messlauf mit 64 Punktlichtern unter Validierung | 0 Fehler; die Listen wie `cull_ref` |
| `shadows` (G5c) | Eine Szene über alle vier Kaskaden (Boden, Würfel bis 58 entfernt, Kugel, Mast, gespiegelter Würfel, eine MASK-Platte mit quadratischen Löchern zur Sonne), 400 × 225, Schattenweite 90, gegen exakte Schattenstrahlen: Jedes Pixel abseits von Kanten muss eine Mischung aus seiner beschatteten und seiner besonnten Farbe zeigen (±1), und die Mischung wird gegen den Strahl beurteilt (mehr als halb auf der anderen Seite: „andere Seite“; innerhalb von 3 Pixeln eines anders entschiedenen Strahls: an einer Schattenkante, sonst „innen“, also Akne oder Lecks); als Gegenprobe dasselbe Bild gegen die Szene ohne Schatten; MASK ohne `fs_shadow`; eine Kaskade zum Vergleich; dasselbe bei 1e7 vom Ursprung; die Radien und das Raster der Kaskaden auf der CPU (40 Kameras); die Karte zurückgelesen nach einer Bewegung um 0,2 und 3,2 Texel | 0 falsch, 0 innen; an Schattenkanten 230 von 53 531 Pixeln auf der anderen Seite (0,43 %: Filter und Normalen-Versatz), bei 1e7 127 (0,24 %); ohne Schatten 2494 falsch; ohne `fs_shadow` 498 statt 230 auf der anderen Seite; eine Kaskade: 601 an Kanten (1,12 %), 11 innen (0,02 %, gröbere Texel); Radien gleich, Mitten höchstens 7,2 · 10⁻⁷ Texel neben dem Raster; Karte 0 von 4 194 304 Texeln anders, um 3 Texel verschoben 0 anders bedeckt |
| `pbr` (G5c) | 8 Kugeln dielektrisch und metallisch, Rauheit 0,25 bis 1, mit Neutral und mit Belichtung 0,6 ohne Tonemapping; dasselbe Licht in einem `Rgba16Float`-Ziel ohne Tonemapping (±2 · 10⁻³ + 2 · 10⁻³ relativ: Halbfloats haben 11 Bit); Weiß-Ofen (weiße Umgebung 1, keine Sonne, Rauheit 0 bis 1); Metallic-Roughness-Textur; Normalenkarten auf Platten (wie sie sind, um 90° gedreht mit Skala 0,8, gespiegelt, mit gespiegeltem u; nächstgelegen) und auf Kugeln (gedreht, gespiegelt mit Skala 1,5; bilinear auf Stufe 0); in welche Richtung eine Normalenkarte kippt (+y im Bild unter einer Sonne von oben: heller, −y dunkler); Emission im Dunkeln; Verdeckung mit Stärke 0,7, und ohne Grundlicht ändert sie nichts. Auf der CPU: die Albedo der BRDF durch Wichtigkeitsabtastung, die Tabelle gegen das eigene Integral, Karis' Näherung gegen dasselbe | 0 falsche Pixel, größte Abweichung 1 (bilinear ±2: 1); `Rgba16Float`: größte relative Abweichung 3,1 · 10⁻³, 0 falsch; Weiß-Ofen: Dielektrikum 1,0000 bis 1,0000, Metall 0,307 bis 1,000; die Normalenkarten ändern 7388 Pixel; Helligkeit 546 > flach 355 > 176; Verdeckung ohne Grundlicht 0 Pixel anders. CPU: weißes Metall höchstens 1,0000 (Einfachstreuung verliert bis 0,307 bei Rauheit 1); weißes Dielektrikum bei n·v 1 und 0,7: 1,000 und 1,001, bei 0,3: 1,151, bei 0,05: 1,719 (die BRDF von Anhang B ist streifend nicht energieerhaltend: `1 − F(v·h)` lässt fast die ganze Streuung stehen, während die Spiegelung wächst); Tabelle 0,0039 neben dem Integral; Karis 0,193 |
| `occlusion` (G5d) | Wände mit 2400 kleinen Instanzen dazwischen und dahinter (ein Drittel gespiegelt), zwei Szenen eines Renderers, eine mit, eine ohne Verdeckung, zwölf Bilder einer Fahrt (Bild 4: 150 Instanzen dazu, 6: ein Sprung, 7: 300 weg, 8: ein neuer Ursprung, ab 9: ein kleineres Ziel), am Ursprung und bei 1e7; in drei Bildern gegen den Strahlenwerfer und gegen das, was seine Strahlen durch die Pixelmitten sehen; die Pyramide eines ersten Bildes (301 × 167, ungerade) gegen die Minima des Tiefenpuffers auf der CPU; drei Bilder über den eigenen Tiefenpuffer (`set_size`, auch eine neue Größe) gegen ohne Verdeckung; Voll und Basis | jedes Bild 0 Pixel anders als ohne; gegen den Strahlenwerfer 0 falsche Pixel; gezeichnet 615 / 1031 / 702 von 1890 / 1646 / 1290 im Kegel (Phase 2: 216 / 707 / 21), die Strahlen sehen 194 / 75 / 68, davon 0 nicht gezeichnet; Phase 2 zeichnete über die Fahrt 1356; Pyramide 9 Stufen, 16 967 Texel, 0 anders; eigener Tiefenpuffer 0 Pixel anders; Validierung 0 Fehler |
| `alpha` | Würfel und Platten mit Löchern (Textur, MASK), gespiegelt und nicht, vor einer Platte: eine Instanz wechselt mit `Scene::set_material` zwischen deckend und MASK (und zwei weitere, eine gespiegelt), zurück, ein Material wechselt seine eigene Klasse (`Renderer::set_material`), die MASK-Instanzen wechseln die Seite, ein Wechsel nach `prepare`; jedes Bild gegen dieselbe Szene neu gebaut und gegen den Strahlenwerfer, die Listen (Mesh, Seite, Klasse, Anzahl), die Zeichenbefehle nach Indexbreite, Klasse und Seite. Detailstufen: 1500 Kugeln (ein Drittel MASK mit Fenstern, ein Drittel gespiegelt), die Wahl (Mesh, Seite, Klasse) je Instanz gegen die CPU, die Listen der Stufen, das Bild mit Verdeckung gegen den Strahlenwerfer. Schatten: die MASK-Platte der Schattenszene deckend und zurück gegen exakte Schattenstrahlen, nur deckende Werfer mit und ohne `set_shadow_mask`. Verdeckung hinter einer MASK-Wand (oben). Voll und Basis | jedes Bild 0 Pixel anders als neu gebaut, gegen den Strahlenwerfer 0 falsch, größte Abweichung 1; Listen wie erwartet, Befehle geordnet; nach `prepare`: das Bild zeigt den Stand von `prepare` (0 Pixel anders), das nächste den Wechsel. Detailstufen: 1500 richtig, 0 falsch (MASK im Kegel je Stufe 21 / 95 / 248), die vier Ausgangslisten haben ihre Stufen gleicher Seite und Klasse; Bild 0 falsch (Grenze 2: an der Kante eines Fensters auf einer Kugel von wenigen Pixeln ändert sich die Farbe innerhalb von 1/64 Pixel um 2; mit 1 schlug ein Pixel an einer Kante fehl, ganze Pixel bleiben bei 1). Schatten: mit Löchern 230 an Kanten auf der anderen Seite, deckend 89, 0 falsch, 0 innen; deckend gegen neu gebaut 0, gegen die Platte mit Löchern 701 Pixel anders; nur deckende Werfer mit und ohne `fs_shadow` 0 Pixel anders; MASK wieder 0 anders als zuerst |
| `sides` (G7f) | [Doppelseitige Materialien](#doppelseitige-materialien-g7f): Platten von hinten (einseitig verworfen; doppelseitig, MASK mit Löchern, gespiegelt, mit Normalenkarte), offene Kästen von vorn hinein, einseitig und doppelseitig, gegen den Strahlenwerfer (der Rückseiten doppelseitiger Instanzen mit umgedrehter Normale schattiert); die Listen (Mesh, Seite, Klasse, Seitigkeit); ein Material einseitig und zurück (`set_material_desc`, gegen neu gebaut), `set_material` behält es doppelseitig; mit und ohne Verdeckung; beschienene Rückseiten mit Schatten gegen exakte Schattenstrahlen; Voll und Basis | 0 falsch (7 Objekte gesehen, größte Abweichung 1); Listen wie erwartet; einseitig 1852 Pixel weg, zurück 0 anders; ohne Verdeckung 0 anders; Schatten 0 falsch, 1 innen (0,002 %, ein Halbschatten-Pixel an einer Silhouette), 134 an Kanten auf der anderen Seite |
| `blend` (G7f) | [Durchsichtiges](#durchsichtiges-g7f): Platten in falscher Reihenfolge hinzugefügt und überlappend, ein durchsichtiger doppelseitiger Würfel (Vorder- und Rückseiten in ihrer Reihenfolge gemischt), ein gespiegelter einseitiger, eine Textur mit steigendem Alpha, eine Platte vor der Löschfarbe, eine hinter der Wand, ein deckender Würfel davor, gegen den Strahlenwerfer, der die Schichten je Instanz von hinten nach vorn mit 8-Bit-Rundung je Schicht legt; die sortierte Liste zurückgelesen (mit Verdeckung ohne die verdeckte Platte, ohne Verdeckung alle; Reihenfolge gegen die CPU, Bits); der Tiefenpuffer wie ohne die durchsichtigen; keine Schatten (mit Schatten Alpha 0 gegen die deckenden allein); eine Platte deckend und zurück; mit Cutoff `Invalid`; 600 durchsichtige Instanzen (Liste 1024: zwei Kacheln) gegen den Strahlenwerfer, 3000 weit gestreut (969 im Kegel, Liste 4096) sortiert; 1500 durchsichtige Kugeln mit Detailstufen; die Blöcke jedes Bildes einzeln gegen die CPU (0, 1, 256, 257, 3000 und 70 000 Instanzen im Bild, Meshes von 6 bis 298 374 Indizes, 16 und 32 Bit, Detailstufen, ein Block je Instanz, mehr Blöcke als Platz), 61 durchsichtige Instanzen fünf verschieden großer Meshes (gespiegelt, doppelseitig) gegen den Strahlenwerfer; eine glTF-Datei mit BLEND und `doubleSided` über `gltf::upload`; Voll und Basis | 0 falsch, größte Abweichung 2 (600: 2); Reihenfolge gleich der der CPU; Tiefe 0 von 57 600 Werten anders; Schatten 0 Pixel anders; Detailstufen 1500 richtig; glTF: Klassen richtig, keine Notiz, 0 falsch |
| `remove` (G7f) | [Entfernen](#entfernen-g7f): Ids (0, 1, 2 ohne Entfernen; ein wieder vergebener Platz mit Generation 1; alte Ids ungültig für `add`, `set_mesh`, `set_lods`, `mesh_info`), was verweigert wird (Instanzen einer Szene, einer zweiten, nach `Drop` nicht mehr; Detailstufe eines anderen Meshes; Textur einer Materialzeile; Material einer Instanz; zweimal entfernt), Bereiche und Ebenen wieder vergeben (dieselbe Basis-Ecke, derselbe erste Index, dieselbe Ebene, die Arrays wachsen nicht), eine Entfernung zwischen `prepare` und `record`, 256 Generationen eines Platzes; die Szene `churn` gegen denselben Inhalt in einem neuen Renderer; 400 Zufallsschritte (Meshes, Texturen, Materialien hinzu und weg, auch tote Ids; Instanzen, `set_mesh`, Detailstufen, Bilder) gegen ein Modell, alle 40 Schritte das Bild gegen das Modell in einem neuen Renderer; `grown_records` (der Fehler unten) | alles wie erwartet; `churn` 0 Pixel anders; Zufallsfolge 0 falsche Antworten, 10 Bilder, 0 anders; Löcher am Ende 4,6 % der Ecken, 3,5 % der 16-Bit-Indizes; `grown_records` 0 Pixel anders (ohne die Korrektur 0 Pixel gezeichnet) |
| `ortho` (G7f Teil 2) | [Orthografische Kamera](#orthografische-kamera-g7f): die Arena (Boden, Wände, Kiste, Rampe, Säule, Kugel, zwei Figuren aus Grundkörpern) von vorn, oben, der Seite und schräg von oben (die nahe Ebene 15 hinter dem Auge) gegen parallele Strahlen des Strahlenwerfers und den linearen Tiefenpuffer; an 0 und 1e7 dasselbe Bild; Zufallsszenen (20 000 und 5000 Instanzen) gegen den exakten Test der Box, Kugeln genau an jeder ihrer sechs Flächen; die Verdeckung über eine Fahrt hinter einer Wand (mit = ohne, 200 von 1199 gezeichnet); Detailstufen nach der Größe allein (Kugeln in −120 bis 40 Tiefe); die Schatten der Sonne (zwei Kaskaden) gegen exakte Schattenstrahlen; durchsichtige Platten nach der Tiefe sortiert, deren Reihenfolge nach dem Abstand eine andere wäre | 0 falsch, Tiefe größter relativer Fehler 1 · 10⁻⁴; Listen 0 fehlend, 0 zu viel; Schatten 0 falsch, 0,02 % innen |
| `toon` (G7f Teil 2) | [Cartoon-Material](#cartoon-material-g7f): die Arena in sechs Looks (1, 2, 3, 4, 8 Bänder, hart und weich, Ränder; harte Stufen nur auf ebenen Flächen) gegen den Strahlenwerfer, der den Look aus seiner Beschreibung rechnet; dieselbe Szene gegen PBR (der Test unterscheidet: 54 157 Pixel falsch); mit den Schatten der Sonne gegen exakte Schattenstrahlen; ein Punkt- und ein Spotlicht, das Mittel der Umgebung als Grundlicht; MASK, doppelseitig von hinten und durchsichtig im Look; `set_material` behält den Look; was `Toon` verweigert | 0 falsch |
| `outline` (G7f Teil 2) | [Umrisse](#umrisse-g7f): Breiten 1 bis 3, schwarz, halb deckend rot, Falten ab 1,5, orthografisch, mit Waffe: gegen dieselbe Formel auf der CPU über den Tiefenpuffer und das Bild der GPU; gegen die exakte Tiefe der Strahlen (jede Linie mit einer der Strahlen höchstens einen Pixel daneben und umgekehrt); ohne lesbaren Tiefenpuffer verweigert | größte Abweichung 1; 0 Linien ohne Gegenstück |
| `fxaa` (G7f Teil 2) | [Kantenglättung](#kantenglättung-g7f): die Arena mit Umrissen in `Rgba8Unorm` (linear), `Rgba8Srgb` und `Bgra8Unorm` mit dem sRGB des Shaders gegen FXAA 3.11 auf der CPU über das Bild der GPU; nur Pixel an Kanten ändern sich; ausgeschaltet wieder das Bild davor; eine glatte Wand bleibt | abseits von Entscheidungen nahe ihrer Schwelle 0 bzw. 7 von 90 000 Pixeln um mehr als 1 |
| `viewmodel` (G7f Teil 2) | [Waffe vor der Kamera](#waffe-vor-der-kamera-g7f): eine Waffe aus drei Teilen nah an einer Wand, ihr Lauf in der Welt hinter der Wandfläche: gegen zwei Strahlenwerfer (die Waffe mit ihrer Linse zuerst, die Welt, wo sie nichts trifft); unter einem Dach in dessen Schatten und in der Sonne gegen exakte Schattenstrahlen von ihren Punkten; eine Sonne im Zenit und die Kamera um eine Viertelumdrehung gedreht: die Waffe bleibt; ihre Listen nur in ihrer Ansicht; die Tiefe der Welt halbiert, die der Waffe in 0,5 bis 1; ohne Waffe die Welt allein; mit und ohne Verdeckung; was verweigert wird | 0 falsch |
| `particles` (G7f Teil 2) | [Partikel](#partikel-g7f): dieselben Aufrufe, dieselben Sätze; die Liste (lebend, sortiert) gegen die Bewegung auf der CPU; das Bild gegen die Partikel, auf der CPU über das Bild und die Tiefe ohne sie gelegt (Funken als Streifen, Rauch, Mündungsfeuer der Waffe); das Ende des Rings, ein nie übergebenes Bild, ein neuer Ursprung, `clear_particles`, kein Platz; ein seitlich fliegender Streifen ist breiter als hoch; was verweigert wird | höchstens 2 Pixel um mehr als 2 |
| `landscape` (GAME2 Welle 1c) | ohne GPU: `geom::height` ([GEOM.md](GEOM.md#höhenfelder-game2-welle-1c)): bilinear gegen die Flächen der Ecken, Normale gegen finite Differenzen, Dreiecke gegen ihre Ebenen, das Netz eines Ausschnitts, die Halbierung gegen ein eigenes Zelt; die Testlandschaft und ihre zwei Prüfsummen | 10 Prüfungen, alle bestanden; die Prüfsummen auf Windows, Linux, macOS und in Node gleich |
| `terrain` (GAME2 Welle 1c) | [Gelände](#gelände-g7j) gegen eine Referenz auf der CPU (eigene Fenster, die Fläche der Stücke mit dem Morph, Strahlen durch die Zellen der Stufen): Farben (die Gewichte der Schichten, flaches Aussehen) und Tiefe in Augenhöhe, von oben, einen Hang hinab, über rauem Boden von oben und senkrecht hinab; keine Löschfarbe, wo die Strahlen das Gelände treffen (Risse); die Texturen zurückgelesen und die Höhen senkrecht hinab gezeichnet gegen die Quelle; ein Flug von 24 Bildern, von Bild zu Bild gegen die Referenz (Springen); dasselbe Bild am Ursprung, 10 km und 1e7 weit; Schatten der Sonne auf dem Gelände und von Kisten darauf gegen exakte Schattenstrahlen; Streifen und gemeldete Bereiche; Voll gegen Basis; was verweigert wird | 40 Prüfungen (je Stufe 18, dazu Voll gegen Basis und drei Verweigerungen), alle bestanden: Farben 0 falsch (größte Abweichung 2), 0 Löschfarbe, Tiefe 0 daneben (die Tiefe darf abweichen, was ein streifender Strahl und das Einrasten der Ecken auf 1/256 Pixel verschieben, höchstens 0,22 davon genutzt); 1 Splitter in 47 726 Pixeln; Texturen 0 von 11 236 Abtastungen anders; Höhen höchstens 1,6 · 10⁻⁵ m daneben; Flug 1,3 · 10⁻⁵ m gegen die Referenz, von Bild zu Bild höchstens 0,082 m (ohne Morph springt es 1,118 m); 10 km und 1e7: 0 Pixel anders (mit dem Ursprung bei 0 statt bei der Kamera 121 anders); Schatten 0 innen falsch; Voll gegen Basis 0 anders |
| `validate_terrain` (GAME2 Welle 1c) | `terrain` unter der Validierungsschicht mit Synchronisationsprüfung | 0 Fehler, 0 Warnungen |
| `skin` (GAME2 Welle 2a) | [Skinning](#skinning-g7i) gegen Linear Blend Skinning im Test (4 × 4-Produkte in `f64`, die Normale durch die Inverse der Mischung per Elimination, das Runden der Gewichte nach seiner Definition) und den Strahlenwerfer: ein Glied aus vier Gelenken (bis zu vier Gewichte je Ecke, ungenormt übergeben) in fünf Posen (gebeugt, verdreht, ein Gelenk ungleich skaliert); die Ecken des Passes zurückgelesen; ohne Gelenke = das gehäutete Mesh selbst; sein Schatten auf einem Boden gegen exakte Schattenstrahlen (und gegen den Schatten der Bindepose: der Test unterscheidet); die Hülle über 120 Bilder eines Schwungs; eine zu kleine Kugel (die der Bindepose, `set_bounds`) schneidet das Glied aus einer Ansicht nur seiner Hand; 300 posierte Meshes eines gehäuteten in eigenen Posen; dasselbe Bild bei 1e7; ein Glied, das hinter einer Wand hervorschwingt, mit und ohne Verdeckung; drei Bilder in Flug; was verweigert wird; glTF ([GLTF.md](GLTF.md#tests)) | 0 falsche Pixel; die Ecken auf 2,7 · 10⁻⁷ (Orte) und 1,2 · 10⁻⁷ (Normalen); jede Ecke in ihrer Hülle; mit der Kugel der Bindepose 2079 von 2079 Pixeln des Glieds falsch (nichts gezeichnet); 0 Pixel zwischen Ursprung und 1e7, mit und ohne Verdeckung, in Flug und allein |
| `validate_skin` (GAME2 Welle 2a) | `skin` unter der Validierungsschicht mit Synchronisationsprüfung | 0 Fehler, 0 Warnungen |
| `ao` (GAME2 Welle 2b) | [Umgebungsverdeckung](#umgebungsverdeckung-gtao): eine Ecke, eine Kiste auf einer Ebene, eine Reihe Säulen nur im Umgebungslicht 1 (weiße matte Flächen zeigen dann die Verdeckung selbst), 256 × 144, Radius 1 m, kurzes Ausblenden (0,05; die Referenzen haben einen harten Radius); die Mittel in Zellen von 16 × 16 (eine Fläche hält fast alle Pixel, nicht am Bildrand) gegen zwei Referenzen der CPU: ins Tiefenbild als Höhenfeld marschierte Strahlen (das Modell von GTAO auf einem anderen Weg: 96 kosinusgewichtete Strahlen je Pixel in 48 Schritten, 1/z zwischen Pixelmitten bilinear) und Strahlen gegen die Blöcke selbst (256 je Pixel); volle und halbe Auflösung; ein offener Boden bleibt hell; Voll und Basis | gegen das Tiefenbild: Mittel 0,011 bis 0,018, größte Zelle 0,061 bis 0,086 (Grenzen 0,02 / 0,08 voll, 0,025 / 0,10 halb); gegen die Blöcke: Mittel 0,009 bis 0,018, größte Zelle 0,062 bis 0,138 (Grenzen 0,025 / 0,12 voll, 0,03 / 0,15 halb; die größten an der Wand hinter den Säulen, wo der Boden vor ihr hinter einer Säule liegt); offen mindestens 0,973 |
| `soft` (GAME2 Welle 2b) | [Weiche Schatten](#weiche-schatten-der-sonne): eine Wand von 1 m und 3 m Höhe, Sonne unter 45°, Scheibe 2,9°, der Schatten ihrer Kante auf dem Boden; das Profil quer zur Kante (in Fächern von 1/24 des erwarteten Halbschattens) gegen den sichtbaren Anteil der Sonnenscheibe aus 256 Strahlen einer Vogel-Scheibe je Punkt; die Breite von 10 % bis 90 %; Voll und Basis | 1 m: Mittel 0,014, größte 0,072, Breite 0,0653 gegen 0,0685 m; 3 m: 0,0055 / 0,031, 0,2029 gegen 0,2056 m (Grenzen 0,03 / 0,12 / 15 %); der Halbschatten 3,1-mal so breit bei 3 m |
| `cascades` (GAME2 Welle 2b) | eine Schattenkante, die über drei Kaskaden von der Kamera wegläuft (2 m hohe Wand, die Kamera über der Kante), Sonnenscheibe 0 (der Filter so schmal wie ein Texel der Kaskade: was zwischen Kaskaden springt); je Zeile des Bildes Mitte und Breite der Kante; mit Band 0,25 und ohne | mit Band wandert die Mitte von Zeile zu Zeile höchstens 0,170 ihrer Breite (Grenze 0,35), ohne 0,728 an der Grenze bei 12,5 m (der Test sieht die Naht) |
| `bloom` (GAME2 Welle 2b) | dunkler Boden, drei Kugeln mit Strahldichte 12, `Tonemap::None`, Belichtung auf 1 gehalten; die Summe des Lichts mit und ohne Bloom; die Pixel um die Kugeln; dasselbe mit Kugeln der Leuchtdichte 0,4 (unter dem Knie) | Summe 0,40 % daneben (Grenze 1 %); 304 von 304 Pixeln um die Kugeln heller; unter der Schwelle 0 Werte anders |
| `grading` (GAME2 Welle 2b) | die Tabelle der Identität (33 Punkte) in `Rgba8Unorm` mit dem sRGB des Shaders, `Rgba8Srgb` und `Rgba32Float`; eine bekannte Tabelle (Kanäle vertauscht und gebogen, 17 und 33 Punkte) gegen `Lut::apply` über das Bild ohne sie und gegen ihre Funktion | Identität 0 Bytes anders; gegen die CPU 6 · 10⁻⁸; gegen die Funktion 0,0013 (17) und 0,0003 (33) |
| `exposure` (GAME2 Welle 2b) | eine Wand, die das Bild füllt (neun Grauwerte); das Bild in linearem Licht, auf der CPU in dieselben Fächer gezählt: Mittel und Ziel; das erste Bild; viermal so viel Licht, 240 Bilder zu 1/60 s gegen die Schritte der CPU | Mittel und Ziel gleich (5 Stellen); das erste Bild nimmt das Ziel; das neue Ziel genau ein Viertel; die Schritte höchstens 4 · 10⁻⁷ daneben, fallend; nach 4 s 0,7 % vom Ziel |
| `detail` (GAME2 Welle 2b) | Platten zwischen 2,5 und 22,5 m mit einer Detail-Albedo 0,75 (Stärke 1, Ausblenden 5 bis 15 m); der Faktor je Platte gegen 1 + 0,5 (1 − smoothstep); ein Renderer mit einem Detail-Material nimmt `look.wgsl` | 0,002 neben dem Faktor (Grenze 0,01) |
| `sky` (GAME2 Welle 2b) | eine weiße raue Kugel nur im Himmelslicht (mit Glühen) gegen die beiden Halbkugeln auf der CPU (Bestrahlung an der Normale, Strahldichte entlang der Spiegelung, die Split-Sum-Tabelle als Daten) | 19 776 Pixel innerhalb 0,25 % (Grenze 2 %); die Seite zur Sonne heller |
| `look` (GAME2 Welle 2b) | alle Teile an, dann wieder aus: das alte Bild Byte für Byte; wieder an, dann eine durchsichtige, eine doppelseitige (mit `alpha_cutoff`) und eine gespiegelte Instanz nach den ersten Bildern (ihre Pipelines macht `prepare` erst dann); was die Setter verweigern; Verdeckung mit einem nicht lesbaren Tiefenanhang | an: 57 600 Pixel anders, aus: 0; die drei gezeichnet (9 949 Pixel anders); 9 von 9 verweigert; `Invalid` |
| `validate_look` (GAME2 Welle 2b) | `look`, `soft`, `cascades`, `bloom`, `grading`, `exposure`, `detail`, `sky` unter der Validierungsschicht mit Synchronisationsprüfung | 0 Fehler, 0 Warnungen |
| `temporal` (GAME2 Welle 5) | [Zeitliche Kantenglättung](#zeitliche-kantenglättung-game2-welle-5) gegen das Mittel vieler um Teile eines Pixels verschobener Bilder: Stangen von einem Drittel Pixel und ein gemusterter Boden, stehend (näher am Mittel als FXAA, und es schimmert nicht) und im Gehen (das Flimmern neben dem von FXAA); um jemanden herum, der nah steht, 4° je Bild (2026-12-23: die Umrisse so glatt wie mit FXAA, nichts zeigt sich, wo nichts ist; vorher ein Viertel schlechter und doppelt so viele falsche Pixel), der Himmel dabei ohne Punktraster an den Wolken und mit wenigstens 60 % ihrer Feinheit (flache 84 %, mit Körper 96 %, vorher 43 %); an Wolken mit Körper vorbei, 5 und 20 m je Bild (2,3 und 2,6 Stufen von dem, was man dort im Stehen sieht, vorher 6,4 und 10,3; kein heller Punkt bleibt zurück); vorbei an offenem Boden und an Dickicht aus Hunderten dünner Halme, 8 cm je Bild (2026-12-23: wenigstens 86 % der Feinheit von dem, der steht, so richtig und so ruhig wie FXAA; `--thicket "moving=8,..;aa=fxaa"` misst andere Werte, `--thicket-shots DIR` legt die Bilder ab); eine Kiste, ein Draht und ein Glied mit Gelenken bewegen sich und lassen nichts zurück (die Kiste ohne ihre Bewegung: der Test merkt es); der Himmel, den ein naher Pfosten im Vorbeigehen freigibt; eine Waffe vor der Kamera im Dauerfeuer und eine stille beim Umsehen (sie ist fest, der Himmel daneben sauber); Schnitt, fremde Szene dazwischen, verlorenes Bild, andere Größe; Verweigerungen | 0,66 Stufen vom Mittel (FXAA 1,10, ohne 1,36); Flimmern im Gehen 0,08 (FXAA 0,16); der Draht behält 98 % und lässt 1 % zurück |
| `filter` (GAME2 Welle 5) | [Texturen unter flachem Winkel](#texturen-unter-flachem-winkel-glanz-in-der-ferne-game2-welle-5): der Kontrast von Streifen in der Ferne gegen 64 Proben je Pixel, der Glanz einer Normalenkarte gegen 144; mit 1 und ausgeschaltet wieder das Bild davor | 30,9 Stufen Kontrast (Referenz 35,8, trilinear 2,6); der Glanz 3,2 statt 4,4 Stufen daneben |
| `validate_temporal` (GAME2 Welle 5) | `temporal` und `filter` unter der Validierungsschicht mit Synchronisationsprüfung | 0 Fehler, 0 Warnungen |
| `compact` (GAME2 L3) | [Ecken in 16 Byte](#ecken-in-16-byte-game2-l3): auf der CPU 200 000 Ecken je Raster hin und zurück, was abgewiesen wird, `center_uvs`; eine Szene mit jeder Art von Liste in 32 Byte, in 16 und gemischt, aus denselben Werten; eine Kugel in sieben Meshes zerschnitten aus drei Entfernungen; Aufkleber 1 mm bis 50 µm über einer schrägen Wand; die Pools | kein Ort weiter als ein halber Schritt weg, Normalen bis 0,0074°; Tiefe überall Bit für Bit gleich, das Bild in 1 von 57 600 Pixeln um 1; in linearem Licht über die Zeit einzelne Pixel an Lichtkanten um mehr als 2, nicht mehr als bei Normalen, deren letzte Stelle anders ist; 0 Löcher an den Nähten (mit einem eigenen Raster je Mesh 230 bis 290); die Aufkleber decken wie mit 32 Byte |
| `plants` (GAME2 Engine-Welle 1) | [Pflanzen](#pflanzen-game2-engine-welle-1): jede, die die GPU setzt, gegen eine Referenz auf der CPU; dieselben nach einer Reise; nichts springt; die Biegung im Wind und ihre Bewegung; Verdeckung, Schatten, Spuren; ohne sie das alte Bild | 0 falsch |
| `farshadow` (GAME2 Engine-Welle 1) | [Ferne Schatten](#ferne-schatten-game2-engine-welle-1): ein Strahl zur Sonne von jedem Punkt, beide Karten, die Naht zur letzten Kaskade; wann die Karten neu entstehen; ohne sie das alte Bild | 0 falsch |
| `validate_plants` (GAME2 Engine-Welle 1) | `plants` und `farshadow` unter der Validierungsschicht mit Synchronisationsprüfung | 0 Fehler |
| `lods` (G5d) | Kugeln mit 16 × 24 Segmenten nehmen unter 0,08 und 0,03 der Bildhöhe Kugeln mit 8 × 12 und 4 × 6 Segmenten und fallen unter 0,008 weg, 1500 Instanzen in 3 bis 160 Abstand (ein Drittel gespiegelt, ein Achtel Würfel ohne Stufen; keine Größe innerhalb von 2 % einer Schwelle); die Wahl je Instanz ohne Verdeckung gegen die CPU (Liste, Mesh und Seite); das zweite Bild mit Verdeckung gegen den Strahlenwerfer, der jede Instanz mit dem Mesh zeichnet, das die CPU wählt; ohne Stufen und wieder mit; die Listen der vier Kaskaden gegen die Wahl der Kamera; eine Stufe 2 neben ihrem Mesh vergrößert die Kugel der Sichtbarkeit; was `set_lods` verweigert; Voll und Basis | 1500 richtig, 0 falsch (im Kegel 81 / 298 / 779 Kugeln je Stufe, 158 Würfel, 184 ausgelassen); 0 falsche Pixel; ohne Stufen 3127 Pixel anders, wieder mit 0; Kaskaden 2397 Einträge, 0 mit anderer Wahl; Kugel 3,0000 statt 1,7321; 6 von 6 verweigert |

**Gelände im Browser** (GAME2 Welle 1c): Das Bild `terrain` der Galerie (die kleine Testlandschaft von oben, Block 16, fünf Stufen, vier Bänder, zwei Kaskaden) weicht in allen drei Bündeln (Chrome 158 kopflos, Stufe Basis) in 6 von 57 600 Pixeln um 1 von Vulkan ab, gegen Voll wie gegen Basis; alle anderen Bilder wie vorher. Die Prüfsummen der Testlandschaft rechnet `tests/landscape_node.mjs` in Node in allen drei Bündeln: dieselben wie nativ.

**Gelände auf allen erreichbaren GPUs** (GAME2 Welle 1c, 2026-12-06, offscreen): `--test landscape,terrain` (10 und 40 Prüfungen) besteht auf der RTX 2070 SUPER (Windows, Vulkan, Voll und Basis, auch unter der Validierungsschicht: 0 Fehler), der Iris Xe und der T500 (ThinkPad, Kubuntu 26.04), der HD 610 (Fedora 44), dem M2 (macOS, Metal) und auf llvmpipe (WSL; ein erster Lauf unter 82 % Last anderer Sitzungen scheiterte am ersten Bild an der Grenze von 10 s, allein bestanden). Die UHD 615 (Surface Go 3) war nicht erreichbar. `build_rs.py test render3dtest --target win`: 42 von 42 Skripten bestanden, mit `landscape.uis`, `terrain.uis` und `validate_terrain.uis`; die 228 Bilder der Galerie in sechs Formaten und beiden Stufen Byte für Byte die von vorher.

**Skinning auf allen erreichbaren GPUs** (GAME2 Welle 2a, 2026-12-06, offscreen): `--test skin` (81 Prüfungen) besteht auf der RTX 2070 SUPER (Windows, Vulkan, Voll und Basis, unter der Validierungsschicht 0 Fehler), der Iris Xe und der T500 (ThinkPad, Kubuntu 26.04), der HD 610 (Fedora 44), dem M2 (macOS, Metal) und auf llvmpipe (WSL); `animtest --test skin` (16 068 Prüfungen) auf allen ebenso. Im Browser ist das Bild `skin` (fünf posierte Glieder und ein gehäutetes Mesh in der Bindepose) in allen drei Bündeln (Chrome 158, Stufe Basis) Pixel für Pixel das von Vulkan, gegen Voll wie gegen Basis. Die 280 Bilder der Galerie in den sieben Formaten von `--dump` sind Byte für Byte die des Standes davor (02f8188d).

**Umgebung im Browser**: Das Bild `env` (8 Kugeln und ein Boden im Himmel, mit Sonne) ist in allen drei Bündeln Pixel für Pixel das von Vulkan.

**Lichter im Browser**: Das Bild `lights` (vier Lichter, Schatten der Sonne in zwei Kaskaden) weicht in einem von 57 600 Pixeln um 1 ab, in allen drei Bündeln, gegen Voll wie gegen Basis (die Grenze des Tests: 2 Stufen, 1 % der Pixel). Vermutlich rundet der Übersetzer des Browsers eine Zeile anders (etwa ein zusammengezogenes Multiplizieren und Addieren im Kegel des Spotlichts, dessen Skala 12,9 kleine Unterschiede vergrößert); nicht weiter verfolgt.

**Verdeckung und Detailstufen im Browser** (G5d): Das Bild `occl` (die Szene des Tests `occlusion` mit Detailstufen, nach sechs Bildern einer Fahrt am Sprung, Phase 2 zeichnet viel) weicht in allen drei Bündeln in einem von 57 600 Pixeln um 1 ab, gegen Voll wie gegen Basis (innerhalb der Grenze des Tests); alle anderen Bilder wie vorher (0 Pixel, `lights` 1 Pixel um 1). Voll gegen Basis: 0 Pixel, auch `occl`. Zuerst schlug das Bild im Browser fehl: Die sechs Bilder davor gingen in dasselbe Ziel mit Rücklese-Puffer, den der Browser nach dem ersten Bild abbildet („used in submit while mapped“); die Bilder davor gehen jetzt in ein Ziel ohne Rücklese-Puffer.

**Bruchtests der Welle 2b** (je eine wesentliche Zeile eines Shaders geändert, die SPIR-V neu geschrieben, die Gruppe laufen lassen, zurück): der Horizont der GTAO wird nie gehoben → `ao` 24 von 48 Prüfungen scheitern (jede Zelle, der offene Boden bleibt); der Halbschatten wächst nicht mit dem Abstand → `soft` 10 von 10; das Band mischt die nächste Kaskade nicht → `cascades` 4 von 4; Bloom addiert statt zu ersetzen → `bloom` 2 von 6 (die Summe 12 % zu hell); die Tabelle mit falschem Gewicht → `grading` 10 von 14; die Belichtung springt jedes Bild → `exposure` 2 von 10; das Detail verblasst nicht → `detail` 2 von 6; das Himmelslicht oben und unten vertauscht → `sky` 2 von 4.

**Im Browser** ([`tests/engine_web.mjs`](../apps/render3dtest/tests/engine_web.mjs); (GAME2 Welle 2b) mit dem Bild `look` der Galerie: jeder Teil von Stil 1 auf einmal, in allen drei Bündeln gegen Vulkan 1 von 57 600 Pixeln um 1 anders, die Galerie in 29 bis 32 s; Bündel bauen mit `python -u build_rs.py app render3dtest --target web`, dazu das Programm für Windows, das die Vergleichsbilder schreibt): Chrome 156 kopflos, alle drei Bündel, eigenes Profil. Die Galerie (die fünf Bilder oben, eins davon an 1e7; die glTF-Szene als `.glb` im Bündel selbst geschrieben und gelesen; seit G5c dazu `pbr`: Kugeln aller Materialien, Platten mit Normalenkarte, Metallic-Roughness-Textur, Emission und Verdeckung, Belichtung 1,2, Neutral) gegen den Vulkan-Weg auf derselben Maschine: **0 von 57 600 Pixeln anders**, auch mit PBR (Wurzeln, Divisionen, die Tabelle mit eigenen Gewichten; keine Exponentialfunktion), gegen Voll wie gegen Basis, in jedem Bündel und jedem Bild, auch dem texturierten mit trilinearer Filterung über den Sampler; der Browser meldet keinen Validierungsfehler; die Zählung der Listen gleich dem exakten Test (2522). Im Browser gilt die Robustheit von WebGPU, auf Vulkan sind die Shader ohne übersetzt; am Bild ändert das nichts. Welches Backend Chrome unter WebGPU nimmt, ist nicht festgehalten, der Adapter heißt `nvidia turing`.

**Texturen in der Referenz.** Der Strahlenwerfer hält jede Textur wie die GPU (Klassengröße, 8-Bit-Stufen aus einem eigenen Kastenfilter, sRGB nach der Definition mit eigenem `exp` und `ln`) und tastet ab, wie Vulkan nächstgelegen, bilinear und trilinear mit den drei Wrap-Modi definiert, unabhängig von `draw.wgsl` (dessen Weg über Texelmitten). Die Stufe kommt aus denselben Ableitungen, die die GPU mit `dpdxFine` nimmt: UV dort, wo die Strahlen der Pixel ihres 2 × 2-Quads die Ebene des Dreiecks treffen. Gespiegelte Instanzen dreht er per Definition um (die Außenseite bleibt vorn). Genau verglichen (±1 je Kanal, wie in G5a wegen der Beleuchtung) wird, wo die GPU treffen muss: nächstgelegene Texel, Stufe 0, eine nächstgelegene Stufe, die Stufen im Array Byte für Byte; bilinear ±2 (die Gewichte der Hardware haben 8 Bit); trilinear über den Sampler ±6 (dort rechnet die Hardware λ selbst und näherungsweise, gemessen 5). Zuerst schlug `textures` an allen linearen Texturen als Grundfarbe fehl: der Shader las dafür nur die sRGB-Arrays. Seitdem trägt das Texturwort den Farbraum, und jeder Platz kann beide.

Die Referenz kennt drei Fälle: Ein Pixel, dessen Strahlen um 1/64 Pixel neben der Mitte dasselbe sehen, muss bis auf ±1 stimmen. Sehen sie Verschiedenes, ist es eine Kante und darf die Farbe eines dieser Objekte zeigen (die GPU rastert auf 1/256 Pixel genau, und ihre Normale liegt an der Kante knapp außerhalb des Dreiecks). Ein Pixel, das einen Treffer eines Nachbarpixels zeigt, wird als Splitter gezählt und darf nur selten sein. Zuerst schlug dieser Vergleich an der Kugel mit einem Pixel fehl: Die Kante lag dort, wo der Test nur exakte Farben der Nachbarstrahlen zuließ.

**Was die Bilder nicht zeigen.** Zuerst fehlte die Barriere zwischen `cull` und dem Vertex-Shader, der die sichtbare Liste liest. Alle Bilder stimmten trotzdem, auf dieser GPU sieht man es nicht, und die Synchronisationsprüfung schwieg, weil sie Shader-Zugriffe erst mit einer eigenen Einstellung ansieht ([GPU.md](GPU.md#validierung)). Mit ihr meldet sie den Fehler; seitdem ist sie immer an. Ob die Barrieren auf anderen GPUs reichen, zeigt ein Lauf dort (G5e).

**Intel HD 610 unter Linux** (2026-11-17, Fedora 44, Mesa 26.2.6, ohne Fenster): `--test all` besteht 636 von 636 Prüfungen. Mesas Treiber gibt dort zwei Shadern mit verschiedenem Bedarf an Scratch-Speicher dieselbe Stelle, und laufen sie nebeneinander, überschreiben sie sich gegenseitig ([RENDER2D.md](RENDER2D.md#die-anderen-ziele-g6e3)). render3d trifft das nicht: Im Befehlsstrom jeder Testgruppe (`INTEL_DEBUG=bat`) braucht kein Fragment- und kein Rechen-Shader Scratch-Speicher, nur in `srgb` ein Vertex-Shader in 6 Draws, allein an seiner Stelle; keiner der 256 Shader, die `srgb` übersetzt, lagert Register aus. Ebenso die sieben Tests von `uigputest` mit GPU (`view`, `viewbasis`, `canvas`, `layers`, `images`, `switch`, `resize`, in einem eigenen KWin ohne Bildschirm): alle bestehen, kein Draw braucht Scratch-Speicher. Ein Shader, der künftig Register auslagert oder ein lokales Feld mit variablem Index liest, kann das ändern.

**Intel unter Windows** (2026-11-18, Surface Go 3, UHD 615, Intels Treiber 31.0.101.2135, ohne Fenster): `--test all` besteht 740 von 740. Zuerst scheiterte „an empty scene: the clear colour“: Das Bild zeigte das vorige (zuerst nur Nullen), weil der Treiber einen Pass, der nur löscht, nach einer Barriere erst hinter der Kopie schrieb ([GPU.md](GPU.md#intel-unter-windows-ein-pass-der-nur-löscht)); `lib/gpu` löscht in solchen Passes jetzt noch einmal. Die zweite und dritte leere Szene des Tests bestanden nur, weil das Bild davor dieselbe Farbe hatte; jede der drei löscht jetzt mit einer eigenen.

**G7f Teil 2 auf allen erreichbaren GPUs** (2026-11-19, offscreen, ohne Fenster): `render3dtest --test all` mit den sechs neuen Tests besteht auf der RTX 2070 SUPER (Windows, Vulkan, Voll und Basis; die neuen Tests auch unter der Validierungsschicht mit Synchronisationsprüfung: 0 Fehler), dem M2 (macOS, Metal: 851 von 851 Prüfungen), der Iris Xe und der T500 (ThinkPad, Linux), auf llvmpipe (WSL; zwei Läufe unter Last anderer Sitzungen scheiterten an der Grenze von 10 s je Bild, allein bestanden). Im Browser (Chrome 157 kopflos, `engine_web.mjs`, alle drei Bündel) weichen die neuen Bilder `ortho`, `toon`, `outline`, `particles` und `viewmodel` gegen Vulkan in höchstens einem von 57 600 Pixeln um 1 ab, `fxaa` in drei (größte Abweichung 3: eine Entscheidung von FXAA nahe ihrer Schwelle). Die alten Bilder der Galerie: in allen acht Formaten und beiden Stufen Byte für Byte die von vorher (208 Bilder). Die HD 610 (Fedora) war nicht erreichbar. Gefunden auf llvmpipe, älter als Teil 2: `FrameStats::visible` las ohne durchsichtige Instanzen den nie geschriebenen Platz ihres Zeichenbefehls mit (dort Unsinn, auf den anderen GPUs zufällig 0); jetzt gelöscht.

## Messwerte

Wie `gputest --bench` ([GPU.md](GPU.md#messszene)): GeForce RTX 2070 SUPER, Treiber 610.88, Ryzen 5 3600, Windows 11, Release-Build, ohne Validierung, offscreen, 1080p, 300 Bilder nach 60 zum Aufwärmen, 3 Bilder in Flug, normale Prozesspriorität. Dieselben Würfel (`move_all` zur Zeit 0), dieselbe Kamerafahrt mit Reverse-Z. Drei Läufe je Variante im Wechsel, gezeigt der Median der Mediane. Parallel lief eine andere Sitzung mit GPU-Tests (bei einem Blick 34 % GPU, 0 bis 1 `rustc`): Die 99. Perzentile lagen deshalb bei beiden Programmen bis 5 ms und werden hier nicht verglichen.

| Bild in ms | Würfel | CPU: aufzeichnen und übergeben | GPU: `move` bzw. Hochladen | GPU: Sichtbarkeit | GPU: Zeichnen | GPU gesamt (Spanne) | Bildabstand |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `gputest --bench` | 1 Mio. | 0,140 | 0,257 | 0,133 | 1,238 | 1,632 (1,631–1,638) | 1,702 |
| Engine | 1 Mio. | 0,124 | 0,002 | 0,063 | 1,241 | 1,306 (1,303–1,315) | 1,357 |
| `gputest --bench` | 100 000 | 0,062 | 0,033 | 0,016 | 0,234 | 0,284 (0,275–0,286) | 0,299 |
| Engine | 100 000 | 0,058 | 0,002 | 0,013 | 0,237 | 0,252 (0,249–0,252) | 0,264 |

Was die Engine gegenüber der nackten Messszene kostet:

- **Zeichnen: nichts Messbares** (1,241 gegen 1,238 ms). Die fertige Matrix spart das Quaternion je Ecke, doch das ist nicht der Engpass, der liegt laut G1 in der festen Funktion. Dafür liest der Vertex-Shader 64 statt 48 Byte je Instanz, und die Grundfarbe kommt je Fragment aus der Tabelle.
- **Sichtbarkeit: weniger als die Hälfte** (0,063 gegen 0,133 ms), weil 16 statt 48 Byte je Instanz gelesen werden. Dazu kommt je sichtbarer Instanz das Nachschlagen der Liste.
- **`move` entfällt**, die Würfel der Engine stehen still (Änderungen kommen von der CPU, unten). Die Engine ist deshalb 0,33 ms schneller je Bild; das ist kein fairer Vergleich mit einem Bild, in dem sich alles bewegt.
- **CPU**: gleich. `prepare` 0,003 ms, aufzeichnen 0,062 ms.
- **Kontrolllauf auf dem fertigen Stand**, mit der Barriere aus [Was die Bilder nicht zeigen](#tests), je ein Lauf, nebenher ein `rustc` einer anderen Sitzung: 1 Mio. Würfel GPU 1,299 ms (Sichtbarkeit 0,063, Zeichnen 1,235) gegen 1,634 ms der Messszene; 100 000 Würfel 0,250 gegen 0,272 ms. Die Barriere kostet also nichts Messbares. CPU je Bild 0,073 gegen 0,051 ms und 0,033 gegen 0,045 ms: Dazu sagt ein Lauf nichts.
- **Speicher**: 1 Mio. Instanzen belegen 107 MiB Blöcke (einschließlich 16 MiB Bildziele) und 80 MB CPU-Speicher. Aufbau: 73 bis 112 ms für die Million `add`, das erste `prepare` 53 bis 61 ms.

Wie die Zeichenzeit zustande kommt (1 Mio. Würfel, `draw` in ms; Wegwerf-Änderungen an der Engine, je Zelle ein bis drei Läufe, mit 200 Bildern statt 300 bei 320 × 180):

| Vertex-Daten | Indizes | 320 × 180 | 1080p |
| --- | --- | ---: | ---: |
| Vertex-Attribute: 12 + 20 + 4 Byte in drei Puffern | 32 Bit | 2,18 | 2,23 |
| Vertex-Attribute: wie oben | 16 Bit | 2,03 | 2,21 |
| Speicherpuffer: 12 + 20 Byte, skalar gelesen | 32 Bit | 1,56 | 1,64 |
| Speicherpuffer: 32 Byte, zwei `vec4f` | 32 Bit | 1,78 | 1,66 |
| Speicherpuffer: 32 Byte, zwei `vec4f` | 16 Bit | 1,17 | 1,24 |
| zum Vergleich `gputest --bench` (Speicherpuffer, 16 Bit, Quaternion je Ecke) | 16 Bit | 1,18 | 1,24 |

Vorwärts-Z statt Reverse-Z machte keinen erkennbaren Unterschied (320 × 180, 32-Bit-Indizes: zwei Läufe 1,88 und 1,56 ms gegen 1,78 ms; die Streuung ist größer).

Änderungen und viele Listen (1 Mio. Würfel, 1080p; ein Satz von je drei Läufen, die andere Sitzung lief mit):

| Variante | CPU je Bild | GPU: Hochladen | GPU: Sichtbarkeit | GPU: Zeichnen (Spanne) |
| --- | ---: | ---: | ---: | ---: |
| eine Liste, Basis-Gerät | 0,134 | 0,002 | 0,063 | 1,237 |
| 10 000 Instanzen je Bild verschoben (`--moved`) | 5,08 | 0,163 | 0,066 | 1,234 |
| 100 000 Instanzen je Bild verschoben | 48,2 | 2,01 | 0,067 | 1,367 (1,24–1,53) |
| 1024 Listen, Voll (ein Multi-Draw) | 0,116 | 0,002 | 0,079 | 1,272 (1,27–1,68) |
| 1024 Listen, Basis (1024 Befehle) | 0,243 | 0,002 | 0,078 | 1,702 (1,27–2,70) |
| 16 384 Listen, Voll | 0,144 | 0,006 | 0,096 | 1,633 (1,33–1,75) |
| 16 384 Listen, Basis | 2,73 | 0,006 | 0,096 | 1,497 (1,50–1,51) |

- **Eine Änderung kostet rund 0,5 µs auf der CPU und 16 bis 20 ns auf der GPU.** Auf der CPU sind das vermutlich vor allem Cache-Fehlschläge: Die Stichprobe greift zufällig in 80 MB. Für eine Million bewegter Objekte taugt das nicht, dafür gehört die Bewegung in einen eigenen Rechen-Shader wie `move` (nicht gebaut).
- **Multi-Draw hilft messbar auf der CPU** (16 384 Listen: 0,14 statt 2,73 ms, je Befehl rund 160 ns samt Push-Wert). Auf der GPU lässt sich mit diesen Läufen nichts sagen, die Spannen überlappen. Ein `draw_indexed_indirect_count` ist nicht gebaut: Es brächte erst etwas mit einem Durchgang, der leere Listen zusammenschiebt, und der lohnt sich mit Hi-Z (G5d).

### G5b: Texturen, Hochladen, glTF

Dieselbe Maschine und Messszene wie oben (Release, offscreen, 1080p, 300 Bilder nach 60, 3 in Flug). Je Variante drei Läufe im Wechsel, gezeigt der Median der Mediane, in Klammern die Spanne. G5a ist der Commit 2a20b91e, für diese Messung neu gebaut, im selben Wechsel gemessen. Nebenher liefen andere Sitzungen (bei Blicken 18 bis 63 % GPU, die CPU einmal bei 79 %, keine `rustc`): Die 99. Perzentile lagen bei allen Varianten um 3,3 ms und werden nicht verglichen, die CPU-Zeiten je Bild schwanken zwischen den Läufen um das Doppelte.

| 1 Mio. Würfel, ms | CPU je Bild | GPU: Sichtbarkeit | GPU: Zeichnen | GPU gesamt | Bildabstand |
| --- | ---: | ---: | ---: | ---: | ---: |
| G5a | 0,065 | 0,063 | 1,240 (1,239–1,243) | 1,305 | 1,346 |
| G5b ohne Texturen | 0,107 | 0,063 | 1,266 (1,265–1,268) | 1,332 | 1,350 |
| G5b, 256 Texturen 256 × 256 (sRGB, wiederholend, trilinear), 1024 Materialien | 0,114 | 0,063 | 1,339 (1,334–1,340) | 1,406 | 1,463 |

- **Ohne Texturen kostet G5b 2 % mehr Zeichenzeit** (1,266 gegen 1,240 ms, die Spannen überlappen nicht). Darin stecken die Ableitungen am Anfang des Fragment-Shaders, die 80 statt 64 Byte große Materialzeile (gelesen werden davon Grundfarbe, Texturwort, Schwelle), die Verzweigung und das `discard`, das MASK in derselben Pipeline braucht.
- **Das meiste davon ist das `discard`**: eine Wegwerf-Änderung ohne die drei Zeilen, im Wechsel mit dem fertigen Stand gemessen (eine Serie von je drei Läufen, mehr GPU-Last nebenher als oben, daher höhere Werte): 1,265 ms (1,258–1,267) ohne gegen 1,285 ms (1,282–1,414) mit. Eine Pipeline ohne `discard` für deckende Listen holt das zurück; sie bräuchte Listen je Mesh, Seite und Alpha-Modus, und die Szene müsste den Modus der Materialien kennen (seit den [Listen je Alpha-Modus](#listen-je-alpha-modus) gebaut, Messung dort).
- **256 Texturen kosten weitere 6 %** (1,339 ms; 8 % über G5a). Die Würfel sind fern und klein; je Fragment ein trilinearer Zugriff über den Sampler.
- **Sichtbarkeit und Hochladen: gleich.** Die 256 Texturen mit ihren Stufen sind 85 MiB Arrays und waren nach 397 ms (349–398) auf der GPU.

Hochladen je Klasse (`render3dtest --bench-upload`; die Stufen auf der CPU allein mit `mip_chain`, dann `add_texture` bis die GPU sie hat, in einem frischen Renderer; je Größe 4 bis 8 Texturen, drei Läufe, Median; die CPU war beschäftigt, die Läufe streuen bis 1,6-fach):

| Textur | Stufen auf der CPU | bis die GPU sie hat | MiB mit Stufen |
| --- | ---: | ---: | ---: |
| 128 × 128 sRGB / linear | 0,30 / 0,13 ms | 0,30 / 0,19 ms | 0,08 |
| 256 × 256 sRGB / linear | 0,73 / 0,38 ms | 1,35 / 0,51 ms | 0,33 |
| 512 × 512 sRGB / linear | 4,4 / 2,0 ms | 5,4 / 4,3 ms | 1,3 |
| 1024 × 1024 sRGB / linear | 18 / 9,2 ms | 26 / 13 ms | 5,3 |
| 2048 × 2048 sRGB / linear | 50 / 29 ms | 126 / 41 ms | 21 |
| 1536 × 1280 sRGB, umgerechnet auf 2048 | 330 ms | 363 ms | 21 |

- **Die sRGB-Kodierung war zuerst der größte Posten**: mit binärer Suche über die 255 Schwellen kosteten die Stufen einer 2048er sRGB-Textur 73 ms gegen 20 ms linear (Faktor 3,7, eine Serie von drei Läufen); über die Tabelle von Startcodes noch 50 gegen 29 ms (Faktor 1,7, eine zweite Serie, unter mehr Last). Die Bytes sind dieselben (der Test liest die Stufen zurück: 0 Byte anders).
- **Das Umrechnen ist teuer** (330 ms für 1536 × 1280 auf 2048): bilinear je Kanal in `f32`, mit Gewichten je Zieltexel. Für Dateien mit vielen Texturen, die keine Zweierpotenzen sind, ist das der erste Hebel.
- **Zum Vergleich**: das Dekodieren eines PNG oder JPEG dieser Größe kostet in derselben Größenordnung; eine GPU-Mip-Erzeugung wäre ein Bruchteil davon (nicht gebaut, oben warum).

glTF laden (`render3dtest --bench-gltf`; die Datei im Programm geschrieben, nicht gezählt; Speicher: private Bytes des Prozesses vor und nach `gltf::load`, darin liegt auch, was der Parser wieder freigab; drei Läufe, Median, in Klammern die Spanne):

| Datei | .glb | `gltf::load` | privater Speicher | das Modell hält | `gltf::upload` | `Scene::add` | erstes `prepare` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 000 Knoten mit Mesh (ein Fünftel gespiegelt) unter 100 Gruppen, 4 Meshes | 17,0 MB | 330 ms (255–457) | +138 MB | 34,4 MB | 58 ms (50–98) | 17 ms | 14 ms |
| ein Mesh mit 1 Mio. Ecken und 2 Mio. Dreiecken | 56,0 MB | 167 ms (138–170) | +56 MB | 56,0 MB | 146 ms (105–182) | – | – |

- **Große Meshes lesen schnell** (330 bis 400 MB/s), der Speicher ist das Modell selbst.
- **Viele Knoten kosten im JSON**: Der Baum aus `formats::json` braucht für 17 MB Text vorübergehend rund das Sechsfache; ein Knoten im Modell hält rund 340 Byte (zwei `f64`-Matrizen, Name, Kinder). Für Szenen mit Millionen Knoten wären ein Leser, der den Baum nicht aufbaut, und schlankere Knoten der Weg (nicht gebaut).

### Messung der Listen je Alpha-Modus

Dieselbe Maschine und Messszene (Release, offscreen, 1080p, 1 Mio. Würfel, 300 Bilder nach 60, 3 in Flug). Vorher ist
origin/main (55732b32) mit dem Schalter `--bench --mask P` (ed6cbf1d), nachher der fertige Stand; beide als Release
gebaut und je Variante im Wechsel gemessen (vorher, nachher, dreimal), in mehreren Runden, gezeigt der Median der
Mediane über alle Läufe und in Klammern ihre Spanne. `--mask 10`: 103 der 1024 Materialien sind MASK (Grenzwert 0,5,
eine 128er-Textur mit quadratischen Löchern auf einem Viertel der Fläche, trilinear), also rund 10 % der Würfel, in
jeder Gruppe von 32 Plätzen gemischt. GPU-Last anderer Prozesse (`nvidia-smi`) vor den Sätzen 7 bis 23 % (Firefox,
Discord, Word und andere Programme mit GPU-Zugriff, kein `rustc`); die ersten beiden Runden des gemischten Satzes ohne
Verdeckung lagen in einer unruhigen Zeit (Spannen bis 0,4 ms, höhere 99. Perzentile) und sind durch eine vierte Runde
ersetzt. „Zeichnen“ sind beide Durchgänge der Kamera.

| 1 Mio., ms | Zeichnen vorher | Zeichnen nachher | | Sichtbarkeit (Kamera) vorher / nachher | GPU gesamt vorher | GPU gesamt nachher |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| nur deckend, mit Verdeckung (n = 6) | 0,381 (0,378–0,428) | 0,325 (0,323–0,327) | −15 % | 0,039 / 0,039 | 0,551 (0,547–0,624) | 0,494 (0,488–0,495) |
| nur deckend, ohne Verdeckung (n = 6) | 1,560 (1,547–1,578) | 1,425 (1,413–1,444) | −9 % | 0,064 / 0,064 | 1,631 (1,618–1,665) | 1,496 (1,484–1,516) |
| 10 % MASK, mit Verdeckung (n = 6) | 0,461 (0,458–0,480) | 0,353 (0,351–0,354) | −23 % | 0,040 / 0,040 | 0,635 (0,631–0,666) | 0,523 (0,522–0,524) |
| 10 % MASK, ohne Verdeckung (n = 6) | 1,645 (1,626–1,659) | 1,427 (1,424–1,438) | −13 % | **0,064 / 0,145** | 1,716 (1,697–1,730) | 1,581 (1,575–1,592) |
| nur deckend, 4 Kaskaden, mit Verdeckung (n = 9) | 0,520 (0,516–0,529) | 0,434 (0,431–0,453) | −17 % | 0,039 / 0,039 | 4,109 (3,982–4,600) | 3,636 (3,515–4,352) |
| 10 % MASK, 4 Kaskaden, mit Verdeckung (n = 9) | 0,585 (0,582–0,606) | 0,471 (0,466–0,475) | −19 % | 0,040 / 0,040 | 4,208 (4,102–4,350) | 3,831 (3,669–3,875) |

Die Kaskaden (Tiefe je Kaskade, Median über alle Läufe; die ferne mit Spanne, die drei nahen als Summe mit Spanne; dazu der Median der Summe je Bild):

| 4 Kaskaden, ms | Kaskade 0 / 1 / 2 | nahe zusammen | ferne Kaskade | Tiefe je Bild | Sichtbarkeit der Kaskaden |
| --- | ---: | ---: | ---: | ---: | ---: |
| nur deckend, `mask_in_shadow` an, vorher (n = 9) | 0,175 / 0,246 / 0,504 | 0,925 (0,920–0,927) | 1,833 (1,829–2,069) | 3,085 (2,965–3,482) | 0,187 |
| nur deckend, `mask_in_shadow` an, nachher | 0,079 / 0,184 / 0,471 | 0,734 (0,729–0,736) | 1,765 (1,751–2,310) | 2,714 (2,494–3,327) | 0,187 |
| nur deckend, nur Tiefe (`set_shadow_mask(false)`), vorher | 0,079 / 0,184 / 0,472 | 0,735 (0,731–0,738) | 1,765 (1,754–2,135) | 2,521 (2,501–3,006) | 0,187 |
| nur deckend, nur Tiefe, nachher | 0,079 / 0,184 / 0,472 | 0,735 (0,730–0,736) | 1,766 (1,761–1,984) | 2,518 (2,507–2,875) | 0,186 |
| 10 % MASK, `mask_in_shadow` an, vorher | 0,181 / 0,258 / 0,517 | 0,956 (0,951–0,959) | 1,880 (1,862–2,100) | 3,079 (3,040–3,262) | 0,187 |
| 10 % MASK, `mask_in_shadow` an, nachher | 0,090 / 0,196 / 0,477 | 0,763 (0,759–0,764) | 1,772 (1,769–1,997) | 2,762 (2,545–2,816) | **0,236** |

- **Der Hauptdurchgang ohne `discard`: 9 bis 23 % weniger Zeichenzeit**, mehr als die 1,6 %, die G5b schätzte. Damals war der Fragment-Shader Lambert und billig; mit PBR kostet jedes Fragment viel, und ohne `discard` verwirft der frühe Tiefentest verdeckte Fragmente vor dem Shader. Am meisten bringt es, wo die Pixel zählen (mit Verdeckung zeichnet die Kamera 30 000 Würfel, der Bildschirm ist voll). Dass die gemischte Szene mehr gewinnt als die deckende (−23 gegen −15 %), liegt daran, dass vorher alle Würfel durch den Shader mit `discard` liefen, nachher nur die 10 % MASK.
- **Die 0,31 ms von `fs_shadow` sind weg**: Nachher zeichnen deckende Werfer mit `mask_in_shadow` genau so schnell wie der Weg nur mit Tiefe (nahe Kaskaden 0,734 gegen 0,735 ms, die ferne 1,765 gegen 1,766). In diesen Läufen kostete `fs_shadow` vorher 0,26 ms nach den Medianen der Kaskaden (0,19 nahe, 0,07 ferne), nach dem Median der Summe je Bild 0,37; G5c maß 0,31. Die ferne Kaskade springt zwischen Läufen und Bildern zwischen etwa 1,76 und 2,0 bis 2,3 ms, bei beiden Programmen und auch auf dem Weg nur mit Tiefe; die Summe je Bild streut deshalb mehr als die nahen Kaskaden.
- **MASK im Schatten**: Mit 10 % MASK kosten die Tiefen-Durchgänge nachher 0,763 ms in den nahen Kaskaden statt 0,956, nur 0,03 mehr als ohne MASK.
- **Was es kostet: die Sichtbarkeit, wenn die Klassen in den Gruppen gemischt sind.** Zwei Listen, deren Zähler dieselbe Arbeitsgruppe mit `atomicAdd` erhöht, sind auf dieser GPU teuer: ohne Verdeckung 0,145 statt 0,064 ms für die Kamera, in der fernen Kaskade 0,107 statt 0,057 ms. Das ist nicht der Umweg über `record`: Zwei deckende Listen im Wechsel (`--meshes 2`) kosten vorher wie nachher 0,316 ms. Gegenprobe aus G5a: 1024 Listen kosteten 0,079 ms; teuer sind wenige Zähler, die viele Gruppen zugleich treffen, vermutlich weil die Hardware gleiche Adressen in einem Warp nur zusammenfasst, wenn alle Aufrufe sie haben. Mit Verdeckung sieht Phase 1 nur 30 000 Instanzen, dort ändert sich nichts. Unter dem Strich bleibt die Szene ohne Verdeckung schneller (GPU gesamt 1,716 → 1,581 ms), die mit Schatten auch (4,208 → 3,831). Ein Hebel, nicht gebaut: Einträge je Arbeitsgruppe vorsammeln (Zähler in Workgroup-Speicher, ein `atomicAdd` je Liste und Gruppe). In echten Szenen liegen Instanzen eines Objekts oft nebeneinander; die Messszene mischt die Klassen in jeder Gruppe von 32 Plätzen.

### G7f: Zähler, Durchsichtiges, Doppelseitiges

Die Zähler: [Zähler der Listen](#zähler-der-listen-g7f). Durchsichtiges und Doppelseitiges kosten (dieselbe Messszene, `--blend P`: P von 100 Materialien durchsichtig mit Alpha 0,5, `--double P`: doppelseitig; drei Läufe, Median der Mediane, die Spannen unter 2 %; `nvidia-smi` vor den Runden 1 bis 61 %):

| 1 Mio. Würfel, ms | GPU je Bild | Sichtbarkeit der Kamera | Phase 2 (mit Sortierung) | Zeichnen (beide Durchgänge) | durchsichtig gezeichnet |
| --- | ---: | ---: | ---: | ---: | ---: |
| nur deckend, mit Verdeckung | 0,488 | 0,039 | 0,077 | 0,326 | – |
| 1 % durchsichtig (10 700 in der Szene, Liste für 16 384), mit Verdeckung | 0,550 | 0,039 | 0,133 | 0,330 | rund 300 |
| 10 % (107 000, Liste für 131 072), mit Verdeckung | 0,671 | 0,042 | 0,213 | 0,366 | rund 3 100 |
| nur deckend, ohne Verdeckung | 1,490 | 0,066 | – | 1,418 | – |
| 1 %, ohne Verdeckung (Sichtbarkeit mit Sortierung) | 1,577 | 0,129 | – | 1,442 | 5 700 |
| 10 %, ohne Verdeckung | 1,968 | 0,299 | – | 1,663 | 57 000 |
| 10 % doppelseitig, mit Verdeckung | 0,498 | 0,039 | 0,076 | 0,335 | – |
| 10 % doppelseitig, ohne Verdeckung | 1,577 | 0,067 | – | 1,504 | – |

- **Die Sortierung** kostet vor allem ihre feste Zahl von Schritten: Die Liste hat Platz für alle durchsichtigen Instanzen der Szene, und so viele Schritte laufen (16 384: 21 Dispatches, 131 072: 45), auch wenn die meisten sofort enden, weil nur wenige im Kegel liegen; rund 2,5 µs je Schritt. Zuerst lief jeder Schritt über den ganzen Platz: Phase 2 mit 10 % kostete 0,469 statt jetzt 0,213 ms. 57 000 Instanzen ohne Verdeckung wirklich zu sortieren, kostet 0,23 ms.
- **Das Zeichnen** von 57 000 durchsichtigen Würfeln: 0,25 ms mehr (36 Ecken je Würfel ohne Cache der Ecken, gemischt); 3 100 mit Verdeckung: 0,04 ms.
- **Doppelseitig**: 3 bis 6 % mehr Zeichenzeit bei 10 % geschlossenen Würfeln (ihre Rückseiten werden gerastert und am Tiefentest verworfen).
- Nachtrag 2026-12-02 (Blöcke statt der Ecken des größten Meshes): Mit den Blöcken kostet dieselbe Szene bei 10 % durchsichtig rund 6 µs mehr (RTX: ohne Verdeckung die Sichtbarkeit mit Sortierung 0,299 → 0,306 ms, mit Verdeckung Phase 2 0,214 → 0,219 ms), das Zeichnen gleich viel.

**Durchsichtige Meshes verschiedener Größe** (`render3dtest --bench-blend`, 1280 × 720, Median von 15 Bildern, drei bis fünf Läufe, 2026-12-02; *alt*: dieselbe Messung mit der Bibliothek von a748625a):

| ms je Bild | RTX 2070 SUPER alt → neu | Apple M2 alt → neu | Intel HD 610 alt → neu |
| --- | ---: | ---: | ---: |
| 2000 Platten (6 Indizes) | 0,9 → 0,9 | 1,8 → 1,9 | 8,8 → 8,8 |
| dazu ein Gitter mit 298 374 Indizes | 44,0 → 0,96 | 222,6 → 2,1 | 2120 → 10,7 |
| 10 000 Platten, 10 000 Würfel, 1000 Kugeln (2304 Indizes) | 4,4 → 1,3 | 21,2 → 4,4 | 187 → 27,3 |

Auf der HD 610 endete die alte Fassung in zwei von drei Läufen ohne Wert (nicht untersucht). Mit fest vorgegebener Eckenzahl gemessen (RTX, drei Läufe, unter Last anderer Programme): mit dem Gitter von 12 bis 768 zwischen 0,7 und 1,2 ms, mit 6 zwischen 1,2 und 1,8; in der gemischten Szene von 24 bis 384 zwischen 1,0 und 1,5 ms, mit 6 zwischen 1,6 und 1,9, mit 768 bei 2,1. Nicht gemessen: AMD, die Iris Xe und Intel unter Windows.

### GAME2 Welle 2a: Skinning

`animtest --bench-skin` ([`skinfig.rs`](../apps/animtest/src/skinfig.rs)), Release, offscreen, 1920 × 1080, Sonne mit Schatten nach der Stufe (`Shadows::for_level`), 60 Bilder nach 10 zum Aufwärmen, Median aus drei Läufen. 100 glatte Figuren zu 21 536 Dreiecken (11 176 Ecken, vier Teile) und 60 Gelenken, 300 zu 4 040 Dreiecken (2172 Ecken) und 20 Gelenken, gehend (jede Figur in eigener Phase des Clips), auf einem Boden; dagegen dieselben Meshes als gewöhnliche Instanzen ohne Skinning. „Pass“: die Zeit der Uploads samt Skinning (`FrameStats::stamps[1] − stamps[0]`, ohne Skinning 0,002 bis 0,02 ms). Die RTX 2070 SUPER unter 94 bis 100 % CPU-Last anderer Sitzungen (ein früherer Lauf, ebenfalls unter Last: Pass 0,23 ms, Bild 2,06 / 1,83 ms auf Voll); ThinkPad (Kubuntu 26.04, Mesa) und Fedora 44 ohne Last.

| GPU (Stufe) | 100 Figuren: Pass | Bild mit / ohne Skinning | 300 Figuren: Pass | Bild mit / ohne Skinning |
| --- | --- | --- | --- | --- |
| RTX 2070 SUPER (Voll) | 0,31 ms | 3,19 / 2,86 ms | 0,27 ms | 1,93 / 1,61 ms |
| RTX 2070 SUPER (Basis) | 0,26 ms | 1,87 / 1,30 ms | 0,21 ms | 1,12 / 1,04 ms |
| Iris Xe (Voll; ThinkPad, Kubuntu) | 1,58 ms | 13,4 / 11,4 ms | 0,91 ms | 10,2 / 9,6 ms |
| Iris Xe (Basis) | 1,50 ms | 9,8 / 7,3 ms | 0,92 ms | 10,2 / 6,7 ms |
| T500 (Voll; ThinkPad) | 1,73 ms | 5,6 / 3,4 ms | 0,89 ms | 3,5 / 2,5 ms |
| HD 610 (Voll; Fedora) | 9,1 ms | 45,8 / 31,9 ms | 4,7 ms | 34,9 / 28,1 ms |
| HD 610 (Basis) | 9,1 ms | 38,1 / 25,0 ms | 4,6 ms | 30,7 / 22,7 ms |
| M2 (Metal: keine Zeitstempel, die Zeit von der Übergabe bis fertig) | | 7,3 / 6,4 ms | | 5,8 / 4,6 ms |

CPU je Bild (100 / 300 Figuren): die Gelenke (`SkinnedFigure::update`) und `prepare` (die Hüllen, Aufträge und Paletten)
zusammen 1,3 / 1,8 ms auf dem Ryzen 5 3600 (unter 94 bis 100 % Last anderer Sitzungen), 2,3 / 3,3 ms auf dem i7-1165G7, 4,2 /
5,5 ms auf dem Pentium G4560T, 0,35 / 0,5 ms auf dem M2; ohne Skinning 0,02 ms. Das Aufzeichnen wächst auf Voll kaum (eine
Liste je Figur und Teil, ein Multi-Draw), auf Basis um einen Zeichenbefehl je Liste und Durchgang: 0,40 statt 0,19 ms (400
Listen) und 0,94 statt 0,18 ms (1200) auf dem Ryzen, 2,5 statt 0,3 und 4,4 statt 0,15 ms auf dem i7 mit der Iris Xe, 3,1 statt
0,7 und 7,7 statt 0,7 ms auf dem Pentium; auf dem M2 0,44 und 1,03 statt 0,13 ms. Der Pass kostet je Ecke 0,2 bis 0,3 ns (RTX),
1,4 ns (Iris Xe), 8 ns (HD 610); dazu lesen Schatten und Hauptdurchgang die Ecken jeder Figur für sich (Iris Xe +0,3 ms, HD
610 +4,8 ms). Skinning im Vertex-Shader wiederholte die Arbeit des Passes in jedem Durchgang (Kamera und zwei bis vier
Kaskaden): auf den schwachen GPUs teurer als die Bandbreite der eigenen Ecken. Für Mengen auf Basis (viele Figuren, viele
Teile) wäre eine Liste je gehäutetem Mesh mit einem Versatz der Ecken je Instanz der Ausweg (eine Zeile im Vertex-Shader,
nicht gebaut).

### G7j: Gelände

`render3dtest --bench-terrain` (Release-Build): die Welt der Bilder (3072 m in 1 m, Samen 3), eine Fahrt die Talstraße entlang (0,3 m je Bild, 2 m über dem Boden, leicht schwenkend: die Fenster rücken, im Mittel 100 bis 200 Abtastungen je Bild), 1920 × 1080 offscreen, 200 Bilder nach 40 (RTX: 300 nach 60), zwei in Arbeit; der Block (`TerrainDesc::for_class`) und die Schatten nach `Quality::of`, vier Schichten mit Texturen im Cartoon-Material. „Nachbearbeitung“: Umrisse von 1 Pixel (`crease` 3) und FXAA. „Dinge“: die Platzhalter der Bilder, 61 782 Instanzen (Häuser mit Dächern, eine Kirche, das Schloss, 25 000 Bäume aus Stamm und Krone, Wasser); „Platte“: dieselben Dinge, eine Ebene statt des Geländes. Die GPU-Zeit je Bild aus den Zeitstempeln (Median); der M2 hat unter Metal keine, dort der Abstand der Bilder auf der Uhr (mit zwei Bildern in Arbeit die Zeit der GPU, wo sie der Engpass ist). Am 2026-12-06; die RTX teilte sich die GPU mit anderen Sitzungen (4 bis 19 % vor den Runden, zwei Runden, die Spannen weit), die anderen Rechner waren ruhig (Last unter 2; der ThinkPad eine Viertelstunde vorher bis 6). Die UHD 615 (Surface Go 3) war nicht erreichbar (SSH: Zeitüberschreitung).

| ms je Bild | RTX 2070 SUPER (High, Block 62) | T500 (High, 62) | Iris Xe (Medium, 46) | M2 (Medium, 46; Abstand) | HD 610 (Low, 30) |
| --- | ---: | ---: | ---: | ---: | ---: |
| das Gelände allein, ohne Schatten und Nachbearbeitung | 0,22 | – | 1,96 | 0,78 | 6,84 |
| dazu die Schatten (High 4 × 2048, sonst 2 × 1024) | 0,44–0,62 | – | 2,81 | 1,10 | 10,82 |
| dazu die Nachbearbeitung | 0,59–0,83 | 2,44 | 3,39–3,43 | 1,79–1,82 | 15,70–15,72 |
| die Dinge auf dem Gelände, alles an | 1,02–1,08 | 3,00 | 4,36–4,38 | 2,48–2,50 | 20,83–20,85 |
| dieselben Dinge auf der Platte | 0,58–0,75 | 1,89 | 3,63–3,69 | 2,36–2,39 | 19,82–19,84 |
| das Gelände mit allem, Block 30 / 46 / 62 | 0,52–0,59 / 0,57–0,83 / 0,59–0,83 | 2,10 / – / 2,44 | 3,05 / 3,39–3,43 / 3,73 | 1,63 / 1,79–1,82 / 1,95 | 15,70 / – / 18,35 |

| Block (Stufen, Reichweite) | Dreiecke der Kamera / der Kaskaden (letztes Bild) | Texturen und Puffer auf der GPU |
| --- | --- | --- |
| 62 (6, 4 km) | 208 000–230 000 / 206 000 (2 Kaskaden) bis 289 000 (4) | 3,1 MiB |
| 46 (7, 6 km) | 134 000–146 000 / 140 000–202 000 | 3,5 MiB |
| 30 (8, 7,8 km) | 67 000–74 000 / 80 000–121 000 | 1,0 MiB |

- **Das Gelände kostet vor allem je Pixel**: ohne Schatten und Nachbearbeitung 0,22 ms auf der RTX, 2,0 ms auf der Iris Xe, 6,8 ms auf der HD 610 für ein Bild voller Gelände (vier Schichten mit Texturen, das Cartoon-Material). Seine Schatten kosten mehr im Empfangen (neun Abtastungen je Pixel im Hauptdurchgang: HD 610 +2,7 ms) als im Werfen (+1,25 ms für zwei Kaskaden).
- **Gegen eine Platte mit denselben Dingen** kostet das Gelände: RTX +0,3 bis 0,45 ms, T500 +1,1 ms (fast alles in den vier Kaskaden zu 2048: 1,0 statt 0,1 ms), Iris Xe +0,7 ms, M2 +0,1 ms, HD 610 +1,0 ms (+0,4 ohne Nachbearbeitung). Die Ziele aus [GAME2.md](GAME2.md#tests-und-messungen) (Iris Xe über 60 Bilder/s, RTX über 144) halten weit.
- **Der Block nach der GPU** (`TerrainDesc::for_class`): von 62 auf 30 spart die HD 610 2,65 ms (15 %), die Iris Xe 0,7 ms (18 %), die T500 0,34 ms (14 %), der M2 0,32 ms (16 %), mit einem Drittel der Dreiecke; die Reichweite wächst dabei (acht Stufen bis 7,8 km). Entschieden: **High 62, Medium 46, Low und Software 30**; Medium liegt dazwischen (Iris Xe 3,4 ms gegen 3,05 und 3,73). Gröber heißt: nahe der Kamera 1 m nur bis 61 statt 125 m, dahinter jede Stufe halb so weit; im Cartoon-Stil kaum zu sehen. `Quality::scale` (75 % für Low) ist in der Messung nicht angewendet: Die Kosten je Pixel fielen dort um rund 44 %.
- **CPU**: `update_terrain` im Median unter 2 µs (die meisten Bilder rückt kein Fenster), p95 0,06 bis 0,5 ms (HD 610 mit dem Pentium G4560T); `prepare` mit den Stücken aller Ansichten 0,1 bis 0,7 ms.

### G7f Teil 2: Cartoon, Umrisse, FXAA, Waffe, Partikel

`render3dtest --bench 100000 --res 1080p --frames 150 --warmup 30` (die Messszene mit 100 000 Würfeln, Release-Build, offscreen), dazu je Variante ein Schalter: `--toon 3` (alle Materialien im Look, 3 Bänder, weich 0,2, Rand), `--outline W`, `--fxaa`, `--viewmodel` (drei Würfel vor der Kamera), `--particles N` (N Partikel mit langem Leben über der Szene, halb additiv, halb Alpha, jedes Bild sortiert), `--ortho`. Je Variante drei Läufe im Wechsel, gezeigt der Median der Mediane der GPU-Zeit je Bild in ms (Spannen unter 3 %, außer Waffe und Partikel 10 000 auf der RTX: Läufe unter Last anderer Sitzungen). RTX 2070 SUPER (Windows, Treiber 610.88), Iris Xe und T500 (ThinkPad, Ubuntu 26.04, Mesa 26.0.8 und NVIDIA 595.99), am 2026-11-19.

| ms je Bild (mehr als ohne) | RTX 2070 SUPER | Iris Xe | T500 |
| --- | ---: | ---: | ---: |
| ohne (PBR) | 0,385 | 2,944 | 1,238 |
| Cartoon-Material, 3 Bänder | 0,337 (−0,048) | 2,682 (−0,262) | 1,060 (−0,178) |
| Umrisse, 1 Pixel | 0,429 (+0,044) | 3,218 (+0,274) | 1,500 (+0,262) |
| Umrisse, 3 Pixel | 0,462 (+0,077) | 3,283 (+0,339) | 1,502 (+0,263) |
| FXAA | 0,534 (+0,149) | 3,377 (+0,434) | 1,648 (+0,410) |
| Waffe (drei Teile) | 0,417 (+0,032) | 3,046 (+0,103) | 1,309 (+0,071) |
| 10 000 Partikel | 0,490 (+0,105) | 3,528 (+0,584) | 1,396 (+0,158) |
| 100 000 Partikel | 0,929 (+0,544) | 6,309 (+3,365) | 3,979 (+2,741) |
| alles (Cartoon, Umrisse 1, FXAA, Waffe, 10 000 Partikel) | 0,663 (+0,279) | 4,078 (+1,135) | 1,958 (+0,720) |

- **Das Cartoon-Material ist billiger als PBR** (keine BRDF, keine Tabelle, keine Umgebung).
- **Umrisse und FXAA** kosten je Pixel des Bildes, nicht je Objekt: in 1080p auf der Iris Xe 0,27 bzw. 0,43 ms, die Breite der Linien kaum (fünf Lesezugriffe je Pixel, nur die Abstände ändern sich). Mit Umrissen zerfällt das Bild in mehr Durchgänge (das Ende des deckenden, die Linien, ein eigener für Durchsichtiges); auf Kachel-GPUs (Telefone, Apple) kostet jedes Laden und Speichern der Ziele mehr, nicht gemessen.
- **Partikel**: Bei 100 000 sind es auf der Iris Xe 0,7 ms Zeichnen (große Billboards übereinander, gemischt) und 2,6 ms Rechnen, Bewegung und Sortierung zusammen (nicht getrennt gemessen; die Sortierung macht bei Platz für 131 072 Partikel 45 Schritte über die Liste von 2 MiB, die Bewegung liest 6,4 MB einmal). Für Spiel 1 mit einigen Tausend Partikeln ist das wenig; der Hebel, wenn es mehr werden: die Sortierung auslassen, solange nur additive Partikel leben (die Reihenfolge ist dort gleich; nicht gebaut), oder nur die Partikel nahe der Kamera sortieren.
- **Die orthografische Kamera** ist keine Kostenfrage: Die Zeile vergleicht eine andere Ansicht derselben Szene (die Box sieht mehr Würfel).
- **Spills auf Intel**: Mesa 26.0.8 auf der Iris Xe (`INTEL_DEBUG=fs,cs,vs`, ohne Shader-Cache) übersetzte in den Tests `toon`, `outline`, `fxaa`, `particles` und `viewmodel` 1252 Shader-Varianten, keine mit Spills oder Fills (`0:0 spills:fills`), kein Scratch-Speicher.

### G5d: Verdeckung, Detailstufen, zweite Warteschlange

Dieselbe Maschine und Messszene (Release, offscreen, 1080p, 300 Bilder nach 60, 3 in Flug), je Variante drei Läufe
im Wechsel (`render3dtest --bench 1000000`), Median der Mediane, in Klammern die Spanne. GPU-Last anderer Sitzungen
vor dem ersten Satz 1 %; die 29 bis 48 % nach den Sätzen zeigte `nvidia-smi` direkt nach dem eigenen Lauf. „Zeichnen“
sind beide Durchgänge der Kamera; Pyramide / Phase 2 sind Bau der Pyramide, Sichtbarkeit und Durchgang der Phase 2
(in „Zeichnen“ steckt der Durchgang der Phase 2 mit). Alle Zeilen außer der dritten liefen mit Rechen-Warteschlange,
damals die Vorgabe (heute `--compute-queue 1`); die dritte zeigt, dass sie hier nichts kostet.

| 1 Mio., ms | gezeichnet | Sichtbarkeit (Phase 1) | Pyramide / Sichtbarkeit / Durchgang Phase 2 | Zeichnen | GPU gesamt | Bildabstand |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Würfel ohne Verdeckung | 528 700 | 0,064 | – | 1,566 (1,555–1,576) | 1,637 | 1,653 |
| Würfel mit Verdeckung | 30 200 (Phase 2: 11 900) | 0,038 | 0,045 / 0,077 / 0,036 | 0,382 (0,382–0,382) | 0,551 (0,550–0,552) | 0,567 |
| dasselbe, eine Warteschlange (`jfgui_GPU_COMPUTE=0`; seit dem Review die Vorgabe) | 30 200 | 0,038 | 0,045 / 0,077 / 0,037 | 0,381 | 0,550 (0,549–0,550) | 0,565 |
| Kugeln 8 × 16 (256 Dreiecke) ohne Verdeckung | 527 200 | 0,064 | – | 16,885 (16,755–16,889) | 16,956 | 16,972 |
| Kugeln mit Verdeckung | 78 800 | 0,045 | 0,057 / 0,080 / 0,897 | 2,530 (2,515–2,535) | 2,732 | 2,748 |
| Kugeln mit Verdeckung und Detailstufen (4 × 8 unter 0,02, 2 × 4 unter 0,008 der Bildhöhe) | 88 200 | 0,051 | 0,054 / 0,083 / 0,104 | 0,669 (0,665–0,669) | 0,867 (0,860–0,867) | 0,882 |
| dasselbe, unter 1 Pixel nichts | 88 200 | 0,052 | 0,053 / 0,083 / 0,103 | 0,665 | 0,863 | 0,879 |
| 4 Kaskaden ohne Verdeckung | 528 700 | 0,064 | – | 1,802 (1,796–1,803) | 5,036 (5,023–5,038) | 5,053 |
| 4 Kaskaden mit Verdeckung | 30 200 | 0,039 | 0,046 / 0,077 / 0,037 | 0,516 (0,515–0,518) | 3,806 (3,800–3,817) | 3,829 |

Kaskaden: Sichtbarkeit 0,187 ms, Tiefen-Durchgänge 2,826 (ohne) und 2,772 ms (mit Verdeckung der Kamera).

Arbeit neben dem Bild (`--async-work N`: der `scatter`-Shader mit N Änderungen in eine zweite Kopie der Instanzdaten):

| 1 Mio. Würfel mit Verdeckung, ms | GPU-Bildabstand, Arbeit nach dem Bild auf der Warteschlange des Geräts | auf der Rechen-Warteschlange |
| --- | ---: | ---: |
| ohne Arbeit daneben | 0,567 | – |
| 10 000 Änderungen | 0,698 (0,696–0,698) | 0,662 (0,660–0,665) |
| 100 000 Änderungen | 2,132 (2,131–2,182) | 2,183 (2,136–2,215) |
| 4 Kaskaden, ohne Arbeit daneben | 3,829 | – |
| 4 Kaskaden, 100 000 Änderungen | 5,428 (5,386–5,446) | 4,699 (4,323–5,011) |

- **Verdeckung: GPU je Bild 1,637 → 0,551 ms (−66 %).** Von 528 700 Würfeln im Kegel zeichnen beide Phasen 30 200
  (5,7 %), Phase 2 davon 11 900. Was die Verdeckung selbst kostet: Pyramide 0,045, Sichtbarkeit der Phase 2 0,077 ms;
  die Sichtbarkeit der Phase 1 ist billiger als die alte (0,038 statt 0,064 ms: weniger Einträge). Die 0,35 ms des
  Durchgangs der Phase 1 sind jetzt vor allem Pixel: Der Bildschirm ist voll, 2 Mio. Fragmente mit PBR.
- **Detailstufen: Kugeln 2,732 → 0,867 ms** mit Verdeckung; ohne beide 16,956 ms.
- **Kleine Objekte auslassen (unter 1 Pixel): nichts** (gleiche Zahl gezeichnet); was so klein ist, verdeckt schon die
  Pyramide. Für die fernen Kaskaden siehe [Detailstufen](#detailstufen-g5d): die Werfer sind 10 bis 30 Texel groß.
- **Kaskaden**: Die Verdeckung der Kamera spart mit Schatten 1,23 ms (ohne 1,09 ms: Der Hauptdurchgang mit Schatten
  ist je Fragment teurer); die Kaskaden selbst (2,8 ms Tiefe) bleiben, wie sie waren.

### G5e2: Schatten auf Basis, schwache GPUs

**Entschieden** (Nutzer, 10.11.2026, wie unten vorgeschlagen; gebaut in G5e3): **Auf Stufe Basis 2 Kaskaden × 1024 bis 100**, Aufteilung 0,75 und Reichweite 100 wie auf Voll. `Shadows::BASIS` ist diese Vorgabe, `Shadows::DEFAULT` bleibt, was es war (4 × 2048 bis 100, die Vorgabe für Voll), und `Shadows::for_level(level)` gibt die Vorgabe für die Stufe eines Geräts: `scene.set_shadows(Some(&Shadows::for_level(dev.level())))`. Basis heißt Browser, ältere und schwache GPUs, Telefone; ein Inhalt einer Ansicht ohne `AF_GPU_3D` bekommt das Basis-Gerät der UI ([In der Oberfläche](#in-der-oberfläche-g5e1)). Keine App wählt bisher Schatten je Gerät: Die Ansichten von `uigputest` und die Seite „3D-Ansicht“ der Taschen-Galerie setzen keine Schatten (ihre Vergleiche mit dem Strahlenwerfer rechnen ohne), die Tests mit Schatten behalten ihre festen Einstellungen.

**Wie es aussieht** (G5e3, zum ersten Mal angesehen): `render3dtest --shadow-shots DIR` zeichnet die Schatten-Galerie (`shadow_gallery_with`, Kamera 7 über dem Boden, 16 vor der Mitte) auf einem auf Basis begrenzten Gerät offscreen in 1920 × 1080, einmal mit 4 × 2048, einmal mit `Shadows::for_level(Basis)`, und schreibt dazu die Kaskaden: mit vier reicht die nahe bis 6,7 (Texel 7 mm), die zweite bis 14,9 (16 mm), die dritte bis 32 (35 mm), die vierte bis 100 (11 cm); mit zwei reicht die nahe bis 14,9 (Texel 32 mm: doppelt so grob wie die zweite von vier, 4,4-mal so grob wie die nahe), die ferne bis 100 (22 cm: sechsmal so grob wie die dritte von vier, doppelt so grob wie die vierte). Im ganzen Bild sind 0,95 % der Pixel anders (8 800 um mehr als 8 Stufen, höchstens 61), alle an Schattenkanten. Zu sehen: Die Kanten werden weicher und breiter (der Filter deckt 4 × 4 Texel, also die doppelte bis sechsfache Breite); am fernen Ende des Schattens der Kugel (rund 11 vor der Kamera) zeigt die Kante Stufen; der Würfel in der Mitte (rund 20 weit) und die Löcher der MASK-Platte werfen erkennbare, aber deutlich weichere Schatten. Akne oder Lücken gibt es in beiden Bildern nicht. Die Bilder liegen nicht im Repository (`build/`, mit dem Befehl oben neu zu machen). Was der Bias dazu tut: Er versetzt um zwei Texel der Kaskade, mit gröberen Texeln also weiter (in der fernen Kaskade bis 0,44); abgelöste Schatten am Fuß der Würfel sind in diesen Bildern nicht zu sehen, an anderen Szenen nicht geprüft.

Für die Entscheidung „Schatten-Vorgaben auf Basis“ (damals `Shadows::DEFAULT`: 4 Kaskaden × 2048 bis 100, für Voll entschieden). `render3dtest --bench 100000 --basis --frames 150 --warmup 30 [--shadows C --shadow-size S --shadow-distance D]`: die Messszene (100 000 Würfel, eine Liste, 1080p, offscreen, Release-Build für Linux), die Sonne mit `fs_shadow`; je Einstellung drei Läufe im Wechsel, gezeigt der Median der Mediane der GPU-Zeit des Bildes (Spannen eng, unter 1 %). Intel HD 610 (Fedora, Last 0,3–1,1), Iris Xe und NVIDIA T500 (ThinkPad, Last 0,2–0,3).

| GPU-Zeit je Bild (ms) | ohne | 4 × 2048 bis 100 (heute) | 4 × 1024 bis 100 | 2 × 2048 bis 100 | 2 × 1024 bis 100 | 2 × 1024 bis 50 | 1 × 1024 bis 50 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Intel HD 610 | 13,31 | 52,46 | 42,47 | 40,77 | 36,05 | 27,74 | 26,32 |
| … davon Kaskaden: Sichtbarkeit / Tiefe | – | 13,62 / 20,60 | 13,63 / 11,25 | 11,14 / 12,55 | 11,13 / 8,19 | 5,70 / 5,00 | 5,66 / 4,45 |
| Intel Iris Xe | 2,91 | 13,38 | 9,25 | 9,77 | 7,57 | 6,09 | 5,63 |
| … davon Kaskaden: Sichtbarkeit / Tiefe | – | 0,23 / 9,33 | 0,23 / 5,43 | 0,18 / 6,05 | 0,19 / 4,00 | 0,12 / 2,59 | 0,09 / 2,33 |
| NVIDIA T500 | 1,26 | 6,52 | 3,73 | 4,44 | 2,88 | 2,60 | 2,43 |
| … davon Kaskaden: Sichtbarkeit / Tiefe | – | 0,13 / 5,20 | 0,13 / 2,37 | 0,07 / 3,20 | 0,07 / 1,53 | 0,06 / 1,25 | 0,04 / 1,10 |
| (RTX 2070 SUPER, Voll, 1 Mio. Würfel, G5c) | 1,63 | 5,02 | | | | | |

- Die heutige Vorgabe kostet auf den schwachen GPUs das Drei- bis Fünffache des Bildes ohne Schatten (HD 610 +39 ms, Iris Xe +10,5 ms, T500 +5,3 ms bei 100 000 Würfeln). Fast alles sind die Tiefen-Durchgänge, und die wachsen mit den Texeln: 1024 statt 2048 halbiert sie auf Iris Xe und T500.
- Auf der HD 610 ist die **Sichtbarkeit der Kaskaden** der zweite große Posten (2,8–3,4 ms je Kaskade bei 100 000 Instanzen, auf den anderen 0,02–0,06 ms): Dort zählt die Zahl der Kaskaden und die Weite, nicht die Größe der Karte.
- **Vorschlag für Basis** (vom Nutzer am 10.11.2026 so entschieden, oben): **2 Kaskaden × 1024 bis 100**. Gleiche Reichweite wie auf Voll, halbe GPU-Zeit der Schatten oder weniger (HD 610 −31 %, Iris Xe −43 %, T500 −56 % des ganzen Bildes); Basis heißt Browser, ältere und schwache GPUs, Telefone. Der Preis sind gröbere Texel nahe der Kamera (zwei statt vier Ausschnitte: die nahe Kaskade reicht weiter, ihr Texel ist größer; G5c maß für eine Kaskade 1,12 % der Pixel an Schattenkanten auf der anderen Seite gegen 0,43 % mit vier); wie es aussieht, ist hier nicht beurteilt. Wer noch weniger will: 2 × 1024 bis 50 spart auf der HD 610 noch einmal 8 ms (die Sichtbarkeit), auf den anderen wenig; dahinter bleibt die Szene ohne Schatten.
- Nicht gemessen: andere Szenen (die Würfel sind klein und dicht; große Werfer und weite Szenen verteilen sich anders), ein Telefon (Basis auf Mali/Adreno). Die Bildqualität der Vorgabe ist seit G5e3 angesehen (oben), an einer Szene; nicht in Zahlen gegen Schattenstrahlen gemessen.

### G5c: PBR

Dieselbe Maschine und Messszene (Release, offscreen, 1080p, 300 Bilder nach 60, 3 in Flug), je drei Läufe im Wechsel mit dem G5b-Stand (e61e1ff7, im selben Wechsel gemessen), Median der Mediane, in Klammern die Spanne. GPU-Last anderer Sitzungen bei Blicken 1, 1 und 27 %.

| 1 Mio. Würfel, ms | CPU je Bild | GPU: Sichtbarkeit | GPU: Zeichnen | GPU gesamt |
| --- | ---: | ---: | ---: | ---: |
| G5b (Lambert) | 0,116 | 0,063 | 1,278 (1,269–1,518) | 1,345 |
| G5c, PBR, Neutral, Grundlicht über die Tabelle | 0,120 | 0,064 | 1,647 (1,567–1,725) | 1,713 |

Schatten (dieselbe Szene, die Sonne bei (0,3, 0,8, 0,5), vier Kaskaden zu 2048 bis 100 bei einer Szene von 300 Einheiten; je drei Läufe im Wechsel, die Spannen eng, die GPU vor dem ersten Satz bei 1 %; die 100 % vor den weiteren Sätzen zeigte `nvidia-smi` direkt nach dem eigenen Lauf davor):

| 1 Mio. Würfel, ms | Sichtbarkeit Kamera | Sichtbarkeit Kaskaden | Tiefen-Durchgänge | Hauptdurchgang | GPU gesamt |
| --- | ---: | ---: | ---: | ---: | ---: |
| PBR ohne Schatten | 0,063 | – | – | 1,565 (1,563–1,731) | 1,634 |
| 4 Kaskaden, mit `fs_shadow` (MASK richtig) | 0,063 | 0,187 | 2,821 (2,804–2,953) | 1,780 | 5,016 |
| 4 Kaskaden, nur Tiefe (MASK voll) | 0,063 | 0,187 | 2,508 (2,507–2,515) | 1,759 | 4,711 |
| 3 / 2 / 1 Kaskaden, mit `fs_shadow` (je ein Lauf) | 0,063 | 0,141 / 0,099 / 0,059 | 2,640 / 2,583 / 2,340 | 1,824 / 2,171 / 2,149 | 4,875 / 5,311 / 5,100 |

Je Kaskade (Sichtbarkeit / Tiefe, ms, Median): mit `fs_shadow` 0,041 / 0,175; 0,040 / 0,250; 0,048 / 0,506; 0,057 / 1,844; nur Tiefe 0,041 / 0,079; 0,040 / 0,185; 0,049 / 0,473; 0,057 / 1,768.

Der fertige Stand im Wechsel mit G5b (drei Läufe, vor dem ersten Satz 11 % GPU; `nvidia-smi` zeigte vor den weiteren Sätzen 100 %, gemessen direkt nach dem eigenen Lauf davor, die Spannen sind eng):

| 1 Mio. Würfel, ms | Sichtbarkeit | Kaskaden: Sichtbarkeit / Tiefe | Zeichnen (Hauptdurchgang) | GPU gesamt |
| --- | ---: | ---: | ---: | ---: |
| G5b (Lambert, e61e1ff7) | 0,063 | – | 1,278 (1,275–1,661) | 1,343 |
| G5c, PBR, Grundlicht | 0,063 | – | 1,578 (1,570–1,585) | 1,648 |
| G5c, PBR, Umgebungslicht (Himmel) | 0,063 | – | 1,653 (1,648–1,658) | 1,728 |
| G5c, Umgebung, 4 Kaskaden, 8 Punktlichter | 0,063 | 0,187 / 2,808 | 2,845 (2,775–2,851) | 6,003 |

- **PBR mit Grundlicht: 23 % mehr Zeichenzeit als G5b** (0,30 ms), die Umgebung weitere 0,075 ms (Polynom der Harmonischen, ein Zugriff auf den Würfel).

Punktlichter (dieselbe Szene ohne Schatten, die Lichter zufällig über die Szene verteilt, Reichweite ein Achtel der Ausdehnung, 37 Einheiten; je drei Läufe im Wechsel; vor dem ersten Satz 1 % GPU):

| 1 Mio. Würfel, ms | 0 | 1 | 8 | 64 | 256 Lichter |
| --- | ---: | ---: | ---: | ---: | ---: |
| Zeichnen (Spanne) | 1,577 (1,573–1,592) | 1,650 (1,647–1,675) | 2,324 (2,324–2,444) | 8,731 (8,659–8,921) | 31,616 (31,171–33,614) |
| je Licht mehr | – | 0,073 | 0,093 | 0,112 | 0,117 |

- **Schatten kosten hier 3,4 ms je Bild**, fast alles in der fernen Kaskade (Radius 100: sie sieht eine Säule von Würfeln bis zur Sonne). Hebel, nicht gebaut: kleine Werfer in fernen Kaskaden auslassen, Hi-Z für Kaskaden (G5d), eine kürzere Schattenweite.
- **Die Sichtbarkeit je Kaskade** kostet 0,04 bis 0,06 ms, wenig mehr als die der Kamera (mehr Instanzen bestehen den Test).
- **Der Hauptdurchgang** zahlt 0,2 ms für die neun Vergleiche (mit einer oder zwei Kaskaden 0,6 ms: größere Texel je Karte, weniger Treffer im Cache).

- **PBR kostet 29 % mehr Zeichenzeit** (0,37 ms). Darin: die BRDF (zwei Wurzeln, eine Normierung des Halbvektors), die vier Lesezugriffe der Tabelle, der Tonemapper, die Weltposition als Varying und ihre zwei Ableitungen, die Sicht im Fragment-Shader. Nicht weiter aufgeteilt. Die Würfel sind klein; je mehr Fläche ein Bild hat, desto mehr zählt der Fragment-Shader.

### GAME2 Welle 2b: das Bild von Stil 1

`render3dtest --bench-look` (Release-Build): die Teststraße der Bilder ([`lookscene.rs`](../apps/render3dtest/lookscene.rs): drei Häuser, Säulengang, Pflaster, Figur, Laterne, Hügel des Geländes; Morgen, erster Blick), 1920 × 1080 offscreen, Schatten 4 × 2048, FXAA, zwei Bilder in Arbeit; je Fall ein Teil an, wie die Straße ihn einstellt: Verdeckung Radius 1,2 m voll mit 3 Ebenen zu 5 Schritten (`7_ao_half`: halb, 2 zu 3, wie `Quality` für Medium), weiche Schatten mit 24 Abgriffen, Suche 12, höchstens 32 Texel, HDR = Bloom, automatische Belichtung und eine Tabelle von 33 Punkten. `4_detail`, `6_all` und `8_all_ao_half` zeichnen die Straße mit Detailtexturen (und das Gelände dreiplanar mit Normalenkarten), die anderen dieselbe ohne. GPU-Zeit je Bild aus den Zeitstempeln (Median zweier Runden); der M2 hat unter Metal keine, dort der Abstand der Bilder. Am 2026-12-07: auf der RTX teilten andere Sitzungen die GPU (12 bis 15 % vor den Runden) und die CPU (100 %, Builds), die Runden streuen um bis zu 0,5 ms; der M2 ruhig (Last 4,8 vom eigenen Build kurz davor). ThinkPad (Iris Xe, T500) und Fedora (HD 610) waren an diesem Abend nicht erreichbar (SSH: Zeitüberschreitung), ihre Zahlen fehlen.

| ms je Bild | RTX 2070 SUPER (High) | M2 (Medium; Abstand) |
| --- | ---: | ---: |
| `0_old`: keiner der Teile (der alte Weg) | 0,77–0,85 | 2,47–2,53 |
| `1_ao`: Verdeckung voll | 2,09–2,10 | 16,98–16,99 |
| `7_ao_half`: Verdeckung halb, 2 × 3 | 1,26–1,34 | 6,37–6,40 |
| `2_soft`: weiche Schatten | 1,23–1,84 | 5,13–5,18 |
| `3_sky`: Himmelslicht | 0,81–1,25 | 3,06–3,11 |
| `5_hdr`: Bloom, Belichtung, Tabelle | 1,06–1,24 | 4,42–4,43 |
| `4_detail`: Detailtexturen, Gelände dreiplanar | 0,86–0,96 | 3,36–3,39 |
| `6_all`: alles, Verdeckung voll | 2,82–3,12 | 20,89–20,90 |
| `8_all_ao_half`: alles, Verdeckung halb | 1,98–2,01 | 10,29 |

- **Die Verdeckung ist der teure Teil**: voll auf der RTX +1,3 ms, auf dem M2 +14,5 ms; halb mit 2 × 3 +0,45 und +3,9 ms. Auf dem M2 kostet sie je Abtastung des Tiefenpuffers ein Vielfaches (vermutet, nicht gemessen: der Cache, die Abtastungen liegen bis zu 0,3 der Bildhöhe auseinander); XeGTAO liest dafür eine Mip-Kette der Tiefe, das ist nicht gebaut. Darum nimmt `Quality` für Medium die halbe Auflösung mit 2 × 3, für Low keine.
- **Weiche Schatten** kosten mit 24 Abgriffen +0,4 bis 1,0 ms (RTX) und +2,6 ms (M2); `Quality` nimmt 16 / 12 / 8. **Himmelslicht** und **Detailtexturen** sind fast frei (der Weg 1 allein: M2 +0,6 ms, RTX in der Streuung). **HDR** (das Bild in `Rgba16Float`, Histogramm, Bloom in sechs Stufen, letzter Durchgang) +0,3 ms (RTX), +1,9 ms (M2).
- **Alles mit halber Verdeckung**: RTX 2,0 ms (Ziel über 144 Bilder/s hält weit), M2 10,3 ms (rund 97 Bilder/s; der M2 ist Medium wie die Iris Xe, deren Ziel 60 Bilder/s sind).

## Was nicht getestet ist

Aus der Engine-Welle 1 (Rauch, Staub, Feuer): andere GPUs als die RTX 2070 SUPER und lavapipe (die Stufen `Medium` und `Low` sind nur mit ihren gröberen Werten auf der RTX gezeichnet, nicht auf schwacher Hardware gemessen), Android und iOS (gebaut für `aarch64-linux-android`, nicht gezeichnet), ein echtes Fenster auf dem Übungsplatz (dieselben Durchgänge offscreen), die zweite Warteschlange.

Aus GAME2 Welle 5 (das ruhige Bild): andere GPUs als die RTX 2070 SUPER und lavapipe (die Kosten auf schwächeren sind geschätzt), der Browser, Android und iOS (gebaut, nicht gezeichnet), Temporal zusammen mit der zweiten Warteschlange oder einer orthografischen Kamera in einem Spiel.

Aus GAME2 Welle 2a (Skinning): Android und iOS (gebaut für `aarch64-linux-android` und wasm32, nicht gezeichnet), die UHD 615 unter Windows, ein echtes Fenster (alles offscreen), posierte Meshes als Waffe vor der Kamera und mit durchsichtigen Materialien (beides geht durch die gewöhnlichen Wege, ohne eigenen Test), ein posiertes Mesh in zwei Szenen zugleich, das Entfernen eines posierten Meshes, während Bilder mit ihm in Flug sind, mehr als 65 535 Arbeitsgruppen in einem Bild (mehrere Dispatches; die Messung kommt auf 17 500).

Aus GAME2 Welle 2b (das Bild von Stil 1): ein echtes Fenster (alles offscreen), Android und iOS (gebaut, nicht gezeichnet), Iris Xe, T500, HD 610 und UHD 615 (am 2026-12-07 nicht erreichbar: die Tests liefen auf der RTX 2070 SUPER, dem M2 und unter Linux in WSL mit llvmpipe, ohne `ao`; im Browser auf der RTX), Firefox und Safari (nur Chrome), das Gelände mit Dreiplanar-Projektion und Normalenkarten gegen eine Referenz (nur angesehen: in den Bildern der Teststraße), die Detail-Normale gegen eine Referenz (nur dass sie nah wirkt), der Cartoon-Look mit Verdeckung, eine orthografische Kamera und die Waffe mit Verdeckung (gebaut, nicht geprüft), Umrisse über dem HDR-Bild, Bloom am Bildrand (der Test hält die hellen Flecken davon fern: dort kehrt der Klemm-Sampler Licht zurück), mehrere Szenen eines Renderers mit verschiedenen Varianten in einem Bild.

Aus G7j (Gelände): Android und iOS (gebaut für `aarch64-linux-android` und wasm32, nicht gezeichnet), ein Fenster (alles offscreen), die Umrisse über dem Gelände gegen eine Referenz (nur in den Bildern angesehen: mit der Vorgabe `crease` 0,5 ziehen streifend gesehene sanfte Hänge in der Ferne Linien, mit 3 kaum), Texturen der Schichten gegen den Strahlenwerfer (die Tests nehmen einfarbige Schichten), die gefilterten gröberen Stufen gegen eine Referenz (die Tests nehmen dieselbe Pyramide für GPU und Referenz), sehr große Höhenunterschiede je Zelle (Steilwände: die Boxen der Sichtbarkeit tragen sie, der Morph auch, geprüft ist rauer Boden bis rund 10 m je 5 m), eine Kamera hoch über dem Gelände (die feinen Stufen zeichnen weiter unter ihr), mehrere Szenen mit Gelände an einem Renderer gleichzeitig.

Aus G7f Teil 2: die Intel HD 610 (Fedora, nicht erreichbar am 2026-11-19), Android, Windows auf ARM64, ein echtes Fenster mit den neuen Durchgängen (alles offscreen), die Waffe mit einer orthografischen Kamera der Welt, Umrisse über durchsichtigen Instanzen (sie kommen danach und haben keine Linien), Partikel in einem 8-Bit-Ziel, für das der Shader sRGB kodiert, gegen eine Referenz (die Tests nehmen lineare Ziele), mehr als einige Tausend Partikel gegen die Referenz (die Messung nimmt 100 000), Texturen in der Referenz des Strahlenwerfers mit einer orthografischen Kamera (die Ableitungen der Referenz setzen ein Auge voraus), FXAA im Browser gegen die CPU (dort nur gegen Vulkan), Kachel-GPUs bei den zusätzlichen Durchgängen (Apple: gemessen nur, dass es stimmt).

Aus G7f: einander durchdringende durchsichtige Instanzen (sie liegen in der Reihenfolge ihrer Mittelpunkte; die Tests meiden das), Durchsichtiges in einem 8-Bit-Ziel, für das der Shader sRGB kodiert, gegen eine Referenz (gemischt wird dort in sRGB-Codes; die Tests vergleichen lineare 8-Bit- und sRGB-Ziele), sehr viele Entfernungen über lange Zeit (Löcher in den Pools, nur 400 Schritte), mehrere Threads, die Szenen eines Renderers gleichzeitig ändern (die Tabelle ist gesperrt, getestet ist ein Thread), die Zähler in Runden auf GPUs außer NVIDIA (siehe [Zähler der Listen](#zähler-der-listen-g7f)).

Aus G5e2: sRGB-Kodieren auf anderen GPUs als der RTX 2070 SUPER und Chromes D3D12 (die Funktion `pow` hat dort andere Genauigkeit; die Ansichten unter Linux und auf Android vergleichen mit dem Strahlenwerfer in sRGB-Stufen, `--test srgb` lief nur hier und am 2026-11-17 auf der HD 610 unter Linux, bestanden), 10-Bit-Ziele (`Rgb10a2Unorm` kodiert nicht), HDR-Ziele. Aus G5e1: mit Schatten, Lichtern und Umgebung in der Ansicht (die Tests nehmen fünf Formen unter der Sonne, die Messung die Galerie).

Aus den Listen je Alpha-Modus: andere GPUs (ob sie den frühen Tiefentest ohne `discard` wirklich ziehen, zeigt nur eine Messung dort), mehrere Szenen eines Renderers mit einem Klassenwechsel zwischen `prepare` und `record` (oben), Szenen mit sehr vielen Listen beider Klassen (Messung mit einer Liste je Klasse), der Klassenwechsel eines Materials mit 1 Mio. Instanzen (die Szene sieht dann alle Plätze an).

Aus G5d: die Verdeckung auf anderen GPUs, in 4K und in einem echten Fenster im Dauerbetrieb (das Fenster-Skript zeichnet sechs Bilder), Tiefenanhänge, die eine Array-Ansicht mit einer Schicht sind (die Pyramide liest `texture_depth_2d`; `lib/gpu` sagt die Dimension einer Ansicht nicht), Szenen, in denen Phase 1 lange nutzlos bleibt (eine Kamera, die in jedem Bild springt), Detailstufen in glTF-Szenen (kein `MSFT_lod`), die Rechen-Warteschlange auf GPUs ohne eigene Familie (der Rückweg ist mit `jfgui_GPU_COMPUTE=0` getestet), auf AMD (dort kostet concurrent sharing vielleicht etwas) und unter Linux.

Aus G5c: Schatten mit Dreiecken, die die nahe Ebene einer Kaskade schneiden (Pancaking), sehr flach stehende Sonne, Kaskaden auf anderen GPUs, Umgebungen aus echten HDR-Dateien (die Tests erzeugen ihre), große Seiten (über 64) und ihre Ladezeit, Normalenkarten, die mit MikkTSpace gebacken wurden (Facetten auf groben Meshes), Spotlichter mit Kegeln nahe π/2, sehr viele Lichter über 256.


Andere GPUs (AMD, Intel außer der HD 610 unter Linux und der UHD 615 unter Windows ohne Fenster; auf Telefonen nur ein Teil: unter Android die 3D-Ansicht der Taschen-Galerie auf dem Galaxy A56 ([GPU.md](GPU.md)), auf dem iPhone `srgb` und `pbr` ([APPLE.md](APPLE.md))), Vulkan 1.1 und 1.2 auf echter Hardware, die Tests unter Linux auf einer echten GPU (auf llvmpipe in WSL, Mesa 25.2.8, bestehen seit dem 2026-11-10 alle 26 Skripte; auf der HD 610 lief nur `--test all` ohne Fenster, [Tests](#tests)), `render3dtest` unter Android, Firefox (kopflos kein WebGPU), Safari, 4K, ein Fenster im Dauerbetrieb, ein verlorenes Gerät mitten in der Arbeit über den Rückgabewert hinaus, Szenen über 1 Mio. Instanzen, Zeiten im Browser. Aus G5b: Texturen mit mehr Ebenen, als eine Klasse auf diesem Gerät hat (2048), eine Klasse am Limit von 256 Ebenen im Browser, Texturen größer als 2048 außer dem einen Fall 4096 × 64, eine sehr große Zahl von Texturen in einem echten glTF (die Tests schreiben ihre Dateien selbst; Beispielmodelle von Khronos wären ein Download), Dateien mit `KHR_texture_transform` und weiteren UV-Sätzen.

## Was nicht gebaut ist

Aus GAME2 Welle 2a (Skinning): Detailstufen posierter Meshes, mehr als vier Gelenke je Ecke (die vier stärksten), Dual-Quaternion-Skinning, Morph-Ziele, Skinning nur sichtbarer Figuren oder nur geänderter Posen, eine gemeinsame Palette für alle Teile einer Figur, eine Liste je gehäutetem Mesh mit einem Versatz der Ecken je Instanz (gegen die vielen Zeichenbefehle auf Basis). Figuren, deren Gelenke sich jedes Bild ändern, gelten der Verdeckung wie bewegte Instanzen in Phase 1 als gesehen.

Aus GAME2 Welle 5: Bewegung von Durchsichtigem, von Spiegelungen und Schatten, Hochrechnen aus kleineren Bildern (die Szene klein gezeichnet, zeitlich auf die volle Größe gebracht). Aus GAME2 Welle 2b: Mehrfachstreuung in der Verdeckung (GTAOs Näherung nach der Albedo), Verdeckung der Spiegelung eigens (sie wirkt wie auf das diffuse Umgebungslicht), Schatten für Punkt- und Spotlichter, ein Cluster-Shading für die Laternen, Reflexionen im Bildschirmraum außer auf [Wasser](#wasser-game2-der-fluss), eine Tiefenpyramide für die Abtastungen der Verdeckung (XeGTAO liest ferne Abtastungen aus gröberen Stufen), ein Karis-Mittel gegen Glühwürmchen im Bloom (es bräche die Erhaltung des Lichts), Detailtexturen auf den Schichten des Geländes. (Skinning braucht keine Variante der Pipelines von `look.wgsl`: Der Pass der Welle 2a schreibt die Ecken vor dem Zeichnen, ein posiertes Mesh ist danach ein Mesh wie jedes andere und geht durch die Wege 1 bis 3.)

Aus G7j (Gelände): das Abschalten feiner Stufen, wenn die Kamera hoch steht, Verdeckung des Geländes selbst gegen die Pyramide (Stücklisten auf der GPU), Normalenkarten aus dem Höhenfeld (die Normale hat die Auflösung der Ecken), Rauheitstexturen der Schichten (Normalenkarten nimmt `TerrainDesc::normals`), acht Schichten, eine Höhenblende zwischen Schichten (die Gewichte entscheiden allein; auf der [Bodenkarte](#bodenkarte-game2-der-landstrich) entscheidet die Höhe).

Aus der Engine-Welle 1 (Rauch): Schatten des Rauchs auf Boden und Dinge, Rauch in Spiegelungen, Bälle im Raum der Waffe, Stöße an anderem als dem Boden unter der Quelle, eine Simulation, die auf Dinge reagiert; die Sortierung zwischen Rauch und Durchsichtigem (Rauch kommt nach ihm, also liegt er auch vor einer Scheibe, hinter der er steht). Was die weichen Partikel, Texturen, Drehung, Licht und Schatten aus der Liste der G7f angeht: Emitter mit `puff` haben sie.

Aus G7f Teil 2: SMAA (es gibt FXAA und die [zeitliche Kantenglättung](#zeitliche-kantenglättung-game2-welle-5)), weiche Partikel und solche mit Texturen, Drehung, Licht und Schatten außer bei Emittern mit `puff` ([Rauch](#rauch-staub-feuer-engine-welle-1)), Kollisionen von Partikeln, ein Überspringen der Sortierung bei nur additiven Partikeln, Partikel zwischen durchsichtige Instanzen sortiert (zwei Listen), Umrisse je Material (die Linien gelten für die ganze Szene; Kanten zwischen Objekten gleicher Tiefe zeigt der Tiefenpuffer nicht, eine Kennung je Pixel fehlt), Linien auf der fernen Seite einer Silhouette, durchsichtige Teile der Waffe, Schatten der Waffe, ein Glanzlicht im Cartoon-Material.

Aus G7f: ein Verschieben der Pools nach Entfernungen (Kompaktieren; keine Messung verlangt es), Schatten durchsichtiger Materialien, ein Sortieren der Dreiecke einer durchsichtigen Instanz und reihenfolgeunabhängige Durchsichtigkeit, ein Überspringen der leeren Schritte der Sortierung (indirekte Dispatches; die feste Zahl der Schritte kostet bei 131 072 Plätzen 0,13 ms), Zähler im Workgroup-Speicher (gemessen, langsamer) und mit Subgroup-Operationen (nicht auf allen Wegen da), `gltf::remove` (ein Import am Stück wieder entfernen; heute Instanzen, Materialien, Texturen und Meshes einzeln).

Aus den Listen je Alpha-Modus: ein Klassenwechsel eines Materials, der nur dessen Instanzen ansieht statt aller Plätze, eine Pipeline ohne `fs_shadow` für MASK-Materialien ohne Löcher in der Textur (das Material sagt MASK, die Textur könnte deckend sein; der Aufrufer weiß es) (die Zähler der Listen: seit G7f in Runden, [Zähler der Listen](#zähler-der-listen-g7f)).

Aus G5d: Verdeckung für die Schatten-Kaskaden, ein Reprojizieren der Pyramide des Bildes davor, ein Bau der Pyramide in einem Dispatch (heute einer je Stufe), feinere Stufen mit mehr als 2 × 2 Texeln je Test, `draw_indexed_indirect_count` mit Zusammenschieben leerer Listen (keine Messung trug es), eine Vereinfachung von Meshes in `render3d` selbst (`geom::simplify` macht sie), `MSFT_lod`, eine eigene Grenze in Texeln für kleine Werfer in den Kaskaden (gebaut, gemessen, wieder entfernt), der Einsatz der Rechen-Warteschlange in render3d (gemessen, kein klarer Gewinn), feinere Wartestufen in `submit_after`, eine Kopierwarteschlange.

Aus G5a heraus bewusst nicht: Skalierung 0 auf einzelnen Achsen (erlaubt, aber die Flächen ohne Normale werden schwarz; 0 auf allen Achsen versteckt eine Instanz sauber), Scherung (ein glTF-Knoten mit Scherung in der Weltmatrix wird ohne sie gezeichnet und gezählt), mehrere Ansichten (die Struktur ist da, `Scene` hält eine), mehr Instanzen, als ein Dispatch erreicht, MSAA (fehlt in `lib/gpu`), Schrumpfen von Kapazitäten, ein Rechen-Shader zum Bewegen. Aus G5b: Bindless auf Voll, Mip-Stufen auf der GPU, weitere UV-Sätze. Aus G5c: Cluster- oder Kachel-Shading für viele Lichter (die Messung verlangt es ab etwa acht), Tangenten aus der Datei oder MikkTSpace, Mehrfachstreuung (weißes Metall verliert bei Rauheit 1 bis 70 %), Schatten des Umgebungslichts (Verdeckung nur aus der Textur), Vorfiltern auf der GPU, RGBE-Leser, Überblenden zwischen Kaskaden und Ausblenden am Ende der Schattenweite ohne [weiche Schatten](#weiche-schatten-der-sonne) (mit ihnen gibt es beides), Schatten für Punkt- und Spotlichter, Auslassen kleiner Werfer in fernen Kaskaden.

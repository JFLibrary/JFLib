# Changelog of jflib-gltf

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Added

- Skins, animations and morph targets (G7i): `Document::skins`, `animations`, `morphs`, `rigs`, `animation_error`, `Limits::animation_values`, `Skin`, `Animation`, `AnimSampler`, `Channel`, `AnimPath`, `Interpolation`, `Morph`, `MorphTarget`, `NodeRig`; read as strictly as the rest but apart from it: a file whose animation part breaks a rule loads as before with the lists empty and the error in `animation_error`; morph targets are read, not applied; `write_document` refuses documents with them
- (game 2 wave 2a) `Document::vertex_skins` (JOINTS_n and WEIGHTS_n of a primitive's vertices, up to `SKIN_SETS_MAX` sets, normalized and unsigned forms), `VertexSkin`, `vertex_skin_error`
- (game 2 wave 5) `load_without_images`: a document with its images' sizes but without their pixels, for programs that have the textures elsewhere

## [0.2.2] - 2026-12-02

### Added

- `write_document(&Document)`: a document as a .glb (meshes with positions, normals, one uv set and u16 or u32 indices; materials by their factors, alpha mode, cutoff and double-sided; nodes with their local matrices; scenes) that `load` reads back as the same document. Textures, images and lights are refused (`Error::Unsupported`) rather than left out.

### Changed

- The JSON of .gltf and .glb files is read and written with jflib-formats (`formats::json`); the crate no longer depends on jflib-agent-core.

### Fixed

- Scenes are read and their instances counted without walking every node once per scene (scenes x nodes; nodes without a mesh never reached the limit), and a document keeps at most 64 different notes.
- write_document refuses a primitive without triangles (its accessor of count 0 made a file the reader refuses) and a .glb of 4 GiB or more (try_write_glb, new: write_glb cast its lengths to u32 unchecked).

### Security

- The image files read count against `Limits::buffer_bytes` together (each file again for every image naming it): only each file's size was limited.

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

First release on crates.io.

### Added

- `gltf::load(bytes, &mut files, &Limits)`: glTF 2.0 from a `.glb` or a `.gltf` (external files
  through the caller's closure, data URIs), told apart by the first bytes, into a `Document` that
  needs no GPU; `glb_chunks` for the parts of a `.glb`.
- Meshes of triangles (`Mesh`, `Primitive`) with positions, normals and one set of texture
  coordinates: byte strides, normalized texture coordinates, sparse accessors, accessors without
  a buffer, strips and fans as lists, flat normals where the file has none.
- Materials after pbrMetallicRoughness with their five textures, the alpha mode and
  `doubleSided`; textures, samplers and images, PNG and JPEG decoded through jflib-img-png and
  jflib-img-jpeg to straight-alpha RGBA.
- Nodes with their world matrices in `f64`, `Document::instances` (each node's primitives with
  its world matrix), `decompose` (translation, rotation, scale, a mirror as a negative x scale,
  and the shear left over), `trs_matrix` and `mat_mul`.
- `KHR_lights_punctual`: `Document::lights`, `Node::light`, `Document::lights_of`; the extension
  may stand in `extensionsRequired`.
- Files are read as untrusted input: every index, range and count is checked, `Limits` bounds
  sizes and counts before anything is allocated (`Limits::buffer_bytes` counts what each buffer
  really holds and the zeros of accessors without a buffer), URIs that leave the file's folder are
  refused, and any other required extension is `Error::Unsupported`.
- `write_glb`, `base64_encode` and `base64_decode`.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0

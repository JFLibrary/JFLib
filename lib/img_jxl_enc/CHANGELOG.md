# Changelog of jflib-img-jxl-enc

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.3.0] - 2026-12-30

### Changed

- The writer refuses an ICC profile past `img_jxl::icc::ICC_MAXSIZE` (16 MiB, the profile or its predicted stream) with `ERR_LIMIT` instead of writing a file the decoder refuses; the lossy writer, which leaves out an sRGB-like profile, does not check such a profile (U25)

### Fixed

- The ICC prediction of the profile written (eicc.rs): a lutAtoB or lutBtoA tag with many inputs made the size of its CLUT (the grid points of each input multiplied) overflow `usize`, a panic where overflow checks are on, as in a debug build; such a CLUT is now written unpredicted. A tag offset or size near the end of `u32` no longer overflows on 32-bit targets either (U25 review)

## [0.2.2] - 2026-12-02

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

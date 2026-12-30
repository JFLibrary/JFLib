# Changelog of jflib-img-jbig2

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.3.0] - 2026-12-30

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.2] - 2026-12-02

First release on crates.io.

### Added

- The JBIG2 decoder, written from ITU-T T.88: PDF's embedded form with its JBIG2Globals (`decode_embedded`) and JBIG2 files, sequential and random-access, every page (`decode_file`); generic regions (MMR; templates 0 to 3 with adaptive pixels and TPGDON; data of unknown length), refinement regions (templates 0 and 1, TPGRON), symbol dictionaries and text regions (arithmetic and Huffman with the standard and custom tables, refinement and aggregate coding, retained contexts, every reference corner, transposed), pattern dictionaries and halftone regions (skip, grids at any angle), intermediate, immediate and lossless regions, striped pages of unknown height, every combination operator; the segments are decoded once, in their order, a page's onto the page its association names (a damaged segment ends its page with what was decoded before it; the global segments and the other pages go on); a stream's work, its pages' and regions' pixels, is bounded (four times `Options::max_pixels` plus 2^22; `decode_file` leaves out the pages past it), bitmaps the allocator refuses are `Error::Limit`, and a symbol dictionary or text region whose arithmetic data has run out stops there instead of decoding up to that bound from the fill; `img_jbig2::CODEC` for img_all (it decodes the first page only).

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2

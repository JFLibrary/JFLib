# Changelog of jflib-archive

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Fixed

- `read` and `ZipFs`: a ZIP64 end-of-central-directory locator naming a record near the end of u64 made the offset of the record's size field overflow (a panic where overflow checks are on, as in a debug build); such a locator now counts as no ZIP64 record. Found by fuzzing (U25)

## [0.2.2] - 2026-12-02

### Added

- DEFLATE when writing: `write_with(entries, limits, Method::Deflate(level))` compresses with
  img_core's DEFLATE and is as deterministic as `write` (the same parts give the same bytes); a
  part that does not get smaller stays stored. `write` itself stays stored, byte for byte as
  before.
- ZIP64: `read` and `ZipFs` take ZIP64 end records, ZIP64 fields in central and local headers and
  64-bit data descriptors, and a version needed up to 4.5 (such archives were `Unsupported`).
  `write` and `write_with` add ZIP64 records only where an archive needs them: 65535 parts or
  more, a size or offset of 4 GiB or more.
- `Limits::ratio`: the highest ratio of a DEFLATE part's size to its compressed size, checked for
  parts over 1 MiB before they are inflated; a denser part is a ZIP bomb (`Limit`). The default,
  1032, is the most DEFLATE can reach and so refuses nothing. A part that claims more than that is
  `Invalid` before its buffer is allocated. `Limits` also derives `Debug`, `PartialEq` and `Eq`.
- `opc`, the Open Packaging Conventions (ECMA-376 Part 2) that DOCX and VSDX are built on, taken
  out of jflib-doc-io: `Package` (`read`, `from_entries`, `part`, `content_type`,
  `relationships`, `resolve`, `main_part`, `set_part`, `replace`, `remove_part`,
  `set_relationships`, `write`; parts nobody touched go back unchanged), `ContentTypes`,
  `Relationship`, `Rules` (macros, exact names, XML limits), `normalize` and `same_part` (part
  names compared ASCII case-insensitive and percent-escape aware), `rels_name`, `rels_source`,
  `parse_relationships` and `relationships_xml`.
- (JD17) archive::cfb reads compound files ([MS-CFB], Microsoft's open specification; the container of Office's binary formats): File::read(bytes, cfb::Limits) checks header, allocation tables and directory (sector numbers inside the file, every chain without loops, the sibling tree without cycles and each entry once, names as the specification allows, file, stream and directory bounded by Limits) and gives entries, children, find(&[path]) and stream(i); version 3 and 4, read only

### Changed

- DEFLATE and CRC-32 come from jflib-compress instead of img_core; the crate no longer depends on img_core.
- `archive::opc` reads and writes its XML through jflib-formats (`formats::xml`, `formats::encoding`); the crate no longer depends on jflib-base. `opc::Rules::xml` and `opc::Error::Xml` take `formats::xml::Limits` and `formats::xml::Error`, the same types as before (base's paths are re-exports of them).

### Fixed

- Archives with many parts: the checks for duplicate names and overlapping records take
  O(n log n) instead of quadratic time.
- write_with stores a part DEFLATE would pack past the writer's Limits::ratio: what is written within limits reads within them (a VSDX or XLSX with a large uniform part, written with the readers' ratio 200, was refused by the same reader).

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

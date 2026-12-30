# Changelog of jflib-doc-io

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.3.0] - 2026-12-30

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.2] - 2026-12-02

### Added

- clipboard_rtf_decode reads the double-byte code pages of Windows, 932, 936, 949 and 950, by \ansicpg or a font's \fcharset 128, 129, 134 and 136 (until now refused as unsupported): a lead byte and its trail byte, escaped or raw, make one character; a lead byte without its trail byte, text between them or two bytes that are no character are Error::Invalid. Johab (1361) stays unsupported

### Changed

- The DOCX reader's package checks (content types, relationships, part names) are jflib-archive's
  `opc` module with `Rules { exact_names: true, .. }`. DOCX files open, are refused and are saved
  exactly as before.
- DOCX parts, RIS and BibTeX are read through jflib-formats (`formats::xml`, `formats::encoding`); the crate no longer depends on jflib-base. Its API is unchanged.

## [0.2.1] - 2026-11-16

### Fixed

- HTML clipboard import: a long run of bare ampersands looked for the closing `;` through the whole rest each time (quadratic); a reference is looked for in its first 32 bytes only

## [0.2.0] - 2026-11-14

### Fixed

- A long formatted document can be saved: `encode_docx` (and so `save_docx`) reads its own output
  back, and the XML reader stopped at 30000 elements and 4 MiB a part, which some dozen pages of
  formatted text reach (`Error::Xml`). The parts that grow with a document's content (the text,
  the notes, the sources, the tables' identities) are now written and read up to 250000 elements
  and 8 MiB, the size a package holds in one part; `decode_docx` reads such documents too.
- HTML clipboard round trips keep the size of raised and lowered text: the import took the shown script size for the nominal one, so every copy and paste shrank such text by a third. The nominal size travels in `data-jf-size`.
- HTML clipboard round trips keep the line spacing: the import cut the decimals of `line-height` and rounds them now.
- A source list that `encode_sources` / `save_sources` writes loads back: `decode_sources` / `load_sources` read with the same limits, 8 MiB and 250000 elements (they stopped at 4 MiB and 30000, so a long list could be saved but not opened); `decode_bibliography` / `load_bibliography` take Word XML up to 8 MiB too

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

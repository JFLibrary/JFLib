# Changelog of jflib-doc-layout

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Fixed

- The caret has its place behind every space at the end of a line: `Line::trailing` (the UTF-8 offset and page x behind each) and `Line::wrapped` (the paragraph goes on in the next line without a line break). The spaces are still no fragments and have no part in the alignment, so painted and printed pages are the same; an editor could not tell where the caret goes behind them. A `\r\n` is one line break: `Line::end` stands before its `\r`, not between the two

## [0.2.2] - 2026-12-02

### Fixed

- A character or note mark wider than its line stands alone on a line, a line taller than the page alone on a page, both past the edge: content that can never fit made `paginate` fail with `Error::Limit` for the whole document (the note-aware paths keep their rules).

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

# Changelog of jflib-style-winui

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Changed

- A menu without icons and without rows that can be checked has no empty column at the left any more, as WinUI's MenuFlyout; it is up to 28 DIP narrower (at least 120 wide). An app whose toggles have no icon marks them with `CF_CHECKABLE` / `ST_CHECKABLE`, else the labels move when the first check mark appears

### Fixed

- The caption buttons' glyphs are 10 DIP as in Windows 11 (they were 6: the size left out the margin of Fluent's glyphs), the minimize line is sharp at 100 %
- Views and lists that scroll only vertically keep the room of the scroll bar (12 DIP) free beside their content, overflowing or not (`StyleList::scrollbar_room`), as in netlab: the bar no longer lies over the content's right edge. In a compact navigation pane it still floats, so the icons stay in the pane's middle

## [0.2.2] - 2026-12-02

### Added

- INFO names and describes the style in English, French, Spanish, Italian, Dutch, Polish, Arabic and Hebrew too (name.<lang>= / desc.<lang>= lines), for the setup's pages; so do the INFO files of BackupCraft's and jfOffice's styles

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

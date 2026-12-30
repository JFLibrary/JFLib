# Changelog of jflib-style-netlab

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.2] - 2026-12-02

### Added

- INFO names and describes the style in English, French, Spanish, Italian, Dutch, Polish, Arabic and Hebrew too (name.<lang>= / desc.<lang>= lines), for the setup's pages; so do the INFO files of BackupCraft's and jfOffice's styles

### Changed

- The ribbon (only ribbons use these; JFNetworker has none): a 92 DIP band in the panel colour
  from edge to edge with a frame line along its bottom (no frame at the sides), groups of 66 DIP
  controls with 16 DIP captions; the register row of `ui.ribbon_tabs` on the window colour,
  the selected register framed on three sides with a 2 DIP accent edge and open toward the
  band, File on the accent, context registers under a 3 DIP edge of their set's colour; key
  tips as small badges in the text colour. Large buttons (`ST_LARGE`) show a 32 DIP icon over up
  to two caption lines (a long caption breaks at its middle blank) and are 66 DIP high.

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

### Added

- NetLab is an official style of JFLib: `jflib` brings it like the other four, as
  `jflib::style_netlab` (its `STYLE`), as `jflib::style` with `JFLIB_STYLE=netlab`, and
  `cargo jflib package --styles netlab` builds it into an app's packages. With 0.1.0 an app
  named the crate itself; it now comes in the same version as `jflib`.

### Fixed

- Views that scroll only vertically keep the room of netlab's always visible scroll bar (10 DIP)
  free beside their content, overflowing or not (`StyleList::scrollbar_room`): the content no
  longer runs under the bar.
- The manifest names the licences of the fonts and the icon font the crate carries:
  `(MIT OR Apache-2.0) AND OFL-1.1 AND MIT` (it said `MIT OR Apache-2.0` alone).

## [0.1.0] - 2026-11-10

First release on crates.io, published on its own.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/jflib-style-netlab-v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/jflib-style-netlab-v0.1.0

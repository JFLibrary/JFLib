# Changelog of jflib-text

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.3.0] - 2026-12-30

### Added

- (game 2 lettering) `outline::Outline::polygons(tolerance)`: the glyph contours as polygons in font units (f64), quadratic and cubic curves flattened by Wang's bound to a tolerance, only + - * / (the same numbers on every target); `POLY_MAX_STEPS`

### Fixed

- A line with right-to-left text laid out without shaping (bidi.rs): the pen added advances and kerning wrapping and the caret arithmetic subtracted the run's ends in i32, so a font whose kerning sends the pen past the end of i32 overflowed (a panic where overflow checks are on, as in a debug build). The pen now saturates as in shaped runs, the carets are computed in i64. Found by fuzzing (U25). The pixel widths and positions rounded from that saturated pen (`width`, `width_n`, `draw`, `draw_n`, `caret_x`, `selection_spans`) added 255 or 128 in i32 and overflowed in turn once the pen saturated at i32::MAX; they round in i64 now (review). The carets inside a shaped cluster (shape_line) subtracted its ends in i32 as well and are computed in i64 too; `ascent`, `descent` and `line_h` added 255 or 128 to a units_fx of 2^31 - 128 (a small unitsPerEm at a large size) and round in i64 (review)

## [0.2.2] - 2026-12-02

### Added

- cff::Cff::outline_seac (the outline and the accent of an endchar with the arguments of seac, for a caller with the glyph names) and Cff::matrix (the FontMatrix in the outline's units); ttf::TtFont::cff (the CFF outlines of an OpenType font)
- Android's fonts.xml: `FontConf::system()` reads `/system/etc/fonts.xml` (also through `jfgui_FONTCONF`, recognised by its `<familyset>`): a named family prefers the families of its fonts (sans-serif -> Roboto), an `<alias>` accepts its target, a fallback family of a language (ja, ko, zh-Hans, zh-Hant) comes first in sans-serif (its `fallbackFor="serif"` fonts in serif), und-Zsye are the emoji; `sys_families()` lists the default family and every fallback family in the file's order, `sys_family(db, file, index)` the family of one of its fonts. `fallback.rs` tries those families in that order (Android: after the language's fonts, before the built-in list); `FontDb::face_by_file` and `fontdb::file_family` find a face by its file name and read a file's family name; built-in Android rules and fallback families stand in where the file is missing

### Changed

- fontconfig files are read with jflib-formats' forgiving `formats::xml::Lenient` instead of a reader of the crate's own (`fontconf`): a '>' inside a quoted attribute value no longer ends the tag, an unquoted value no longer ends the attributes; the system's 63 fontconfig files give the same rules as before.

### Fixed

- `segment::wrap_end` / `wrap_end_hyph` read the break opportunities in a window that grows while its text fits, and measure the rest of the paragraph only that far; every line scanned and measured the whole rest (quadratic over a long paragraph). A line start inside a character counts from that character's start (it panicked); words longer than about 256 characters are no longer hyphenated (they were found and hyphenated whole for every line).
- `segment::word_bounds` counts a run of regional indicators along instead of walking back over it for every pair (quadratic in the run).
- `Text::hit` measures the line once instead of every prefix up to the hit (quadratic in the index).
- A line with right-to-left characters (Hebrew, Arabic, ... or RLM, RLE, RLO, RLI) is laid out by the Unicode bidi algorithm also while shaping is off (bidi.rs; `Text::set_bidi`, on by default; `has_rtl`): its runs in visual order, a right-to-left run shaped with its TrueType / OpenType font (the fallback font, usually: Arabic joined, marks placed, brackets mirrored), other right-to-left text drawn cluster by cluster from the right with mirrored brackets. Measure, draw, `caret_x`, `hit` and `selection_spans` read the same layout; the last 128 such lines are kept. Lines without right-to-left characters keep their metrics and pixels. Before, such lines were drawn in logical order: Hebrew and Arabic read backwards ("מחיקה" as "הקיחמ") wherever shaping was off, in all of ui's controls

### Security

- CFF: a Private DICT is read to at most 64 KiB. Each of up to 256 font DICTs may name its own, and walking each to the end of the file was 256 times the file.

## [0.2.1] - 2026-11-16

### Fixed

- Line breaking with soft hyphens (`segment::wrap_end_hyph`) stops measuring the later soft hyphens once one does not fit. 30 KB of text with many of them froze the UI.
- The CFF charstring operator `roll` rotates in one pass. A roll of the whole CFF2 stack cost num × r moves while the budget counted one operator; such a font took about 35 s to load.

## [0.2.0] - 2026-11-14

### Added

- macOS and iOS: `FontDb` scans the system's font folders there (`/System/Library/Fonts`,
  `/Library/Fonts`, `~/Library/Fonts`), for the installed fonts and the system fonts that draw
  missing characters.

### Fixed

- `Text::set_system_fallback` also forgets the line it shaped last: a line shaped before the
  switch kept its old glyphs.
- Overflows that only a build with overflow checks saw (a debug build of an app without JFLib's profile aborted): the underline position of variable fonts, shaped glyph offsets near i32::MAX.
- macOS and iOS: the system fallback and `FontConf`'s built-in tables name Apple's fonts (Helvetica Neue, Hiragino, Heiti, Apple SD Gothic Neo, Thonburi, Kohinoor, Geeza Pro, ...); they named Linux families, so Chinese, Japanese, Korean and other scripts found no font there. Emoji still have none: Apple Color Emoji's glyphs are sbix bitmaps, which `text` does not draw

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

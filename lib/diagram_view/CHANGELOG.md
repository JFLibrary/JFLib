# Changelog of jflib-diagram-view

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Added

- (JD22) Blurred shadows on the CPU path, in PNG and JPEG, as `feGaussianBlur` in SVG and as a picture in PDF; `PageView::from_drawing` (a display list made elsewhere), `pdf::Sheets::overlay` (a second drawing over a sheet, unclipped: print headers and footers), `Metrics::line`
- (after JD22, Visio check) Shadows as one coverage (blurred, transparent, of pictures) are drawn from all their parts: texts by their glyph outlines, lines with joins, ends and dashes, pictures by their alpha; on the screen, in PNG and JPEG, as a picture in PDF (300 DPI without a blur) and as a group with an opacity and a filter in SVG; texts that lean or grow (oblique and magnified shadows)
- (after JD22, Visio check) `Paint::Pattern` on the screen, in PNG and JPEG (gfx), in PDF (clipped bands) and SVG (a mask)
- (JD52) image::adjusted: a picture with its shape's corrections; PageView keeps decoded pictures per source and corrections

### Fixed

- (after JD22, Visio check) Inner shadows (`SoftItem::inner`) on the screen, in PNG and JPEG, as a picture in PDF and as a filter in SVG (the shape's alpha less itself offset, feComposite out)

## [0.2.2] - 2026-12-02

First release on crates.io.

### Added

- (JD21, CN-06) Line jumps on the screen and in every export (rows of the connectors' Geometry, diagram_core::jumps: a connector whose jumps change is a changed shape)
- (JD8 rest) GIF (the first frame) and BMP pictures are decoded and drawn (`image::decode`, through
  img_gif and img_bmp); they were placeholders

- New crate `diagram_view` (`jflib::diagram_view`): draws a page's display list (diagram_core::render) on a render2d scene -- its CPU path without a device; gradient fills and pictures drawn by gfx between the scene's layers -- `PageView` (`draw`, `render`, `fit`), `FontSet` with the app's fonts and installed ones (`FontSource`), missing families substituted by class with a width factor, PNG and JPEG pictures decoded, placeholders for EMF and WMF
- `diagram_view::export` (JD12): pages as vector PDF through `jflib-pdf` (`pdf::write`: text in embedded subsets as wide as measured, gradients as shadings, hatches, pictures, the shapes' hyperlinks, a bookmark per page; `pdf::Sheets`: drawings on sheets of paper for printing), as SVG (`svg::write`: paths, text with its measured width, gradients, hatch patterns, pictures, links, shape data as attributes), as PNG and JPEG (`raster::render` at any resolution, a region, the page's colour or transparent; `raster::png`, `raster::jpeg`); `export::pages` (current page, all, a range), `export::links`, `export::page_name`

### Fixed

- PageView decodes each picture source once for all its items and keeps its pictures within PIC_BUDGET pixels (256 MB; past it a placeholder; PageView::picture_pixels says how many): 30 pictures of 4096 x 4096 held 2 GB. The CPU drawing passes over gradients and pictures outside the view, so they neither cost a pass of their own nor split the layers into passes.
- Export: SVG writes each picture once in <defs> and a <use> for each item (each item wrote its bytes again), gives a background page's shapes ids with their page (shape IDs are unique per page only: the same id twice), finds the links of shapes and their parents in a map; PDF reads and hashes each picture source once per page, not twice for each item; the link boxes of a page are gathered through a map.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
- (JD7) `PageView::update(&doc, &mut fonts, &shapes) -> Option<[f64; 4]>`: the changed top-level shapes again in the scene (entities updated in place where the structure stays), the changed box for a partial repaint; `diagram_view::Metrics`, the formula engine's `TextMetrics` with the fonts and substitutions pages are drawn with (TEXTWIDTH and TEXTHEIGHT give what is drawn); `FontSet` is `Clone` (a shared handle); `PageView::draw` keeps to the clip of its dc


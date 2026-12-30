# Changelog of jflib-img-core

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Fixed

- `io::decode_ex` (PNG, JPEG, BMP and GIF through `io::core_decode`): a header `meta::dims_check` refuses with ERR_DIMS (a side over IMG_MAXDIM) now gives ERR_DIMS under a memory budget too, at once, before the decoder (a side of 0 still reaches the decoder, which tells why: JPEG's height from DNL is ERR_UNSUPPORTED); the check went on to compute w * h * 4, which gave ERR_LIMIT and for 2^32 - 1 x 2^32 - 1 overflowed u64 (a panic where overflow checks are on, as in a debug build). Found by fuzzing (U25)

## [0.2.2] - 2026-12-02

### Added

- `icc_cms`: ICC colour transforms for every device space. `ColorTransform::new(src, dst, intent, flags)` takes profiles of class scnr, mntr, prtr or spac with grey, RGB, CMY, CMYK, 2 to 15 colours (nCLR, MCHn), Lab, XYZ or another three-channel space and a PCS of XYZ or Lab (dst `None`: the built-in sRGB): matrix/TRC, kTRC and lut8, lut16, mAB and mBA tags of 1 to 15 channels, all four intents, black point compensation (`ICF_BPC`) with LittleCMS's black point detection. `eval` converts one colour in f64; `ColorGrid` samples a transform of 1 to 4 inputs for many pixels (`eval`, `rows8`), prelinearised as LittleCMS does; `profile_info` reads a profile's header. Curves are clipped to 0..1 (ICC.1); an mAB or mBA without B curves is `ERR_HDR`. Within 0.0012 of LittleCMS 2.17 on the 74 profiles of tools/cms_check.py; abstract, link and named colour profiles and mpet tags give `ERR_UNSUPPORTED`, hostile ones an error, a non-monotonic curve of 2^20 entries as a destination builds in bounded time
- JDF_RAW_CMYK: a 4-component JPEG's samples as stored (YCCK after its YCC step, as libjpeg gives them) in the bytes R, G, B and A, for a caller with its own CMYK conversion
- `IMGF_JP2`: the slot of JPEG 2000, the one before `IMGF_SVG`, outside the static table (img_all fills it with img_jp2's codec); `register_slot` takes it as it takes `IMGF_SVG`, and `register_external` stops before it, so the external codecs keep their numbers 23 to 52 (a 31st external registration, which got slot 53 before, now gets 0, and a stored 53 now names JPEG 2000)
- `IMGF_JBIG2`: the slot of JBIG2, the one before `IMGF_JP2`, outside the static table (img_all fills it with img_jbig2's codec); `register_slot` takes it as it takes `IMGF_SVG`, and `register_external` stops before it, so the external codecs keep their numbers 23 to 51 (a 30th external registration, which got slot 52 before, now gets 0, and a stored 52 now names JBIG2)

### Changed

- `inflate`, `deflate`, `gzip` and `checksum` call jflib-compress, where the code lives now (`compress::deflate`, `zlib`, `gzip`, `crc32`, `adler32`); their functions keep their names, signatures, bytes and `ERR_*` codes. The internal code tables `inflate::{LBASE, LEXT, DBASE, DEXT, CLORDER, rev16}` are gone. The crate's licence is MIT or Apache-2.0 again; the zlib, miniz and stb_image notices moved with the code.

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

### Changed

- The format table gives Paint.NET files (`IMGF_PDN`) the MIME type `image/x-paint.net`; it was
  `image/x-PaintCraft`, a leftover of a renaming.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

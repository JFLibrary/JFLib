# Changelog of jflib

What changed in JFLib, seen from an app that depends on `jflib`: the facade's own changes and
the headlines of its crates. Each crate keeps a changelog of its own with the details, linked
below; the [repository's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md)
has everything, down to the test apps and tools. All of JFLib's crates share one version and are
released together. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Added

- `netfs` (Amazon S3, WebDAV and SFTP; not in the browser), `voice` (voice chat) and `anim` (skeletal animation)
- docs/UPGRADING.md in the repository: what an app on 0.2.2 has to change for 0.2.3, by the compiler's message and by
  what behaves differently

### Changed

- 0.2.3 breaks parts of the API although its number does not say so (docs/VERSIONING.md would ask for a new middle
  number; `jflib = "=0.2.2"` stays on the old one): `netpkt::ssh` and `netio::ssh`, `datastore` (whose stores are converted at their
  first open; 0.2.2 cannot read them afterwards), the widgets of diagram editors in `ui`, `diagram_core`. The changelogs
  of these crates have the details
- `docs/GUIDE.md` of the package is the whole developer guide in one file, written anew

## [0.2.2] - 2026-12-02

### Added

- `netio` on Android too (it needed plat's sockets, docs/ANDROID.md AN2); `update` still not there
- `jflib::cas` and `jflib::datastore` on Android too (`plat::fs` there since AN3, docs/ANDROID.md); docs.rs builds them for `aarch64-linux-android`

### Changed

- 0.2.2 has incompatible changes although its number does not say so (docs/VERSIONING.md would ask for 0.3.0): `netio::tls::Identity::key` is an `x509::PrivateKey` and `netio::tls::keysched` takes the hash; `netio::roots::verify_system` and `plat::certs::verify_tls_server` take more arguments and answer `Refused`; `netpkt::x509` is the crate `jflib-x509` (`CertSpec` is `CertBuilder`, `Cert::key` a `PubKey`, `Cert::fingerprint` a text); `netpkt::dns::RData` is `#[non_exhaustive]`; the tables of `img_core::inflate` are gone; `plat::gpu_thread_spawn` takes a boxed closure. `jflib = "=0.2.1"` stays on the release before

## [0.2.1] - 2026-11-16

### Changed

- The template: `.cargo/config.toml` has no Linux tables any more, so `cargo run` builds the app on
  Linux as on Windows and macOS, without `--target`; one static file keeps its two rustflags
  (commented there) and `--target`. A project made from a template up to 0.2.0 drops the
  `[target.*-unknown-linux-gnu]` tables of its `.cargo/config.toml` (with them it still builds
  with `--target`). Building a Linux program on Windows goes through `cargo jflib package` now.

## [0.2.0] - 2026-11-14

### Added

- Three crates join the facade: `jflib::render3d`, a 3D engine on the GPU layer with physically
  based materials, shadows, lights, occlusion culling and detail levels
  ([jflib-render3d](https://docs.rs/crate/jflib-render3d/latest/source/CHANGELOG.md));
  `jflib::gltf`, glTF 2.0 import of `.gltf` and `.glb` files
  ([jflib-gltf](https://docs.rs/crate/jflib-gltf/latest/source/CHANGELOG.md)); and
  `jflib::render2d`, a 2D renderer for CAD drawings with lines, arcs, curves, fills, hatches,
  dashes, blocks and transparency ([jflib-render2d](https://docs.rs/crate/jflib-render2d/latest/source/CHANGELOG.md)).
- NetLab is an official style: `jflib::style_netlab`, and `JFLIB_STYLE=netlab` makes it
  `jflib::style` ([jflib-style-netlab](https://docs.rs/crate/jflib-style-netlab/latest/source/CHANGELOG.md)).
- The feature `unwind` (it implies `std`, and both profiles say `panic = "unwind"`): a panic the
  app catches with `std::panic::catch_unwind` leaves it running, on any thread; one nobody
  catches still ends it with JFLib's crash report
  ([jflib-rt](https://docs.rs/crate/jflib-rt/latest/source/CHANGELOG.md)).
- macOS and iOS on Apple silicon: apps run natively, in windows through AppKit and UIKit, with
  the system's services, VoiceOver and, on the Mac, their menus in the menu bar
  ([jflib-plat](https://docs.rs/crate/jflib-plat/latest/source/CHANGELOG.md),
  [jflib-ui](https://docs.rs/crate/jflib-ui/latest/source/CHANGELOG.md)); the GPU layer has a
  Metal backend ([jflib-gpu](https://docs.rs/crate/jflib-gpu/latest/source/CHANGELOG.md)),
  updates replace a Mac app bundle ([jflib-update](https://docs.rs/crate/jflib-update/latest/source/CHANGELOG.md)),
  and `cargo jflib mac` and `cargo jflib package --formats dmg` make a Mac app and its disk image
  ([cargo-jflib](https://docs.rs/crate/cargo-jflib/latest/source/CHANGELOG.md)).
- Windows and Linux on ARM64, with crash reports that show the call chain and, on Linux, plugins
  and loadable modules
  ([jflib-rt](https://docs.rs/crate/jflib-rt/latest/source/CHANGELOG.md),
  [jflib-plat](https://docs.rs/crate/jflib-plat/latest/source/CHANGELOG.md)).
- The UI: views of GPU content beside the widgets (`ui.gpu_view`), phones and tablets
  (`ui.form_factor()`), what an app that hosts web content needs (canvases that take the
  keyboard, raw key events, input methods for fields it draws, more mouse cursors, popups at any
  point, a web page's accessibility tree), several files from one file dialog, `ui.calendar`,
  dock groups and syntax highlighting of JavaScript, CSS, HTML and WAT
  ([jflib-ui](https://docs.rs/crate/jflib-ui/latest/source/CHANGELOG.md)).
- The platform layer: an app can register as a web browser (`browser=1` in `PACKAGE`) and ask
  for its default status, print jobs of several pages (`plat::PrintDoc`) and drop effects per
  target ([jflib-plat](https://docs.rs/crate/jflib-plat/latest/source/CHANGELOG.md)).
- Smaller additions: ISO weeks in [jflib-datetime](https://docs.rs/crate/jflib-datetime/latest/source/CHANGELOG.md),
  limits of one's own for the XML reader in [jflib-base](https://docs.rs/crate/jflib-base/latest/source/CHANGELOG.md),
  a compute queue of its own on Vulkan in [jflib-gpu](https://docs.rs/crate/jflib-gpu/latest/source/CHANGELOG.md),
  SPIR-V to the Metal Shading Language in [jflib-shader](https://docs.rs/crate/jflib-shader/latest/source/CHANGELOG.md),
  and in [cargo-jflib](https://docs.rs/crate/cargo-jflib/latest/source/CHANGELOG.md) a style of
  the app's own in `package` and `test --features` and `--dir`.
- Every crate has a README of its own, the page crates.io and docs.rs show, and a CHANGELOG.md
  in its package.

### Changed

- `plat::dl_sym` and `plat::dl_close` are `unsafe fn`
  ([jflib-plat](https://docs.rs/crate/jflib-plat/latest/source/CHANGELOG.md)).
- The software math that replaces the x87 unit outside x86-64 is within about half an ulp
  ([jflib-rt](https://docs.rs/crate/jflib-rt/latest/source/CHANGELOG.md)).
- Large frames reach the screen faster: blits and the present step copy in bands on several
  threads ([jflib-gfx](https://docs.rs/crate/jflib-gfx/latest/source/CHANGELOG.md),
  [jflib-plat](https://docs.rs/crate/jflib-plat/latest/source/CHANGELOG.md)), and an unchanged
  accessibility tree is not built again ([jflib-ui](https://docs.rs/crate/jflib-ui/latest/source/CHANGELOG.md)).
- `cargo jflib package` packages an app with std for the system it runs on by default
  ([cargo-jflib](https://docs.rs/crate/cargo-jflib/latest/source/CHANGELOG.md)).

### Fixed

- Programs link with Rust 1.99 again: with 0.1.0 every program on Windows failed with
  "unresolved external symbol wcslen" ([jflib-rt](https://docs.rs/crate/jflib-rt/latest/source/CHANGELOG.md)).
- Deadlocks in channels and async tasks, races in the worker pool, a crash report that could
  hang, and calls on the UI thread's state from other threads, which panic now instead of racing
  ([jflib-plat](https://docs.rs/crate/jflib-plat/latest/source/CHANGELOG.md)).
- A backup could lose its new chunks to a garbage collection on another thread
  ([jflib-cas](https://docs.rs/crate/jflib-cas/latest/source/CHANGELOG.md)); long formatted
  documents are saved again ([jflib-doc-io](https://docs.rs/crate/jflib-doc-io/latest/source/CHANGELOG.md)).
- Text boxes with the same id in two windows no longer share their caret and undo, and several
  inputs that made the UI panic are handled ([jflib-ui](https://docs.rs/crate/jflib-ui/latest/source/CHANGELOG.md)).
- `cargo jflib package` builds its stubs from the app's own JFLib checkout and always with
  `panic = "abort"`, and the Windows setup removes every file it installed
  ([cargo-jflib](https://docs.rs/crate/cargo-jflib/latest/source/CHANGELOG.md),
  [jflib-installer](https://docs.rs/crate/jflib-installer/latest/source/CHANGELOG.md)).

### Security

- The Markdown, HTML and rich-text views open only http, https and mailto links by themselves
  and read no images from network or device paths
  ([jflib-ui](https://docs.rs/crate/jflib-ui/latest/source/CHANGELOG.md)); `plat::open_url`
  takes only absolute URLs, so a path can no longer start a program
  ([jflib-plat](https://docs.rs/crate/jflib-plat/latest/source/CHANGELOG.md)).
- Hostile files are bounded: JPEG XL, JPEG XR, HEIF, TIFF, paint.net and SVG images, and Ogg
  Vorbis sounds can no longer make a small file allocate gigabytes or decode for minutes
  ([jflib-img-jxl](https://docs.rs/crate/jflib-img-jxl/latest/source/CHANGELOG.md),
  [jflib-img-jxr](https://docs.rs/crate/jflib-img-jxr/latest/source/CHANGELOG.md),
  [jflib-img-heif](https://docs.rs/crate/jflib-img-heif/latest/source/CHANGELOG.md),
  [jflib-img-tiff](https://docs.rs/crate/jflib-img-tiff/latest/source/CHANGELOG.md),
  [jflib-img-pdn](https://docs.rs/crate/jflib-img-pdn/latest/source/CHANGELOG.md),
  [jflib-img-svg](https://docs.rs/crate/jflib-img-svg/latest/source/CHANGELOG.md),
  [jflib-plat](https://docs.rs/crate/jflib-plat/latest/source/CHANGELOG.md)).
- The packet dissector no longer panics on packets from the network
  ([jflib-netpkt](https://docs.rs/crate/jflib-netpkt/latest/source/CHANGELOG.md)).

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

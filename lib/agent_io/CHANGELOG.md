# Changelog of jflib-agent-io

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

### Fixed

- `serve_stdio`: only the protocol's responses reach stdout, as its documentation says: from the call until the
  process ends, what the program writes with `plat::write_stdout` goes to stderr
  (`plat::stdout_for_protocol`). An app's dry runs (`sound: NAME`, `tray: ...`) wrote between the responses

## [0.2.2] - 2026-12-02

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

### Added

- macOS and iOS: `ipc::Server`, the local endpoint for the current user, as on Windows and Linux.
  It is a Unix socket with mode 0600 in a private folder (`/tmp/jfgui-agent-<uid>` on macOS, the
  app's own temporary folder on iOS), and the peer's user is checked with `getpeereid`.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...HEAD
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

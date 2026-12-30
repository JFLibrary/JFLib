# Changelog of jflib-voice

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.3.0] - 2026-12-30

First release on crates.io.

### Added

- `Chat`: a client's voice chat: push to talk, voice activation or an open microphone, 64 channels,
  who speaks, and for each speaker mute, volume, a place in stereo and a filter of the app's own
- `Relay` and the trait `Hearing`: the server's side: rooms, who may speak where, who hears whom and
  how loud, the loudest voices for each listener, an allowance for each speaker, mute by the server;
  what is under way when somebody changes rooms is heard in neither of them
- `codec`: speech at 16 kHz in packets of 20 ms and a constant 20 to 80 bytes (8 to 32 kbit/s), lost
  packets covered, version 1 of its bit stream
- `front`: level control and voice activation for a microphone; `jitter`: the jitter buffer; `mix`:
  voices into stereo

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.3.0

# Changelog of jflib-anim

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Added

- `jflib-anim` (new, G7i, game 2 wave 1a): skeletal animation without a GPU, the same bits on every target: skeletons and poses (`Skeleton`, `Pose`, model space through the hierarchy), clips with glTF's step, linear (slerp) and cubic-spline keys, looping or clamped, events and root motion (`Clip`, `Track`, `RootMotion`, also across loops), blending by weights, per-bone masks, an additive layer and `BlendSpace1D`, a state machine with fades (`Machine`, `Runtime`: a step and a pose allocate nothing), two-bone IK with a pole, look-at with limits (`ik`), skeletons and clips from glTF skins and animations (`Rig`)

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3

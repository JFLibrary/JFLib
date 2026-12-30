# Changelog of jflib-wgsl

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.2] - 2026-12-02

### Fixed

- An override-sized workgroup array is at least 1 long in SPIR-V compiled with the defaults (max(n, 1) as specialization constant operations): specialized later to 0 or a negative value it was empty, and the robust index clamp and its zero initialisation were unbounded.
- An assignment to a swizzle of a vector in memory (`v.xz = ...`) stores only those components in SPIR-V. It loaded and stored the whole vector, a race with other invocations writing its other components.
- The "meintest du" suggestions compute the edit distance only near the diagonal (a whole table over two names of 50000 characters was 2.5e9 steps per candidate), and past `MAX_ERRORS`, whose messages are dropped, no unknown name walks every known one.
- `false && f()` / `true || f()` with a runtime right side is no const-expression (as Tint): it was folded to the constant, so `const c = false && f();` was accepted.
- SPIR-V: a && b and a || b go through a u32 variable (1 for true) instead of a bool one. Intel's Windows driver (UHD 615, 31.0.101.2135) took such a bool for false in large fragment shaders (render2d's fs_fill: the pass of a dash pattern, the end of an arc in an insert); with OpPhi instead it went wrong in far more places. The embedded SPIR-V of render2d and render3d is written again

## [0.2.1] - 2026-11-16

### Fixed

- `atomic<vec2<u32>>` (`enable atomic_vec2u_min_max;`) is refused outside the storage address space. A workgroup variable of it was taken, and `workgroupUniformLoad` of it panicked in the SPIR-V backend.

## [0.2.0] - 2026-11-14

### Fixed

- A compound assignment of a vector with a scalar (`v += 1.0`, `v -= s`, `v /= 2.0`, `w += 1` of an integer vector, also through a swizzle) splats the scalar as `v + 1.0` does. In SPIR-V `v += 1.0` became a multiplication by 1.0 (`-=` and `/=` alike), and integer vectors gave invalid SPIR-V; a float `v *= s` stays a vector times a scalar.
- A module whose SPIR-V needs an instruction longer than 65535 words (a name of 262,140 characters or more, a constant with that many components) is a compile error instead of a broken module.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

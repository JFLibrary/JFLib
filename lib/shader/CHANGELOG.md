# Changelog of jflib-shader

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

- `reflect::constant_values` measures each type once and refuses constants of more than 4 Mi words in all: nested composites, a ConstantNull of a huge array or nested structs took any amount of memory or exponential time when a compute pipeline was made.
- The validator refuses a composite type that names itself or a type declared after it (`Rule::Type`): the layout's walks over such a cycle overflowed the stack; layout sizes past u32 are None, a scalar of no whole bytes has no layout (a divisor of 0).

## [0.2.1] - 2026-11-16

No changes in this crate. It was released with the others because all of JFLib's crates move together.

## [0.2.0] - 2026-11-14

### Added

- `shader::msl`: SPIR-V to the Metal Shading Language. `msl::translate(words, &msl::Options)`
  gives an `Msl` with the source text and, per entry point (`msl::Entry`), the MSL function's
  name, the workgroup size with the constants substituted, the slot of each resource, whether it
  reads push constants (`PUSH_SLOT`), buffer sizes (`SIZES_SLOT`) or `DrawIndex`
  (`DRAW_INDEX_AT`), and the locations of its vertex inputs. jflib-gpu's Metal backend translates
  every module with it, so the SPIR-V of jflib-wgsl and of this crate's builder runs on macOS and
  iOS unchanged.
- The translation substitutes specialization constants (`Options::spec`), turns arrays of images,
  samplers and storage buffers into Metal 3 argument buffers (MSL 3.0), wraps signed integer
  arithmetic as SPIR-V does, clamps image reads into the image and drops stores outside it, as
  WGSL allows.

### Fixed

- An instruction longer than SPIR-V's 65535 words is written with the word count 0, which no reader accepts, instead of a count that wrapped and made its operands look like the next instructions.

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

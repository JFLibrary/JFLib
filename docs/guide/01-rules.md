# 1. Rules of the code base

This chapter lists the rules that all code in the JFLib repository follows. You need them when you change
the library or write an app inside the repository. An app of your own may follow them as it likes.
`build_rs.py` checks the rules before every build. To run this check alone:

```sh
python build_rs.py check --quick
```

## Write an app of your own

`#![no_std]` means that a crate does without Rust's standard library. It is the best choice for your own
app too: JFLib's runtime brings the entry point, the panic handler and the allocator. Other `no_std`
crates are allowed there.

Does your app need a crate that uses `std`? Turn on the feature `std` of `jflib`. Then `std` brings those
three parts, and every `std` crate links. [Chapter 2](02-skeleton.md) shows how, under "An app with std".

> **Warning:** Code that makes system calls of its own passes by `plat`, so `PERMISSIONS` does not see it.
> Examples are `std::fs`, `windows-sys` and `rustix`. Only the line `sandbox` in the manifest confines such
> code, as far as the operating system enforces the manifest. See [PERMISSIONS.md](../PERMISSIONS.md), "OS sandbox".

## Follow the rules of the repository

### Crates and dependencies

| Rule | Details |
|---|---|
| `#![no_std]` everywhere | Only `core` and `alloc` may be `extern crate`d. |
| No foreign crates | `build_rs.py` refuses `std` and every foreign dependency. |
| Everything is a Cargo package | Every crate and app belongs to the workspace in the root `Cargo.toml`. `build_rs.py` builds through Cargo. |
| Edition 2024 | `gen` is a keyword, so you cannot use it as a name. |
| No warnings | A warning fails the build (`-D warnings`). |

### System libraries

JFLib brings its own fonts, icons and codecs. From the system it uses very little:

| System | Allowed |
|---|---|
| Windows | kernel32, user32 and gdi32. Other DLLs only through `GetProcAddress`, inside `plat`. |
| Linux | nothing but syscalls |

### Unsafe code

`unsafe` is allowed only in `rt`, `simd`, `plat` and `gpu`. An app needs no more than the safe interfaces of
these four crates.

| Code | Attribute |
|---|---|
| every other library crate and style crate | `#![forbid(unsafe_code)]` |
| apps | `#![deny(unsafe_code)]`. The only exception is the entry point `ui::main!`. |

### Texts and colours

* Strings are UTF-8 everywhere. The apps' UI texts are German.
* Colours in the API are `0xAARRGGBB` with straight alpha: the colour values are not multiplied by the alpha.
* Images and layers are premultiplied (`gfx::FMT_PARGB`).
* Effects work on straight `FMT_ARGB`.

## Keep float results reproducible

Some library code must stay bit-identical to the assembly reference. There, float code keeps a fixed order of
operations. App code needs this only when it promises reproducible output.

| Instead of | Use |
|---|---|
| FMA (multiply and add in one step) | separate operations |
| your own SSE conversions | `rt::fx`: `cvtt`, `cvtd`, `minsd` and others |
| your own x87 steps | `rt::x87` |

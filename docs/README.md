# JFLib documentation

JFLib is a GUI library in Rust with its own renderer, fonts, codecs and platform layer, and what
apps need around it: files, the network, documents, the GPU. [`../README.md`](../README.md) is the
way in; this page lists the documents of this folder. The website builds the main ones into
[jflib.org/docs](https://jflib.org/docs/). Documents marked (German) are plans and references kept
in German.

## Writing apps

| Document | Content |
|---|---|
| [GUIDE.md](GUIDE.md) | writing an app, 40 chapters in [guide/](guide): the model, layout, every widget family, menus, dialogs, windows, files, codecs, threads, effects, the test script language, testing, pitfalls. In German: [GUIDE.de.md](GUIDE.de.md) |
| [API.md](API.md) | the API reference, generated from the doc comments (`python tools/gendoc.py`, `--check`) |
| [STYLES.md](STYLES.md) | the style model (`ui::Style` + sub-traits), the styles, writing and checking a style |
| [VFS.md](VFS.md) | one file namespace: `app://` (bundled `apps/NAME/assets`), `config://`, `data://`, `cache://`, `mem://`, your own mounts (folders, overlays, ZIP) |
| [PERMISSIONS.md](PERMISSIONS.md) | `apps/NAME/PERMISSIONS`: the files, programs, URL schemes, plugins, printing and network addresses an app may use, and how `plat` enforces them |
| [SECRETS.md](SECRETS.md) | `plat::secret`: passwords, tokens and keys in the Credential Manager (DPAPI files for large values) and the Secret Service, the `secrets` permission, limits |
| [PACKAGING.md](PACKAGING.md) | `tools/package.py`: setup.exe with a choice of style, the .deb, AppImage (runtime `apps/appimagert`), RPM .spec, Flatpak, MSIX, icons, `apps/NAME/PACKAGE`, signing (Authenticode, MSIX, apt repository, Android release key), `pkg_check.py`; the setup's languages, all-users installs and quiet mode, `setup_check.py` (Windows or Wine) |
| [UPDATES.md](UPDATES.md) | `lib/update`: signed update channels, background download, putting in place at the next start, health marker, rollback |
| [VERSIONING.md](VERSIONING.md) | the library's version and the apps' own (`rt::app_version!()`), what the public API is, the SemVer rules, deprecations, `build_rs.py api-diff` / `release`, the [changelog](../CHANGELOG.md) |
| [UPGRADING.md](UPGRADING.md) | what an app has to change for a release that breaks the API: from 0.2.2 to 0.2.3 |
| [AGENT_WEB.md](AGENT_WEB.md) | modular source layout, opt-in CLI/JSON/MCP control, shared browser host, capabilities and measured platform coverage |

Every crate under `lib/` has a `README.md` with examples and a `CHANGELOG.md` of its own.

## Graphics and games

| Document | Content |
|---|---|
| [GPU.md](GPU.md) | `lib/gpu`: compute, rendering, swapchains, the UI's output through the GPU, each platform's state (German) |
| [WGSL.md](WGSL.md) | `lib/wgsl`: from WGSL text to a checked module, SPIR-V and MSL (German) |
| [SHADER.md](SHADER.md) | `lib/shader`: writing, reading and validating SPIR-V (German) |
| [RENDER2D.md](RENDER2D.md) | `lib/render2d`: the 2D renderer for CAD, text, snapping, DXF, the CPU path (German) |
| [RENDER3D.md](RENDER3D.md) | `lib/render3d`: meshes, materials, light and shadows, visibility on the GPU (German) |
| [GLTF.md](GLTF.md) | `lib/gltf`: glTF 2.0 import (German) |
| [GAME.md](GAME.md) | the plan of the game engine, stages G7a to G7p (German) |
| [GAMECORE.md](GAMECORE.md) | `lib/game`: entities, the fixed tick, input actions, cameras (German) |
| [PHYSICS.md](PHYSICS.md) | `lib/physics`: collision, rigid bodies, the character controller (German) |
| [ANIM.md](ANIM.md) | `lib/anim`: skeletons, clips, blending, a state machine, root motion, IK; figures of rigid parts (German) |
| [GEOM.md](GEOM.md) | `lib/geom` and `apps/modeltool`: models described in JFScript (German) |
| [TRANSPORT.md](TRANSPORT.md) | `lib/netchan` and WebSocket: message channels for games (German) |
| [NETCODE.md](NETCODE.md) | `game::net`: server, prediction, snapshots, rooms (German) |
| [VOICECHAT.md](VOICECHAT.md) | `lib/voice`: voice chat for several people: the codec, the jitter buffer, rooms and channels, the server's relay (German) |
| [GAME1.md](GAME1.md) | the first game on the engine (German) |
| [GAME2.md](GAME2.md) | the plan of the second game: a town in 1912, single player, a large world (German) |
| [LEISTUNG_PLAN.md](LEISTUNG_PLAN.md) | what is left to gain in speed and memory: every piece with its state and its measure (German); the research and measurements behind it: [ENGINE_LEISTUNG.md](ENGINE_LEISTUNG.md) |

## Platforms

| Document | Content |
|---|---|
| [ANDROID.md](ANDROID.md) | Android: threads, network, files, printing, fonts (German) |
| [APPLE.md](APPLE.md) | native macOS and iOS, Metal, the iPad (German) |
| [INTEL_MAC.md](INTEL_MAC.md) | Macs with an Intel processor (German) |
| [VOICEOVER.md](VOICEOVER.md) | VoiceOver on Mac and iPhone (German) |
| [ARM64.md](ARM64.md) | Windows and Linux on ARM64 (German) |
| [WASM_COMPUTE.md](WASM_COMPUTE.md) | SIMD and parallel jobs in the browser (German) |
| [LINUX_TESTPLAN.md](LINUX_TESTPLAN.md) | what is checked on real Linux desktops (German) |

## The project

| Document | Content |
|---|---|
| [ROADMAP.md](ROADMAP.md) | where the library is going: goals, stages up to 1.0, the work list with its measures (German) |
| [ROADMAP_2026.md](ROADMAP_2026.md) | the archive: the survey of October to December 2026, which comments and the changelog cite as ROADMAP §1 to §13 (German) |
| [CRATES.md](CRATES.md) | how JFLib became crates on crates.io (German) |
| [PLAT_INPUTS.md](PLAT_INPUTS.md) | Other programs' data in `plat`: clipboard, drag and drop, Wayland, X11, D-Bus, the agent interface; how each way is bounded, where its `unsafe` is, what tests it (`plattest --test wirefuzz`), what is open |
| [EXTERNAL_SUITES.md](EXTERNAL_SUITES.md) | Wycheproof, x509-limbo, tlsfuzzer and TLS-Anvil against `lib/crypto`, `lib/x509` and netio's TLS: the commands, the results, every failure with its cause |
| [JFGUI_RENAME.md](JFGUI_RENAME.md) | the check of the rename to jfgui, October 2026 (German) |
| [S5_MEASUREMENTS.md](S5_MEASUREMENTS.md) | JFScript measured against its targets (German) |

## Older names

JFLib was first written in x86-64 assembly (jfguiLib) and then rebuilt in Rust. Some documents and
module headers still name the old places: `RustLib/` is this repository's root, and `legacy/`
(a source like `[src/gfx/raster.s]`), `rewrite/` and `booksAndContext/` are not part of it. What the
code has to do stands in the module headers.

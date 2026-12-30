# Changelog of jflib-gpu

What changed in this crate. All of JFLib's crates share one version and are released together;
the [library's changelog](https://github.com/JFLibrary/JFLib/blob/main/CHANGELOG.md) has the
whole picture. The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) as JFLib's
[VERSIONING.md](https://github.com/JFLibrary/JFLib/blob/main/docs/VERSIONING.md) describes.

## [Unreleased]

## [0.2.3] - 2026-12-30

### Added

- (engine wave L2) `Device::memory_budget() -> Option<MemoryBudget>`: what the system lets the device use now and what the process uses (Vulkan with VK_EXT_memory_budget, Metal on macOS; None in the browser)

### Changed

- (engine wave L2) Vulkan: a write to a buffer or texture submits the uploads so far once more than 64 MB are staged, so a world that puts a gigabyte up before its first frame no longer holds all of it in staging buffers at once

### Fixed

- Windows, Vulkan: a request for GPU memory the driver refuses is made again for up to a second. While Windows grows its page file every request fails, however empty the graphics card is, and one refused block cost a window's 3D view its device (the picture stopped with "out of GPU or host memory")
- A buffer larger than the driver makes (VkPhysicalDeviceMaintenance4Properties::maxBufferSize, which drivers name from Vulkan 1.3 on) is OutOfMemory at once; vkCreateBuffer was asked for it, which Vulkan forbids

## [0.2.2] - 2026-12-02

### Fixed

- Vulkan staging: an upload above half a staging chunk gets a buffer of its own rounded up to 64 KiB, no longer at least 512 KiB (a canvas tile of 256 KiB took 512), and once the GPU is done with them only one of the largest such buffers stays for the next second: a frame of 130 tiles kept all 130 (65 MiB of host memory, in the process's working set) until then.
- Vulkan memory: an empty block is kept for reuse only up to twice the pool's first size (8 MiB of device memory, 2 MiB of host memory), and a pool with nothing left in it starts again with a block of that size. A burst that grew the blocks to 64 MiB (a zoom over canvas tiles) left an empty 64 MiB block behind for good, and every later block started at 64 MiB.
- Vulkan, several threads: a buffer or image dropped while another thread has taken the pending uploads but not submitted them yet is destroyed only after their submission. It took the next submission's value, which could be another thread's submission without the uploads, and the driver then copied from or into a destroyed buffer.
- Vulkan: a dropped timestamp query pool waits for the open upload like a buffer (a device without hostQueryReset records its reset there); a swapchain whose images or semaphores could not all be made is not kept half (the next acquire indexed its empty lists); a swapchain's surface is kept until the swapchain is destroyed (the Swapchain's own surface went first when it was dropped).
- Browser: `write_texture` checks that the region's bytes lie inside the data after the offset (only the offset was checked, and writeTexture read past the slice).
- Metal: binding a Bindless table keeps what it holds retained while useResources reads it; the ids were taken under the table's lock and handed to Metal after it, so a set_* on another thread could free a texture first (a dangling pointer to Metal).
- Metal: the swapchain's throttle counts per layer what was presented and what reached the screen, and per swapchain only what is taken and not presented; the layer's entry goes with its last surface. A new swapchain on a window's layer (after a lost one) did not see the old one's drawables on their way, so nextDrawable could block up to a second, and dropping a second surface reset the count, so the window drew about once a second.
- Vulkan: a render pass that recorded no draw clears its clearing attachments once more at its end (vkCmdClearAttachments). On Intel's Windows driver (UHD 615, 31.0.101.2135) a pass that only cleared, after a global barrier earlier in the command buffer, was written after the copy behind it, so the copy read the image before (render3d's empty scene showed the frame before); the barriers are Vulkan's, with a draw in the pass it was right
- Metal swapchains: present counts the frame off its own swapchain, and a present that fails no longer counts as on its way to the screen (nextDrawable waited up to a second a frame for it).

## [0.2.1] - 2026-11-16

### Added

- Metal on Intel Macs (`x86_64-apple-darwin`): `MTLSize` results through `objc_msgSend_stret`; built and run under Rosetta 2 (on the Mac's own GPU), not checked on an Intel or AMD GPU ([INTEL_MAC.md](https://github.com/JFLibrary/JFLib/blob/main/docs/INTEL_MAC.md))

### Changed

- Metal on an Intel Mac's GPU (Mac2 without an Apple family) reports subgroup sizes from 8 to 64 (`Limits::subgroup_min_size`, `subgroup_max_size`: the driver chooses per pipeline), and `Device::create_compute_pipeline_sized` takes only 0 there; Apple's GPUs stay at 32
- Linux: the build script sets `--cfg jfgui_glibc` (Vulkan through the system's dynamic linker)
  also without std, unless `-C target-feature=+crt-static` asks for one static file; so a JFLib
  app builds on Linux with plain `cargo run`, no flags and no `--target`.

## [0.2.0] - 2026-11-14

### Added

- A Metal backend for macOS and iOS (`aarch64-apple-darwin`, `aarch64-apple-ios`,
  `aarch64-apple-ios-sim`) with the same types and methods as on Vulkan. `ShaderModule::from_spirv`
  translates the SPIR-V to the Metal Shading Language through `shader::msl`; the device's timeline
  is an `MTLSharedEvent`, and a command buffer that ends in an error loses the device as a driver
  reset does on Vulkan. `jfgui_GPU_VALIDATE=1` turns on Metal's API validation. Not on Metal yet:
  timestamps and a compute queue of its own.
- Swapchains on Metal sit on a `CAMetalLayer` (BGRA8, the sRGB colour space, three drawables);
  they present with `Fifo` only (`Mailbox` and `Immediate` become `Fifo`), and `try_acquire` never
  waits.
- Level `Voll` on Metal for devices with Metal 3 (A14, M1 and newer): bindless tables as Metal 3
  argument buffers, `draw_indexed_indirect_multi` as a loop of indirect draws,
  `draw_indexed_indirect_count` through a compute pass while the render pass is suspended, draw
  parameters and subgroups. Other devices and the iOS simulator get `Basis`.
- A queue of its own for compute and copies on Vulkan, only when asked for:
  `Adapter::create_device_with(&DeviceDesc, &DeviceOptions)` with `DeviceOptions::compute_queue`
  (`DeviceOptions` is `#[non_exhaustive]`: start from `DeviceOptions::DEFAULT` or use
  `with_compute_queue()`). `Device::compute_queue()` gives `Option<&ComputeQueue>` with `encoder`,
  `submit` and `submit_after`: a queue family without graphics where the device has one, `None`
  in the browser, on Metal, when not asked for and with `jfgui_GPU_COMPUTE=0`. With it, buffers and
  textures other than render targets are shared by both families; render passes stay on the
  device's queue. `create_device` keeps one queue and exclusive resources, as in 0.1.0.
- `Queue::submit_after(&[id], ..)`: a submission that waits for earlier ones of either queue
  through their timelines. `Device::wait`, `is_done` and `wait_idle` cover both queues.
- `TextureView::usage` (what its texture may be used for) and `TextureView::same` (the same view
  or a clone of it, not merely one of the same range: a key for a cache).

### Changed

- Validation with `jfgui_GPU_VALIDATE=1` on Vulkan also checks what shaders read and write through
  their bindings (the layer's `syncval_shader_accesses_heuristic`), so a missing barrier between
  two shaders no longer goes unreported. The layer infers these accesses from the SPIR-V and can
  report false positives.

### Fixed

- Range checks add without wrapping (Vulkan, Metal, WebGPU): push constants, indirect dispatch, texture barriers, views, the region and data span of texture copies, bind group and bindless buffer ranges. An offset or base near u32::MAX wrapped the sum small, passed the check and reached the driver; now it is `GpuError::Invalid`.
- `GpuError::NoLoader` never comes on macOS and iOS (no Metal device is `NoAdapter`): the docs say so, and its text there no longer claims a missing Metal device

## [0.1.0] - 2026-11-08

First release on crates.io.

[Unreleased]: https://github.com/JFLibrary/JFLib/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/JFLibrary/JFLib/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/JFLibrary/JFLib/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/JFLibrary/JFLib/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JFLibrary/JFLib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/JFLibrary/JFLib/releases/tag/v0.1.0

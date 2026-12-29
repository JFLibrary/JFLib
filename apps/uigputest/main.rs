// uigputest -- the UI's output through the GPU with real windows (lib/ui/gpu_out.rs, docs/GPU.md
// "Ausgabe der UI")
//
//   uigputest --test NAME     one test: a real window, the real window loop (ui::run_window),
//                             shown without activation, no real input; a line per check, exit
//                             code 1 when one fails.  Without a usable GPU: SKIP, passed.  A check of
//                             the screen where another window lies on top of ours is a note, no
//                             result.  Linux (the build against glibc): what the window system holds
//                             instead of the screen (X11 GetImage); a Wayland client cannot read a
//                             window back, those checks are notes and every presented image is still
//                             read back from the GPU; the modal size loop is Windows' alone
//     switch    the first frames on the CPU path, then the swapchain; the screen never shows
//               anything else than the picture meanwhile; a small change uploads little; every
//               presented image equals the framebuffer
//     resize    SetWindowPos and the modal size loop: CPU frames (the screen follows), the swapchain
//               again when the size has settled
//     minimize  minimised: nothing uploaded or presented; restored: what changed meanwhile shows
//     dpi       a DPI change: the bigger frame, the swapchain again
//     windows   a second window on the same device; a popup outside the window stays on the CPU
//               path; the second window closes and comes back with its picture
//     off       jfgui_GPU=0: the CPU path, the window's DC shows the frame
//     noloader  jfgui_GPU_DLL names a missing file: the CPU path, no retry, no message
//     lose      Device::test_lose: the frame back through the CPU path and on the screen (GDI
//               shows again: the swapchain lives on a child), a new device after a while
//     idle      no frame and hardly any CPU time while nothing changes; a caret blink is one small
//               upload
//     csd       a window with the library's frame (AF_CUSTOM_TITLEBAR): the resize band answers
//               through the child, a new size and back on the swapchain (maximise and full screen
//               take the activation, so no test does them; by hand they go the same way)
//     monitors  (with two monitors, else SKIP) moved to the other monitor: the frames go on
//     shaders   wgsl::compile of lib/ui/gpu_out.wgsl = the embedded SPIR-V, word for word
//     adapter   the ranking of adapters for the UI; on this machine the adapter of the display
//     hwnd      (information, no failure) a swapchain directly on a window: GDI before it, GDI
//               after it was destroyed: why lib/ui's swapchains live on a child window
//     layers    every combination of the layers above the base (shadows, translucent parts, text)
//               opened, moved and closed: the presented image equals the framebuffer each time,
//               nothing of the base is drawn or uploaded, closing uploads nothing, the textures go
//               with their layer; a change below open layers; a new size; a lost device
//     images    a big image: no texture while it does not change, one after the redraws have cost
//               its upload, then only the cells at its edge go up; drawn over, under a layer, in
//               a new version, at another size, scaled up; eviction, over the budget, translucent
//               (stays on the CPU), a lost device
//     imgplain  the same image without reading back (the framebuffer really lacks its pixels):
//               Ui::gpu_settle, and the way back to the CPU path shows them
//     canvas    a canvas (lib/ui/canvas.rs): no tile while its view stands still, a pan and a zoom
//               from tiles with next to nothing drawn or uploaded, the CPU's picture and no more
//               frames after them, an edit, damage, a popup and something of the base over it, a
//               new size, eviction, a budget of nothing, a lost device, the tiles' end (no frame)
//     canvasplain  the same without reading back: during a gesture the framebuffer lacks the view,
//               Ui::gpu_settle gives it; at rest it holds it
//     canvasoff jfgui_GPU=0: the same canvas on the CPU path: no tiles, the framebuffer in every frame
//     view, views2, viewsize, viewlose, viewplain, viewcpu, viewoff, viewbasis, viewgate   (G5e1) a view of GPU content
//               (lib/ui/gpu_view.rs): a render3d scene between widgets, against render3d offscreen and the ray
//               caster; view.rs says what each does
//   uigputest --bench view [..]    (G5e1) what a view costs per frame, composed or read back (view.rs)
//   uigputest --gen-shaders FILE   lib/ui/gpu_out_spv.rs from lib/ui/gpu_out.wgsl
//   uigputest --bench latency [--scene small|full] [--n N] [--burst]   event -> present returned and
//                             event -> the screen changed (a thread posts key presses and reads the
//                             screen); jfgui_GPU=0|1, jfgui_GPU_PRESENT choose the path
//   uigputest --bench idle|caret      a window with nothing to do / with a blinking caret, until
//                             --auto-close: frames and uploads on stdout (the process's counters
//                             are read from outside)
//     nodmabuf  jfgui_GPU_DMABUF=0 (Linux): the display takes no GPU buffers: the CPU path for good,
//               no message
//     refused   jfgui_GPU_DMABUF=refuse (Linux): the display refuses the buffers (as zwp_linux_buffer_
//               params_v1.failed or an X error would): the CPU path for good, the picture stays
//   uigputest --bench stages [--n N]  (Linux) one window: a whole page, a small patch, a popup opened
//                             and closed, a canvas panned, at 60 frames per second, N frames each:
//                             per frame the CPU time of this process and the GPU time (fdinfo),
//                             with jfgui_BENCH_KWIN=PID also the compositor's; memory.  jfgui_GPU=0|1
//   uigputest --bench layers [--n N]  one window of 1920 x 1080 over a full page: a popup, a tooltip,
//                             a dialog dragged, a big image, N frames each; per scene and frame
//                             the median and p95 of render, present, bytes uploaded and pixels of
//                             the base drawn; memory.  jfgui_GPU_LAYERS=0: one texture (G3a)
//
// Every test runs under VK_LAYER_KHRONOS_validation when it is installed (a message fails the
// test) and with jfgui_GPU_VERIFY=1, except where a test says otherwise.  --plain: neither.
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use gfx::{Surface, FMT_XRGB};
use ui::*;

// (G5e1) views of GPU content; render3dtest's geometry and ray caster as they are
mod view;
#[allow(dead_code)]
#[path = "../render3dtest/common.rs"]
mod common;
#[allow(dead_code)]
#[path = "../render3dtest/cpu.rs"]
mod cpu;
#[allow(dead_code)]
#[path = "../render3dtest/gltfgen.rs"]
mod gltfgen;

const DESC: AppDesc = AppDesc { title: "uigputest", flags: AF_RESIZABLE, w: 640, h: 480, min_w: 200, min_h: 150, ..AppDesc::NONE };

const BANDS: [u32; 6] = [0xFF20_3040, 0xFF40_6080, 0xFF80_4020, 0xFF10_7050, 0xFF70_1060, 0xFF50_5050];
#[cfg(windows)]
const WM_KEYDOWN: u32 = 0x0100;
#[cfg(windows)]
const WM_KEYUP: u32 = 0x0101;
const WM_ENTERSIZEMOVE: u32 = 0x0231;
const WM_EXITSIZEMOVE: u32 = 0x0232;
const VK_F9: u32 = 0x78;
const SW_SHOWMINNOACTIVE: i32 = 7;
const SW_SHOWNOACTIVATE: i32 = 4;

fn out(s: &str) {
    plat::write_stdout(s.as_bytes());
    plat::write_stdout(b"\n");
}

fn screen_px(x: i32, y: i32) -> u32 {
    plat::win_test_screen(x, y, 1, 1).map_or(0xDEAD_0000, |v| v[0] as u32 | (v[1] as u32) << 8 | (v[2] as u32) << 16)
}

/// the colour shown at client pixel x, y of window 0: Windows the composed screen, Linux what the
/// window system holds; None: no way to know
/// the window's pixel once it is want, else what it is after 1.5 s (a Wayland window says nothing
/// while its buffer waits for the compositor: a busy machine, a WSLg just waking up)
fn pixel_becomes(x: i32, y: i32, want: i64) -> i64 {
    let t0 = plat::time_us();
    let mut p = plat::win_test(plat::WT_PIXEL, 0, [x, y, 0, 0]);
    while p != want && plat::time_us() < t0 + 1_500_000 {
        plat::sleep_ms(4);
        plat::gpu_wait(plat::time_us());
        p = plat::win_test(plat::WT_PIXEL, 0, [x, y, 0, 0]);
    }
    p
}

fn shown_px(x: i32, y: i32) -> Option<u32> {
    if cfg!(windows) {
        plat::win_get_rect(0).map(|r| screen_px(r[0] + x, r[1] + y))
    } else {
        let p = plat::win_test(plat::WT_PIXEL, 0, [x, y, 0, 0]);
        if p < 0 { None } else { Some(p as u32) }
    }
}

/// (Windows) the output runs on a software GPU (named with jfgui_GPU_ADAPTER, it takes none by itself): lavapipe
/// presents with GDI, and on the CI's machines the screen goes on showing the CPU path's last picture under the child
/// window.  What the window's swapchain got is still read back and compared (gpu_test's images)
fn software_gpu() -> bool {
    static KNOWN: AtomicU32 = AtomicU32::new(0); // 0: not asked yet, 1: no, 2: yes
    if !cfg!(windows) || plat::env("jfgui_GPU_ADAPTER").is_none_or(|s| s.is_empty()) {
        return false;
    }
    if KNOWN.load(Ordering::Relaxed) == 0 {
        let soft = gpu::Instance::new().and_then(|i| i.adapter().map(|a| a.info().kind == gpu::AdapterKind::Cpu)).unwrap_or(false);
        KNOWN.store(1 + soft as u32, Ordering::Relaxed);
    }
    KNOWN.load(Ordering::Relaxed) == 2
}

/// a window's picture through the swapchain that did not reach the screen: SKIP on a software GPU (software_gpu)
fn not_on_screen(ui: &Ui, win: u32, what: &str) -> bool {
    let skip = ui.gpu_output(win).on && software_gpu();
    if skip {
        out(&format!("SKIP: {what}: a software GPU, its frames do not reach the screen here"));
    }
    skip
}

/// a thread watches points of the screen: everything but the expected colours counts
struct Watch {
    stop: AtomicBool,
    samples: AtomicU32,
    bad: AtomicU32,
    covered: AtomicU32,
    last_bad: AtomicU32,
    /// samples wrong only in the strip's outermost columns on either side (a note, not wrong)
    edge: AtomicU32,
    /// samples that show the bands scaled about the window's centre by 95 to 100 % (a note: Windows opening the window)
    scaled: AtomicU32,
    /// wrong samples before the first right one, in the first EARLY_US of the watch (a note: the window not on the
    /// screen yet)
    early: AtomicU32,
}

/// how long after the watcher starts a wrong sample before the first right one is the window not shown yet (the
/// Surface Go 3 after a cold start: the first sample, 60 ms after the window's first frame, showed what lay behind it)
const EARLY_US: u64 = 300_000;

/// what a test or a bench draws beside the picture: panels on the layers above the base, images
#[derive(Default)]
struct Scene {
    /// bit 0: L_DIALOG, bit 1: L_POPUP, bit 2: L_TIP
    mask: u32,
    dx: i32,
    dy: i32,
    panel: [i32; 2],
    smoke: bool,
    /// images: surface, version, x, y, w, h
    imgs: Vec<(Rc<Surface>, u32, [i32; 4])>,
    /// a rectangle of the base over the first image
    over: bool,
    /// a full page below it all, its version
    page: u32,
    page_on: bool,
    /// a small widget that changes
    tick: u32,
    /// a canvas (lib/ui/canvas.rs), with something over it
    canvas: Option<TestCanvas>,
    /// (G5e1) views of GPU content (view.rs)
    views: view::ViewSc,
}

const CANVAS_ID: u32 = 700;
const CANVAS_RECT: [i32; 4] = [20, 20, 600, 440];
const CANVAS_CELL: f64 = 64.0;

/// a canvas of a test: its view and content version; a rectangle of the base over it
#[derive(Clone, Copy)]
struct TestCanvas {
    view: CanvasView,
    ver: u32,
    over: bool,
    mode: CanvasGpu,
}

/// the content: cells of 64 x 64 units in colours of their place and version; a ring and a line in
/// some of them (shapes in absolute coordinates: what cannot be the same everywhere)
struct CanvasFill {
    ver: u32,
}

fn cell_color(i: i64, j: i64, ver: u32) -> u32 {
    let (a, b) = (i.rem_euclid(16) as u32, j.rem_euclid(16) as u32);
    0xFF00_0000 | (a * 15) << 16 | (b * 15) << 8 | (ver.wrapping_mul(37) & 0xFF)
}

// the first whole pixel at or right of x
fn px_at(x: f64) -> i32 {
    let f = x + 0.5;
    let t = f as i64;
    (if (t as f64) > f { t - 1 } else { t }) as i32
}

fn cell_of(x: i32, o: f64, s: f64) -> i64 {
    let mut i = ((x as f64 - o) / s / CANVAS_CELL) as i64 - 1;
    while px_at(o + (i + 1) as f64 * CANVAS_CELL * s) <= x {
        i += 1;
    }
    i
}

impl CanvasContent for CanvasFill {
    fn draw_view(&self, g: &mut Gfx, v: CanvasView, _rect: [i32; 4]) {
        let k = g.dc.clip;
        if k[2] <= k[0] || k[3] <= k[1] {
            return;
        }
        let (i0, i1) = (cell_of(k[0], v.ox, v.scale), cell_of(k[2] - 1, v.ox, v.scale));
        let (j0, j1) = (cell_of(k[1], v.oy, v.scale), cell_of(k[3] - 1, v.oy, v.scale));
        for j in j0..=j1 {
            for i in i0..=i1 {
                let (x0, x1) = (px_at(v.ox + i as f64 * CANVAS_CELL * v.scale), px_at(v.ox + (i + 1) as f64 * CANVAS_CELL * v.scale));
                let (y0, y1) = (px_at(v.oy + j as f64 * CANVAS_CELL * v.scale), px_at(v.oy + (j + 1) as f64 * CANVAS_CELL * v.scale));
                g.dc.set_color(cell_color(i, j, self.ver));
                g.dc.fill(g.sf, x0, y0, x1 - x0, y1 - y0);
                if (i + j).rem_euclid(8) == 0 {
                    let (cx, cy) = ((x0 + x1) << 7, (y0 + y1) << 7);
                    g.dc.set_color(0xFFFF_FFFF);
                    g.shapes().stroke_circle_fx(cx, cy, (x1 - x0) << 6, 2 << 8);
                    g.dc.set_color(0xFF00_0000);
                    g.shapes().line_fx(x0 << 8, y0 << 8, x1 << 8, y1 << 8, 1 << 8);
                }
            }
        }
    }
}

/// the canvas's command through its view
struct CanvasShow {
    view: CanvasView,
    c: Rc<CanvasFill>,
}

impl Draw for CanvasShow {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        self.c.draw_view(g, self.view, r);
    }
}

// the framebuffer's pixel of the canvas at x, y where its content is one colour there (None: a ring)
fn canvas_expected(c: &TestCanvas, x: i32, y: i32) -> Option<u32> {
    let (i, j) = (cell_of(x, c.view.ox, c.view.scale), cell_of(y, c.view.oy, c.view.scale));
    ((i + j).rem_euclid(8) != 0).then(|| cell_color(i, j, c.ver) & 0xFF_FFFF)
}

/// a surface full of detail: no two neighbours alike
fn pattern(w: i32, h: i32, fmt: u8, alpha: u32) -> Rc<Surface> {
    let mut sf = Surface::new(w, h, fmt);
    let stride = sf.stride as usize;
    for y in 0..h as usize {
        for x in 0..w as usize {
            let (a, b, c) = ((x * 7 + y * 3) as u32 & 255, (x * 3 ^ y * 5) as u32 & 255, (x + y * 11) as u32 & 255);
            let p = c | b << 8 | a << 16 | alpha << 24;
            let o = y * stride + x * 4;
            sf.px[o..o + 4].copy_from_slice(&p.to_le_bytes());
        }
    }
    Rc::new(sf)
}

struct Test {
    sc: Scene,
    name: String,
    fails: u32,
    pc: u32,
    since: u64,
    patch: u32,
    full: u32,
    done: bool,
    t_first: bool,
    started: bool,
    passes: u64,
    since_pass: u64,
    watch: Option<Arc<Watch>>,
    mark: [u64; 4],
    second: Shared<i32>,
    text: String,
    caret: bool,
    mode: u32,
    bench: Option<Arc<Bench>>,
}

fn band_of(x: i32, w: i32) -> u32 {
    BANDS[(x * 6 / w.max(1)).clamp(0, 5) as usize]
}

fn bgr(c: u32) -> u32 {
    c & 0xFF_FFFF
}

impl Test {
    fn ok(&mut self, cond: bool, what: &str) -> bool {
        if cond {
            out(&format!("  ok   {what}"));
        } else {
            self.fails += 1;
            out(&format!("FAIL {what}"));
        }
        cond
    }

    /// the main window, not its child, is found at a client point (a window of another program on
    /// top of ours is a note, no result)
    fn finds_window(&mut self, x: i32, y: i32, what: &str) {
        match plat::win_test(plat::WT_FROM_POINT, 0, [x, y, 0, 0]) {
            0 => out(&format!("note: {what}: another window lies on top of ours (no result)")),
            at => {
                self.ok(at == 1, what);
            }
        }
    }

    fn next(&mut self) {
        self.pc += 1;
        self.since = plat::time_us();
        self.since_pass = self.passes;
    }

    /// the step has waited ms, and what it changed has been drawn (a pass and its frame followed,
    /// also when this process got no time for a while on a busy machine)
    fn after(&self, ms: u64) -> bool {
        plat::time_us() >= self.since + ms * 1000 && self.passes >= self.since_pass + 2
    }

    fn finish(&mut self, ui: &mut Ui) {
        if let Some(w) = self.watch.take() {
            w.stop.store(true, Ordering::Relaxed);
        }
        let (e, w) = gpu::validation_messages();
        if plat::env("jfgui_GPU_VALIDATE").is_some() {
            self.ok(e == 0, &format!("validation layer: {e} errors, {w} warnings"));
        }
        let o = ui.gpu_output(0);
        if o.verified != 0 {
            self.ok(o.verify_bad == 0, &format!("{} presented images read back, {} differ", o.verified, o.verify_bad));
        }
        self.done = true;
        if cfg!(target_os = "ios") {
            out(&if self.fails != 0 { format!("{} check(s) failed", self.fails) } else { String::from("all checks passed") });
        }
        ui.quit();
    }

    /// waits for the swapchain -> Some(true) when on; a failure ends the test
    fn wait_on(&mut self, ui: &mut Ui, ms: u64) -> Option<bool> {
        let o = ui.gpu_output(0);
        if o.never {
            out(&format!("SKIP: no GPU output: {}", o.error.as_deref().unwrap_or("")));
            self.done = true;
            ui.quit();
            return None;
        }
        if o.on {
            return Some(true);
        }
        if self.after(ms) {
            self.ok(false, &format!("the swapchain did not come: {:?}", o.error));
            self.finish(ui);
            return None;
        }
        Some(false)
    }

    /// the picture's colour at client pixel x, y
    fn expected(&self, ui: &Ui, x: i32, y: i32) -> u32 {
        let fb = ui.fb();
        if self.full != 0 {
            return bgr(self.full);
        }
        if (100..300).contains(&x) && (100..140).contains(&y) {
            return bgr(self.patch);
        }
        bgr(band_of(x, fb.w))
    }

    /// a strip of the window on the screen, below the patch: it shows the bands, or else
    #[cfg(not(windows))]
    fn watch_start(&mut self, _ui: &Ui) {
        out("note: nothing watches the screen here: a thread may not ask the window system");
    }

    #[cfg(windows)]
    fn watch_start(&mut self, ui: &Ui) {
        let Some(r) = plat::win_get_rect(0) else { return };
        let fb = ui.fb();
        // (40 px above the bottom: Windows 11 rounds the window's corners, at 200 % by about 16 px; 8 px above it the
        // strip's fifth column showed the desktop, 0c0c0c)
        let (x0, y0, w) = (r[0], r[1] + fb.h - 40, fb.w);
        let want: Vec<u32> = (0..w).map(|x| bgr(band_of(x, w))).collect();
        let watch = Arc::new(Watch { stop: AtomicBool::new(false), samples: AtomicU32::new(0), bad: AtomicU32::new(0), covered: AtomicU32::new(0), last_bad: AtomicU32::new(0),
                                     edge: AtomicU32::new(0), scaled: AtomicU32::new(0), early: AtomicU32::new(0) });
        let w2 = watch.clone();
        let ours = plat::win_native(0).map_or(0, |n| n.hwnd);
        let th = plat::thread_spawn(0, Box::new(move || {
            let t0 = plat::time_us();
            // a sample showed the bands (also scaled, also with wrong outermost columns): the window is on the screen
            let mut seen = false;
            while !w2.stop.load(Ordering::Relaxed) {
                let Some(px) = plat::win_test_screen(x0, y0, w, 1) else { continue };
                w2.samples.fetch_add(1, Ordering::Relaxed);
                // (the outermost EDGE columns on either side: Windows 11 drew the window's edge there in every sample,
                // in the first column at 150 % (30383f), in the second at 200 % (3a3e44); the Surface Go 3 and WS33)
                const EDGE: usize = 4;
                let n = (px.len() / 4).min(want.len());
                let rgb = |k: usize| px[4 * k] as u32 | (px[4 * k + 1] as u32) << 8 | (px[4 * k + 2] as u32) << 16;
                // the first wrong column, the strip seen as the bands scaled by s about the window's centre: Windows 11
                // scaled the window as it opened, also with its transitions off (WS33, 200 %: the edge between the first
                // two bands moved from 297 to 286 px in the first 100 ms, a column there 40607f); scaled, the columns
                // within 1.5 px of a band's edge and those outside the window do not count
                let wrong_at = |s: f32| -> Option<usize> {
                    let (cx, band) = (n as f32 / 2.0, n as f32 / 6.0);
                    (EDGE..n.saturating_sub(EDGE)).find(|&k| {
                        let c = if s == 1.0 {
                            want[k]
                        } else {
                            let x = cx + (k as f32 + 0.5 - cx) / s;
                            let f = x / band - (x / band) as i32 as f32;
                            if x < 0.0 || x >= n as f32 || f.min(1.0 - f) * band < 1.5 {
                                return false;
                            }
                            bgr(band_of(x as i32, n as i32))
                        };
                        rgb(k) != c
                    })
                };
                let mut wrong = wrong_at(1.0);
                if wrong.is_none() && (0..n).any(|k| rgb(k) != want[k]) {
                    w2.edge.fetch_add(1, Ordering::Relaxed);
                }
                if wrong.is_some() && (950..1000).any(|m| wrong_at(m as f32 / 1000.0).is_none()) {
                    w2.scaled.fetch_add(1, Ordering::Relaxed);
                    wrong = None;
                }
                if wrong.is_none() {
                    seen = true;
                }
                if let Some(i) = wrong {
                    let (v, c) = (rgb(i), want[i]);
                    if plat::win_test_window_at(x0 + i as i32, y0) != ours {
                        w2.covered.fetch_add(1, Ordering::Relaxed); // another window on top of ours
                        continue;
                    }
                    // (the hit test finds a window before Windows shows it; once it was right, every wrong sample
                    // counts, and so does one after EARLY_US: a frame that never shows is not this)
                    if !seen && plat::time_us() < t0 + EARLY_US {
                        w2.early.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    if w2.bad.fetch_add(1, Ordering::Relaxed) < 6 {
                        out(&format!("  screen: t={} x={i} {v:06x}, not {c:06x}", plat::time_us() / 1000 % 100000));
                    }
                    w2.last_bad.store(v, Ordering::Relaxed);
                }
            }
        }));
        drop(th);
        self.watch = Some(watch);
    }

    /// what the watcher saw (samples where another window lay on top of ours do not count)
    fn watch_result(&mut self, what: &str) {
        let Some(w) = self.watch.take() else { return };
        w.stop.store(true, Ordering::Relaxed);
        let (n, b, c) = (w.samples.load(Ordering::Relaxed), w.bad.load(Ordering::Relaxed), w.covered.load(Ordering::Relaxed));
        if c != 0 {
            out(&format!("note: {what}: another window lay on top of ours in {c} of {n} samples"));
        }
        let e = w.edge.load(Ordering::Relaxed);
        if e != 0 {
            out(&format!("note: {what}: only the strip's outermost columns wrong in {e} of {n} samples"));
        }
        let s = w.scaled.load(Ordering::Relaxed);
        if s != 0 {
            out(&format!("note: {what}: the bands scaled about the window's centre (the window opening) in {s} of {n} samples"));
        }
        let e = w.early.load(Ordering::Relaxed);
        if e != 0 {
            out(&format!("note: {what}: the window not on the screen yet in {e} of {n} samples (before the first right one, in the first {} ms)", EARLY_US / 1000));
        }
        self.ok(b == 0, &format!("{what}: {n} screen samples, {b} wrong (last {:06x})", w.last_bad.load(Ordering::Relaxed)));
    }

    /// the screen at the patch shows c by now (a window covering ours: a note)
    fn screen_check(&mut self, ui: &Ui, what: &str) {
        let Some(mut got) = shown_px(150, 120) else {
            out(&format!("note: {what}: no way to read the window back here (no result)"));
            return;
        };
        let want = self.expected(ui, 150, 120);
        // what was presented reaches the screen with the next compositions; a busy machine takes
        // longer
        let t0 = plat::time_us();
        while got != want && plat::time_us() < t0 + 1_500_000 {
            plat::sleep_ms(4);
            // (Linux: the commit comes from the window loop, this frame waits for nobody)
            plat::gpu_wait(plat::time_us());
            got = shown_px(150, 120).unwrap_or(got);
        }
        if got != want && plat::win_test(plat::WT_FROM_POINT, 0, [150, 120, 0, 0]) != 1 {
            out(&format!("note: {what}: another window lies on top of ours (no result)"));
            return;
        }
        if got != want && not_on_screen(ui, 0, what) {
            return;
        }
        self.ok(got == want, &format!("{what}: the screen shows {got:06x}, expected {want:06x}"));
    }

    // the middle of the second window (plat window 1, filled in the frame) as the screen shows it
    fn second_on_screen(&mut self, what: &str) {
        let Some(r) = plat::win_get_rect(1).filter(|_| cfg!(windows)) else {
            out(&format!("note: {what}: no way to read the window back here (no result)"));
            return;
        };
        let (x, y) = (r[2] / 2, r[3] / 2);
        let want = 0x60_4080;
        let mut got = screen_px(r[0] + x, r[1] + y);
        let t0 = plat::time_us();
        while got != want && plat::time_us() < t0 + 1_500_000 {
            plat::sleep_ms(4);
            plat::gpu_wait(plat::time_us());
            got = screen_px(r[0] + x, r[1] + y);
        }
        if got != want && plat::win_test(plat::WT_FROM_POINT, 1, [x, y, 0, 0]) != 1 {
            out(&format!("note: {what}: another window lies on top of ours (no result)"));
            return;
        }
        self.ok(got == want, &format!("{what}: the screen shows {got:06x}, expected {want:06x}"));
    }

    // ---------------------------------------------------------------- the tests

    fn t_switch(&mut self, ui: &mut Ui) {
        match self.pc {
            0 => {
                // the first frame is drawn right after this pass: nothing of the GPU waits for it
                let o = ui.gpu_output(0);
                self.ok(!o.on && !o.building, "first pass: no swapchain yet, nothing started");
                self.next();
            }
            1 => {
                if self.after(40) {
                    self.watch_start(ui);
                    self.next();
                }
            }
            2 => {
                let t = plat::time_us() - self.since;
                match self.wait_on(ui, 15_000) {
                    Some(true) => {
                        out(&format!("  swapchain after {:.1} ms at t={}", t as f64 / 1000.0, plat::time_us() / 1000 % 100000));
                        let o = ui.gpu_output(0);
                        out(&format!("  {} ({}), {} MiB reserved", o.adapter, o.present_mode, o.reserved >> 20));
                        self.ok(o.switches == 1 && o.cpu_frames >= 1, &format!("{} CPU frame(s), then the switch", o.cpu_frames));
                        self.mark[0] = o.upload_bytes;
                        self.mark[1] = o.frames;
                        self.next();
                    }
                    _ => {}
                }
            }
            3 => {
                if self.after(200) {
                    self.watch_result("the screen during the switch");
                    self.finds_window(320, 240, "the pointer finds the window, not the child on it");
                    self.patch = 0xFF00_C0F0;
                    self.next();
                }
            }
            4 => {
                if self.after(100) {
                    let o = ui.gpu_output(0);
                    let up = o.upload_bytes - self.mark[0];
                    self.ok(o.frames == self.mark[1] + 1, &format!("a change: {} frame(s)", o.frames - self.mark[1]));
                    // the 32 px cells the 200 x 40 patch touches: at most 8 x 3 cells
                    self.ok(up > 0 && up <= (8 * 32 * 3 * 32 * 4) as u64, &format!("a change of 200 x 40 px uploaded {up} bytes"));
                    self.screen_check(ui, "the change");
                    self.patch = 0xFF00_40F0;
                    self.next();
                }
            }
            5 => {
                if self.after(100) {
                    self.screen_check(ui, "the next change");
                    // a burst: every pass a new colour, none waits for the display
                    self.mode = 1;
                    self.mark[0] = plat::time_us();
                    self.next();
                }
            }
            6 => {
                self.patch = self.patch.wrapping_add(0x10);
                ui.invalidate();
                if self.after(300) {
                    self.mode = 0;
                    let o = ui.gpu_output(0);
                    out(&format!("  burst: {} frames in 300 ms, frame pending: {}", o.frames - self.mark[1], o.pending));
                    self.next();
                }
            }
            7 => {
                if self.after(100) {
                    self.ok(!ui.gpu_output(0).pending, "after the burst no frame waits");
                    self.screen_check(ui, "after the burst");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_resize(&mut self, ui: &mut Ui) {
        let (x, y) = plat::win_get_rect(0).map_or((100, 100), |r| (r[0], r[1]));
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.next();
                }
            }
            1 => {
                // like the user's snap: outside the modal loop
                plat::win_test(plat::WT_MOVE, 0, [x, y, 720, 500]);
                self.next();
            }
            2 => {
                let o = ui.gpu_output(0);
                if ui.fb().w == 720 {
                    if o.leaves == 1 {
                        self.ok(!o.on, "a new size: back on the CPU path");
                        self.next();
                    } else if self.after(1000) {
                        self.ok(false, "a new size: no CPU frame");
                        self.finish(ui);
                    }
                }
            }
            3 => {
                if self.wait_on(ui, 3000) == Some(true) {
                    self.ok(ui.gpu_output(0).switches == 2, "the swapchain again when the size has settled");
                    self.screen_check(ui, "after the resize");
                    self.next();
                }
            }
            4 => {
                if !cfg!(windows) {
                    // (no modal size loop here)
                    self.patch = 0xFF30_D020;
                    self.pc = 11;
                    self.since = plat::time_us();
                    self.since_pass = self.passes;
                    return;
                }
                // the modal size loop: every frame through the CPU path, the swapchain after it
                plat::win_test_send(0, WM_ENTERSIZEMOVE, 0, 0);
                self.mark[0] = 0;
                self.next();
            }
            5 | 6 | 7 | 8 => {
                let k = self.pc as i32 - 5;
                plat::win_test(plat::WT_MOVE, 0, [x, y, 600 + 37 * k, 420 + 23 * k]);
                self.next();
            }
            9 => {
                if self.after(300) {
                    let o = ui.gpu_output(0);
                    self.ok(!o.on && !o.building, "in the size loop: the CPU path, no swapchain being built");
                    self.ok(ui.fb().w == 600 + 37 * 3, "the frames follow the size");
                    self.screen_check(ui, "in the size loop");
                    plat::win_test_send(0, WM_EXITSIZEMOVE, 0, 0);
                    self.next();
                }
            }
            10 => {
                if self.wait_on(ui, 3000) == Some(true) {
                    self.ok(ui.gpu_output(0).switches == 3, "the swapchain again after the size loop");
                    self.patch = 0xFF30_D020;
                    self.next();
                }
            }
            11 => {
                if self.after(100) {
                    self.screen_check(ui, "a change after the size loop");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_minimize(&mut self, ui: &mut Ui) {
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    plat::win_test(plat::WT_SHOW, 0, [SW_SHOWMINNOACTIVE, 0, 0, 0]);
                    if !cfg!(windows) {
                        out("note: Wayland: nobody can undo a minimise; `back` comes from a test aid there, the frame then waits for the compositor up to 1 s");
                    }
                    self.next();
                }
            }
            1 => {
                if plat::win_state(0) & plat::WST_MINIMIZED != 0 {
                    let o = ui.gpu_output(0);
                    self.mark[0] = o.frames;
                    self.mark[1] = o.upload_bytes;
                    self.patch = 0xFFD0_A000;
                    self.next();
                } else if self.after(3000) {
                    self.ok(false, "the window did not minimise");
                    self.finish(ui);
                }
            }
            2 => {
                if self.after(150) {
                    let o = ui.gpu_output(0);
                    self.ok(o.frames == self.mark[0], "minimised: nothing presented");
                    self.ok(o.upload_bytes == self.mark[1], "minimised: nothing uploaded");
                    self.ok(o.pending, "minimised: a frame waits");
                    plat::win_test(plat::WT_SHOW, 0, [SW_SHOWNOACTIVATE, 0, 0, 0]);
                    self.next();
                }
            }
            3 => {
                if plat::win_state(0) & plat::WST_MINIMIZED == 0 && !ui.gpu_output(0).pending {
                    self.next();
                } else if self.after(3000) {
                    self.ok(false, "restored: the waiting frame was not shown");
                    self.finish(ui);
                }
            }
            4 => {
                if self.after(350) {
                    self.ok(ui.gpu_output(0).on, "restored: on the swapchain");
                    self.next();
                }
            }
            5 => {
                if self.after(100) {
                    self.screen_check(ui, "what changed while minimised");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_dpi(&mut self, ui: &mut Ui) {
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.mark[0] = ui.fb().w as u64;
                    if plat::win_test(plat::WT_DPI, 0, [144, 0, 0, 0]) < 0 {
                        out("SKIP: no second scale for a window here");
                        self.done = true;
                        ui.quit();
                        return;
                    }
                    self.next();
                }
            }
            1 => {
                if ui.fb().w as u64 > self.mark[0] {
                    self.ok(true, "150 %: the bigger frame");
                    self.next();
                } else if self.after(2000) {
                    self.ok(false, &format!("150 %: the frame is {} wide", ui.fb().w));
                    self.finish(ui);
                }
            }
            2 => {
                if self.after(50) && self.wait_on(ui, 3000) == Some(true) {
                    self.ok(ui.gpu_output(0).switches == 2, "150 %: the swapchain again");
                    self.screen_check(ui, "150 %");
                    plat::win_test(plat::WT_DPI, 0, [96, 0, 0, 0]);
                    self.next();
                }
            }
            3 => {
                if self.after(50) && ui.fb().w as u64 == self.mark[0] && self.wait_on(ui, 3000) == Some(true) {
                    self.screen_check(ui, "100 % again");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_windows(&mut self, ui: &mut Ui) {
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.second.set(1);
                    self.next();
                }
            }
            1 => {
                let o = ui.gpu_output(1);
                if o.on {
                    self.ok(o.adapter == ui.gpu_output(0).adapter, "the second window on the same device");
                    self.ok(ui.gpu_output(0).on, "the first window stays on its swapchain");
                    // a popup that does not fit: a window of its own on the CPU path
                    ui.popup_open(901);
                    self.next();
                } else if self.after(5000) {
                    self.ok(false, "the second window did not reach its swapchain");
                    self.finish(ui);
                }
            }
            2 => {
                if self.after(120) {
                    let r = plat::win_test(plat::WT_POPUP_RECT, 0, [0; 4]);
                    self.ok(r != -1, "a popup window is shown");
                    self.ok(ui.gpu_output(0).on, "the owner stays on its swapchain");
                    self.mode = 2; // closes the popup
                    self.next();
                }
            }
            3 => {
                if self.after(100) {
                    self.mode = 0;
                    self.second.set(0);
                    self.next();
                }
            }
            4 => {
                if self.after(150) {
                    self.ok(ui.gpu_output(0).on, "the second window closed: the first window goes on");
                    self.patch = 0xFFE0_E000;
                    self.next();
                }
            }
            5 => {
                if self.after(100) {
                    self.screen_check(ui, "the first window");
                    self.second.set(1);
                    self.next();
                }
            }
            6 => {
                // (hidden, its swapchain's image did not come back with it: what the CPU path holds does)
                if self.after(300) {
                    self.second_on_screen("the second window is back");
                    self.next();
                }
            }
            7 => {
                if self.after(600) {
                    let o = ui.gpu_output(1);
                    self.ok(o.on, "the second window shows again, on its swapchain");
                    self.ok(o.switches == 2, &format!("hidden, it went back to the CPU path and came back ({} switches)", o.switches));
                    self.second_on_screen("the second window on its swapchain again");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_cpu_only(&mut self, ui: &mut Ui, never: bool) {
        match self.pc {
            0 => {
                if self.after(if never { 800 } else { 300 }) {
                    let o = ui.gpu_output(0);
                    self.ok(!o.on && !o.building, "the CPU path");
                    self.ok(o.never == never, &format!("no output for this run: {} ({:?})", o.never, o.error));
                    self.ok(o.frames == 0, "nothing through a swapchain");
                    let p = pixel_becomes(150, 120, bgr(self.patch) as i64);
                    self.ok(p == bgr(self.patch) as i64, &format!("the window's DC shows the frame ({p:06x})"));
                    self.patch = 0xFF00_90F0;
                    self.next();
                }
            }
            1 => {
                if self.after(100) {
                    let p = pixel_becomes(150, 120, bgr(self.patch) as i64);
                    self.ok(p == bgr(self.patch) as i64, "a change shows");
                    self.screen_check(ui, "a change");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_lose(&mut self, ui: &mut Ui) {
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.patch = 0xFFFF_3020;
                    self.next();
                }
            }
            1 => {
                if self.after(400) {
                    self.screen_check(ui, "before");
                    ui.gpu_test_lose();
                    self.patch = 0xFF20_30FF;
                    self.next();
                }
            }
            2 => {
                let o = ui.gpu_output(0);
                if !o.on {
                    self.ok(o.leaves == 1, "lost: back on the CPU path with the next frame");
                    self.mark[0] = o.cpu_frames;
                    self.next();
                } else if self.after(1000) {
                    self.ok(false, "lost: still on the swapchain");
                    self.finish(ui);
                }
            }
            3 => {
                if self.after(100) {
                    self.screen_check(ui, "the frame after the loss (GDI shows again)");
                    self.patch = 0xFF20_FF30;
                    self.next();
                }
            }
            4 => {
                if self.after(100) {
                    self.screen_check(ui, "the CPU path goes on");
                    self.next();
                }
            }
            5 => {
                if self.wait_on(ui, 8000) == Some(true) {
                    self.ok(ui.gpu_output(0).switches == 2, "a new device, the swapchain again");
                    self.patch = 0xFF80_90A0;
                    self.next();
                }
            }
            6 => {
                if self.after(100) {
                    self.screen_check(ui, "after the recovery");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    /// the counters since the last mark: upload, to the base, base pixels
    fn since_mark(&self, ui: &Ui) -> (u64, u64, u64) {
        let o = ui.gpu_output(0);
        (o.upload_bytes - self.mark[0], o.upload_base - self.mark[1], o.base_px - self.mark[2])
    }

    fn set_mark(&mut self, ui: &Ui) {
        let o = ui.gpu_output(0);
        self.mark[0] = o.upload_bytes;
        self.mark[1] = o.upload_base;
        self.mark[2] = o.base_px;
        self.mark[3] = o.split_frames;
    }

    /// no presented image differed so far
    fn same_so_far(&mut self, ui: &Ui, what: &str) {
        let o = ui.gpu_output(0);
        if o.verified != 0 {
            self.ok(o.verify_bad == 0, &format!("{what}: {} images read back, {} differ", o.verified, o.verify_bad));
        }
    }

    fn t_layers(&mut self, ui: &mut Ui) {
        // the panel of a layer: 240 x 160, its shadow, the 32 px cells around it
        let panel = |n: u64| n * (240 + 2 * (24 + 32)) as u64 * (160 + 2 * (24 + 32)) as u64 * 4;
        const COMBOS: u32 = 8;
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.set_mark(ui);
                    self.since = plat::time_us();
                    self.mode = 1; // the combination
                    self.pc = 10;
                }
            }
            // ---- every combination: open it from nothing, move it, close it
            10 => {
                self.sc.mask = self.mode;
                self.set_mark(ui);
                self.next();
            }
            11 => {
                if self.after(40) {
                    let (up, base, px) = self.since_mark(ui);
                    let m = self.sc.mask;
                    let n = m.count_ones();
                    let o = ui.gpu_output(0);
                    self.ok(o.layer_textures == n, &format!("layers {m:03b} open: {} textures", o.layer_textures));
                    self.ok(base == 0 && px == 0, &format!("layers {m:03b} open: {base} bytes to the base, {px} of its pixels drawn"));
                    self.ok(up > 0 && up <= panel(n as u64), &format!("layers {m:03b} open: {up} bytes uploaded"));
                    self.same_so_far(ui, "open");
                    self.set_mark(ui);
                    self.sc.dx = 13;
                    self.sc.dy = 21;
                    self.next();
                }
            }
            12 => {
                if self.after(40) {
                    let (up, base, px) = self.since_mark(ui);
                    let m = self.sc.mask;
                    self.ok(base == 0 && px == 0, &format!("layers {m:03b} moved: {base} bytes to the base, {px} of its pixels drawn"));
                    self.ok(up > 0 && up <= panel(m.count_ones() as u64), &format!("layers {m:03b} moved: {up} bytes uploaded"));
                    self.same_so_far(ui, "moved");
                    self.set_mark(ui);
                    self.sc.mask = 0;
                    self.sc.dx = 0;
                    self.sc.dy = 0;
                    self.next();
                }
            }
            13 => {
                if self.after(40) {
                    let (up, base, px) = self.since_mark(ui);
                    let o = ui.gpu_output(0);
                    self.ok(up == 0 && base == 0 && px == 0, &format!("closed: {up} bytes uploaded, {px} pixels of the base drawn"));
                    self.ok(o.layer_textures == 0, &format!("closed: {} textures in use", o.layer_textures));
                    self.same_so_far(ui, "closed");
                    self.mode += 1;
                    self.pc = if self.mode < COMBOS { 10 } else { 20 };
                    self.since = plat::time_us();
                    self.since_pass = self.passes;
                }
            }
            // ---- one layer closes under another, the top one moves off
            20 => {
                self.sc.mask = 7;
                self.next();
            }
            21 => {
                if self.after(40) {
                    self.set_mark(ui);
                    self.sc.mask = 5; // the popup goes, the dialog and the tooltip stay
                    self.next();
                }
            }
            22 => {
                if self.after(40) {
                    let (_, base, px) = self.since_mark(ui);
                    self.ok(base == 0 && px == 0, &format!("the middle layer closed: {base} bytes to the base"));
                    self.same_so_far(ui, "the middle layer closed");
                    self.ok(ui.gpu_output(0).layer_textures == 2, "the middle layer's texture is gone");
                    self.set_mark(ui);
                    self.sc.mask = 7;
                    self.next();
                }
            }
            // ---- something changes below open layers
            23 => {
                if self.after(40) {
                    self.set_mark(ui);
                    self.patch = 0xFF00_C0F0;
                    self.next();
                }
            }
            24 => {
                if self.after(40) {
                    let (up, base, _) = self.since_mark(ui);
                    self.ok(base > 0 && up > base, &format!("a change below: {base} bytes to the base, {} to the layers", up - base));
                    self.same_so_far(ui, "a change below");
                    // the layers' pixels below follow the change: closing shows it
                    self.set_mark(ui);
                    self.sc.mask = 0;
                    self.next();
                }
            }
            25 => {
                if self.after(40) {
                    let (up, _, px) = self.since_mark(ui);
                    self.ok(up == 0 && px == 0, &format!("closed after the change: {up} bytes uploaded"));
                    self.screen_check(ui, "closed after the change");
                    self.sc.mask = 7;
                    self.sc.smoke = true;
                    self.next();
                }
            }
            // ---- a layer over the whole window
            26 => {
                if self.after(60) {
                    let o = ui.gpu_output(0);
                    self.ok(o.layer_textures == 3, "smoke over the whole window");
                    self.same_so_far(ui, "smoke");
                    self.set_mark(ui);
                    self.sc.smoke = false;
                    self.sc.mask = 7;
                    self.next();
                }
            }
            27 => {
                if self.after(60) {
                    let (_, base, px) = self.since_mark(ui);
                    self.ok(base == 0 && px == 0, &format!("smoke gone: {base} bytes to the base, {px} of its pixels drawn"));
                    self.same_so_far(ui, "smoke gone");
                    // a new size with open layers: through the CPU path, back with them
                    let (x, y) = plat::win_get_rect(0).map_or((100, 100), |r| (r[0], r[1]));
                    plat::win_test(plat::WT_MOVE, 0, [x, y, 700, 520]);
                    self.mark[2] = ui.gpu_output(0).leaves as u64;
                    self.next();
                }
            }
            28 => {
                if ui.fb().w == 700 && ui.gpu_output(0).leaves as u64 > self.mark[2] {
                    let o = ui.gpu_output(0);
                    self.ok(!o.on && o.layer_textures == 0, "a new size: the CPU path, no layer textures");
                    self.next();
                } else if self.after(2000) {
                    self.ok(false, "a new size: no CPU frame");
                    self.finish(ui);
                }
            }
            29 => {
                if self.wait_on(ui, 5000) == Some(true) {
                    self.sc.dx = 30; // the next change brings the layers back
                    self.next();
                }
            }
            30 => {
                if self.after(60) {
                    let o = ui.gpu_output(0);
                    self.ok(o.layer_textures == 3, &format!("after the new size: {} layer textures", o.layer_textures));
                    self.same_so_far(ui, "after the new size");
                    ui.gpu_test_lose();
                    self.sc.dx = 45;
                    self.next();
                }
            }
            // ---- a lost device with open layers
            31 => {
                let o = ui.gpu_output(0);
                if !o.on {
                    self.ok(o.layer_textures == 0, "lost: the CPU path, no layer textures");
                    self.next();
                } else if self.after(1000) {
                    self.ok(false, "lost: still on the swapchain");
                    self.finish(ui);
                }
            }
            32 => {
                if self.wait_on(ui, 8000) == Some(true) {
                    self.sc.dx = 60;
                    self.next();
                }
            }
            33 => {
                if self.after(60) {
                    let o = ui.gpu_output(0);
                    self.ok(o.layer_textures == 3, &format!("a new device: {} layer textures", o.layer_textures));
                    self.same_so_far(ui, "a new device");
                    self.sc.mask = 0;
                    self.next();
                }
            }
            34 => {
                if self.after(60) {
                    self.ok(ui.gpu_output(0).layer_textures == 0, "closed");
                    self.screen_check(ui, "the end");
                    self.next();
                }
            }
            35 => {
                // the memory follows a moment later, without a frame
                if self.after(1400) {
                    let o = ui.gpu_output(0);
                    self.ok(o.layer_bytes == 0 && o.layer_store == 0, &format!("a moment later: {} bytes of textures, {} kept", o.layer_bytes, o.layer_store));
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    /// the image's pixel the CPU draws at window pixel x, y of rectangle r
    fn image_px(sf: &Surface, r: [i32; 4], x: i32, y: i32) -> u32 {
        let sx = ((x - r[0]) as u64 * (((sf.w as u64) << 16) / r[2] as u64) + (((sf.w as u64) << 16) / r[2] as u64 >> 1)) >> 16;
        let sy = ((y - r[1]) as u64 * (((sf.h as u64) << 16) / r[3] as u64) + (((sf.h as u64) << 16) / r[3] as u64 >> 1)) >> 16;
        let o = sy as usize * sf.stride as usize + sx as usize * 4;
        u32::from_le_bytes([sf.px[o], sf.px[o + 1], sf.px[o + 2], sf.px[o + 3]]) & 0xFF_FFFF
    }

    /// the first image moved by a pixel in this pass
    fn image_step(&mut self) {
        if let Some(e) = self.sc.imgs.first_mut() {
            e.2[0] = 20 + (e.2[0] - 20 + 1) % 40;
        }
    }

    fn t_images(&mut self, ui: &mut Ui) {
        const IW: i32 = 1600;
        const IH: i32 = 1200;
        const BYTES: u64 = IW as u64 * IH as u64 * 4;
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.sc.imgs.push((pattern(IW, IH, FMT_XRGB, 255), 1, [20, 30, 500, 400]));
                    self.next();
                }
            }
            1 => {
                // something elsewhere changes, the image does not
                self.patch = self.patch.wrapping_add(0x11);
                if self.after(300) {
                    let o = ui.gpu_output(0);
                    self.ok(o.image_textures == 0, "shown once and not changing: no texture");
                    self.set_mark(ui);
                    self.next();
                }
            }
            2 => {
                // redrawn every pass: the texture comes when that has cost what its upload costs
                self.image_step();
                let o = ui.gpu_output(0);
                if o.image_textures == 1 {
                    let (up, _, _) = self.since_mark(ui);
                    self.ok(o.image_uploads == 1 && o.image_bytes == BYTES, &format!("the texture: {} upload(s), {} bytes", o.image_uploads, o.image_bytes));
                    self.ok(up >= BYTES && up < BYTES * 3, &format!("redraws + the upload: {up} bytes, the image {BYTES}"));
                    self.next();
                } else if self.after(5000) {
                    self.ok(false, "no texture after 5 s of redraws");
                    self.finish(ui);
                }
            }
            3 => {
                self.image_step();
                if self.after(30) {
                    self.set_mark(ui);
                    self.next();
                }
            }
            4 => {
                self.image_step();
                self.mode += 1;
                if self.mode >= 12 {
                    let (up, _, _) = self.since_mark(ui);
                    let per = up / self.mode as u64;
                    // 500 x 400 moved: only the cells at its edges (without the texture 800 000 bytes)
                    let o = ui.gpu_output(0);
                    self.ok(per <= 300_000, &format!("moved: {per} bytes per frame"));
                    self.ok(o.image_quads == 1 && o.image_uploads == 1 && o.image_hits >= 5, &format!("drawn by the GPU: {} frames, {} upload(s)", o.image_hits, o.image_uploads));
                    self.same_so_far(ui, "moved");
                    self.sc.over = true;
                    self.mode = 0;
                    self.next();
                }
            }
            5 => {
                // something of the base over it: those cells the usual way
                if self.after(40) {
                    self.same_so_far(ui, "drawn over");
                    self.sc.over = false;
                    self.sc.mask = 7;
                    self.next();
                }
            }
            6 => {
                // the layers over it
                if self.after(40) {
                    self.ok(ui.gpu_output(0).layer_textures == 3, "three layers over the image");
                    self.same_so_far(ui, "layers over it");
                    self.set_mark(ui);
                    self.sc.mask = 0;
                    self.next();
                }
            }
            7 => {
                if self.after(40) {
                    let (up, _, px) = self.since_mark(ui);
                    self.ok(up == 0 && px == 0, &format!("the layers closed over it: {up} bytes uploaded"));
                    self.same_so_far(ui, "closed over it");
                    // moved while a layer is open
                    self.sc.mask = 2;
                    self.next();
                }
            }
            8 => {
                self.image_step();
                if self.after(60) {
                    self.same_so_far(ui, "moved below a layer");
                    self.sc.mask = 0;
                    // at another size, and one to one, scaled up: the same texture
                    if let Some(e) = self.sc.imgs.first_mut() {
                        e.2 = [20, 30, 640, 480];
                    }
                    self.next();
                }
            }
            9 => {
                if self.after(60) {
                    let o = ui.gpu_output(0);
                    self.ok(o.image_uploads == 1, "another size: no new upload");
                    self.same_so_far(ui, "another size");
                    if let Some(e) = self.sc.imgs.first_mut() {
                        e.2 = [-100, -50, IW, IH];
                    }
                    self.next();
                }
            }
            10 => {
                if self.after(60) {
                    self.same_so_far(ui, "one to one, cut by the window");
                    if let Some(e) = self.sc.imgs.first_mut() {
                        e.2 = [-300, -300, IW * 2 + 5, IH * 2 + 3];
                    }
                    self.next();
                }
            }
            11 => {
                if self.after(60) {
                    let o = ui.gpu_output(0);
                    self.ok(o.image_uploads == 1 && o.image_quads == 1, "scaled up: drawn by the GPU");
                    self.same_so_far(ui, "scaled up");
                    self.mark[3] = o.image_evicted;
                    if let Some(e) = self.sc.imgs.first_mut() {
                        e.1 = 2; // a new version
                        e.2 = [20, 30, 500, 400];
                    }
                    self.next();
                }
            }
            12 => {
                if self.after(60) {
                    let o = ui.gpu_output(0);
                    self.ok(o.image_textures == 0 && o.image_evicted == self.mark[3] + 1 && o.image_bytes == 0, "a new version: the old texture is gone");
                    self.same_so_far(ui, "a new version");
                    self.next();
                }
            }
            13 => {
                self.image_step();
                if ui.gpu_output(0).image_textures == 1 {
                    // a second image takes the first one's place under a small budget
                    ui.gpu_test_image_budget(BYTES);
                    self.mark[3] = ui.gpu_output(0).image_evicted;
                    self.sc.imgs.clear();
                    self.sc.imgs.push((pattern(IW, IH, FMT_XRGB, 255), 1, [20, 30, 500, 400]));
                    self.next();
                } else if self.after(5000) {
                    self.ok(false, "the new version got no texture");
                    self.finish(ui);
                }
            }
            14 => {
                self.image_step();
                let o = ui.gpu_output(0);
                if o.image_evicted > self.mark[3] && o.image_textures == 1 && o.image_bytes == BYTES {
                    self.ok(true, "evicted: the image that was not drawn, the budget holds");
                    self.same_so_far(ui, "evicted");
                    // over the budget: the CPU goes on drawing it
                    ui.gpu_test_image_budget(BYTES / 2);
                    self.sc.imgs.clear();
                    self.sc.imgs.push((pattern(IW, IH, FMT_XRGB, 255), 1, [20, 30, 500, 400]));
                    self.mode = 0;
                    self.next();
                } else if self.after(5000) {
                    self.ok(false, &format!("no eviction: {} textures, {} bytes", o.image_textures, o.image_bytes));
                    self.finish(ui);
                }
            }
            15 => {
                self.image_step();
                self.mode += 1;
                if self.mode >= 30 {
                    let o = ui.gpu_output(0);
                    self.ok(o.image_quads == 0, "over the budget: drawn by the CPU");
                    self.same_so_far(ui, "over the budget");
                    ui.gpu_test_image_budget(256 << 20);
                    // translucent: the CPU blends it, whatever it costs
                    self.sc.imgs.clear();
                    self.sc.imgs.push((pattern(IW, IH, gfx::FMT_PARGB, 255), 1, [20, 30, 500, 400]));
                    // (premultiplied values above the alpha would not be valid: a pattern under 128)
                    if let Some(e) = self.sc.imgs.first_mut() {
                        let mut sf = Surface::new(IW, IH, gfx::FMT_PARGB);
                        let stride = sf.stride as usize;
                        for y in 0..IH as usize {
                            for x in 0..IW as usize {
                                let v = ((x * 3 + y) & 127) as u32;
                                let p = v | v << 8 | v << 16 | 128u32 << 24;
                                let o = y * stride + x * 4;
                                sf.px[o..o + 4].copy_from_slice(&p.to_le_bytes());
                            }
                        }
                        e.0 = Rc::new(sf);
                    }
                    self.mode = 0;
                    self.next();
                }
            }
            16 => {
                self.image_step();
                self.mode += 1;
                if self.mode >= 40 {
                    let o = ui.gpu_output(0);
                    self.ok(o.image_quads == 0, "translucent: drawn by the CPU");
                    self.same_so_far(ui, "translucent");
                    // opaque in a format with alpha: as XRGB
                    self.sc.imgs.clear();
                    self.sc.imgs.push((pattern(IW, IH, gfx::FMT_PARGB, 255), 1, [20, 30, 500, 400]));
                    self.mode = 0;
                    self.next();
                }
            }
            17 => {
                self.image_step();
                let o = ui.gpu_output(0);
                if o.image_quads == 1 {
                    self.ok(true, "alpha 255 everywhere: drawn by the GPU");
                    self.next();
                } else if self.after(5000) {
                    self.ok(false, "alpha 255 everywhere: no texture");
                    self.finish(ui);
                }
            }
            18 => {
                self.image_step();
                if self.after(40) {
                    self.same_so_far(ui, "premultiplied, opaque");
                    self.mark[3] = ui.gpu_output(0).image_uploads;
                    ui.gpu_test_lose();
                    self.next();
                }
            }
            // ---- a lost device: the CPU path, then the texture again
            19 => {
                self.image_step();
                let o = ui.gpu_output(0);
                if !o.on {
                    self.ok(o.image_quads == 0 && o.image_textures == 0 && o.image_bytes == 0, "lost: no image textures");
                    self.next();
                } else if self.after(1000) {
                    self.ok(false, "lost: still on the swapchain");
                    self.finish(ui);
                }
            }
            20 => {
                self.image_step();
                if self.wait_on(ui, 8000) == Some(true) {
                    self.next();
                }
            }
            21 => {
                self.image_step();
                let o = ui.gpu_output(0);
                if o.image_quads == 1 && o.image_uploads > self.mark[3] {
                    self.ok(true, "a new device: the texture again");
                    self.next();
                } else if self.after(4000) {
                    self.ok(false, "a new device: no texture");
                    self.finish(ui);
                }
            }
            22 => {
                self.image_step();
                if self.after(40) {
                    self.same_so_far(ui, "a new device");
                    self.sc.imgs.clear();
                    self.next();
                }
            }
            23 => {
                if self.after(60) {
                    self.ok(ui.gpu_output(0).image_quads == 0, "the image gone from the page");
                    self.same_so_far(ui, "the image gone from the page");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    /// no read-back: the framebuffer lacks what the GPU draws
    fn canvas_set(&mut self) {
        self.sc.canvas = Some(TestCanvas { view: CanvasView { scale: 1.0, ox: 20.0, oy: 20.0 }, ver: 1, over: false, mode: CanvasGpu::Zoom });
    }

    // a step of a gesture: `f` on the view for n frames -> done
    fn canvas_move(&mut self, n: u32, f: fn(&mut CanvasView, u32)) -> bool {
        let k = self.mode;
        if let Some(c) = self.sc.canvas.as_mut() {
            f(&mut c.view, k);
        }
        self.mode += 1;
        if self.mode > n {
            self.mode = 0;
            return true;
        }
        false
    }

    fn t_canvas(&mut self, ui: &mut Ui) {
        const TILE_BYTES: u64 = 256 * 256 * 4;
        let o = ui.gpu_output(0);
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.canvas_set();
                    self.next();
                }
            }
            1 => {
                if self.after(150) {
                    self.ok(o.canvas_apart == 0 && o.canvas_tiles == 0 && o.canvas_bytes == 0, "a canvas that does not move: no tile");
                    self.set_mark(ui);
                    self.next();
                }
            }
            2 => {
                // a pan by whole pixels: its tiles once, then next to nothing
                if self.canvas_move(30, |v, k| v.ox = 20.0 - 3.0 * (k + 1) as f64) {
                    let (up, _, _) = self.since_mark(ui);
                    self.ok(o.canvas_apart == 1, "a pan: the canvas comes from tiles");
                    self.ok(o.canvas_quads == 1 && o.canvas_frames >= 8, &format!("drawn by the GPU, {} frames", o.canvas_frames));
                    self.ok(o.canvas_tiles >= 4 && o.canvas_bytes == o.canvas_tiles as u64 * TILE_BYTES, &format!("{} tiles, {} KiB", o.canvas_tiles, o.canvas_bytes >> 10));
                    // 600 x 440 fall into 33 frames: what the tiles take, no view
                    self.ok(up < o.canvas_bytes + 1_500_000, &format!("uploaded: {up} bytes, the view's pixels alone are {} per frame", 600 * 440 * 4));
                    self.same_so_far(ui, "during a pan: outside the tiles");
                    self.next();
                }
            }
            3 => {
                // the gesture ends: a frame of the CPU, then nothing
                if ui.gpu_output(0).canvas_apart == 0 && self.after(50) {
                    self.ok(o.canvas_settles == 1, "the CPU's picture after the pan");
                    self.mark[3] = o.frames;
                    self.next();
                } else if self.after(3000) {
                    self.ok(false, "still apart after 3 s");
                    self.finish(ui);
                }
            }
            4 => {
                if self.after(300) {
                    self.ok(o.frames <= self.mark[3] + 1, &format!("at rest: {} frames after it", o.frames - self.mark[3]));
                    self.same_so_far(ui, "at rest after a pan");
                    self.ok(o.canvas_diff_max <= 16, &format!("a pan's tiles against the CPU: {} pixels differ, by {} at most", o.canvas_diff_px, o.canvas_diff_max));
                    self.next();
                }
            }
            5 => {
                // a zoom: scaled tiles, the CPU's picture after it
                if self.canvas_move(20, |v, k| {
                    let s = 1.0 + 0.02 * (k + 1) as f64;
                    v.ox = 20.0 - 40.0 * s;
                    v.oy = 20.0 - 30.0 * s;
                    v.scale = s;
                }) {
                    self.ok(o.canvas_apart == 1, "a zoom: the canvas comes from tiles");
                    self.same_so_far(ui, "during a zoom: outside the tiles");
                    self.next();
                }
            }
            6 => {
                if o.canvas_apart == 0 && self.after(50) {
                    self.ok(o.canvas_settles == 2, "the CPU's picture after the zoom");
                    self.ok(o.canvas_diff_px != 0, &format!("scaled tiles against the CPU: {} pixels differ, by {} at most", o.canvas_diff_px, o.canvas_diff_max));
                    self.same_so_far(ui, "at rest after a zoom");
                    self.next();
                } else if self.after(3000) {
                    self.ok(false, "still apart after 3 s");
                    self.finish(ui);
                }
            }
            7 => {
                // an edit: the CPU at once, the tiles gone (within a second: 20 ms after the edit the Surface Go 3's UHD 615
                // at 150 % had drawn no frame yet, and its output's numbers came a frame later than on the RTX)
                if let Some(c) = self.sc.canvas.as_mut() {
                    c.ver += 1;
                }
                self.mark[3] = o.frames;
                self.next();
            }
            8 => {
                let gone = o.canvas_apart == 0 && o.canvas_tiles == 0;
                if (gone && self.after(20)) || self.after(1000) {
                    self.ok(gone, &format!("an edit: nothing apart, {} tiles ({} frame(s) after it)", o.canvas_tiles, o.frames - self.mark[3]));
                    self.same_so_far(ui, "after an edit");
                    self.next();
                }
            }
            9 => {
                // a pan, then damage in the content: its tiles go, the frame is the CPU's
                if self.mode <= 6 {
                    let _ = self.canvas_move(6, |v, k| v.ox = 8.0 - 2.0 * k as f64);
                    if self.mode == 0 {
                        self.mode = 7;
                    }
                } else if self.after(60) {
                    self.mode = 0;
                    self.mark[2] = o.canvas_tiles as u64;
                    ui.canvas_gpu_damage(CANVAS_ID, [0.0, 0.0, 40.0, 40.0]);
                    self.next();
                }
            }
            10 => {
                if self.after(20) {
                    self.ok(o.canvas_apart == 0 && (o.canvas_tiles as u64) < self.mark[2], &format!("damage: nothing apart, {} of {} tiles left", o.canvas_tiles, self.mark[2]));
                    self.same_so_far(ui, "after damage");
                    // a popup, something of the base over the canvas
                    self.sc.mask = 2;
                    if let Some(c) = self.sc.canvas.as_mut() {
                        c.over = true;
                    }
                    self.next();
                }
            }
            11 => {
                if self.canvas_move(10, |v, k| v.oy = 20.0 - 4.0 * (k + 1) as f64) {
                    self.ok(o.layer_textures == 1 && o.canvas_apart == 1, "a pan under a popup and a rectangle: a layer and tiles");
                    self.same_so_far(ui, "a pan under a popup");
                    self.next();
                }
            }
            12 => {
                if self.canvas_move(10, |v, k| {
                    let s = 1.0 + 0.01 * (k + 1) as f64;
                    v.scale = s;
                }) {
                    self.same_so_far(ui, "a zoom under a popup");
                    self.next();
                }
            }
            13 => {
                if o.canvas_apart == 0 && self.after(50) {
                    self.same_so_far(ui, "at rest under a popup");
                    self.sc.mask = 0;
                    if let Some(c) = self.sc.canvas.as_mut() {
                        c.over = false;
                    }
                    self.next();
                } else if self.after(3000) {
                    self.ok(false, "still apart after 3 s");
                    self.finish(ui);
                }
            }
            14 => {
                // eviction: room for 16 tiles, a long way
                if self.after(50) {
                    self.same_so_far(ui, "the popup closed");
                    ui.gpu_test_canvas_budget(16 * TILE_BYTES);
                    self.mark[1] = o.canvas_evicted;
                    self.next();
                }
            }
            15 => {
                if self.canvas_move(60, |v, k| {
                    v.scale = 1.0;
                    v.ox = 20.0 - 32.0 * (k + 1) as f64;
                }) {
                    self.ok(o.canvas_evicted > self.mark[1], &format!("evicted: {} tiles", o.canvas_evicted - self.mark[1]));
                    self.ok(o.canvas_bytes <= 16 * TILE_BYTES, &format!("{} KiB of tiles under a budget of {} KiB", o.canvas_bytes >> 10, (16 * TILE_BYTES) >> 10));
                    self.same_so_far(ui, "under a small budget");
                    // no room at all: the CPU's way
                    ui.gpu_test_canvas_budget(0);
                    ui.gpu_canvas_settle();
                    self.next();
                }
            }
            16 => {
                if self.after(100) {
                    self.mark[0] = o.canvas_fills;
                    self.next();
                }
            }
            17 => {
                if self.canvas_move(8, |v, k| v.oy = 20.0 + 3.0 * k as f64) {
                    self.same_so_far(ui, "a budget of nothing");
                    ui.gpu_test_canvas_budget(128 << 20);
                    ui.gpu_canvas_settle();
                    self.next();
                }
            }
            18 => {
                // a lost device: the frame on the CPU path, the tiles gone; a new one: tiles again
                if self.after(100) {
                    ui.gpu_test_lose();
                    self.next();
                }
            }
            19 => {
                if let Some(c) = self.sc.canvas.as_mut() {
                    c.view.ox += 1.0;
                }
                if !o.on && o.leaves >= 1 {
                    self.ok(o.canvas_tiles == 0 && o.canvas_bytes == 0, "the device lost: no tiles");
                    self.next();
                } else if self.after(5000) {
                    self.ok(false, "the device was not noticed");
                    self.finish(ui);
                }
            }
            20 => {
                if let Some(true) = self.wait_on(ui, 15_000) {
                    self.mode = 0;
                    self.next();
                }
            }
            21 => {
                if self.after(100) && self.canvas_move(6, |v, k| v.ox = -60.0 - 5.0 * k as f64) {
                    self.ok(o.canvas_tiles > 0 && o.canvas_apart == 1, &format!("a new device: {} tiles", o.canvas_tiles));
                    self.same_so_far(ui, "with the new device");
                    self.next();
                }
            }
            22 => {
                if o.canvas_apart == 0 && self.after(50) {
                    self.same_so_far(ui, "at rest with the new device");
                    self.next();
                } else if self.after(3000) {
                    self.ok(false, "still apart after 3 s");
                    self.finish(ui);
                }
            }
            23 => {
                // a new size: back to the CPU path, the swapchain again; a pan from tiles
                self.mark[1] = o.leaves as u64;
                let (x, y) = plat::win_get_rect(0).map_or((100, 100), |r| (r[0], r[1]));
                plat::win_test(plat::WT_MOVE, 0, [x, y, 720, 500]);
                self.next();
            }
            24 => {
                if o.leaves as u64 > self.mark[1] && o.on {
                    self.next();
                } else if self.after(10_000) {
                    self.ok(false, "no swapchain after the new size");
                    self.finish(ui);
                }
            }
            25 => {
                if self.after(50) && self.canvas_move(6, |v, k| v.oy = 40.0 - 5.0 * k as f64) {
                    self.pc = 27;
                }
            }
            28 => {
                // the tiles go by themselves a while after the last move, without a frame
                if self.canvas_move(4, |v, k| v.oy = 20.0 - 6.0 * k as f64) {
                    self.pc = 29;
                }
            }
            29 => {
                if o.canvas_apart == 0 && o.canvas_settles > self.mark[3] {
                    self.mark[0] = o.frames;
                    self.mark[3] = o.reserved;
                    self.pc = 30;
                    self.since = plat::time_us();
                    self.since_pass = self.passes;
                } else if o.canvas_apart != 0 {
                    self.mark[3] = o.canvas_settles;
                }
                if self.after(5000) {
                    self.ok(false, "still apart after 5 s");
                    self.finish(ui);
                }
            }
            30 => {
                if o.canvas_tiles == 0 && o.canvas_bytes == 0 {
                    self.ok(o.frames <= self.mark[0] + 1, &format!("the tiles gone by themselves, {} frames for it", o.frames - self.mark[0]));
                    self.pc = 31;
                    self.since = plat::time_us();
                    self.since_pass = self.passes;
                } else if self.after(5000) {
                    self.ok(false, "the tiles did not go");
                    self.finish(ui);
                }
            }
            31 => {
                // (the device gives its blocks back when it next looks)
                if self.after(2000) {
                    out(&format!("  note reserved with the tiles {} MiB, 2 s after them {} MiB", self.mark[3] >> 20, o.reserved >> 20));
                    self.finish(ui);
                }
            }
            27 => {
                if o.canvas_apart == 1 {
                    self.ok(o.canvas_frames > 0, "a new size: tiles again");
                    self.pc = 26;
                } else if self.after(1000) {
                    self.ok(false, "a new size: no tiles");
                    self.finish(ui);
                }
            }
            26 => {
                if o.canvas_apart == 0 && self.after(50) {
                    self.same_so_far(ui, "at rest at the new size");
                    ui.gpu_test_canvas_unused(300);
                    self.pc = 28;
                    self.since = plat::time_us();
                    self.since_pass = self.passes;
                } else if self.after(3000) {
                    self.ok(false, "still apart after 3 s");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    // the canvas's cells in the framebuffer -> how many are wrong (the first three printed)
    fn canvas_fb_wrong(&self, ui: &Ui) -> u32 {
        self.canvas_fb_bad(ui, true)
    }

    fn canvas_fb_bad(&self, ui: &Ui, say: bool) -> u32 {
        let Some(c) = self.sc.canvas.as_ref() else { return 0 };
        let fb = ui.fb();
        let mut bad = 0;
        let r = CANVAS_RECT;
        let mut y = r[1] + 3;
        while y < r[1] + r[3] {
            let mut x = r[0] + 3;
            while x < r[0] + r[2] {
                if let Some(want) = canvas_expected(c, x, y) {
                    let o = y as usize * fb.stride as usize + x as usize * 4;
                    let have = u32::from_le_bytes([fb.px[o], fb.px[o + 1], fb.px[o + 2], 0]);
                    if have != want && bad < 3 && say {
                        out(&format!("  at {x}, {y}: {have:06x}, not {want:06x}"));
                    }
                    bad += (have != want) as u32;
                }
                x += 37;
            }
            y += 41;
        }
        bad
    }

    fn t_canvas_plain(&mut self, ui: &mut Ui) {
        let o = ui.gpu_output(0);
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.canvas_set();
                    self.next();
                }
            }
            1 => {
                if self.after(150) {
                    self.ok(self.canvas_fb_wrong(ui) == 0, "at rest: the framebuffer holds the canvas");
                    self.next();
                }
            }
            2 => {
                if self.canvas_move(12, |v, k| v.ox = 20.0 - 7.0 * (k + 1) as f64) {
                    self.next();
                }
            }
            3 => {
                if self.after(30) {
                    self.pc = 6;
                }
            }
            6 => {
                // the frame with the last view is out: the framebuffer lacks it, gpu_settle gives it
                let wrong = self.canvas_fb_wrong(ui);
                self.ok(o.canvas_apart == 1 && wrong != 0, &format!("during a gesture the framebuffer lacks the view: {wrong} samples differ"));
                ui.gpu_settle();
                let wrong = self.canvas_fb_wrong(ui);
                self.ok(wrong == 0, &format!("Ui::gpu_settle: {wrong} samples wrong"));
                self.pc = 4;
                self.since = plat::time_us();
                self.since_pass = self.passes;
            }
            4 => {
                if o.canvas_apart == 0 && self.after(50) {
                    self.next();
                } else if self.after(3000) {
                    self.ok(false, "still apart after 3 s");
                    self.finish(ui);
                }
            }
            5 => {
                // (its frame follows this pass)
                if self.after(40) {
                    let wrong = self.canvas_fb_wrong(ui);
                    self.ok(wrong == 0, &format!("the gesture over: {wrong} samples wrong"));
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_canvas_off(&mut self, ui: &mut Ui) {
        let o = ui.gpu_output(0);
        match self.pc {
            0 => {
                self.canvas_set();
                self.ok(!ui.canvas_gpu_wanted(), "jfgui_GPU=0: nobody asks for a CanvasDesc");
                self.next();
            }
            1 => {
                // (its first frame: on a slow machine with a display that never waits, such as Xvfb in the ARM64 VM,
                // two passes take less than the CPU's first picture of the canvas; at most 3 s, as pixel_becomes waits)
                if self.after(50) && (self.canvas_fb_bad(ui, false) == 0 || self.after(3000)) {
                    self.ok(self.canvas_fb_wrong(ui) == 0, "the framebuffer holds the canvas");
                    self.next();
                }
            }
            2 => {
                if self.canvas_move(20, |v, k| {
                    v.ox = 20.0 - 5.0 * (k + 1) as f64;
                    v.scale = 1.0 + 0.01 * k as f64;
                }) {
                    self.next();
                }
            }
            3 => {
                if self.after(30) {
                    self.ok(self.canvas_fb_wrong(ui) == 0, "moved: the framebuffer holds it in every frame");
                    self.ok(o.canvas_tiles == 0 && o.canvas_frames == 0 && !o.on, "the CPU path, no tiles");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_imgplain(&mut self, ui: &mut Ui) {
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.sc.imgs.push((pattern(1000, 800, FMT_XRGB, 255), 1, [20, 30, 500, 400]));
                    self.next();
                }
            }
            1 => {
                self.image_step();
                if ui.gpu_output(0).image_quads == 1 {
                    self.next();
                } else if self.after(5000) {
                    self.ok(false, "no texture after 5 s of redraws");
                    self.finish(ui);
                }
            }
            2 => {
                self.image_step();
                if self.after(100) {
                    self.mode = 1; // stands still from here on
                    self.next();
                }
            }
            3 => {
                if self.after(60) {
                    // the framebuffer lacks the image until asked
                    let r = self.sc.imgs[0].2;
                    let sf = self.sc.imgs[0].0.clone();
                    let (x, y) = (r[0] + 200, r[1] + 200);
                    let read_at = |ui: &Ui, x: i32, y: i32| {
                        let fb = ui.fb();
                        let o = y as usize * fb.stride as usize + x as usize * 4;
                        u32::from_le_bytes([fb.px[o], fb.px[o + 1], fb.px[o + 2], fb.px[o + 3]]) & 0xFF_FFFF
                    };
                    let read = |ui: &Ui| read_at(ui, x, y);
                    let want = Test::image_px(&sf, r, x, y);
                    // many points: the pattern is blocky, one of them can match an older position
                    let pts: Vec<(i32, i32)> = (0..64).map(|k| (x + (k % 8) * 11, y + (k / 8) * 13)).collect();
                    let lacking = pts.iter().filter(|&&(px, py)| read_at(ui, px, py) != Test::image_px(&sf, r, px, py)).count();
                    // (a busy machine: that frame went the CPU's way, or the image stands where the CPU
                    // last drew it) once more
                    if lacking == 0 && self.mark[3] < 5 {
                        self.mark[3] += 1;
                        self.mode = 0;
                        self.pc = 1;
                        self.next();
                        return;
                    }
                    ui.gpu_settle();
                    let after = read(ui);
                    self.ok(lacking > 0, &format!("the CPU drew nothing of it: the framebuffer differs from the image in {lacking} of {} points", pts.len()));
                    self.ok(after == want, &format!("settled: {after:06x}"));
                    // on the screen it is the image's pixel
                    if let Some(got) = shown_px(x, y) {
                        if got != want && plat::win_test(plat::WT_FROM_POINT, 0, [x, y, 0, 0]) != 1 {
                            out("note: the screen: another window lies on top of ours (no result)");
                        } else if got == want || !not_on_screen(ui, 0, "the image") {
                            self.ok(got == want, &format!("the screen shows {got:06x}"));
                        }
                    }
                    self.mode = 0;
                    self.next();
                }
            }
            4 => {
                // moved again (the framebuffer lacks it), then the way back to the CPU path
                self.image_step();
                if self.after(60) {
                    ui.gpu_test_lose();
                    self.image_step();
                    self.mode = 1;
                    self.next();
                }
            }
            5 => {
                self.mode = 1;
                if !ui.gpu_output(0).on {
                    self.next();
                } else if self.after(1000) {
                    self.ok(false, "lost: still on the swapchain");
                    self.finish(ui);
                }
            }
            6 => {
                if self.after(100) {
                    let r = self.sc.imgs[0].2;
                    let sf = self.sc.imgs[0].0.clone();
                    let (x, y) = (r[0] + 200, r[1] + 200);
                    let want = Test::image_px(&sf, r, x, y);
                    if let Some(got) = shown_px(x, y) {
                        if got != want && plat::win_test(plat::WT_FROM_POINT, 0, [x, y, 0, 0]) != 1 {
                            out("note: the screen: another window lies on top of ours (no result)");
                        } else {
                            self.ok(got == want, &format!("back on the CPU path the screen shows the image: {got:06x}"));
                        }
                    }
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_csd(&mut self, ui: &mut Ui) {
        const WM_NCHITTEST: u32 = 0x0084;
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    let r = plat::win_get_rect(0).unwrap_or([0; 4]);
                    if cfg!(windows) {
                        let lp = |x: i32, y: i32| ((x as u32 & 0xFFFF) | (y as u32) << 16) as i32 as isize;
                        let top = plat::win_test_send(0, WM_NCHITTEST, 0, lp(r[0] + 200, r[1] + 1));
                        let mid = plat::win_test_send(0, WM_NCHITTEST, 0, lp(r[0] + 200, r[1] + 200));
                        self.ok(top == 12, &format!("the resize band at the top: HTTOP ({top})"));
                        self.ok(mid == 1, &format!("the middle: HTCLIENT ({mid})"));
                        self.finds_window(200, 1, "the band's point finds the window, not the child");
                    }
                    self.screen_check(ui, "the library's frame");
                    plat::win_test(plat::WT_MOVE, 0, [r[0], r[1], 700, 500]);
                    self.next();
                }
            }
            1 => {
                if ui.gpu_output(0).leaves == 1 {
                    self.next();
                } else if self.after(3000) {
                    self.ok(false, "a new size: no new frame");
                    self.finish(ui);
                }
            }
            2 => {
                if self.wait_on(ui, 5000) == Some(true) {
                    self.ok(ui.gpu_output(0).switches == 2, "a new size: the swapchain again");
                    self.next();
                }
            }
            3 => {
                if self.after(100) {
                    self.screen_check(ui, "a new size");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_monitors(&mut self, ui: &mut Ui) {
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    let ms = plat::monitors();
                    let here = plat::win_get_rect(0).unwrap_or([0; 4]);
                    let inside = |m: &plat::Monitor| here[0] >= m.rect[0] && here[0] < m.rect[0] + m.rect[2] && here[1] >= m.rect[1] && here[1] < m.rect[1] + m.rect[3];
                    let Some(other) = ms.iter().find(|m| !inside(m)) else {
                        out("SKIP: one monitor");
                        self.done = true;
                        ui.quit();
                        return;
                    };
                    plat::win_set_rect(0, other.rect[0] + 60, other.rect[1] + 60, plat::PW_KEEP, plat::PW_KEEP);
                    self.next();
                }
            }
            1 => {
                if self.after(300) && self.wait_on(ui, 3000) == Some(true) {
                    self.screen_check(ui, "on the other monitor");
                    self.patch = 0xFFA0_60F0;
                    self.next();
                }
            }
            2 => {
                if self.after(100) {
                    self.screen_check(ui, "a change on the other monitor");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }

    fn t_idle(&mut self, ui: &mut Ui) {
        match self.pc {
            0 => {
                if self.wait_on(ui, 15_000) == Some(true) {
                    self.next();
                }
            }
            1 => {
                if self.after(300) {
                    let o = ui.gpu_output(0);
                    self.mark[0] = o.frames;
                    self.mark[1] = o.cpu_frames;
                    self.mark[2] = plat::win_test_usage().0;
                    self.next();
                }
            }
            2 => {
                if self.after(1000) {
                    let o = ui.gpu_output(0);
                    let cpu = plat::win_test_usage().0 - self.mark[2];
                    self.ok(o.frames == self.mark[0] && o.cpu_frames == self.mark[1], "1 s with nothing to do: no frame");
                    out(&format!("  CPU time over 1 s: {:.2} ms (the test's own timer included)", cpu as f64 / 1000.0));
                    self.ok(!o.pending, "no frame waits");
                    self.caret = true; // a text box with the focus: its caret blinks
                    self.mark[0] = o.frames;
                    self.mark[1] = o.upload_bytes;
                    self.next();
                }
            }
            3 => {
                if self.after(1700) {
                    let o = ui.gpu_output(0);
                    let (n, up) = (o.frames - self.mark[0], o.upload_bytes - self.mark[1]);
                    let each = up.checked_div(n).unwrap_or(0);
                    out(&format!("  caret over 1.7 s: {n} frames, {each} bytes each"));
                    self.ok((1..=8).contains(&n), "the caret blinks");
                    // the first frame includes the focus ring and the whole text box
                    self.ok(each < 256 << 10, "a blink is a small upload");
                    self.finish(ui);
                }
            }
            _ => {}
        }
    }
}

impl App for Test {
    fn frame(&mut self, ui: &mut Ui) {
        let pressed = self.bench.as_ref().is_some_and(|b| b.key.swap(false, Ordering::Relaxed));
        if ui.key(VK_F9) || pressed {
            self.patch = self.patch ^ 0x00FF_FFFF;
            if let Some(b) = &self.bench {
                if b.full {
                    self.full = if self.full == 0xFF20_4060 { 0xFF60_4020 } else { 0xFF20_4060 };
                }
                if b.burst {
                    self.mark[3] += 1;
                    self.patch = 0xFF00_0000 | (self.mark[3] as u32 & 0xFFFF);
                }
            }
        }
        draw_page(self, ui);
        // the picture: six bands, a patch that changes, or one colour over everything
        let (w, h) = (ui.fb().w, ui.fb().h);
        if self.full != 0 {
            ui.draw_color(self.full);
            ui.draw_rect(0, 0, w, h);
        } else {
            for k in 0..6 {
                ui.draw_color(BANDS[k as usize]);
                // the same split as band_of
                let x0 = (k * w + 5) / 6;
                let x1 = ((k + 1) * w + 5) / 6;
                ui.draw_rect(x0, 0, x1 - x0, h);
            }
            ui.draw_color(self.patch);
            ui.draw_rect(100, 100, 200, 40);
        }
        draw_scene(self, ui);
        if self.caret {
            ui.next_size(200, 30);
            if !self.t_first {
                self.t_first = true;
                ui.focus(77);
            }
            let mut t = core::mem::take(&mut self.text);
            ui.textbox(77, None, &mut t, 0);
            self.text = t;
        }
        let second = self.second.clone();
        let mut close = false;
        if ui.window_begin(900, "zweites Fenster", Some(&second), WF_TOOL | WF_RESIZABLE, None) {
            ui.draw_color(0xFF60_4080);
            ui.draw_rect(0, 0, 400, 300);
            if let Some(c) = &self.sc.views.win2 {
                let r = view::VIEW3_RECT;
                ui.next_rect_px(r[0], r[1], r[2], r[3]);
                let _ = ui.gpu_view(view::VIEW_ID3, c, self.sc.views.ver3);
            }
            ui.window_end();
        } else {
            ui.window_end();
        }
        if ui.flyout_begin(901, 0) {
            ui.text(TS_BODY, "Popup");
            if self.mode == 2 {
                close = true;
            }
        }
        ui.flyout_end();
        if close {
            ui.popup_close();
        }
        if self.done {
            return;
        }
        if self.bench.is_none() {
            if !self.started {
                self.started = true; // the waits of the tests count from the first pass
                self.since = plat::time_us();
            }
            self.passes += 1;
            let name = core::mem::take(&mut self.name);
            match name.as_str() {
                "switch" => self.t_switch(ui),
                "resize" => self.t_resize(ui),
                "minimize" => self.t_minimize(ui),
                "dpi" => self.t_dpi(ui),
                "windows" => self.t_windows(ui),
                "off" => self.t_cpu_only(ui, false),
                "noloader" => self.t_cpu_only(ui, true),
                "lose" => self.t_lose(ui),
                "idle" => self.t_idle(ui),
                "csd" => self.t_csd(ui),
                "monitors" => self.t_monitors(ui),
                "layers" => self.t_layers(ui),
                "images" => self.t_images(ui),
                "imgplain" => self.t_imgplain(ui),
                "canvas" => self.t_canvas(ui),
                "nodmabuf" | "refused" => {
                    if cfg!(windows) || cfg!(target_vendor = "apple") {
                        out("SKIP: Linux only");
                        self.done = true;
                        ui.quit();
                    } else {
                        self.t_cpu_only(ui, true);
                    }
                }
                "canvasplain" => self.t_canvas_plain(ui),
                "canvasoff" => self.t_canvas_off(ui),
                "view" => self.t_view(ui),
                "views2" => self.t_views2(ui),
                "viewsize" => self.t_viewsize(ui),
                "viewlose" => self.t_viewlose(ui),
                "viewplain" => self.t_viewplain(ui),
                "viewcpu" => self.t_viewcpu(ui),
                "viewoff" => self.t_viewoff(ui),
                "viewbasis" => self.t_viewbasis(ui),
                "viewgate" => self.t_viewgate(ui),
                _ => {
                    self.done = true;
                    ui.quit();
                }
            }
            self.name = name;
            // the next look (a real timer: the window loop goes on as it does for the app)
            ui.timer(1, 5);
        }
    }

    fn command(&mut self, ui: &mut Ui, id: u32, _arg: u32) -> bool {
        if id == UIC_TIMER {
            ui.invalidate();
            return true;
        }
        if id == UIC_EXIT && self.bench.is_some() {
            let o = ui.gpu_output(0);
            out(&format!("frames {} cpu_frames {} upload_bytes {} reserved {} on {}", o.frames, o.cpu_frames, o.upload_bytes, o.reserved, o.on));
        }
        false
    }
}

// a full page for the bench: rows of rounded boxes with text (what lies below the layers)
fn draw_page(t: &Test, ui: &mut Ui) {
    if !t.sc.page_on {
        return;
    }
    let (w, h) = (ui.fb().w, ui.fb().h);
    ui.draw_color(0xFF20_2428);
    ui.draw_rect(0, 0, w, h);
    let font = (13u32 << 16) | FONT_REG;
    let tint = t.sc.page.wrapping_mul(0x0003_0507) & 0x0007_0707;
    let mut y = 8;
    let mut row = 0;
    while y < h {
        let mut x = 8;
        let mut col = 0;
        while x < w {
            ui.cmd_rrect(x, y, 112, 28, 4, 1, 0xFF30_3840 + tint, 0xFF50_5860, 0xFF40_4850);
            ui.draw_color(0xFFE0_E4E8);
            let label = format!("Zeile {row} Feld {col}");
            ui.draw_text(x + 6, y + 19, &label, font);
            x += 120;
            col += 1;
        }
        y += 36;
        row += 1;
    }
}

// the images and panels of a test or a bench
fn draw_scene(t: &Test, ui: &mut Ui) {
    let sc = &t.sc;
    if let Some(c) = &sc.canvas {
        let r = CANVAS_RECT;
        let content = Rc::new(CanvasFill { ver: c.ver });
        let d: DrawRef = Rc::new(CanvasShow { view: c.view, c: content.clone() });
        let hash = c.view.scale.to_bits() as u32 ^ (c.view.ox.to_bits() >> 20) as u32 ^ (c.view.oy.to_bits() >> 8) as u32 ^ c.ver;
        ui.draw_clip(r[0], r[1], r[2], r[3]);
        ui.cmd_custom(r[0], r[1], r[2], r[3], Some(d), 0, hash);
        ui.canvas_gpu(CanvasDesc { id: CANVAS_ID, name: "test", rect: r, view: c.view, ver: c.ver, content, gpu: c.mode, exact_pan: false });
        if c.over {
            ui.draw_color(0xC040_8040);
            ui.draw_rect(r[0] + 100, r[1] + 100, 150, 60);
        }
        ui.draw_unclip();
    }
    for (sf, ver, r) in &sc.imgs {
        ui.draw_image(sf, *ver, r[0], r[1], r[2], r[3]);
    }
    view::draw_views(&sc.views, ui);
    if sc.over {
        if let Some((_, _, r)) = sc.imgs.first() {
            ui.draw_color(0xFF40_8040);
            ui.draw_rect(r[0] + 100, r[1] + 100, 150, 60);
            ui.draw_color(0xFFFF_FFFF);
            ui.draw_text(r[0] + 110, r[1] + 130, "darüber", (14u32 << 16) | FONT_REG);
        }
    }
    if sc.page_on {
        // something small that changes (a clock, a progress value)
        ui.draw_color(0xFF10_1418);
        ui.draw_rect(ui.fb().w - 200, 8, 192, 28);
        ui.draw_color(0xFFFF_E080);
        let label = format!("Takt {}", sc.tick);
        ui.draw_text(ui.fb().w - 190, 27, &label, (14u32 << 16) | FONT_REG);
    }
    let (pw, ph) = (if sc.panel[0] != 0 { sc.panel[0] } else { 240 }, if sc.panel[1] != 0 { sc.panel[1] } else { 160 });
    for (idx, layer) in [(0, L_DIALOG), (1, L_POPUP), (2, L_TIP)] {
        if sc.mask & (1 << idx) == 0 {
            continue;
        }
        let prev = ui.cmd_layer(layer);
        if sc.smoke && idx == 0 {
            ui.draw_color(0x8000_0000);
            ui.draw_rect(0, 0, ui.fb().w, ui.fb().h);
        }
        let (x, y) = (60 + 90 * idx + sc.dx, 50 + 60 * idx + sc.dy);
        // shadow, translucent fill, border; text, shapes, a translucent rectangle, a clip
        ui.draw_color(0x6000_0000);
        ui.cmd_shadow(x, y, pw, ph, 8, 12);
        ui.cmd_rrect(x, y, pw, ph, 8, 1, 0xE0F0_E8D8, 0xFF40_4040, 0xFF20_2020);
        ui.draw_color(0xFF10_2030);
        let font = (14u32 << 16) | FONT_REG;
        let mut ty = y + 26;
        let mut k = 0;
        while ty < y + ph - 60 {
            let label = format!("Ebene {layer}, Zeile {k}");
            ui.draw_text(x + 14, ty, &label, font);
            ty += 22;
            k += 1;
        }
        ui.draw_color(0x8000_A0FF);
        ui.draw_rect(x + 12, y + ph - 56, 100, 30);
        ui.draw_color(0xFFC0_4020);
        ui.draw_circle((x + 160) << 8, (y + ph - 40) << 8, 16 << 8, 0);
        ui.draw_color(0xC020_8040);
        ui.draw_line((x + 120) << 8, (y + ph - 16) << 8, (x + 220) << 8, (y + ph - 44) << 8, 3 << 8);
        ui.draw_clip(x + 200, y + 6, 30, 30);
        ui.draw_color(0xFF00_8080);
        ui.draw_rrect(x + 190, y, 60, 60, 12);
        ui.draw_unclip();
        ui.cmd_layer(prev);
    }
}

// ---------------------------------------------------------------- layers and images: what they save

/// a bench's scene: what changes in each frame
struct Stage {
    name: &'static str,
    frames: usize,
    set: fn(&mut Scene, usize),
    /// frames before the samples start (e.g. until an image has its texture)
    settle: usize,
    /// sample only the frames where this holds
    pick: fn(usize) -> bool,
}

fn every(_: usize) -> bool {
    true
}

fn even(k: usize) -> bool {
    k % 2 == 0
}

fn odd(k: usize) -> bool {
    k % 2 == 1
}

/// a frame's costs since the last one
#[derive(Clone, Copy)]
struct Sample {
    render: u64,
    present: u64,
    up: u64,
    base: u64,
}

struct LayerBench {
    t: Test,
    stages: Vec<Stage>,
    stage: usize,
    frame: usize,
    samples: Vec<Sample>,
    last: Sample,
    n: usize,
    started: bool,
    wait: u32,
    done: bool,
    big: Option<Rc<Surface>>,
    mem: String,
}

fn counters(ui: &Ui) -> Sample {
    let o = ui.gpu_output(0);
    Sample { render: o.render_us, present: o.present_us, up: o.upload_bytes, base: o.base_px }
}

impl App for LayerBench {
    fn frame(&mut self, ui: &mut Ui) {
        // this pass's frame comes after this call: the last one's costs are in the counters
        let now = counters(ui);
        if !self.started {
            // the page, the swapchain
            self.t.sc.page_on = true;
            if ui.gpu_output(0).on || ui.gpu_output(0).never {
                self.wait += 1;
                if self.wait > 40 {
                    self.started = true;
                    self.last = now;
                    let o = ui.gpu_output(0);
                    out(&format!("path: on={} {} ({}), window {}x{}, reserved {} MiB", o.on, o.adapter, o.present_mode, ui.fb().w, ui.fb().h, o.reserved >> 20));
                }
            }
            self.t.frame(ui);
            ui.timer(1, 8);
            return;
        }
        // (a settle pass of the same frame: the scene stays)
        if now.render == self.last.render {
            self.t.frame(ui);
            ui.timer(1, 8);
            return;
        }
        if self.stage < self.stages.len() {
            let (st_frames, st_settle, st_pick, st_set, st_name) = {
                let st = &self.stages[self.stage];
                (st.frames, st.settle, st.pick, st.set, st.name)
            };
            if self.frame > st_settle && st_pick(self.frame - 1) {
                self.samples.push(Sample {
                    render: now.render - self.last.render,
                    present: now.present - self.last.present,
                    up: now.up - self.last.up,
                    base: now.base - self.last.base,
                });
            }
            self.last = now;
            if self.frame >= st_frames + st_settle {
                report(st_name, &mut self.samples);
                let o = ui.gpu_output(0);
                self.mem.push_str(&format!("MEM {st_name}: layer textures {} = {} KiB, kept below {} KiB, image textures {} = {} MiB, uploads {}, reserved {} MiB\n",
                    o.layer_textures, o.layer_bytes >> 10, o.layer_store >> 10, o.image_textures, o.image_bytes >> 20, o.image_uploads, o.reserved >> 20));
                self.samples.clear();
                self.stage += 1;
                self.frame = 0;
                self.t.sc = Scene { page_on: true, ..Scene::default() };
                if (6..=9).contains(&self.stage) {
                    if let Some(b) = &self.big {
                        self.t.sc.imgs.push((b.clone(), 1, [20, 60, 1200, 900]));
                    }
                }
            } else {
                (st_set)(&mut self.t.sc, self.frame);
                self.frame += 1;
            }
        } else if !self.done {
            self.done = true;
            plat::write_stdout(self.mem.as_bytes());
            let o = ui.gpu_output(0);
            out(&format!("TOTAL frames {} split {} verified {} differ {}", o.frames, o.split_frames, o.verified, o.verify_bad));
            ui.quit();
        }
        let _ = self.n;
        self.t.frame(ui);
        ui.timer(1, 8);
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        self.t.command(ui, id, arg)
    }
}

fn report(name: &str, v: &mut [Sample]) {
    if v.is_empty() {
        out(&format!("RESULT {name}: no samples"));
        return;
    }
    fn stat(v: &mut [Sample], f: fn(&Sample) -> u64) -> (u64, u64) {
        let mut x: Vec<u64> = v.iter().map(f).collect();
        x.sort_unstable();
        (x[x.len() / 2], x[x.len() * 95 / 100])
    }
    let (rm, rp) = stat(v, |s| s.render);
    let worst = v.iter().map(|s| s.render + s.present).max().unwrap_or(0);
    let (pm, pp) = stat(v, |s| s.present);
    let (um, up) = stat(v, |s| s.up);
    let (bm, bp) = stat(v, |s| s.base);
    out(&format!("RESULT {name:<16} n={:<4} render {rm:>6} us (p95 {rp:>6})  present {pm:>6} us (p95 {pp:>6})  upload {um:>9} B (p95 {up:>9})  base px {bm:>8} (p95 {bp:>8})  worst frame {worst} us", v.len()));
}

/// (Linux) the GPU's time for a process (ns of the render engine) and what the driver has of its
/// memory (KiB), from its DRM file descriptors (each client once); 0: no number (a compositor with
/// file capabilities does not show them, kwin_wayland on Fedora)
#[cfg(not(windows))]
fn fdinfo(pid: &str) -> (u64, u64) {
    let (mut ns, mut kib) = (0u64, 0u64);
    let mut clients: Vec<u64> = Vec::new();
    for k in 0..256 {
        let Some(b) = plat::read_file(&format!("/proc/{pid}/fdinfo/{k}")) else { continue };
        let text = String::from_utf8_lossy(&b);
        let num = |key: &str| text.lines().find(|l| l.starts_with(key)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok());
        let Some(id) = num("drm-client-id:") else { continue };
        if !clients.contains(&id) {
            clients.push(id);
            ns += num("drm-engine-render:").unwrap_or(0);
            kib += num("drm-total-system0:").unwrap_or(0);
        }
    }
    (ns, kib)
}

/// (Linux) the CPU time of a process in us (utime + stime of /proc/PID/stat, 10 ms steps)
#[cfg(not(windows))]
fn proc_cpu(pid: &str) -> u64 {
    let Some(b) = plat::read_file(&format!("/proc/{pid}/stat")) else { return 0 };
    let s = String::from_utf8_lossy(&b);
    let rest = s.rsplit(')').next().unwrap_or("");
    let f: Vec<&str> = rest.split_whitespace().collect();
    let t = |k: usize| f.get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    (t(11) + t(12)) * 10_000
}

#[cfg(not(windows))]
struct StageApp {
    t: Test,
    stage: usize,
    frame: usize,
    n: usize,
    wait: u32,
    started: bool,
    last: u64,
    kwin: String,
    mark: [u64; 7],
}

#[cfg(not(windows))]
const STAGE_NAMES: [&str; 4] = ["page", "patch", "popup", "pan"];

#[cfg(not(windows))]
impl StageApp {
    fn marks(&self, ui: &Ui) -> [u64; 7] {
        let (gn, _) = fdinfo("self");
        let (kn, _) = if self.kwin.is_empty() { (0, 0) } else { fdinfo(&self.kwin) };
        let o = ui.gpu_output(0);
        [plat::time_us(), plat::win_test_usage().0, gn, if self.kwin.is_empty() { 0 } else { proc_cpu(&self.kwin) }, kn, o.frames + o.cpu_frames, o.upload_bytes]
    }

    fn step(&mut self, k: usize) {
        let sc = &mut self.t.sc;
        match self.stage {
            0 => sc.page = k as u32,
            1 => self.t.patch = 0xFF00_0000 | (k as u32).wrapping_mul(0x0101_17),
            2 => {
                sc.panel = [320, 420];
                sc.mask = if k % 2 == 0 { 2 } else { 0 };
            }
            _ => {
                if let Some(c) = sc.canvas.as_mut() {
                    c.view.ox = 20.0 + (k % 200) as f64;
                    c.view.oy = 20.0 + (k % 97) as f64;
                }
            }
        }
    }
}

#[cfg(not(windows))]
impl App for StageApp {
    fn frame(&mut self, ui: &mut Ui) {
        let o = ui.gpu_output(0);
        if !self.started {
            self.t.sc.page_on = true;
            if o.on || o.never || plat::env("jfgui_GPU").as_deref() == Some("0") {
                self.wait += 1;
                if self.wait > 60 {
                    self.started = true;
                    self.mark = self.marks(ui);
                    self.last = plat::time_us();
                    out(&format!("path: on={} {} ({}), window {}x{}, reserved {} MiB", o.on, o.adapter, o.present_mode, ui.fb().w, ui.fb().h, o.reserved >> 20));
                }
            }
            self.t.frame(ui);
            ui.timer(1, 8);
            return;
        }
        let now = plat::time_us();
        if self.stage < STAGE_NAMES.len() && now >= self.last + 16_666 {
            self.last = now;
            if self.frame == self.n {
                let m = self.marks(ui);
                let d = |i: usize| m[i].saturating_sub(self.mark[i]) as f64 / self.n as f64;
                out(&format!("RESULT {:<6} n={} ms/frame: wall {:.2}, CPU {:.3}, GPU {:.3}, compositor CPU {:.3}, compositor GPU {:.3}; frames shown {:.0}, upload {:.0} B/frame",
                    STAGE_NAMES[self.stage], self.n, d(0) / 1000.0, d(1) / 1000.0, d(2) / 1e6, d(3) / 1000.0, d(4) / 1e6, d(5) * self.n as f64, d(6)));
                self.stage += 1;
                self.frame = 0;
                self.t.sc = Scene { page_on: true, ..Scene::default() };
                if self.stage == 3 {
                    self.t.sc.page_on = false;
                    self.t.sc.canvas = Some(TestCanvas { view: CanvasView { scale: 1.0, ox: 20.0, oy: 20.0 }, ver: 1, over: false, mode: CanvasGpu::Zoom });
                }
                self.mark = self.marks(ui);
            } else {
                self.step(self.frame);
                self.frame += 1;
            }
        }
        if self.stage >= STAGE_NAMES.len() {
            let u = plat::win_test_usage();
            let (_, kib) = fdinfo("self");
            out(&format!("MEM rss {} KiB, anon {} KiB, GPU driver total {} KiB, reserved {} KiB", u.1 >> 10, u.2 >> 10, kib, o.reserved >> 10));
            ui.quit();
        }
        self.t.frame(ui);
        ui.timer(1, 8);
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        self.t.command(ui, id, arg)
    }
}

#[cfg(not(windows))]
fn stage_bench(n: usize) -> i32 {
    let mut app = StageApp { t: new_test("bench"), stage: 0, frame: 0, n, wait: 0, started: false, last: 0, kwin: plat::env("jfgui_BENCH_KWIN").unwrap_or_default(), mark: [0; 7] };
    app.t.bench = Some(Arc::new(Bench { full: false, burst: false, stop: AtomicBool::new(false), key: AtomicBool::new(false), press: rt::sync::SpinLock::new(Vec::new()), hwnd: AtomicU64::new(0), x: AtomicU32::new(0), y: AtomicU32::new(0) }));
    let d = AppDesc { w: 1280, h: 800, flags: AF_RESIZABLE, ..DESC };
    ui::run_window(&d, &mut app, &style::STYLE)
}

fn layer_bench(n: usize) -> i32 {
    let big = pattern(4000, 3000, FMT_XRGB, 255);
    let stages = alloc::vec![
        // a popup over the page: open, close
        Stage { name: "popup open", frames: n, settle: 0, pick: even, set: |s, k| {
            s.panel = [320, 420];
            s.mask = if k % 2 == 0 { 2 } else { 0 };
        } },
        Stage { name: "popup close", frames: n, settle: 0, pick: odd, set: |s, k| {
            s.panel = [320, 420];
            s.mask = if k % 2 == 0 { 2 } else { 0 };
        } },
        Stage { name: "popup move", frames: n, settle: 2, pick: every, set: |s, k| {
            s.panel = [320, 420];
            s.mask = 2;
            s.dx = (k as i32 * 7) % 700;
            s.dy = (k as i32 * 3) % 300;
        } },
        Stage { name: "tooltip open", frames: n, settle: 0, pick: even, set: |s, k| {
            s.panel = [200, 72];
            s.mask = if k % 2 == 0 { 4 } else { 0 };
        } },
        Stage { name: "tooltip close", frames: n, settle: 0, pick: odd, set: |s, k| {
            s.panel = [200, 72];
            s.mask = if k % 2 == 0 { 4 } else { 0 };
        } },
        Stage { name: "dialog drag", frames: n, settle: 2, pick: every, set: |s, k| {
            s.panel = [560, 380];
            s.mask = 1;
            s.dx = (k as i32 * 3) % 900;
            s.dy = (k as i32 * 2) % 500;
        } },
        // the whole page changes, alone and under an open dialog
        Stage { name: "page", frames: n, settle: 2, pick: every, set: |s, k| {
            s.page = k as u32;
        } },
        Stage { name: "page, dialog", frames: n, settle: 2, pick: every, set: |s, k| {
            s.panel = [560, 380];
            s.mask = 1;
            s.page = k as u32;
        } },
        // a big image: something beside it changes; it stands still under a popup; it moves
        Stage { name: "image, beside", frames: n, settle: 2, pick: every, set: |s, k| {
            s.tick = k as u32;
        } },
        Stage { name: "image, page", frames: n, settle: 0, pick: every, set: |s, k| {
            s.page = k as u32; // the whole page changes
        } },
        Stage { name: "image, moved", frames: n, settle: 60, pick: every, set: |s, k| {
            if let Some(e) = s.imgs.first_mut() {
                e.2[0] = 20 + (k as i32 % 60);
            }
        } },
        Stage { name: "image, popup", frames: n, settle: 2, pick: every, set: |s, k| {
            s.panel = [320, 420];
            s.mask = if k % 2 == 0 { 2 } else { 0 };
        } },
        // smoke over the whole window with a dialog
        Stage { name: "smoke dialog", frames: n, settle: 2, pick: every, set: |s, k| {
            s.panel = [560, 380];
            s.mask = 1;
            s.smoke = true;
            s.dx = (k as i32 * 3) % 900;
        } },
    ];
    let mut app = LayerBench {
        t: new_test("bench"),
        stages,
        stage: 0,
        frame: 0,
        samples: Vec::new(),
        last: Sample { render: 0, present: 0, up: 0, base: 0 },
        n,
        started: false,
        wait: 0,
        done: false,
        big: Some(big),
        mem: String::new(),
    };
    app.t.bench = Some(Arc::new(Bench { full: false, burst: false, stop: AtomicBool::new(false), key: AtomicBool::new(false), press: rt::sync::SpinLock::new(Vec::new()), hwnd: AtomicU64::new(0), x: AtomicU32::new(0), y: AtomicU32::new(0) }));
    let d = AppDesc { w: 1920, h: 1000, flags: AF_RESIZABLE, ..DESC };
    ui::run_window(&d, &mut app, &style::STYLE)
}

// ---------------------------------------------------------------- latency

struct Bench {
    full: bool,
    burst: bool,
    stop: AtomicBool,
    hwnd: AtomicU64,
    x: AtomicU32,
    y: AtomicU32,
    /// Linux: the press, for the next frame (a thread cannot post to a window there)
    key: AtomicBool,
    /// Linux: when the presses were made
    #[cfg_attr(windows, allow(dead_code))]
    press: rt::sync::SpinLock<Vec<u64>>,
}

/// a key press (the window's key message on Windows)
#[cfg(windows)]
fn bench_press(_b: &Bench, hwnd: isize, down: bool) {
    if down {
        plat::win_test_post(hwnd, WM_KEYDOWN, VK_F9 as usize, 0x0001_0001);
    } else {
        plat::win_test_post(hwnd, WM_KEYUP, VK_F9 as usize, 0xC001_0001u32 as isize);
    }
}

/// a key press: the window loop's next frame takes it (the wake-up costs what an event costs)
#[cfg(not(windows))]
fn bench_press(b: &Bench, _hwnd: isize, down: bool) {
    if down {
        b.key.store(true, Ordering::Relaxed);
        b.press.lock().push(plat::time_us());
        plat::wake();
    }
}

/// the thread: a key press, the present, the screen; `burst`: the next press as soon as the
/// present returned
fn bench_thread(b: Arc<Bench>, n: usize, burst: bool) {
    while b.hwnd.load(Ordering::Relaxed) == 0 {
        plat::sleep_ms(5);
    }
    plat::sleep_ms(if plat::env("jfgui_GPU").as_deref() != Some("0") { 2500 } else { 500 });
    plat::present_time(); // (from here on the numbers count)
    let hwnd = b.hwnd.load(Ordering::Relaxed) as isize;
    let (x, y) = (b.x.load(Ordering::Relaxed) as i32, b.y.load(Ordering::Relaxed) as i32);
    let (mut to_present, mut to_screen) = (Vec::new(), Vec::new());
    let mut seed = 12345u32;
    let t00 = plat::time_us();
    if burst {
        // presses as fast as the UI takes them; the patch's colour is the press's number: how old is
        // what the screen shows?
        let issued: Arc<Vec<AtomicU64>> = Arc::new((0..n + 2).map(|_| AtomicU64::new(0)).collect());
        let done = Arc::new(AtomicBool::new(false));
        let (i2, d2) = (issued.clone(), done.clone());
        let lags = Arc::new(rt::sync::SpinLock::new(Vec::new()));
        let l2 = lags.clone();
        let th = plat::thread_spawn(0, Box::new(move || {
            let mut last = 0;
            while !d2.load(Ordering::Relaxed) {
                let c = screen_px(x, y) as usize;
                if c != last && c < i2.len() {
                    last = c;
                    let t = i2[c].load(Ordering::Relaxed);
                    if t != 0 {
                        l2.lock().push(plat::time_us().saturating_sub(t));
                    }
                }
            }
        }));
        for k in 0..n {
            let frames = plat::present_time().0;
            let t0 = plat::time_us();
            issued[k + 1].store(t0, Ordering::Relaxed);
            bench_press(&b, hwnd, true);
            while plat::time_us() < t0 + 500_000 && plat::present_time().0 == frames {
                plat::thread_yield();
            }
            to_present.push(plat::time_us() - t0);
            bench_press(&b, hwnd, false);
        }
        done.store(true, Ordering::Relaxed);
        if let Some(t) = th {
            t.join();
        }
        to_screen = core::mem::take(&mut *lags.lock());
    }
    for _ in 0..(if burst { 0 } else { n }) {
        let before = screen_px(x, y);
        let frames = plat::present_time().0;
        let t0 = plat::time_us();
        bench_press(&b, hwnd, true);
        // the present returned
        let mut t1 = t0;
        while plat::time_us() < t0 + 500_000 {
            if plat::present_time().0 != frames {
                t1 = plat::time_us();
                break;
            }
            plat::thread_yield();
        }
        to_present.push(t1 - t0);
        bench_press(&b, hwnd, false);
        // the screen changed (Linux: the window loop asks the compositor, LatencyApp)
        let mut t2 = t0;
        while cfg!(windows) && plat::time_us() < t0 + 500_000 {
            if screen_px(x, y) != before {
                t2 = plat::time_us();
                break;
            }
        }
        if cfg!(windows) {
            to_screen.push(t2.saturating_sub(t0));
        }
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        plat::sleep_ms(15 + (seed >> 28));
    }
    let total = plat::time_us() - t00;
    let stat = |v: &mut Vec<u64>| -> (f64, f64, f64) {
        if v.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        v.sort_unstable();
        (v[v.len() / 2] as f64 / 1000.0, v[v.len() * 95 / 100] as f64 / 1000.0, v[v.len() - 1] as f64 / 1000.0)
    };
    let (pm, pp, px) = stat(&mut to_present);
    let (sm, sp, sx) = stat(&mut to_screen);
    plat::write_stdout(format!(
        "RESULT n={n} present_median={pm:.3} present_p95={pp:.3} present_max={px:.3} screen_median={sm:.2} screen_p95={sp:.2} screen_max={sx:.2} total_ms={:.0}\n",
        total as f64 / 1000.0).as_bytes());
    b.stop.store(true, Ordering::Relaxed);
}

/// Linux, Wayland with jfgui_WL_FEEDBACK=1: press -> commit and press -> on the screen, from what the
/// compositor said (wp_presentation)
#[cfg(not(windows))]
fn presented_report(b: &Bench) {
    let (presses, commits) = (b.press.lock().clone(), plat::gpu_test_presented());
    let (mut to_commit, mut to_screen) = (Vec::new(), Vec::new());
    let discarded = commits.iter().filter(|c| c.1 == 0).count();
    for (k, &t) in presses.iter().enumerate() {
        // what shows this press first: the first commit after it, on the screen
        let end = presses.get(k + 1).copied().unwrap_or(u64::MAX);
        if let Some(c) = commits.iter().find(|c| c.0 >= t && c.0 < end) {
            to_commit.push(c.0 - t);
        }
        if let Some(c) = commits.iter().find(|c| c.0 >= t && c.1 != 0) {
            to_screen.push(c.1.saturating_sub(t));
        }
    }
    let stat = |v: &mut Vec<u64>| -> (f64, f64, f64) {
        if v.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        v.sort_unstable();
        (v[v.len() / 2] as f64 / 1000.0, v[v.len() * 95 / 100] as f64 / 1000.0, v[v.len() - 1] as f64 / 1000.0)
    };
    let (cm, cp, cx) = stat(&mut to_commit);
    let (sm, sp, sx) = stat(&mut to_screen);
    plat::write_stdout(format!(
        "PRESENTED presses={} commits={} discarded={discarded} commit_median={cm:.3} commit_p95={cp:.3} commit_max={cx:.3} screen_median={sm:.2} screen_p95={sp:.2} screen_max={sx:.2}\n",
        presses.len(), commits.len()).as_bytes());
}

struct LatencyApp {
    t: Test,
    b: Arc<Bench>,
}

impl App for LatencyApp {
    fn frame(&mut self, ui: &mut Ui) {
        self.t.frame(ui);
        if self.b.hwnd.load(Ordering::Relaxed) == 0 {
            #[cfg(windows)]
            if let (Some(n), Some(r)) = (plat::win_native(0), plat::win_get_rect(0)) {
                self.b.x.store((r[0] + 150) as u32, Ordering::Relaxed);
                self.b.y.store((r[1] + 120) as u32, Ordering::Relaxed);
                self.b.hwnd.store(n.hwnd as u64, Ordering::Relaxed);
            }
            #[cfg(not(windows))]
            self.b.hwnd.store(1, Ordering::Relaxed);
        }
        if self.b.stop.load(Ordering::Relaxed) {
            #[cfg(not(windows))]
            presented_report(&self.b);
            let o = ui.gpu_output(0);
            plat::write_stdout(format!("path: on={} frames={} cpu_frames={} mode={} adapter={}\n", o.on, o.frames, o.cpu_frames, o.present_mode, o.adapter).as_bytes());
            ui.quit();
        }
        ui.timer(1, 50);
    }
    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        self.t.command(ui, id, arg)
    }
}

fn new_test(name: &str) -> Test {
    Test {
        name: String::from(name),
        fails: 0,
        pc: 0,
        since: plat::time_us(),
        patch: 0xFFFF_FF00,
        full: 0,
        done: false,
        t_first: false,
        started: false,
        passes: 0,
        since_pass: 0,
        watch: None,
        mark: [0; 4],
        second: Shared::new(0),
        text: String::new(),
        caret: false,
        mode: 0,
        bench: None,
        sc: Scene::default(),
    }
}

// ---------------------------------------------------------------- without a window

/// the output's shaders: vs, fs, fs_image, fs_tile, (G7b) fs_veil
type Shaders = (Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>);

fn compile_shaders() -> Option<Shaders> {
    let opt = wgsl::CompileOptions { robust: false, ..wgsl::CompileOptions::new(shader::BASIS) };
    match wgsl::compile(ui::GPU_OUT_WGSL, &opt) {
        Ok(o) => Some((o.entry("vs")?.words.clone(), o.entry("fs")?.words.clone(), o.entry("fs_image")?.words.clone(), o.entry("fs_tile")?.words.clone(),
                       o.entry("fs_veil")?.words.clone())),
        Err(d) => {
            out(&format!("FAIL gpu_out.wgsl: {:?}", d.first().map(|x| format!("{x}"))));
            None
        }
    }
}

fn gen_shaders(path: &str) -> i32 {
    let Some((vs, fs, fs_image, fs_tile, fs_veil)) = compile_shaders() else { return 1 };
    let mut s = String::from("// written by uigputest --gen-shaders from gpu_out.wgsl (shader::BASIS, no robustness); do not edit\n");
    for (name, w) in [("VS", &vs), ("FS", &fs), ("FS_IMAGE", &fs_image), ("FS_TILE", &fs_tile), ("FS_VEIL", &fs_veil)] {
        s.push_str(&format!("pub const {name}: &[u32] = &[\n"));
        for row in w.chunks(10) {
            s.push_str("    ");
            for v in row {
                s.push_str(&format!("{v:#x}, "));
            }
            s.truncate(s.len() - 1);
            s.push('\n');
        }
        s.push_str("];\n");
    }
    if plat::write_file(path, s.as_bytes()) {
        out(&format!("wrote {path}: {} + {} + {} + {} + {} words", vs.len(), fs.len(), fs_image.len(), fs_tile.len(), fs_veil.len()));
        0
    } else {
        1
    }
}

fn t_shaders() -> i32 {
    let Some((vs, fs, fs_image, fs_tile, fs_veil)) = compile_shaders() else { return 1 };
    let mut fails = 0;
    for (name, a, b) in [("vs", &vs[..], ui::GPU_OUT_VS), ("fs", &fs[..], ui::GPU_OUT_FS), ("fs_image", &fs_image[..], ui::GPU_OUT_FS_IMAGE), ("fs_tile", &fs_tile[..], ui::GPU_OUT_FS_TILE),
                         ("fs_veil", &fs_veil[..], ui::GPU_OUT_FS_VEIL)] {
        if a == b {
            out(&format!("  ok   {name}: {} words as wgsl::compile makes them", b.len()));
        } else {
            out(&format!("FAIL {name}: the embedded SPIR-V ({} words) is not what wgsl::compile makes ({} words): uigputest --gen-shaders lib/ui/gpu_out_spv.rs", b.len(), a.len()));
            fails += 1;
        }
    }
    (fails != 0) as i32
}

fn t_adapter() -> i32 {
    use gpu::AdapterKind::*;
    let mut fails = 0;
    let mut ok = |c: bool, what: &str| {
        if c {
            out(&format!("  ok   {what}"));
        } else {
            out(&format!("FAIL {what}"));
            fails += 1;
        }
    };
    let r = gpu::low_power_rank;
    ok(r(Integrated, true) < r(Discrete, true), "both drive the display: integrated first");
    ok(r(Discrete, true) < r(Integrated, false), "the adapter that drives the display before one that does not");
    ok(r(Integrated, false) < r(Discrete, false), "neither drives it: integrated first");
    ok(r(Cpu, false).is_none() && r(Virtual, true).is_none() && r(Other, true).is_none(), "CPU, virtual and other adapters: never");
    let (x, y) = plat::screen::test_place(40, 40);
    let w = plat::win_create("uigputest", 200, 150, plat::PWF_SYSFRAME, plat::PW_NOOWNER, x, y);
    let display = plat::win_display_adapter(w);
    out(&format!("  the display's adapter: {display:04x?}"));
    match gpu::Instance::new() {
        Err(e) => out(&format!("SKIP: {e}")),
        Ok(inst) => match inst.adapters_low_power(display) {
            Err(e) => out(&format!("SKIP: {e}")),
            Ok(list) => {
                for a in &list {
                    let i = a.info();
                    out(&format!("  {} ({:?}, {:04x}:{:04x})", i.name, i.kind, i.vendor_id, i.device_id));
                }
                let first = list[0].info();
                if let Some((v, d)) = display {
                    ok(first.vendor_id == v && first.device_id == d, "the display's adapter comes first");
                }
                let all = inst.adapter().map(|a| a.info().name.clone()).unwrap_or_default();
                out(&format!("  instance.adapter() keeps its choice: {all}"));
                // (G5e2) the choice of the UI's device with and without AF_GPU_3D (gpu_out.rs build_device: the first
                // of the list that can present this window; AF_GPU_3D's list is fast_adapters: discrete before
                // integrated, no CPU or virtual adapter)
                match gpu::Surface::new(&inst, w) {
                    Err(e) => out(&format!("  no surface for the window: {e}")),
                    Ok(surf) => {
                        let fast: Vec<gpu::Adapter> = if plat::env("jfgui_GPU_ADAPTER").is_some_and(|s| !s.is_empty()) {
                            inst.adapter().into_iter().collect()
                        } else {
                            inst.adapters().unwrap_or_default().into_iter().filter(|a| a.info().missing.is_none() && r(a.info().kind, false).is_some()).collect()
                        };
                        for (what, l) in [("AF_GPU_3D", &fast), ("without AF_GPU_3D", &list)] {
                            let names: Vec<String> = l.iter().map(|a| format!("{} ({:?}, {:?}, presents: {})", a.info().name, a.info().kind, a.level(), a.can_present(&surf))).collect();
                            let pick = l.iter().find(|a| a.can_present(&surf)).map_or(String::from("none: the CPU path"), |a| a.info().name.clone());
                            out(&format!("  {what}: {} -> {pick}", names.join(", ")));
                        }
                    }
                }
            }
        },
    }
    plat::win_destroy(w);
    (fails != 0) as i32
}

#[cfg(not(windows))]
fn t_hwnd() -> i32 {
    out("SKIP: Windows only: the same wl_surface or X window takes shared memory and GPU buffers in turn here");
    0
}

/// what the screen does with GDI and a swapchain on one window, and with a child that holds the
/// swapchain (printed: it may differ between drivers)
#[cfg(windows)]
fn t_hwnd() -> i32 {
    use gpu::*;
    let pump = |ms: u64| {
        let dl = plat::time_us() + ms * 1000;
        loop {
            plat::wait(dl);
            while plat::evq_pop().is_some() {}
            if plat::time_us() >= dl {
                break;
            }
        }
    };
    let inst = match Instance::new() {
        Ok(i) => i,
        Err(e) => {
            out(&format!("SKIP: {e}"));
            return 0;
        }
    };
    let (Ok(adapter), true) = (inst.adapter(), true) else {
        out("SKIP: no adapter");
        return 0;
    };
    let Ok(dev) = adapter.create_device(&DeviceDesc { max_level: Level::Basis }) else {
        out("SKIP: no device");
        return 0;
    };
    let (x, y) = plat::screen::test_place(60, 60);
    let w = plat::win_create("uigputest", 300, 200, plat::PWF_SYSFRAME, plat::PW_NOOWNER, x, y);
    plat::win_test(plat::WT_NOANIM, w, [0; 4]);
    plat::win_show(w, plat::PWS_SHOWNA);
    pump(100);
    let Some(r) = plat::win_get_rect(w) else { return 1 };
    let (cw, ch) = plat::win_size(w);
    let gdi = |c: u32| {
        let (cw, ch) = plat::win_size(w);
        let px: Vec<u8> = (0..cw * ch).flat_map(|_| [c as u8, (c >> 8) as u8, (c >> 16) as u8, 255]).collect();
        plat::win_present(w, &plat::Frame { px: &px, w: cw, h: ch, stride: cw * 4 }, None);
    };
    let gpu_frame = |sc: &mut Swapchain, c: [f32; 4]| -> gpu::Result<()> {
        let Some(fr) = sc.acquire()? else { return Ok(()) };
        let sc = &*sc;
        let mut e = dev.encoder()?;
        e.begin_render(&RenderPassDesc {
            color: &[ColorAttachment { view: sc.view(&fr), load: Load::Clear, clear: c, store: true, before: Layout::Undefined, after: Layout::Present }],
            depth: None,
        });
        e.end_render();
        let cmd = e.finish()?;
        sc.present(fr, [cmd]).map(|_| ())
    };
    let seen = || screen_px(r[0] + 50, r[1] + 50);
    if plat::win_test(plat::WT_FROM_POINT, w, [50, 50, 0, 0]) != 1 {
        out("note: another window lies on top of ours: the colours below say nothing");
    }
    gdi(0xFF0000);
    pump(80);
    out(&format!("  GDI red: the screen shows {:06x}", seen()));
    {
        let Ok(surf) = Surface::new(&inst, w) else { return 1 };
        let Ok(mut sc) = dev.create_swapchain(&surf, &SwapchainDesc::DEFAULT) else { return 1 };
        pump(80);
        out(&format!("  a swapchain on the window, nothing presented: {:06x}", seen()));
        let _ = gpu_frame(&mut sc, [0.0, 1.0, 0.0, 1.0]);
        pump(80);
        out(&format!("  green presented: {:06x}", seen()));
        gdi(0x0000FF);
        pump(80);
        out(&format!("  GDI blue on top of it: {:06x}", seen()));
    }
    pump(80);
    out(&format!("  the swapchain and the surface gone: {:06x}", seen()));
    gdi(0xFFFFFF);
    pump(100);
    let back = seen();
    out(&format!("  GDI white afterwards: {back:06x}: GDI {} on this window", if back == 0xFFFFFF { "shows again" } else { "stays invisible" }));
    plat::win_test(plat::WT_REDRAW, w, [0; 4]);
    pump(80);
    out(&format!("  after a redraw: {:06x}", seen()));
    plat::win_set_rect(w, plat::PW_KEEP, plat::PW_KEEP, cw + 1, ch);
    pump(80);
    gdi(0xFFFFFF);
    pump(80);
    out(&format!("  after a new size: {:06x}", seen()));
    plat::win_show(w, plat::PWS_HIDE);
    pump(80);
    plat::win_show(w, plat::PWS_SHOWNA);
    pump(80);
    out(&format!("  after hiding and showing it: {:06x}", seen()));
    plat::win_destroy(w);
    // the same with a child that holds the swapchain
    let (x, y) = plat::screen::test_place(60, 60);
    let w = plat::win_create("uigputest", 300, 200, plat::PWF_SYSFRAME, plat::PW_NOOWNER, x, y);
    plat::win_test(plat::WT_NOANIM, w, [0; 4]);
    plat::win_show(w, plat::PWS_SHOWNA);
    pump(100);
    let Some(r) = plat::win_get_rect(w) else { return 1 };
    let seen = || screen_px(r[0] + 50, r[1] + 50);
    let gdi = |c: u32| {
        let px: Vec<u8> = (0..cw * ch).flat_map(|_| [c as u8, (c >> 8) as u8, (c >> 16) as u8, 255]).collect();
        plat::win_present(w, &plat::Frame { px: &px, w: cw, h: ch, stride: cw * 4 }, None);
    };
    gdi(0xFF0000);
    pump(80);
    let Some(nw) = plat::win_gpu_child(w) else { return 1 };
    let Ok(surf) = Surface::native(&inst, nw, w) else { return 1 };
    let Ok(mut sc) = dev.create_swapchain(&surf, &SwapchainDesc::DEFAULT) else { return 1 };
    let _ = gpu_frame(&mut sc, [0.0, 1.0, 0.0, 1.0]);
    plat::win_gpu_child_show(w, true);
    pump(100);
    out(&format!("  the child with a swapchain, green: {:06x}", seen()));
    gdi(0x0000FF);
    plat::win_gpu_child_show(w, false);
    pump(100);
    out(&format!("  GDI blue, the child hidden: {:06x}", seen()));
    drop(sc);
    drop(surf);
    plat::win_destroy(w);
    pump(20);
    0
}

fn run() -> i32 {
    let args = plat::args();
    let val = |n: &str| plat::arg_value(n);
    if let Some(p) = val("--gen-shaders") {
        return gen_shaders(&p);
    }
    let plain = args.iter().any(|a| a == "--plain");
    if let Some(b) = val("--bench") {
        plat::setenv("jfgui_STATE", Some("0"));
        plat::setenv("jfgui_TEST_NOACTIVATE", Some("1"));
        if b == "latency" {
            let full = val("--scene").as_deref() == Some("full");
            let n: usize = val("--n").and_then(|v| v.parse().ok()).unwrap_or(200);
            let burst = args.iter().any(|a| a == "--burst");
            let bench = Arc::new(Bench { full, burst, stop: AtomicBool::new(false), key: AtomicBool::new(false), press: rt::sync::SpinLock::new(Vec::new()), hwnd: AtomicU64::new(0), x: AtomicU32::new(0), y: AtomicU32::new(0) });
            let mut t = new_test("bench");
            t.bench = Some(bench.clone());
            let b2 = bench.clone();
            let th = plat::thread_spawn(0, Box::new(move || bench_thread(b2, n, burst)));
            drop(th);
            let mut app = LatencyApp { t, b: bench };
            let d = AppDesc { w: val("--w").and_then(|v| v.parse().ok()).unwrap_or(1280), h: val("--h").and_then(|v| v.parse().ok()).unwrap_or(800), ..DESC };
            return ui::run_window(&d, &mut app, &style::STYLE);
        }
        if b == "idle" || b == "caret" {
            let mut t = new_test("bench");
            t.bench = Some(Arc::new(Bench { full: false, burst: false, stop: AtomicBool::new(false), key: AtomicBool::new(false), press: rt::sync::SpinLock::new(Vec::new()), hwnd: AtomicU64::new(0), x: AtomicU32::new(0), y: AtomicU32::new(0) }));
            t.caret = b == "caret";
            let d = AppDesc { w: 1280, h: 800, ..DESC };
            return ui::run_window(&d, &mut t, &style::STYLE);
        }
        if b == "layers" {
            return layer_bench(val("--n").and_then(|v| v.parse().ok()).unwrap_or(200));
        }
        if b == "view" {
            return view::view_bench(val("--n").and_then(|v| v.parse().ok()).unwrap_or(300));
        }
        #[cfg(not(windows))]
        if b == "stages" {
            return stage_bench(val("--n").and_then(|v| v.parse().ok()).unwrap_or(120));
        }
        out("--bench latency|idle|caret|layers");
        return 2;
    }
    let Some(test) = val("--test") else {
        plat::write_stderr(b"uigputest: --test NAME, --gen-shaders FILE, --bench latency (see apps/uigputest/main.rs)\n");
        return 2;
    };
    out(&format!("== {test}"));
    match test.as_str() {
        "shaders" => return t_shaders(),
        "adapter" => return t_adapter(),
        "hwnd" => return t_hwnd(),
        // (iOS: one window the system sizes, no second one, no way to look at what it shows)
        "resize" | "minimize" | "dpi" | "windows" | "csd" | "monitors" | "layers" | "canvas" | "off" | "canvasoff" | "viewoff" | "views2" | "view"
        | "viewsize" | "viewcpu" | "viewgate" if cfg!(target_os = "ios") => {
            out("SKIP: needs the windows of a desktop");
            return 0;
        }
        "noloader" if cfg!(target_vendor = "apple") => {
            out("SKIP: no loader to miss here: Metal is part of the system");
            return 0;
        }
        _ => {}
    }
    plat::setenv("jfgui_STATE", Some("0"));
    plat::setenv("jfgui_TEST_NOACTIVATE", Some("1"));
    // `switch` without the variable: the swapchain is the default
    plat::setenv("jfgui_GPU", if test == "off" || test == "canvasoff" || test == "viewoff" { Some("0") } else if test == "switch" && !cfg!(target_vendor = "apple") { None } else { Some("1") }); // (Apple: off by default so far, gpu_out.rs)
    if !plain {
        plat::setenv("jfgui_GPU_VERIFY", Some("1"));
        plat::setenv("jfgui_GPU_VALIDATE", Some("1"));
    }
    match test.as_str() {
        "noloader" => {
            plat::setenv("jfgui_GPU_DLL", Some("missing-vulkan-loader.dll"));
        }
        "nodmabuf" => {
            plat::setenv("jfgui_GPU_DMABUF", Some("0"));
        }
        "refused" => {
            plat::setenv("jfgui_GPU_DMABUF", Some("refuse"));
        }
        "canvas" | "canvasplain" => {
            plat::setenv("jfgui_GPU_RETRY_MS", Some("300"));
            // (frames read back on a loaded machine: a move must not count as over between two of them)
            plat::setenv("jfgui_GPU_CANVAS_SETTLE_MS", Some("500"));
        }
        "lose" | "layers" | "images" | "imgplain" | "viewlose" => {
            plat::setenv("jfgui_GPU_RETRY_MS", Some("300"));
        }
        "viewcpu" => {
            plat::setenv("jfgui_GPU_OUTPUT", Some("0"));
        }
        _ => {}
    }
    if test == "imgplain" || test == "canvasplain" || test == "viewplain" {
        plat::setenv("jfgui_GPU_VERIFY", None);
    }
    #[cfg_attr(target_os = "ios", allow(unused_mut))]
    let mut t = new_test(&test);
    let d = if test == "csd" {
        AppDesc { flags: AF_RESIZABLE | AF_CUSTOM_TITLEBAR, ..DESC }
    } else if test.starts_with("view") && test != "viewbasis" {
        AppDesc { flags: AF_RESIZABLE | AF_GPU_3D, ..DESC } // (G5e1: the app shows 3D views)
    } else {
        DESC
    };
    // (iOS: UIKit's host runs the app, ui.quit ends the process: finish says the result)
    #[cfg(target_os = "ios")]
    return ui::launch(&d, t, &style::STYLE);
    #[cfg(not(target_os = "ios"))]
    let code = ui::run_window(&d, &mut t, &style::STYLE);
    #[cfg(not(target_os = "ios"))]
    if code != 0 {
        return code;
    }
    #[cfg(not(target_os = "ios"))]
    if t.fails != 0 {
        out(&format!("{} check(s) failed", t.fails));
        return 1;
    }
    #[cfg(not(target_os = "ios"))]
    if !t.done {
        out("FAIL the test did not end");
        return 1;
    }
    #[cfg(not(target_os = "ios"))]
    out("all checks passed");
    #[cfg(not(target_os = "ios"))]
    0
}

ui::main!(run());

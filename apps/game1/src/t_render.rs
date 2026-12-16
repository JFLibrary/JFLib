// t_render -- the group "render": the client's scene (scene.rs) offscreen from a fixed camera, a sanity check of the
// picture (no golden image): the sky where the camera looks over the wall, the yard below it, the same frame twice
// gives the same pixels, figures change the picture where they stand, the weapon in front of the camera changes its
// lower right quarter only and leaves the crosshair's surroundings free (all four weapons, 16:9, 4:3, 21:9 and a narrow
// window), an impact's, a shell's and a burst's particles show; every choice of the settings' graphics page changes the
// picture as it should and back again to the same pixels; a figure of the red team is redder than one of the blue team
// (the jacket changes on the same instances); another map changes the picture, the first one again gives its pixels.  Without Vulkan or a usable GPU: SKIP; before that, without a
// GPU, the place of each weapon through its lens on windows from 9:21 to 32:9 in rest, kicking, lowered and bobbing, on
// narrow ones the ammunition above it, the kick lifting the muzzle, a weapon put away below the window, and the own
// tracer's start on the screen at the muzzle for fields of view of 70 to 120 degrees.  Also the offscreen target the
// measurement (bench.rs) draws into.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use game::Vec3;
use gpu::{Access, Buffer, BufferDesc, BufferUsage, ColorAttachment, DataLayout, Device, DeviceDesc, GpuError, Layout, Load, MemoryKind, Texture, TextureDesc, TextureRegion, TextureUsage};

use game1_core::rules::{GUNS, TEAM_BLUE, TEAM_NONE, TEAM_RED, WEAPONS, W_SPARK};

use crate::look::{self, Pose, VmState};
use crate::scene::{Frame, Fx, Gfx, ShadowMode, View};
use crate::shells::ShellView;
use crate::{out, Ctx};

/// an offscreen target (the view's format) and the read-back of its image
pub struct Off {
    pub w: u32,
    pub h: u32,
    stride: u32,
    color: Texture,
    rb: Buffer,
    used: bool,
}

impl Off {
    pub fn new(dev: &Device, w: u32, h: u32) -> gpu::Result<Off> {
        let stride = (w * 4).div_ceil(256) * 256;
        Ok(Off {
            w,
            h,
            stride,
            color: dev.create_texture(&TextureDesc::d2(w, h, ui::GPU_VIEW_FORMAT, TextureUsage::COLOR_TARGET | TextureUsage::COPY_SRC))?,
            rb: dev.create_buffer(&BufferDesc { size: stride as u64 * h as u64, usage: BufferUsage::NONE, memory: MemoryKind::Readback })?,
            used: false,
        })
    }

    /// one frame of the view; `read`: copy it back and wait (rows without padding, B G R x), else only submit
    pub fn frame(&mut self, dev: &Device, v: &mut View, read: bool, wait: bool) -> gpu::Result<Option<Vec<u8>>> {
        v.prepare(self.w, self.h)?;
        let mut e = dev.encoder()?;
        let color = ColorAttachment { view: self.color.view(), load: Load::Clear, clear: [0.0; 4], store: true, before: if self.used { Layout::CopySrc } else { Layout::Undefined }, after: Layout::CopySrc };
        v.record(&mut e, color, None)?;
        if read {
            e.copy_texture_to_buffer(TextureRegion::mip(&self.color, 0), &self.rb, DataLayout { offset: 0, bytes_per_row: self.stride, rows_per_image: 0 });
            e.barrier(Access::COPY_WRITE, Access::HOST_READ);
        }
        let cmd = e.finish()?;
        let id = dev.queue().submit([cmd])?;
        v.submitted_as(id);
        self.used = true;
        if !(read || wait) {
            return Ok(None);
        }
        if !dev.wait(id, 10_000_000_000)? {
            return Err(GpuError::Invalid("the GPU did not finish within 10 s"));
        }
        if !read {
            return Ok(None);
        }
        let mut raw = vec![0u8; self.rb.size() as usize];
        self.rb.read(0, &mut raw)?;
        let mut img = Vec::with_capacity((self.w * self.h * 4) as usize);
        for y in 0..self.h as usize {
            img.extend_from_slice(&raw[y * self.stride as usize..y * self.stride as usize + (self.w * 4) as usize]);
        }
        Ok(Some(img))
    }
}

/// a device for offscreen work, or why there is none (SKIP)
pub fn device(name: &str) -> Result<Device, alloc::string::String> {
    let inst = gpu::Instance::with(&gpu::InstanceDesc { app_name: "game1", validate: false }).map_err(|e| format!("{}", e))?;
    let adapter = inst.adapter().map_err(|e| format!("{}", e))?;
    let dev = adapter.create_device(&DeviceDesc::DEFAULT).map_err(|e| format!("{}", e))?;
    out(&format!("  {}: {}, level {:?}\n", name, adapter.info().name, dev.level()));
    Ok(dev)
}

/// the shapes of window the weapon is checked on (width / height)
const ASPECTS: [(&str, f64); 9] = [("16:9", 16.0 / 9.0), ("16:10", 1.6), ("4:3", 4.0 / 3.0), ("5:4", 1.25), ("21:9", 64.0 / 27.0), ("32:9", 32.0 / 9.0), ("1:1", 1.0), ("9:16", 9.0 / 16.0), ("9:21", 9.0 / 21.0)];

/// the square around the crosshair the weapon leaves free: this much of the window's measure (its height, on a
/// window narrower than 4:3 its width / (4/3)) to each side
const FREE: f64 = 0.15;

/// how far from the right edge the HUD's ammunition reaches (in heights: its margin and "17 / 20" at 34 / 900,
/// measured 0.172 at 1280 x 720 and 1680 x 720)
const AMMO: f64 = 0.175;

fn tan_half(fov: f64) -> f64 {
    let (s, c) = physics::math::sincos(fov * 0.5);
    s / c
}

/// the weapon in front of the camera without a GPU: every vertex of its parts through the viewmodel's lens on every
/// shape of window, in rest, kicking, lowered and bobbing: all of it right of and below the crosshair, the square
/// FREE around it empty, some of it on the screen; the own tracer starts where the screen shows the muzzle (the
/// world's camera with fields of view 70 to 120 degrees, horizontal at 16:9 as the settings count them)
fn layout(c: &mut Ctx, v: &View, w: u8) {
    let t = tan_half(look::VM_FOV);
    let (gun, name_of) = (&v.guns[w as usize], GUNS[w as usize].name);
    let parts = v.models.vm_parts(w);
    let verts: usize = parts.iter().map(|p| p.positions.len()).sum();
    c.check(parts.len() >= 3 && verts > 0, || format!("{}: {} parts with {} vertices", name_of, parts.len(), verts));
    // the kick lifts the muzzle (against the middle of the weapon) and where it points; a weapon put away is below the
    // window on every shape of it
    for (_, a) in ASPECTS {
        let (rest, kick) = (VmState::default(), VmState { kick: 1.0, ..VmState::default() });
        let up = |s: &VmState| look::viewmodel_point(gun, s, a, gun.muzzle).y - look::viewmodel_point(gun, s, a, gun.anchor).y;
        let dir = |s: &VmState| look::viewmodel_dir(gun, s, a).y;
        c.check(up(&kick) > up(&rest) + 0.02 * look::vm_scale(gun, a) && dir(&kick) > dir(&rest) + 0.05, || format!("{}: the kick moves the muzzle by {:.4}, its direction from {:.3} to {:.3}", name_of, up(&kick) - up(&rest), dir(&rest), dir(&kick)));
        let away = VmState { draw: 1.0, ..VmState::default() };
        let top = parts.iter().flat_map(|p| p.positions.iter()).map(|q| {
            let m = look::viewmodel_point(gun, &away, a, Vec3::new(q[0] as f64, q[1] as f64, q[2] as f64));
            m.y / (-m.z * t)
        });
        let top = top.fold(f64::NEG_INFINITY, f64::max);
        c.check(top < -1.0, || format!("{}: put away it reaches y {:.3} of the window", name_of, top));
    }
    let mut states = vec![("rest", VmState::default()), ("kick", VmState { kick: 1.0, ..VmState::default() }), ("lowered", VmState { reload: 1.0, ..VmState::default() })];
    for k in 0..8 {
        let bob = k as f64 * core::f64::consts::FRAC_PI_4;
        states.push(("bobbing", VmState { bob, bob_amount: 1.0, ..VmState::default() }));
        states.push(("bobbing, kick, half lowered", VmState { bob, bob_amount: 1.0, kick: 1.0, reload: 0.5, draw: 0.0 }));
    }
    let mut closest = f64::INFINITY;
    let mut gap = f64::INFINITY;
    for (name, a) in ASPECTS {
        let fit = look::vm_fit(a);
        for (k, (state, vm)) in states.iter().enumerate() {
            let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
            for p in &parts {
                for q in &p.positions {
                    let m = look::viewmodel_point(gun, vm, a, Vec3::new(q[0] as f64, q[1] as f64, q[2] as f64));
                    let (x, y) = (m.x / (-m.z * t * a), m.y / (-m.z * t));
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
            // the box's corner next to the crosshair, in the window's measure (half a height is 1 in y)
            let right = x0 * a * 0.5 / fit;
            let below = -y1 * 0.5 / fit;
            closest = closest.min(right.max(below));
            c.check(x0 > 0.0 && y1 < 0.0 && right.max(below) >= FREE, || format!("{} {} {}: the weapon reaches x {:.3} y {:.3} (from the crosshair {:.3} right, {:.3} below; free {})", name_of, name, state, x0, y1, right, below, FREE));
            c.check(x0 < 0.9 && y1 > -0.9 && x1 > x0 && y1 > y0, || format!("{} {} {}: the weapon is hardly on the screen: x {:.3}..{:.3}, y {:.3}..{:.3}", name_of, name, state, x0, x1, y0, y1));
            // on a narrow window it shrinks into the corner: the ammunition stands above it (not while it is lowered)
            if fit < 1.0 && vm.reload == 0.0 {
                let h = 1000.0;
                let top = (0.5 - y1 * 0.5) * h;
                let base = crate::app::ammo_base((h * a) as i32, h as i32) as f64;
                c.check(base < top, || format!("{} {} {}: the weapon's top at {:.0}, the ammunition's baseline at {:.0} of 1000", name_of, name, state, top, base));
            }
            // at rest on 4:3 to 21:9 it ends left of the ammunition (the HUD's lower right corner: AMMO)
            if k == 0 && fit >= 1.0 && a <= 2.4 {
                let g = (1.0 - x1) * a * 0.5;
                gap = gap.min(g);
                c.check(g >= AMMO, || format!("{} {} at rest: the weapon ends {:.3} heights from the right edge (the ammunition takes {})", name_of, name, g, AMMO));
            }
        }
    }
    // the own tracer's start
    let vm = VmState { kick: 1.0, bob: 0.7, bob_amount: 1.0, reload: 0.0, draw: 0.0 };
    let mut worst = 0.0f64;
    for (_, a) in ASPECTS {
        for deg in [70.0, 100.0, 120.0] {
            let fov = 2.0 * physics::math::atan2(tan_half(deg * core::f64::consts::PI / 180.0) / (16.0 / 9.0), 1.0);
            let (eye, yaw, pitch) = (Vec3::new(3.0, 1.65, -7.0), 0.9, -0.35);
            let m = look::viewmodel_point(gun, &vm, a, gun.muzzle);
            let w = look::vm_to_world(m, eye, yaw, pitch, fov);
            let mut fp = game::FirstPerson::new(eye);
            fp.yaw = yaw;
            fp.pitch = pitch;
            let view = fp.view();
            let right = view.forward.cross(view.up);
            let d = w - eye;
            let (x, y, z) = (d.dot(right), d.dot(view.up), d.dot(view.forward));
            let tw = tan_half(fov);
            let err = (x / (z * tw * a) - m.x / (-m.z * t * a)).abs().max((y / (z * tw) - m.y / (-m.z * t)).abs());
            worst = worst.max(err);
            c.check(err < 1e-9 && z > 0.05, || format!("aspect {:.3}, field of view {}: the tracer starts {:.2e} away from the muzzle on the screen (depth {:.3})", a, deg, err, z));
        }
    }
    c.note(&format!("{}: {} vertices, {} windows x {} states, the crosshair's surroundings free by {:.3} at least ({}), at rest {:.3} from the right edge ({}); the own tracer's start off the muzzle by {:.1e}", name_of, verts, ASPECTS.len(), states.len(), closest, FREE, gap, AMMO, worst));
}

fn diff(a: &[u8], b: &[u8], w: u32, region: [u32; 4]) -> u32 {
    let mut n = 0;
    for y in region[1]..region[3] {
        for x in region[0]..region[2] {
            let i = ((y * w + x) * 4) as usize;
            if a[i..i + 3] != b[i..i + 3] {
                n += 1;
            }
        }
    }
    n
}

/// the camera of the test: above the south wall, looking north over the yard
pub fn test_frame() -> Frame {
    Frame { eye: Vec3::new(0.0, 7.0, 24.0), yaw: 0.0, pitch: -0.28, fov: 1.0, ..Frame::default() }
}

/// figures in a row in front of the camera
pub fn test_figures(n: usize, t: f64) -> Vec<(u16, Pose)> {
    (0..n)
        .map(|k| {
            let x = -8.0 + 16.0 * k as f64 / (n.max(2) - 1) as f64;
            (k as u16 + 1, Pose { feet: Vec3::new(x, 0.0, 12.0 - (k % 3) as f64 * 3.0), yaw: t + k as f64, pitch: 0.1 * k as f64 - 0.3, crouched: k % 5 == 4, grounded: true, phase: t * 8.0 + k as f64, swing: 1.0, weapon: (k % 4) as u8 })
        })
        .collect()
}

/// the weapon in front of the camera on a w x h window: it changes some pixels of the lower right quarter, none
/// elsewhere, none in the square FREE around the crosshair
fn weapon_pixels(c: &mut Ctx, dev: &Device, v: &mut View, f: &Frame, gun: u8, (w, h): (u32, u32)) {
    let mut off = match Off::new(dev, w, h) {
        Ok(o) => o,
        Err(e) => {
            c.check(false, || format!("target {} x {}: {}", w, h, e));
            return;
        }
    };
    // (later than every particle's life: the two frames differ by the weapon alone)
    let mut pics = Vec::new();
    for show in [false, true] {
        v.frame = Frame { show_vm: show, gun, time: f.time + 10.0, ..f.clone() };
        match off.frame(dev, v, true, true) {
            Ok(Some(img)) => pics.push(img),
            r => {
                c.check(false, || format!("frame {} x {}: {:?}", w, h, r.err()));
                return;
            }
        }
    }
    let r = (FREE * h.min(w * 3 / 4) as f64) as u32;
    let lower_right = diff(&pics[0], &pics[1], w, [w / 2, h / 2, w, h]);
    let rest = diff(&pics[0], &pics[1], w, [0, 0, w, h]) - lower_right;
    let centre = diff(&pics[0], &pics[1], w, [w / 2 - r, h / 2 - r, w / 2 + r, h / 2 + r]);
    c.check(lower_right > w * h / 200 && rest == 0 && centre == 0, || format!("{} {} x {}: the weapon changed {} pixels lower right, {} elsewhere, {} around the crosshair", GUNS[gun as usize].name, w, h, lower_right, rest, centre));
    c.note(&format!("{} {} x {}: {} px, all lower right, none within {} px of the crosshair", GUNS[gun as usize].name, w, h, lower_right, r));
}

/// an adapter as a backend describes it (the tests of the automatic choice)
fn adapter(name: &str, vendor: &'static str, vendor_id: u32, kind: gpu::AdapterKind, backend: &'static str, arch: &str) -> gpu::AdapterInfo {
    gpu::AdapterInfo { name: name.into(), vendor_id, device_id: 0, vendor, kind, driver: alloc::string::String::new(), driver_info: arch.into(), driver_version: alloc::string::String::new(),
                       api_version: (1, 3, 0), backend, missing: None }
}

/// the settings' "automatic" without a GPU: what the defaults come to on each class of GPU and level (shadows and
/// resolution), on the GPUs measured (as their backends name them), what the player chose stays as it is, and the
/// settings file keeps either
fn automatic(c: &mut Ctx) {
    use gpu::{AdapterKind as K, Level};
    use render3d::{GpuClass, Quality, Shadows};
    let auto = Gfx::default();
    c.check(auto.shadows == ShadowMode::Auto && auto.scale == crate::scene::SCALE_AUTO && auto.fxaa, || format!("the defaults: {:?}", auto));
    let at = |g: Gfx, class: GpuClass, level: Level| {
        let r = g.resolve(&Quality::for_class(class, level));
        (r.shadows, r.scale)
    };
    for (class, level, shadows, scale) in [
        (GpuClass::High, Level::Voll, Shadows::DEFAULT, 100),
        (GpuClass::High, Level::Basis, Shadows::BASIS, 100),
        (GpuClass::Medium, Level::Voll, Shadows::BASIS, 100),
        (GpuClass::Medium, Level::Basis, Shadows::BASIS, 100),
        (GpuClass::Low, Level::Voll, Shadows::BASIS, 75),
        (GpuClass::Software, Level::Voll, Shadows::BASIS, 75),
    ] {
        let got = at(auto, class, level);
        c.check(got == (Some(shadows), scale), || format!("automatic on {:?} / {:?}: {:?}", class, level, got));
        // what the player chose stays
        let hand = [(ShadowMode::High, 100, Some(Shadows::DEFAULT), 100), (ShadowMode::Low, 67, Some(Shadows::BASIS), 67), (ShadowMode::Off, 50, None, 50), (ShadowMode::High, 75, Some(Shadows::DEFAULT), 75)];
        for (mode, pct, want_s, want_p) in hand {
            let g = Gfx { shadows: mode, scale: pct, fxaa: false };
            let r = g.resolve(&Quality::for_class(class, level));
            c.check((r.shadows, r.scale, r.fxaa) == (want_s, want_p, false), || format!("{:?} at {} % on {:?}: {:?}", mode, pct, class, r));
        }
        // one automatic, the other chosen
        c.check(at(Gfx { scale: 50, ..auto }, class, level) == (Some(shadows), 50), || format!("automatic shadows at 50 % on {:?}", class));
        c.check(at(Gfx { shadows: ShadowMode::Off, ..auto }, class, level) == (None, scale), || format!("no shadows, automatic resolution on {:?}", class));
    }
    // the GPUs of the measurements as their backends name them
    let gpus = [
        (adapter("NVIDIA GeForce RTX 2070 SUPER", "NVIDIA", 0x10de, K::Discrete, "Vulkan", ""), GpuClass::High),
        (adapter("NVIDIA T500", "NVIDIA", 0x10de, K::Discrete, "Vulkan", ""), GpuClass::High),
        (adapter("Intel(R) Xe Graphics (TGL GT2)", "Intel", 0x8086, K::Integrated, "Vulkan", ""), GpuClass::Medium),
        (adapter("Intel(R) Iris(R) Xe Graphics", "Intel", 0x8086, K::Integrated, "Vulkan", ""), GpuClass::Medium),
        (adapter("Intel(R) HD Graphics 610 (KBL GT1)", "Intel", 0x8086, K::Integrated, "Vulkan", ""), GpuClass::Low),
        (adapter("Intel(R) UHD Graphics 615", "Intel", 0x8086, K::Integrated, "Vulkan", ""), GpuClass::Low),
        (adapter("Apple M2", "Apple", 0x106b, K::Integrated, "Metal", "Apple8"), GpuClass::Medium),
        (adapter("Intel(R) UHD Graphics 630", "Apple", 0x106b, K::Integrated, "Metal", "Mac2"), GpuClass::Low),
        (adapter("llvmpipe (LLVM 20.1.2, 256 bits)", "Mesa", 0x10005, K::Cpu, "Vulkan", ""), GpuClass::Software),
        (adapter("intel gen-9", "Intel", 0, K::Other, "WebGPU", "gen-9"), GpuClass::Low),
        (adapter("nvidia turing", "NVIDIA", 0, K::Other, "WebGPU", "turing"), GpuClass::High),
    ];
    for (info, class) in &gpus {
        c.check(GpuClass::of(info) == *class, || format!("{} ({}) is {:?}, not {:?}", info.name, info.backend, GpuClass::of(info), class));
    }
    // HD 610 and UHD 615: the choice that held 60 frames a second on the HD 610 (wave 3), the RTX: the full picture
    let full = (Some(Shadows::DEFAULT), 100);
    let weak = (Some(Shadows::BASIS), 75);
    let level_of = |i: &gpu::AdapterInfo| if i.backend == "WebGPU" { Level::Basis } else { Level::Voll };
    let on = |i: &gpu::AdapterInfo| {
        let r = auto.resolve(&Quality::for_adapter(i, level_of(i)));
        (r.shadows, r.scale)
    };
    c.check(on(&gpus[0].0) == full && on(&gpus[4].0) == weak && on(&gpus[5].0) == weak, || format!("RTX {:?}, HD 610 {:?}, UHD 615 {:?}", on(&gpus[0].0), on(&gpus[4].0), on(&gpus[5].0)));
    // the settings file: "automatic" is 0, an older file's 100 stays 100 (it may have been chosen), nonsense is automatic
    let mut ini = base::Ini::new();
    crate::app::settings::Options::default().store(&mut ini, "game1");
    let back = crate::app::settings::Options::load(&ini, "game1").gfx;
    let mut old = base::Ini::new();
    old.set("game1", "scale", "100");
    old.set("game1", "shadows", "auto");
    let was = crate::app::settings::Options::load(&old, "game1").gfx;
    c.check(ini.get("game1", "scale") == Some("0") && back == auto && was.scale == 100 && was.shadows == ShadowMode::Auto, || format!("through the file: {:?} ({:?}), an older file {:?}", back, ini.get("game1", "scale"), was));
    c.note(&format!("automatic: {} GPUs named, classes and levels resolved", gpus.len()));
}

pub fn run(c: &mut Ctx) {
    automatic(c);
    let v = View::new(game1_core::map::werft());
    for w in 0..WEAPONS as u8 {
        layout(c, &v, w);
    }
    let dev = match device("render") {
        Ok(d) => d,
        Err(e) => {
            out(&format!("  render: SKIP: {}\n", e));
            return;
        }
    };
    let (w, h) = (480u32, 270u32);
    let mut v = View::new(game1_core::map::werft());
    // (the full picture on every GPU, as before the automatic choice by the GPU's class; that one below)
    v.gfx = Gfx { shadows: ShadowMode::High, fxaa: true, scale: 100 };
    if let Err(e) = v.attach_to(&dev) {
        c.check(false, || format!("attach: {}", e));
        return;
    }
    let mut off = match Off::new(&dev, w, h) {
        Ok(o) => o,
        Err(e) => {
            c.check(false, || format!("target: {}", e));
            return;
        }
    };
    let mut shot = |v: &mut View, f: Frame, c: &mut Ctx| -> Vec<u8> {
        v.frame = f;
        match off.frame(&dev, v, true, true) {
            Ok(Some(img)) => img,
            r => {
                c.check(false, || format!("frame: {:?}", r.err()));
                vec![0; (w * h * 4) as usize]
            }
        }
    };
    let empty = shot(&mut v, test_frame(), c);
    let again = shot(&mut v, test_frame(), c);
    c.check(empty == again, || "the same frame twice gave other pixels".into());
    // the sky: the top row is the clear colour (linear light, encoded to sRGB codes by render3d: one colour, blue
    // above red)
    let want = [empty[0] as i32, empty[1] as i32, empty[2] as i32];
    c.check(want[0] > want[2] + 30, || format!("the sky's corner is not blue: B G R {:?}", want));
    let mut skyish = 0;
    for x in 0..w {
        let i = (x * 4) as usize;
        if (0..3).all(|k| (empty[i + k] as i32 - want[k]).abs() <= 2) {
            skyish += 1;
        }
    }
    c.check(skyish > w * 9 / 10, || format!("{} of {} pixels of the top row are sky ({:?} against {:?}, the middle row {:?})", skyish, w, &empty[..4], want, &empty[(w * h * 2) as usize..(w * h * 2) as usize + 4]));
    // the yard: the lower half is not sky and not one colour
    let mut colours = alloc::collections::BTreeSet::new();
    let mut not_sky = 0;
    for y in h / 2..h {
        for x in (0..w).step_by(7) {
            let i = ((y * w + x) * 4) as usize;
            colours.insert((empty[i] >> 3, empty[i + 1] >> 3, empty[i + 2] >> 3));
            if (0..3).any(|k| (empty[i + k] as i32 - want[k]).abs() > 8) {
                not_sky += 1;
            }
        }
    }
    c.check(colours.len() > 12 && not_sky > 0, || format!("the yard: {} colours, {} pixels not sky", colours.len(), not_sky));
    // figures change the middle of the picture
    let mut f = test_frame();
    f.figures = test_figures(6, 0.5);
    let with = shot(&mut v, f.clone(), c);
    let d = diff(&empty, &with, w, [0, h / 4, w, h]);
    c.check(d > 600, || format!("six figures changed {} pixels", d));
    // the weapon in front of the camera: the lower right
    let mut g = f.clone();
    g.show_vm = true;
    let vm = shot(&mut v, g.clone(), c);
    let dr = diff(&with, &vm, w, [w / 2, h / 2, w, h]);
    let dl = diff(&with, &vm, w, [0, 0, w / 3, h / 2]);
    c.check(dr > 500 && dl == 0, || format!("the weapon changed {} pixels lower right and {} upper left", dr, dl));
    // particles: an impact in the yard and the own muzzle flash
    v.fx.push(Fx::Impact { at: Vec3::new(0.0, 0.0, 15.0), normal: Vec3::new(0.0, 1.0, 0.0) });
    v.fx.push(Fx::MuzzleOwn { weapon: W_SPARK });
    g.time += 0.05;
    let px = shot(&mut v, g.clone(), c);
    let dp = diff(&vm, &px, w, [0, 0, w, h]);
    c.check(dp > 20, || format!("the particles changed {} pixels", dp));
    c.note(&format!("{} x {}: figures {} px, weapon {} px, particles {} px, instances {}", w, h, d, dr, dp, v.stats.instances));
    // the settings' graphics: one moment, the choices one after the other
    let choice = |v: &mut View, gfx: Gfx, c: &mut Ctx, shot: &mut dyn FnMut(&mut View, Frame, &mut Ctx) -> Vec<u8>| {
        v.gfx = gfx;
        shot(v, Frame { time: g.time + 20.0, ..f.clone() }, c)
    };
    let full = Gfx { shadows: ShadowMode::High, fxaa: true, scale: 100 };
    let base = choice(&mut v, full, c, &mut shot);
    let low = choice(&mut v, Gfx { shadows: ShadowMode::Low, ..full }, c, &mut shot);
    let none = choice(&mut v, Gfx { shadows: ShadowMode::Off, ..full }, c, &mut shot);
    let hard = choice(&mut v, Gfx { fxaa: false, ..full }, c, &mut shot);
    let half = choice(&mut v, Gfx { scale: 50, ..full }, c, &mut shot);
    let back = choice(&mut v, full, c, &mut shot);
    let auto = choice(&mut v, Gfx::default(), c, &mut shot);
    // (what "automatic" is here, chosen by hand: the same pixels)
    let q = v.quality().unwrap_or(render3d::Quality::for_class(render3d::GpuClass::High, gpu::Level::Voll));
    let r = Gfx::default().resolve(&q);
    let mode = match r.shadows {
        None => ShadowMode::Off,
        Some(s) if s == render3d::Shadows::BASIS => ShadowMode::Low,
        _ => ShadowMode::High,
    };
    let by_hand = choice(&mut v, Gfx { shadows: mode, scale: r.scale, ..full }, c, &mut shot);
    let sum = |p: &[u8]| p.iter().map(|x| *x as u64).sum::<u64>();
    let d = |p: &[u8]| diff(&base, p, w, [0, 0, w, h]);
    c.check(base == back, || "back to the first choice: other pixels".into());
    c.check(auto == by_hand, || format!("the automatic choice ({:?}: {:?} at {} %) is not that choice by hand", q.class, mode, r.scale));
    c.note(&format!("automatic here: class {:?}, shadows {:?}, {} %", q.class, mode, r.scale));
    c.check(d(&low) > 50 && diff(&low, &none, w, [0, 0, w, h]) > 50 && sum(&none) > sum(&base).max(sum(&low)), || format!("shadows low: {} pixels, off: {}, brightness {} against {}", d(&low), d(&none), sum(&none), sum(&base)));
    c.check(d(&hard) > 200 && d(&hard) < w * h / 4, || format!("without FXAA: {} pixels", d(&hard)));
    // half: other pixels at the edges, the same picture as a whole, and what a half picture is: each 2 x 2 nearly one colour
    let blur = |p: &[u8]| {
        let mut n = 0u64;
        for y in (0..h - 1).step_by(2) {
            for x in (0..w - 1).step_by(2) {
                let i = ((y * w + x) * 4) as usize;
                n += (p[i] as i32 - p[i + 4] as i32).unsigned_abs() as u64;
            }
        }
        n
    };
    let (a, b) = (sum(&base), sum(&half));
    c.check(d(&half) > 1000 && a.abs_diff(b) < a / 50 && blur(&half) * 5 < blur(&hard) * 4, || format!("half the resolution: {} pixels, brightness {} against {}, steps within pairs {} against {}", d(&half), b, a, blur(&half), blur(&hard)));
    c.note(&format!("graphics, pixels of {} that change: shadows low {}, off {}, no FXAA {}, half the resolution {}", w * h, d(&low), d(&none), d(&hard), d(&half)));
    // (the rest as before the automatic choice by the GPU's class: the full picture on every GPU)
    v.gfx = full;
    // a shell in flight: its model, then its trail; a burst; the figures' weapons differ
    let mut s = test_frame();
    s.time = 30.0;
    let none = shot(&mut v, s.clone(), c);
    let shell = |z: f64| ShellView { key: 5, pos: Vec3::new(0.0, 4.0, z), dir: Vec3::new(0.6, 0.0, -0.8), muzzle: 0.0, own: false, owner: 2 };
    s.shells = vec![shell(16.0)];
    let one = shot(&mut v, s.clone(), c);
    let ds = diff(&none, &one, w, [0, 0, w, h]);
    s.shells = vec![ShellView { pos: shell(16.0).pos + shell(16.0).dir * 2.0, ..shell(16.0) }];
    s.time += 0.08;
    let trail = shot(&mut v, s.clone(), c);
    let dt = diff(&none, &trail, w, [0, 0, w, h]);
    c.check(ds > 20 && dt > ds + 50, || format!("a shell changed {} pixels, with its trail {}", ds, dt));
    s.shells.clear();
    s.time += 10.0;
    let gone = shot(&mut v, s.clone(), c);
    c.check(diff(&none, &gone, w, [0, 0, w, h]) == 0, || "a shell that is gone left something in the picture".into());
    v.fx.push(Fx::Burst { at: Vec3::new(0.0, 1.0, 14.0) });
    s.time += 0.05;
    let burst = shot(&mut v, s.clone(), c);
    let db = diff(&none, &burst, w, [0, 0, w, h]);
    c.check(db > 1000, || format!("a burst changed {} pixels", db));
    let mut held = Vec::new();
    for g in 0..WEAPONS as u8 {
        let mut f = test_frame();
        f.time = 60.0;
        f.figures = vec![(1, Pose { weapon: g, ..test_figures(1, 0.0)[0].1 })];
        held.push(shot(&mut v, f, c));
    }
    let same = (0..WEAPONS).flat_map(|a| (a + 1..WEAPONS).map(move |b| (a, b))).filter(|(a, b)| diff(&held[*a], &held[*b], w, [0, 0, w, h]) < 5).count();
    c.check(same == 0, || format!("{} pairs of weapons look the same in a figure's hand", same));
    c.note(&format!("a shell {} px, with its trail {} px, a burst {} px", ds, dt, db));
    // the teams' jackets: one figure as red, as blue, as nobody's (PALETTE): how much redder than blue its pixels are
    let mut t = test_frame();
    t.time = 70.0;
    let bare = shot(&mut v, t.clone(), c);
    t.figures = vec![(3, test_figures(1, 0.0)[0].1)];
    let mut tints = Vec::new();
    for side in [TEAM_RED, TEAM_BLUE, TEAM_NONE, TEAM_RED] {
        t.sides = if side == TEAM_NONE { Vec::new() } else { vec![(3, side)] };
        let img = shot(&mut v, t.clone(), c);
        let (mut rb, mut n) = (0i64, 0i64);
        // (B G R x)
        for i in (0..img.len()).step_by(4) {
            if (0..3).any(|k| (img[i + k] as i32 - bare[i + k] as i32).abs() > 12) {
                rb += img[i + 2] as i64 - img[i] as i64;
                n += 1;
            }
        }
        tints.push((rb / n.max(1), n));
    }
    c.check(tints[0].1 > 100 && tints[0].0 > tints[1].0 + 40 && tints[2] != tints[0] && tints[2] != tints[1] && tints[3] == tints[0], || format!("the jackets, red minus blue of the figure's pixels (and how many): red team {:?}, blue team {:?}, none {:?}, red again {:?}", tints[0], tints[1], tints[2], tints[3]));
    c.note(&format!("a figure's pixels, red minus blue on the average: red team {}, blue team {}, without a team {} ({} pixels)", tints[0].0, tints[1].0, tints[2].0, tints[0].1));
    // another map: the picture changes; the first one again: the same pixels
    let first = v.map.clone();
    t.figures.clear();
    let before = shot(&mut v, t.clone(), c);
    match crate::t_round::variant(&first, true, 0.0, |_| "") {
        Some(other) => {
            v.set_map(&other);
            let mirrored = shot(&mut v, t.clone(), c);
            v.set_map(&first);
            let back = shot(&mut v, t.clone(), c);
            let dm = diff(&before, &mirrored, w, [0, 0, w, h]);
            c.check(dm > 2000 && back == before, || format!("another map changed {} pixels, the first one again {}", dm, diff(&before, &back, w, [0, 0, w, h])));
            c.note(&format!("the mirrored Werft changed {} pixels, the Werft again none", dm));
        }
        None => {
            c.check(false, || "the mirrored Werft did not build".into());
        }
    }
    // each weapon on other shapes of window: 16:9, 4:3, 21:9, narrow
    for gun in 0..WEAPONS as u8 {
        for size in [(480, 270), (360, 270), (630, 270), (150, 270)] {
            weapon_pixels(c, &dev, &mut v, &f, gun, size);
        }
    }
}
